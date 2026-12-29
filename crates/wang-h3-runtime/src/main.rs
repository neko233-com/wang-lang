// Isolated HTTP3/QUIC feasibility proof, not Wang AOT or a public gateway.
use bytes::{Buf, Bytes};
use h3::error::Code;
use http::{HeaderMap, Request, Response};
use quinn::crypto::rustls::{HandshakeData, QuicClientConfig, QuicServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::{
    error::Error,
    fs,
    future::poll_fn,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    sync::{oneshot, Notify},
    task::JoinSet,
    time::{sleep, timeout},
};
type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const BODY: usize = 262144;
const CHUNK: usize = 8192;
fn file(path: &str) -> Result<Vec<u8>> {
    let m = fs::metadata(path)?;
    if !m.is_file() || m.len() == 0 || m.len() > 16384 {
        return Err("invalid certificate/key input size".into());
    }
    Ok(fs::read(path)?)
}
fn transport() -> Arc<quinn::TransportConfig> {
    let mut cfg = quinn::TransportConfig::default();
    cfg.max_concurrent_bidi_streams(8u32.into())
        .max_concurrent_uni_streams(8u32.into())
        .stream_receive_window(16384u32.into())
        .receive_window(65536u32.into())
        .send_window(65536)
        .max_idle_timeout(Some(Duration::from_secs(5).try_into().unwrap()))
        .datagram_receive_buffer_size(None)
        .datagram_send_buffer_size(0);
    Arc::new(cfg)
}
fn server_config(cert: &str, key: &str, alpn: Option<&[u8]>) -> Result<quinn::ServerConfig> {
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(file(cert)?)],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(file(key)?)),
    )?;
    tls.alpn_protocols = alpn.into_iter().map(|x| x.to_vec()).collect();
    tls.max_early_data_size = 0;
    let mut config = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls)?));
    config.transport_config(transport());
    Ok(config)
}
fn client_config(ca: &str) -> Result<quinn::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from(file(ca)?))?;
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_root_certificates(roots)
    .with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    tls.enable_early_data = false;
    let mut config = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls)?));
    config.transport_config(transport());
    Ok(config)
}
fn check_alpn(c: &quinn::Connection) -> Result<()> {
    let h = c
        .handshake_data()
        .ok_or("missing handshake data")?
        .downcast::<HandshakeData>()
        .map_err(|_| "wrong handshake type")?;
    if h.protocol.as_deref() != Some(b"h3") {
        return Err("exact h3 ALPN required".into());
    }
    Ok(())
}
fn exact_address(value: &str) -> Result<SocketAddr> {
    let addr: SocketAddr = value.parse()?;
    if !addr.ip().is_loopback() || !addr.is_ipv4() || addr.port() == 0 {
        return Err("numeric IPv4 loopback only".into());
    }
    Ok(addr)
}
fn pattern(at: usize) -> Bytes {
    Bytes::from(
        (at..at + CHUNK)
            .map(|i| (i % 251) as u8)
            .collect::<Vec<_>>(),
    )
}
fn verify_piece(mut b: impl Buf, at: &mut usize) -> Result<()> {
    while b.has_remaining() {
        let chunk = b.chunk();
        if chunk.is_empty() {
            return Err("invalid empty buffer segment".into());
        }
        for x in chunk {
            if *at >= BODY || *x != (*at % 251) as u8 {
                return Err("body byte mismatch".into());
            }
            *at += 1;
        }
        let n = chunk.len();
        b.advance(n);
    }
    Ok(())
}
fn trailer(name: &'static str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(name, "complete".parse().unwrap());
    h
}
fn ok() -> Response<()> {
    Response::builder().status(200).body(()).unwrap()
}
struct Shared {
    held: AtomicBool,
    fast: AtomicBool,
    notified: Notify,
}
async fn serve(cert: &str, key: &str) -> Result<()> {
    let ep = quinn::Endpoint::server(
        server_config(cert, key, Some(b"h3"))?,
        "127.0.0.1:0".parse()?,
    )?;
    let bound = ep.local_addr()?;
    println!("ready {bound}");
    let conn = ep.accept().await.ok_or("no connection")?.await?;
    check_alpn(&conn)?;
    eprintln!("authenticated exact h3");
    let mut builder = h3::server::builder();
    builder.max_field_section_size(16384);
    let mut h3 = builder
        .build(h3_quinn::Connection::new(conn.clone()))
        .await?;
    let shared = Arc::new(Shared {
        held: AtomicBool::new(false),
        fast: AtomicBool::new(false),
        notified: Notify::new(),
    });
    let mut tasks = JoinSet::new();
    // This executable accepts one QUIC connection, four total test streams;
    // at most eight transport-level streams can be retained.
    for _ in 0..4 {
        let resolver = h3.accept().await?.ok_or("early H3 close")?;
        let state = shared.clone();
        tasks.spawn(async move {
            let (r, mut stream) = resolver.resolve_request().await?;
            eprintln!("accepted {}", r.uri().path());
            if r.uri().scheme_str() != Some("https")
                || r.uri().host() != Some("localhost")
                || r.uri().port_u16() != Some(bound.port())
                || r.headers().len() > 128
            {
                return Err("invalid request target/headers".into());
            }
            match r.uri().path() {
                "/hold" => {
                    if r.method() != http::Method::POST || state.held.swap(true, Ordering::SeqCst) {
                        return Err("duplicate hold".into());
                    }
                    if !state.fast.load(Ordering::SeqCst) {
                        state.notified.notified().await;
                    }
                    let mut at = 0;
                    while let Some(b) = stream.recv_data().await? {
                        verify_piece(b, &mut at)?;
                    }
                    if at != BODY
                        || stream
                            .recv_trailers()
                            .await?
                            .and_then(|h| h.get("x-client-proof").cloned())
                            .as_ref()
                            .and_then(|v| v.to_str().ok())
                            != Some("complete")
                    {
                        return Err("missing body/trailer".into());
                    }
                    stream.send_response(ok()).await?;
                    for at in (0..BODY).step_by(CHUNK) {
                        stream.send_data(pattern(at)).await?;
                    }
                    stream.send_trailers(trailer("x-server-proof")).await?;
                    stream.finish().await?;
                }
                "/fast" => {
                    if !state.held.load(Ordering::SeqCst) || state.fast.swap(true, Ordering::SeqCst)
                    {
                        return Err("fast not isolated".into());
                    }
                    stream.send_response(ok()).await?;
                    stream.send_data(Bytes::from_static(b"fast")).await?;
                    stream.finish().await?;
                    state.notified.notify_one();
                }
                "/reset" => {
                    stream.stop_sending(Code::H3_REQUEST_CANCELLED);
                    stream.stop_stream(Code::H3_REQUEST_CANCELLED);
                }
                "/after" => {
                    stream.send_response(ok()).await?;
                    stream.send_data(Bytes::from_static(b"after")).await?;
                    stream.finish().await?;
                }
                _ => return Err("unexpected path".into()),
            }
            Ok::<_, Box<dyn Error + Send + Sync>>(())
        });
    }
    while let Some(r) = tasks.join_next().await {
        r??;
    }
    // Peer receives all stream results before closing; send explicit GOAWAY.
    h3.shutdown(0).await?;
    println!("H3 server four requests, held/fast, trailers/reset/GOAWAY");
    let _ = timeout(Duration::from_secs(3), conn.closed()).await;
    ep.close(0u32.into(), b"proof finished");
    ep.wait_idle().await;
    Ok(())
}
type H3Send = h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>;
fn request(address: SocketAddr, path: &str, post: bool) -> Request<()> {
    Request::builder()
        .method(if post { "POST" } else { "GET" })
        .uri(format!("https://localhost:{}{path}", address.port()))
        .body(())
        .unwrap()
}
async fn get(send: &mut H3Send, addr: SocketAddr, path: &str, expected: &[u8]) -> Result<()> {
    let mut s = send.send_request(request(addr, path, false)).await?;
    s.finish().await?;
    if s.recv_response().await?.status() != 200 {
        return Err("bad response".into());
    }
    let mut seen = 0;
    while let Some(mut b) = s.recv_data().await? {
        while b.has_remaining() {
            let c = b.chunk();
            if seen + c.len() > expected.len() || c != &expected[seen..seen + c.len()] {
                return Err("unexpected short response".into());
            }
            seen += c.len();
            let n = c.len();
            b.advance(n);
        }
    }
    if seen != expected.len() {
        return Err("short body".into());
    }
    Ok(())
}
async fn client(addr: SocketAddr, ca: &str, name: &str) -> Result<()> {
    let mut ep = quinn::Endpoint::client("127.0.0.1:0".parse()?)?;
    ep.set_default_client_config(client_config(ca)?);
    let conn = ep.connect(addr, name)?.await?;
    check_alpn(&conn)?;
    eprintln!("authenticated exact h3");
    let mut builder = h3::client::builder();
    builder.max_field_section_size(16384);
    let (mut driver, mut send) = builder
        .build(h3_quinn::Connection::new(conn.clone()))
        .await?;
    let driving = tokio::spawn(async move { poll_fn(|cx| driver.poll_close(cx)).await });
    let mut upload = send.clone();
    let (tx, rx) = oneshot::channel();
    let sent = Arc::new(AtomicBool::new(false));
    let sent_copy = sent.clone();
    let held = tokio::spawn(async move {
        let mut s = upload.send_request(request(addr, "/hold", true)).await?;
        let _ = tx.send(());
        for at in (0..BODY).step_by(CHUNK) {
            s.send_data(pattern(at)).await?;
        }
        sent_copy.store(true, Ordering::SeqCst);
        s.send_trailers(trailer("x-client-proof")).await?;
        s.finish().await?;
        if s.recv_response().await?.status() != 200 {
            return Err("held response status".into());
        }
        let mut at = 0;
        while let Some(b) = s.recv_data().await? {
            verify_piece(b, &mut at)?;
        }
        if at != BODY
            || s.recv_trailers()
                .await?
                .and_then(|h| h.get("x-server-proof").cloned())
                .as_ref()
                .and_then(|v| v.to_str().ok())
                != Some("complete")
        {
            return Err("held body/trailer".into());
        }
        Ok::<_, Box<dyn Error + Send + Sync>>(())
    });
    rx.await?;
    eprintln!("held upload launched");
    sleep(Duration::from_millis(50)).await;
    if sent.load(Ordering::SeqCst) {
        return Err("pressure fixture invalid: upload completed before fast".into());
    }
    get(&mut send, addr, "/fast", b"fast").await?;
    eprintln!("fast passed");
    held.await??;
    eprintln!("held passed");
    let mut reset = send.send_request(request(addr, "/reset", false)).await?;
    reset.finish().await?;
    if reset.recv_response().await.is_ok() {
        return Err("cancelled stream accepted".into());
    }
    get(&mut send, addr, "/after", b"after").await?;
    println!("H3 client held-stream pressure, fast independent, 256KiB both ways, trailers, reset and same connection after");
    // Give the bounded server driver time to emit its GOAWAY after all data.
    sleep(Duration::from_millis(100)).await;
    drop(send);
    conn.close(0u32.into(), b"done");
    driving.abort();
    let _ = driving.await;
    ep.wait_idle().await;
    Ok(())
}
async fn reject_server(cert: &str, key: &str, mode: &str) -> Result<()> {
    let alpn = if mode == "wrong" {
        Some(b"hq".as_slice())
    } else if mode == "missing" {
        None
    } else {
        Some(b"h3".as_slice())
    };
    let ep = quinn::Endpoint::server(server_config(cert, key, alpn)?, "127.0.0.1:0".parse()?)?;
    println!("ready {}", ep.local_addr()?);
    match ep.accept().await.ok_or("no incoming")?.await {
        Ok(c) => {
            if timeout(Duration::from_millis(500), c.accept_bi())
                .await
                .is_ok_and(|x| x.is_ok())
            {
                return Err("negative dispatched app stream".into());
            }
            c.close(0u32.into(), b"negative done");
        }
        Err(_) => {}
    }
    ep.close(0u32.into(), b"done");
    ep.wait_idle().await;
    println!("negative origin zero app bidi streams");
    Ok(())
}
async fn reject_client(addr: SocketAddr, ca: &str, name: &str) -> Result<()> {
    let mut ep = quinn::Endpoint::client("127.0.0.1:0".parse()?)?;
    ep.set_default_client_config(client_config(ca)?);
    let result = ep.connect(addr, name)?.await;
    if let Ok(c) = result {
        if check_alpn(&c).is_ok() {
            return Err("negative authenticated unexpectedly".into());
        }
        c.close(0u32.into(), b"alpn rejected");
    }
    ep.close(0u32.into(), b"done");
    ep.wait_idle().await;
    println!("negative client rejected before app");
    Ok(())
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let run = async {
        match args.as_slice(){
            [_,mode,cert,key] if mode=="server"=>serve(cert,key).await,
            [_,mode,addr,ca,name] if mode=="client"=>client(exact_address(addr)?,ca,name).await,
            [_,mode,cert,key,alpn] if mode=="reject-server"=>reject_server(cert,key,alpn).await,
            [_,mode,addr,ca,name] if mode=="reject-client"=>reject_client(exact_address(addr)?,ca,name).await,
            _=>Err("usage: server CERT KEY | client ADDR CA NAME | reject-server CERT KEY MODE | reject-client ADDR CA NAME".into()),
        }
    };
    timeout(Duration::from_secs(10), run).await?
}
