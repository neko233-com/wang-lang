//! 统一阻塞 HTTP 客户端：HTTP/1.1、HTTP/2 与 HTTP/3。
//!
//! * h1/h2：reqwest（rustls，ALPN 协商；`Proto::Http11` 强制仅 HTTP/1.1）。
//! * h3：quinn + h3（QUIC/TLS1.3，ALPN `h3`），共享有界 tokio runtime，
//!   对 Wang 宿主保持同步 API。
//!
//! 不做透明降级：调用方指定 `Http3` 而网络/服务器不支持时直接返回错误；
//! `Auto` 只在 h1/h2 的 TLS ALPN 内协商，不做 h3 alt-svc 升级（后续缓存层负责）。

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use h3_quinn::quinn;
use serde_json::Value as JsonValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    /// ALPN 自动协商 h1/h2。
    Auto,
    Http11,
    Http2,
    Http3,
}

impl Proto {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "1" | "1.0" | "1.1" | "h1" | "http1" | "http/1" | "http/1.1" => Some(Self::Http11),
            "2" | "2.0" | "h2" | "http2" | "http/2" => Some(Self::Http2),
            "3" | "3.0" | "h3" | "http3" | "http/3" => Some(Self::Http3),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Http11 => "HTTP/1.1",
            Self::Http2 => "HTTP/2",
            Self::Http3 => "HTTP/3",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub proto: Proto,
    pub timeout: Duration,
    pub ca_pem: Option<String>,
    pub max_response_bytes: usize,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".into(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
            proto: Proto::Auto,
            timeout: Duration::from_secs(30),
            ca_pem: None,
            max_response_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub version: &'static str,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug)]
pub struct HttpError(pub String);

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HttpError {}

impl From<reqwest::Error> for HttpError {
    fn from(e: reqwest::Error) -> Self {
        Self(format!("http1/2 transport: {e}"))
    }
}

pub fn send(req: &HttpRequest) -> Result<HttpResponse, HttpError> {
    match req.proto {
        Proto::Http3 => send_h3(req),
        Proto::Auto | Proto::Http11 | Proto::Http2 => send_h1_h2(req),
    }
}

/// Decode only when the Wang caller requests it. Otherwise preserve the
/// transport bytes and the original Content-Encoding for binary consumers.
pub(crate) fn fetch(req: &HttpRequest, decode: bool) -> Result<HttpResponse, HttpError> {
    if !decode {
        return send(req);
    }
    let mut request = req.clone();
    if !request
        .headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("accept-encoding") || k.eq_ignore_ascii_case("range"))
    {
        request
            .headers
            .push(("accept-encoding".into(), "br, gzip".into()));
    }
    let mut response = send(&request)?;
    if request.method == "HEAD" || matches!(response.status, 204 | 206 | 304) {
        return Ok(response);
    }
    let Some((_, coding)) = response
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-encoding"))
    else {
        return Ok(response);
    };
    use std::io::Read;
    let mut decoded = Vec::new();
    let max = req.max_response_bytes as u64 + 1;
    match coding.trim().to_ascii_lowercase().as_str() {
        "gzip" => flate2::read::MultiGzDecoder::new(&response.body[..])
            .take(max)
            .read_to_end(&mut decoded),
        "br" => brotli::Decompressor::new(&response.body[..], 16384)
            .take(max)
            .read_to_end(&mut decoded),
        "identity" => return Ok(response),
        _ => return Err(HttpError("unsupported response encoding".into())),
    }
    .map_err(|_| HttpError("cannot decompress response".into()))?;
    if decoded.len() > req.max_response_bytes {
        return Err(HttpError(
            "decompressed response exceeds maxResponseBytes".into(),
        ));
    }
    response.headers.retain(|(name, _)| {
        !name.eq_ignore_ascii_case("content-encoding")
            && !name.eq_ignore_ascii_case("content-length")
    });
    response.body = decoded;
    Ok(response)
}

fn send_h1_h2(req: &HttpRequest) -> Result<HttpResponse, HttpError> {
    // Keep connection pools separate by ALPN policy. A private CA applies to
    // exactly one request and must never leak into a shared trust store.
    type Client = reqwest::blocking::Client;
    static POOLS: [std::sync::OnceLock<Client>; 3] = [const { std::sync::OnceLock::new() }; 3];
    let pool = &POOLS[match req.proto {
        Proto::Http11 => 1,
        Proto::Http2 => 2,
        _ => 0,
    }];
    let mut builder = reqwest::blocking::Client::builder()
        .pool_idle_timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(8)
        .redirect(reqwest::redirect::Policy::limited(10));
    builder = match req.proto {
        Proto::Http11 => builder.http1_only(),
        // 对 https 而言 ALPN 仍可协商；prior knowledge 只影响 h2c 明文。
        Proto::Http2 => builder.http2_prior_knowledge(),
        _ => builder,
    };
    if let Some(pem) = &req.ca_pem {
        let certs = reqwest::Certificate::from_pem_bundle(pem.as_bytes())?;
        if certs.is_empty() {
            return Err(HttpError("empty caPem".into()));
        }
        for cert in certs {
            builder = builder.add_root_certificate(cert);
        }
    }
    let client = if req.ca_pem.is_some() {
        builder.build()?
    } else if let Some(client) = pool.get() {
        client.clone()
    } else {
        let client = builder.build()?;
        pool.get_or_init(|| client).clone()
    };

    let mut rb = client
        .request(
            req.method
                .parse()
                .map_err(|_| HttpError(format!("bad method {}", req.method)))?,
            &req.url,
        )
        .timeout(req.timeout);
    for (k, v) in &req.headers {
        rb = rb.header(k, v);
    }
    if let Some(body) = &req.body {
        rb = rb.body(body.clone());
    }
    let resp = rb.send()?;
    let status = resp.status().as_u16();
    let version = match resp.version() {
        reqwest::Version::HTTP_09 | reqwest::Version::HTTP_10 | reqwest::Version::HTTP_11 => {
            "HTTP/1.1"
        }
        reqwest::Version::HTTP_2 => "HTTP/2",
        reqwest::Version::HTTP_3 => "HTTP/3",
        _ => "unknown",
    };
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    use std::io::Read;
    let mut body = Vec::new();
    resp.take(req.max_response_bytes as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|e| HttpError(e.to_string()))?;
    if body.len() > req.max_response_bytes {
        return Err(HttpError("response exceeds maxResponseBytes".into()));
    }
    Ok(HttpResponse {
        status,
        version,
        headers,
        body,
    })
}

fn network_runtime() -> Result<&'static tokio::runtime::Runtime, HttpError> {
    static RT: std::sync::OnceLock<std::io::Result<tokio::runtime::Runtime>> =
        std::sync::OnceLock::new();
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(HttpError(
            "synchronous client called on async runtime".into(),
        ));
    }
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("wang-quic-client")
            .enable_all()
            .build()
    })
    .as_ref()
    .map_err(|e| HttpError(e.to_string()))
}

async fn connect_quic(
    addr: SocketAddr,
    host: &str,
    ca: Option<&str>,
    alpn: &[u8],
) -> Result<(quinn::Endpoint, quinn::Connection), HttpError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(pem) = ca {
        use rustls::pki_types::{pem::PemObject, CertificateDer};
        let mut count = 0;
        for cert in CertificateDer::pem_slice_iter(pem.as_bytes()) {
            roots
                .add(cert.map_err(|_| HttpError("invalid caPem".into()))?)
                .map_err(|_| HttpError("invalid CA".into()))?;
            count += 1;
        }
        if count == 0 {
            return Err(HttpError("empty caPem".into()));
        }
    }
    let mut crypto = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| HttpError(format!("tls versions: {e}")))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    if alpn.is_empty() || alpn.len() > 255 {
        return Err(HttpError("invalid ALPN".into()));
    }
    crypto.alpn_protocols = vec![alpn.to_vec()];
    let quic_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(crypto)
        .map_err(|e| HttpError(format!("quic tls config: {e}")))?;
    let mut client_config = quinn::ClientConfig::new(Arc::new(quic_crypto));
    let mut transport = quinn::TransportConfig::default();
    transport.max_idle_timeout(Some(
        quinn::IdleTimeout::try_from(Duration::from_secs(30))
            .map_err(|e| HttpError(format!("idle timeout: {e}")))?,
    ));
    client_config.transport_config(Arc::new(transport));

    let mut endpoint = quinn::Endpoint::client(SocketAddr::new(
        if addr.is_ipv6() {
            "::".parse().unwrap()
        } else {
            "0.0.0.0".parse().unwrap()
        },
        0,
    ))
    .map_err(|e| HttpError(format!("quic endpoint: {e}")))?;
    endpoint.set_default_client_config(client_config);

    let connection = endpoint
        .connect(addr, host)
        .map_err(|e| HttpError(format!("quic connect setup: {e}")))?
        .await
        .map_err(|e| HttpError(format!("quic connect: {e}")))?;

    Ok((endpoint, connection))
}

pub(crate) fn quic_exchange(d: &JsonValue) -> Result<JsonValue, HttpError> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
    let addr: SocketAddr = d["address"]
        .as_str()
        .ok_or_else(|| HttpError("expected address".into()))?
        .parse()
        .map_err(|_| HttpError("invalid QUIC address".into()))?;
    let default_name = addr.ip().to_string();
    let host = d["serverName"].as_str().unwrap_or(&default_name);
    let ca = d["caPem"].as_str();
    let alpn = d["alpn"].as_str().unwrap_or("wang/1");
    let limit = d["limit"]
        .as_u64()
        .unwrap_or(1024 * 1024)
        .clamp(1, 16 * 1024 * 1024) as usize;
    let timeout = Duration::from_millis(d["timeoutMs"].as_u64().unwrap_or(10000).clamp(1, 300000));
    let text = d["base64"]
        .as_str()
        .ok_or_else(|| HttpError("expected base64".into()))?;
    if text.len() > 24 * 1024 * 1024 {
        return Err(HttpError("QUIC request too large".into()));
    }
    let body = B64
        .decode(text)
        .map_err(|_| HttpError("invalid base64".into()))?;
    network_runtime()?.block_on(async {
        tokio::time::timeout(timeout, async {
            let (_endpoint, connection) = connect_quic(addr, host, ca, alpn.as_bytes()).await?;
            let (mut tx, mut rx) = connection
                .open_bi()
                .await
                .map_err(|e| HttpError(e.to_string()))?;
            let send = async {
                tx.write_all(&body)
                    .await
                    .map_err(|e| HttpError(e.to_string()))?;
                tx.finish().map_err(|e| HttpError(e.to_string()))
            };
            let read = async {
                rx.read_to_end(limit)
                    .await
                    .map_err(|e| HttpError(e.to_string()))
            };
            let (_, data) = tokio::try_join!(send, read)?;
            Ok(serde_json::json!({"base64": B64.encode(data)}))
        })
        .await
        .map_err(|_| HttpError("QUIC timeout".into()))?
    })
}

fn send_h3(req: &HttpRequest) -> Result<HttpResponse, HttpError> {
    let url = reqwest::Url::parse(&req.url).map_err(|e| HttpError(format!("bad url: {e}")))?;
    if url.scheme() != "https" {
        return Err(HttpError("HTTP/3 requires https:// (QUIC + TLS1.3)".into()));
    }
    let host = url
        .host_str()
        .ok_or_else(|| HttpError("missing host".into()))?
        .to_string();
    let port = url.port_or_known_default().unwrap_or(443);
    let path = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_string(),
    };

    let timeout = req.timeout;
    network_runtime()?.block_on(async move {
        tokio::time::timeout(timeout, h3_exchange(req, &host, port, &path))
            .await
            .map_err(|_| HttpError("HTTP/3 request timed out".into()))?
    })
}

async fn h3_exchange(
    req: &HttpRequest,
    host: &str,
    port: u16,
    path: &str,
) -> Result<HttpResponse, HttpError> {
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let addr = resolve_first(host, port).await?;

    let (_endpoint, connection) = connect_quic(addr, host, req.ca_pem.as_deref(), b"h3").await?;
    let h3_quinn_conn = h3_quinn::Connection::new(connection);
    let (mut h3_conn, mut send_request) = h3::client::new(h3_quinn_conn)
        .await
        .map_err(|e| HttpError(format!("h3 handshake: {e}")))?;

    // 驱动控制连接直到结束；请求流本身独立返回。
    let driver = tokio::spawn(async move {
        let _ = h3_conn.wait_idle().await;
    });

    let authority = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    let mut builder = http::Request::builder()
        .method(req.method.as_str())
        .uri(format!("https://{authority}:{port}{path}"));
    for (k, v) in &req.headers {
        builder = builder.header(k.as_str(), v.as_str());
    }
    let request = builder
        .body(())
        .map_err(|e| HttpError(format!("h3 request build: {e}")))?;

    let mut stream = send_request
        .send_request(request)
        .await
        .map_err(|e| HttpError(format!("h3 send: {e}")))?;
    if let Some(body) = &req.body {
        stream
            .send_data(Bytes::copy_from_slice(body))
            .await
            .map_err(|e| HttpError(format!("h3 body: {e}")))?;
    }
    stream
        .finish()
        .await
        .map_err(|e| HttpError(format!("h3 finish: {e}")))?;

    let response = stream
        .recv_response()
        .await
        .map_err(|e| HttpError(format!("h3 response: {e}")))?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();

    let mut body = Vec::new();
    while let Some(mut chunk) = stream
        .recv_data()
        .await
        .map_err(|e| HttpError(format!("h3 data: {e}")))?
    {
        use bytes::Buf;
        while chunk.has_remaining() {
            let bytes = chunk.chunk();
            if bytes.len() > req.max_response_bytes.saturating_sub(body.len()) {
                return Err(HttpError("response exceeds maxResponseBytes".into()));
            }
            body.extend_from_slice(bytes);
            let n = bytes.len();
            chunk.advance(n);
        }
    }

    driver.abort();
    Ok(HttpResponse {
        status,
        version: "HTTP/3",
        headers,
        body,
    })
}

async fn resolve_first(host: &str, port: u16) -> Result<SocketAddr, HttpError> {
    let mut iter = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| HttpError(format!("dns: {e}")))?;
    iter.next()
        .ok_or_else(|| HttpError(format!("dns: no address for {host}")))
}

/// 从 JSON options 读取请求配置。未知字段忽略（前向兼容）。
pub fn request_from_json(url: String, opts: &JsonValue) -> Result<HttpRequest, HttpError> {
    let mut req = HttpRequest::get(url);
    if let Some(ca) = opts.get("caPem") {
        req.ca_pem = Some(
            ca.as_str()
                .filter(|pem| !pem.is_empty() && pem.len() <= 1024 * 1024)
                .ok_or_else(|| HttpError("invalid caPem".into()))?
                .to_owned(),
        );
    }
    if let Some(size) = opts.get("maxResponseBytes") {
        req.max_response_bytes =
            size.as_u64()
                .filter(|&v| v > 0 && v <= 256 * 1024 * 1024)
                .ok_or_else(|| HttpError("invalid maxResponseBytes".into()))? as usize;
    }
    if let Some(method) = opts.get("method").and_then(|v| v.as_str()) {
        req.method = method.to_ascii_uppercase();
    }
    if let Some(proto) = opts.get("proto").and_then(|v| v.as_str()) {
        req.proto = Proto::parse(proto)
            .ok_or_else(|| HttpError(format!("unknown http proto `{proto}` (auto/1.1/2/3)")))?;
    } else if let Some(v) = opts.get("http").and_then(|v| v.as_str()) {
        req.proto =
            Proto::parse(v).ok_or_else(|| HttpError(format!("unknown http version `{v}`")))?;
    }
    if let Some(ms) = opts
        .get("timeoutMs")
        .or_else(|| opts.get("timeout_ms"))
        .and_then(|v| v.as_u64())
    {
        req.timeout = Duration::from_millis(ms.clamp(1, 24 * 60 * 60 * 1000));
    }
    if let Some(body) = opts.get("body") {
        req.body = Some(match body {
            JsonValue::String(s) => s.as_bytes().to_vec(),
            JsonValue::Null => Vec::new(),
            other => other.to_string().into_bytes(),
        });
    }
    if let Some(headers) = opts.get("headers").and_then(|v| v.as_object()) {
        for (k, v) in headers {
            let value = match v {
                JsonValue::String(s) => s.clone(),
                other => other.to_string(),
            };
            req.headers.push((k.clone(), value));
        }
    }
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn proto_parses_user_aliases() {
        assert_eq!(Proto::parse("1.1"), Some(Proto::Http11));
        assert_eq!(Proto::parse("h2"), Some(Proto::Http2));
        assert_eq!(Proto::parse("HTTP/3"), Some(Proto::Http3));
        assert_eq!(Proto::parse(""), Some(Proto::Auto));
        assert_eq!(Proto::parse("quic"), None);
    }

    #[test]
    fn reject_invalid_options_and_bound_decompression() {
        for opts in [
            serde_json::json!({"caPem":""}),
            serde_json::json!({"maxResponseBytes":0}),
            serde_json::json!({"maxResponseBytes":-1}),
        ] {
            assert!(request_from_json("https://example.invalid/".to_owned(), &opts).is_err());
        }
        for limit in [1024, 4096] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            let peer = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut hdr = String::new();
                while !hdr.ends_with("\r\n\r\n") {
                    assert!(std::io::BufRead::read_line(&mut reader, &mut hdr).unwrap() > 0);
                }
                assert!(hdr.to_lowercase().contains("accept-encoding: br, gzip"));
                let mut body = Vec::new();
                {
                    let mut w = brotli::CompressorWriter::new(&mut body, 4096, 4, 20);
                    w.write_all(&[42; 4096]).unwrap();
                }
                write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: br\r\nConnection: close\r\n\r\n",body.len()).unwrap();
                stream.write_all(&body).unwrap();
            });
            let mut req = HttpRequest::get(url);
            req.max_response_bytes = limit;
            let response = fetch(&req, true);
            peer.join().unwrap();
            if limit < 4096 {
                assert!(response.unwrap_err().0.contains("maxResponseBytes"));
            } else {
                assert_eq!(response.unwrap().body, vec![42; 4096]);
            }
        }
    }

    #[test]
    fn json_options_map_to_request() {
        let opts = serde_json::json!({
            "method": "post",
            "proto": "3",
            "timeoutMs": 1234,
            "body": "hi",
            "headers": {"x-test": "1"}
        });
        let req = request_from_json("https://example.com".into(), &opts).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.proto, Proto::Http3);
        assert_eq!(req.timeout, Duration::from_millis(1234));
        assert_eq!(req.body.as_deref(), Some(b"hi".as_slice()));
        assert_eq!(req.headers[0], ("x-test".into(), "1".into()));
    }

    #[test]
    fn http11_call_hits_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            assert!(String::from_utf8_lossy(&buf[..n]).starts_with("GET /ping"));
            let response = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\npong";
            stream.write_all(response.as_bytes()).unwrap();
        });
        let req = HttpRequest {
            method: "GET".into(),
            url: format!("http://127.0.0.1:{port}/ping"),
            headers: Vec::new(),
            body: None,
            proto: Proto::Http11,
            timeout: Duration::from_secs(5),
            ca_pem: None,
            max_response_bytes: 64 * 1024 * 1024,
        };
        let resp = send(&req).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.version, "HTTP/1.1");
        assert_eq!(&resp.body, b"pong");
        server.join().unwrap();
    }

    /// 公网 h2 冒烟：`cargo test -p wang-core --lib httpc -- --ignored`
    #[test]
    #[ignore = "requires public network"]
    fn public_http2_smoke() {
        let req = HttpRequest {
            method: "GET".into(),
            url: "https://www.cloudflare.com/".into(),
            headers: Vec::new(),
            body: None,
            proto: Proto::Http2,
            timeout: Duration::from_secs(15),
            ca_pem: None,
            max_response_bytes: 64 * 1024 * 1024,
        };
        let resp = send(&req).unwrap();
        assert_eq!(resp.version, "HTTP/2");
        assert!(resp.status < 500);
    }

    /// 公网 h3 冒烟：需要服务器与网络同时支持 QUIC。
    #[test]
    #[ignore = "requires public network and UDP/443"]
    fn public_http3_smoke() {
        let req = HttpRequest {
            method: "GET".into(),
            url: "https://cloudflare-quic.com/".into(),
            headers: Vec::new(),
            body: None,
            proto: Proto::Http3,
            timeout: Duration::from_secs(15),
            ca_pem: None,
            max_response_bytes: 64 * 1024 * 1024,
        };
        let resp = send(&req).unwrap();
        assert_eq!(resp.version, "HTTP/3");
        assert!(resp.status < 500);
    }
}
