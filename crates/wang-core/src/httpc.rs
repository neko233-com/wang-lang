//! Shared canonical HTTP client implementation; existing Wang core API and tests
//! remain here while native provider qualification is developed independently.
pub use wang_http_client_runtime::{HttpError, HttpRequest, HttpResponse, Proto, request_from_json, send};
pub(crate) use wang_http_client_runtime::{fetch, quic_exchange};

#[cfg(test)]
use std::time::Duration;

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
