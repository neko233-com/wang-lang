//! Real loopback clients with a private CA, no global trust changes.
use super::*;
use crate::httpc;
use rcgen::{BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose};
use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    thread,
};

// Both tests own the same process-local TCP listener and route registry.
static TCP_HTTP_TEST_SERIAL: Mutex<()> = Mutex::new(());

struct TestRoot(PathBuf);
impl Drop for TestRoot {
    fn drop(&mut self) {
        let _ = io("tcp_close", &V::Null);
        let _ = fs::remove_dir_all(&self.0);
    }
}
// Use a fresh, short-lived loopback identity with explicit server usage.
// No private keys are committed and platform verification stays enabled.
fn loopback_identity(cert: &Path, key: &Path) -> String {
    let now = time::OffsetDateTime::now_utc();
    let mut issuer = CertificateParams::default();
    issuer.distinguished_name = DistinguishedName::new();
    issuer.distinguished_name.push(DnType::CommonName, "Wang loopback test CA");
    issuer.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    issuer.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    issuer.not_before = now - time::Duration::days(1);
    issuer.not_after = now + time::Duration::days(7);
    let signer = KeyPair::generate().unwrap();
    let ca = issuer.self_signed(&signer).unwrap();
    let mut server = CertificateParams::new(vec!["localhost".into(), "127.0.0.1".into()]).unwrap();
    server.distinguished_name = DistinguishedName::new();
    server.distinguished_name.push(DnType::CommonName, "localhost");
    server.not_before = now - time::Duration::hours(1);
    server.not_after = now + time::Duration::days(1);
    server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    server.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let pair = KeyPair::generate().unwrap();
    let leaf = server.signed_by(&pair, &ca, &signer).unwrap();
    fs::write(cert, leaf.pem()).unwrap();
    fs::write(key, pair.serialize_pem()).unwrap();
    ca.pem()
}
fn call(name: &str, data: V) -> V {
    let op = super::super::operation(name).expect("registered Wang primitive");
    super::super::dispatch(op, &data).unwrap_or(V::Null)
}
fn fetch(
    port: u64,
    proto: &str,
    ca: Option<&str>,
    path: &str,
    mut opts: V,
) -> thread::JoinHandle<httpc::HttpResponse> {
    opts["proto"] = json!(proto);
    opts["timeoutMs"] = json!(6000);
    let scheme = if let Some(pem) = ca {
        opts["caPem"] = json!(pem);
        "https"
    } else {
        "http"
    };
    let req =
        httpc::request_from_json(format!("{scheme}://127.0.0.1:{port}{path}"), &opts).unwrap();
    thread::spawn(move || httpc::send(&req).unwrap())
}

#[test]
fn tcp_loopback_tls_plain_streaming_and_shutdown() {
    let _serial = TCP_HTTP_TEST_SERIAL.lock().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../build")
        .join(format!(
            "tcp-http-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
    fs::create_dir_all(&root).unwrap();
    let fixture = TestRoot(root);
    let cert = fixture.0.join("cert.pem");
    let key = fixture.0.join("key.pem");
    let ca = loopback_identity(&cert, &key);
    let mut config = json!({"address":"127.0.0.1:0","cert":cert,"key":key,
        "maxConnections":12,"maxStreams":2,"timeoutMs":5000});
    let mut bad = config.clone();
    bad["key"] = json!(cert);
    assert!(call("Sys.Http2Listen", bad).is_null());
    config["maxStreams"] = json!(0);
    assert!(call("Sys.Http2Listen", config.clone()).is_null());
    config["maxStreams"] = json!(2);
    let port = call("Sys.Http2Listen", config).as_u64().unwrap();
    assert!(is_listening());
    assert!(call("Sys.Http2Accept", json!(2)).is_null());
    let untrusted = httpc::request_from_json(
        format!("https://127.0.0.1:{port}/"),
        &json!({"proto":"2","timeoutMs":1800}),
    )
    .unwrap();
    assert!(httpc::send(&untrusted).is_err());

    let first = fetch(
        port,
        "2",
        Some(&ca),
        "/items?q=%E9%9B%AA",
        json!({"method":"POST","body":"{\"id\":7}"}),
    );
    let item = call("Sys.Http2Accept", json!(5000));
    assert_eq!(item["protocol"], "HTTP/2");
    assert_eq!(item["path"], "/items");
    assert_eq!(item["query"]["q"], "雪");
    assert!(is_request(item["rid"].as_u64().unwrap()));
    let get_body = json!({"rid":item["rid"],"limit":32});
    assert_eq!(call("Sys.HttpBody", get_body.clone()), json!({"id":7}));
    assert!(call("Sys.HttpBody", get_body).is_null());

    let path = fixture.0.join("file.bin");
    let blob: Vec<_> = (0..180000).map(|i| (i % 251) as u8).collect();
    fs::write(&path, &blob).unwrap();
    let second = fetch(
        port,
        "1.1",
        Some(&ca),
        "/range",
        json!({"headers":{"Range":"bytes=4-151001"}}),
    );
    let get = call("Sys.Http2Accept", json!(4000));
    assert_eq!(get["protocol"], "HTTP/1.1");
    assert_eq!(get["headers"]["range"], "bytes=4-151001");
    let overload = fetch(port, "2", Some(&ca), "/full", json!({})).join().unwrap();
    assert_eq!(overload.status, 503);
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":get["rid"],"status":200,
        "headers":{},"file":path,"range":get["headers"]["range"]})
        ),
        true
    );
    let range = second.join().unwrap();
    assert_eq!(range.version, "HTTP/1.1");
    assert_eq!(range.status, 206);
    assert_eq!(range.body, &blob[4..=151001]);
    let reply = json!({"rid":item["rid"],"status":201,"headers":{},"text":"ready"});
    assert_eq!(call("Sys.HttpReply", reply.clone()), true);
    assert!(call("Sys.HttpReply", reply).is_null());
    let response = first.join().unwrap();
    assert_eq!(response.status, 201);
    assert_eq!(response.version, "HTTP/2");
    assert_eq!(response.body, b"ready");
    assert_eq!(call("Sys.Http2Close", V::Null), true);
    assert!(!is_listening());

    let clear = call(
        "Sys.HttpListen",
        json!({"address":"127.0.0.1:0","timeoutMs":5000}),
    )
    .as_u64()
    .unwrap();
    let multipart=format!("--abc\r\nContent-Disposition: form-data; name=\"tags\"\r\n\r\nwind\r\n--abc\r\nContent-Disposition: form-data; name=\"file\"; filename=\"clip.wav\"\r\n\r\n{}\r\n--abc--\r\n","x".repeat(150000));
    let form = fetch(
        clear,
        "2",
        None,
        "/form",
        json!({"method":"POST","headers":{
        "Content-Type":"multipart/form-data; boundary=abc","Content-Length":multipart.len().to_string()},"body":multipart}),
    );
    let post = call("Sys.HttpAccept", json!(4000));
    assert_eq!(post["protocol"], "HTTP/2");
    let upload = call(
        "Sys.HttpForm",
        json!({"rid":post["rid"],"type":post["headers"]["content-type"],"dir":fixture.0,"maxBytes":200000,"maxFiles":1}),
    );
    assert_eq!(upload["fields"]["tags"], "wind");
    assert_eq!(upload["files"][0]["bytes"], 150000);
    assert_eq!(fs::read(fixture.0.join("0")).unwrap(), vec![b'x'; 150000]);
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":post["rid"],"status":204,"headers":{}})
        ),
        true
    );
    assert_eq!(form.join().unwrap().status, 204);

    let pending = fetch(
        clear,
        "1.1",
        None,
        "/pending",
        json!({"method":"POST","body":"{\"key\":23}"}),
    );
    let post = call("Sys.Http2Accept", json!(4000));
    assert_eq!(post["protocol"], "HTTP/1.1");
    assert!(call("Sys.HttpBody", json!({"rid":post["rid"],"limit":2})).is_null());
    assert_eq!(call("Sys.Http2Close", V::Null), true);
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":post["rid"],"status":413,"headers":{}})
        ),
        true
    );
    assert_eq!(pending.join().unwrap().status, 413);
    assert!(!is_listening());
    assert!(ROUTES.lock().unwrap().is_empty());
}

// Use only a bounded raw numeric loopback H1 peer for this admission witness.
fn local_h1_request(port: u16, path: &'static str) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        stream.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
        stream.write_all(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
        let mut raw = Vec::new();
        stream.take(4096).read_to_end(&mut raw).unwrap();
        assert!(raw.len() < 4096);
        raw
    })
}

fn local_h1_response_body(raw: &[u8], status: u16) -> &[u8] {
    let line = raw.windows(2).position(|p| p == b"\r\n").unwrap();
    assert!(raw[..line].starts_with(format!("HTTP/1.1 {status} ").as_bytes()));
    let headers = raw.windows(4).position(|p| p == b"\r\n\r\n").unwrap();
    &raw[headers + 4..]
}

struct CloseTcpFixture;
impl Drop for CloseTcpFixture {
    fn drop(&mut self) {
        let _ = io("tcp_close", &V::Null);
    }
}

#[test]
fn tcp_unaccepted_timeout_releases_pending_admission() {
    let _serial = TCP_HTTP_TEST_SERIAL.lock().unwrap();
    let port = io("tcp_listen", &json!({"address":"127.0.0.1:0",
        "maxConnections":2,"maxStreams":1,"timeoutMs":500})).unwrap().as_u64().unwrap() as u16;
    let _fixture = CloseTcpFixture;
    // No accept calls: wait for this unaccepted route to expire and receive 504.
    let expired = local_h1_request(port, "/expired").join().unwrap();
    assert!(local_h1_response_body(&expired, 504).is_empty());
    let queue = LISTENER.lock().unwrap().as_ref().unwrap().queue.clone();
    assert!(ROUTES.lock().unwrap().is_empty());
    // Old behavior leaves this queue full despite every route being retired.
    assert!(queue.is_empty_for_test());
    let fresh = local_h1_request(port, "/fresh");
    let desc = io("tcp_accept", &json!(2000)).unwrap();
    assert_eq!(desc["path"], "/fresh");
    assert_eq!(desc["protocol"], "HTTP/1.1");
    assert_eq!(io("reply", &json!({"rid":desc["rid"],"status":201,"headers":{},"text":"ok"})).unwrap(), true);
    assert_eq!(local_h1_response_body(&fresh.join().unwrap(), 201), b"ok");
    assert!(queue.is_empty_for_test());
    assert!(ROUTES.lock().unwrap().is_empty());
    assert_eq!(io("tcp_close", &V::Null).unwrap(), true);
}
