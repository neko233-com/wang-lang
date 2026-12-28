//! Real TLS and UDP loopback. Reuse only the repository's private test CA
//! fixture. No system trust-store writes, external network or TLS override.
use super::*;
use crate::httpc;
use base64::engine::general_purpose::STANDARD;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    thread,
};

const CA: &str = include_str!("../../../wang-cli/tests/fixtures/https/ca.pem");
const CERT: &[u8] = include_bytes!("../../../wang-cli/tests/fixtures/https/server.der");
const KEY: &[u8] = include_bytes!("../../../wang-cli/tests/fixtures/https/server.key.der");

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build");
        fs::create_dir_all(&root).unwrap();
        let dir = root.join(format!(
            "quic-test-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self(dir);
        fixture.pem("cert.pem", "CERTIFICATE", CERT);
        fixture.pem("key.pem", "PRIVATE KEY", KEY);
        fixture
    }

    fn pem(&self, path: &str, name: &str, bytes: &[u8]) {
        let mut text = format!("-----BEGIN {name}-----\n");
        for line in STANDARD.encode(bytes).as_bytes().chunks(64) {
            text.push_str(std::str::from_utf8(line).unwrap());
            text.push('\n');
        }
        text.push_str(&format!("-----END {name}-----\n"));
        fs::write(self.0.join(path), text).unwrap();
    }

    fn config(&self) -> V {
        json!({"address":"127.0.0.1:0","cert":self.0.join("cert.pem"), "key":self.0.join("key.pem"),
            "maxConnections":16,"maxStreams":16,"timeoutMs":5000})
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = io("h3_close", &V::Null);
        let _ = io("quic_shutdown", &V::Null);
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(name: &str, value: V) -> V {
    let op = super::super::operation(name).expect("Wang builtin not registered");
    super::super::dispatch(op, &value).unwrap_or(V::Null)
}

fn fetch(port: u64, path: &str, mut opts: V) -> thread::JoinHandle<httpc::HttpResponse> {
    opts["proto"] = json!("3");
    opts["caPem"] = json!(CA);
    opts["timeoutMs"] = json!(5000);
    let req = httpc::request_from_json(format!("https://127.0.0.1:{port}{path}"), &opts).unwrap();
    thread::spawn(move || httpc::send(&req).unwrap())
}

#[test]
fn verified_tls_loopback_h3_and_quic() {
    let fixture = Fixture::new();
    let mut config = fixture.config();
    config["maxStreams"] = json!(0);
    assert!(call("Sys.Http3Listen", config).is_null());
    let mut config = fixture.config();
    config["key"] = config["cert"].clone();
    assert!(call("Sys.Http3Listen", config).is_null());
    let port = call("Sys.Http3Listen", fixture.config()).as_u64().unwrap();
    assert!(call("Sys.Http3Accept", json!(2)).is_null());
    // No implicit fallback to cleartext or public trust for this private CA.
    let untrusted = httpc::request_from_json(
        format!("https://127.0.0.1:{port}/"),
        &json!({"proto":"3","timeoutMs":1500}),
    )
    .unwrap();
    assert!(httpc::send(&untrusted).is_err());

    // Complete a second request before replying to the first. A single
    // blocked connection must not hold up dispatch or monopolize a worker.
    let first = fetch(
        port,
        "/items?q=%E9%9B%AA",
        json!({"method":"POST",
        "headers":{"X-Test":"item","Accept-Encoding":"gzip"},"body":"{\"id\":7}"}),
    );
    let desc = call("Sys.Http3Accept", json!(5000));
    assert_eq!(desc["protocol"], "HTTP/3");
    assert_eq!(desc["path"], "/items");
    assert_eq!(desc["method"], "POST");
    assert_eq!(desc["query"]["q"], "雪");
    assert_eq!(desc["peer"], "127.0.0.1");
    assert_eq!(desc["headers"]["x-test"], "item");
    let rid = desc["rid"].clone();
    assert_eq!(
        call("Sys.HttpBody", json!({"rid":rid,"limit":128})),
        json!({"id":7})
    );
    assert!(call("Sys.HttpBody", json!({"rid":rid,"limit":128})).is_null());
    let path = fixture.0.join("range.bin");
    let content = (0..140000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    fs::write(&path, &content).unwrap();
    let second = fetch(
        port,
        "/range",
        json!({"headers":{"Range":"bytes=5-135000"}}),
    );
    let get = call("Sys.Http3Accept", json!(3000));
    assert_eq!(get["path"], "/range");
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":get["rid"],"status":200,
        "headers":{},"file":path,"range":get["headers"]["range"]})
        ),
        true
    );
    let range = second.join().unwrap();
    assert_eq!(range.version, "HTTP/3");
    assert_eq!(range.status, 206);
    assert_eq!(range.body, &content[5..=135000]);
    let data = "stream reply ".repeat(256);
    let reply = json!({"rid":rid,"status":200,"headers":{"Content-Type":"text/plain"},
        "text":data,"compress":true});
    assert_eq!(call("Sys.HttpReply", reply.clone()), true);
    assert!(call("Sys.HttpReply", reply).is_null());
    let result = first.join().unwrap();
    assert_eq!(result.status, 200);
    assert!(result
        .headers
        .iter()
        .any(|(k, v)| k == "content-encoding" && v == "gzip"));
    assert!(result
        .headers
        .iter()
        .any(|(k, v)| k == "vary" && v == "Accept-Encoding"));
    let mut decoded = String::new();
    flate2::read::GzDecoder::new(&result.body[..])
        .read_to_string(&mut decoded)
        .unwrap();
    assert_eq!(decoded, data);

    let oversized = fetch(
        port,
        "/limit",
        json!({"method":"POST","body":"{\"id\":123}"}),
    );
    let desc = call("Sys.Http3Accept", json!(3000));
    assert!(call("Sys.HttpBody", json!({"rid":desc["rid"],"limit":3})).is_null());
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":desc["rid"],"status":413,"headers":{}})
        ),
        true
    );
    assert_eq!(oversized.join().unwrap().status, 413);

    let multipart="--abc\r\nContent-Disposition: form-data; name=\"tags\"\r\n\r\nwind\r\n--abc\r\nContent-Disposition: form-data; name=\"file\"; filename=\"one.wav\"\r\n\r\nraw\r\n--abc--\r\n";
    let form = fetch(
        port,
        "/upload",
        json!({"method":"POST","headers":{"Content-Type":"multipart/form-data; boundary=abc",
        "Content-Length":multipart.len().to_string()},"body":multipart}),
    );
    let desc = call("Sys.Http3Accept", json!(3000));
    let parsed = call(
        "Sys.HttpForm",
        json!({"rid":desc["rid"],"type":desc["headers"]["content-type"],
        "dir":fixture.0,"maxBytes":4096,"maxFiles":1}),
    );
    assert_eq!(parsed["fields"]["tags"], "wind");
    assert_eq!(parsed["files"][0]["bytes"], 3);
    assert_eq!(fs::read(fixture.0.join("0")).unwrap(), b"raw");
    assert_eq!(
        call(
            "Sys.HttpReply",
            json!({"rid":desc["rid"],"status":204,"headers":{}})
        ),
        true
    );
    assert_eq!(form.join().unwrap().status, 204);
    assert_eq!(call("Sys.Http3Close", V::Null), true);

    let raw_port = call("Sys.QuicListen", fixture.config()).as_u64().unwrap();
    let payload = b"\x00\xFFquic\r\n";
    let address = format!("127.0.0.1:{raw_port}");
    let mut exchange = json!({"address":address,"caPem":CA,"serverName":"localhost",
        "base64":B64.encode(payload),"limit":64,"timeoutMs":4000});
    exchange["alpn"] = json!("other-protocol");
    assert!(call("Sys.QuicExchange", exchange.clone()).is_null());
    exchange["alpn"] = json!("wang/1");
    let client = thread::spawn(move || call("Sys.QuicExchange", exchange));
    let desc = call("Sys.QuicAccept", json!(4000));
    assert_eq!(desc["peer"], "127.0.0.1");
    assert!(desc["connection"].is_u64());
    let sid = desc["sid"].clone();
    let mut received = Vec::new();
    for _ in 0..8 {
        let read = call("Sys.QuicRead", json!({"sid":sid,"limit":3}));
        if read["eof"] == true {
            break;
        }
        received.extend(B64.decode(read["base64"].as_str().unwrap()).unwrap());
    }
    assert_eq!(received, payload);
    assert!(call("Sys.QuicWrite", json!({"sid":sid,"base64":"?!"})).is_null());
    assert!(call("Sys.HttpBody", json!({"rid":sid,"limit":32})).is_null());
    for part in [b"reply".as_slice(), payload.as_slice()] {
        assert_eq!(
            call(
                "Sys.QuicWrite",
                json!({"sid":sid,"base64":B64.encode(part)})
            ),
            true
        );
    }
    assert_eq!(call("Sys.QuicClose", json!({"sid":sid})), true);
    assert_eq!(
        client.join().unwrap()["base64"],
        B64.encode([b"reply".as_slice(), payload].concat())
    );
    assert!(call("Sys.QuicRead", json!({"sid":sid,"limit":1})).is_null());
    assert_eq!(call("Sys.QuicShutdown", V::Null), true);
}
