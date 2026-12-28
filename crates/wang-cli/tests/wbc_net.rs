use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-net"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn net_loopback_and_http_helpers_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let net = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/Net.wang"),
    )
    .unwrap();
    fs::write(scratch.0.join("main.wang"), net).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    support::wbc_archive(&scratch.0, "main.wang", "net.wanglib");
    let wbc = cli(&scratch.0, &["run", "net.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    let normalize = |out: &Output| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|line| {
                if let Some(rest) = line.strip_prefix("tcp listen 127.0.0.1:") {
                    format!("tcp listen 127.0.0.1:{}", if rest.chars().all(|c| c.is_ascii_digit()) { "<port>" } else { rest })
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(normalize(&vm), normalize(&wbc));
    assert!(String::from_utf8_lossy(&vm.stdout).contains("tcp got=ping"));
    assert!(String::from_utf8_lossy(&vm.stdout).contains("udp got=pong"));

    let http = r#"
fn main() {
    const req = "GET /a/b?x=1 HTTP/1.1\r\nHost: example.test\r\n\r\n";
    Io.Println(Http.Method(req));
    Io.Println(Http.Path(req));
    Io.Println(Http.Query(req));
    Io.Println(Http.Header(req, "Host"));
    Io.Println(Http.Response(200, "text/plain", "ok").Len() > 0);
}
"#;
    fs::write(scratch.0.join("http.wang"), http).unwrap();
    let vm = cli(&scratch.0, &["run", "http.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    support::wbc_archive(&scratch.0, "http.wang", "http.wanglib");
    let wbc = cli(&scratch.0, &["run", "http.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(vm.stdout, wbc.stdout);
    assert_eq!(
        String::from_utf8_lossy(&vm.stdout),
        "GET\n/a/b\nx=1\nexample.test\ntrue\n"
    );
}

#[test]
fn net_echo_window_example_matches_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/NetEchoBytes.wang"),
    )
    .unwrap();
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    support::wbc_archive(&scratch.0, "main.wang", "echo.wanglib");
    let wbc = cli(&scratch.0, &["run", "echo.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    let tail = |out: &Output| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(tail(&vm), "sent=5 recv=5 reply=5 match=true");
    assert_eq!(tail(&vm), tail(&wbc));
}

struct HttpOrigin {
    port: u16,
    stop: Arc<AtomicBool>,
    served: Arc<AtomicUsize>,
    requests: Arc<std::sync::Mutex<Vec<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl HttpOrigin {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let stop = Arc::new(AtomicBool::new(false));
        let served = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let thread_stop = Arc::clone(&stop);
        let thread_served = Arc::clone(&served);
        let thread_requests = Arc::clone(&requests);
        let thread = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(20);
            while !thread_stop.load(Ordering::SeqCst) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let mut raw = Vec::new();
                        let mut buf = [0u8; 4096];
                        loop {
                            match stream.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    raw.extend_from_slice(&buf[..n]);
                                    if let Some(pos) =
                                        raw.windows(4).position(|window| window == b"\r\n\r\n")
                                    {
                                        let head = String::from_utf8_lossy(&raw[..pos]).to_string();
                                        let content_length = head
                                            .lines()
                                            .find_map(|line| {
                                                let (key, value) = line.split_once(':')?;
                                                key.eq_ignore_ascii_case("content-length")
                                                    .then(|| value.trim().parse::<usize>().ok())
                                                    .flatten()
                                            })
                                            .unwrap_or(0);
                                        while raw.len() < pos + 4 + content_length {
                                            match stream.read(&mut buf) {
                                                Ok(0) => break,
                                                Ok(n) => raw.extend_from_slice(&buf[..n]),
                                                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                                                Err(_) => break,
                                            }
                                        }
                                        break;
                                    }
                                }
                                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                                Err(_) => break,
                            }
                        }
                        let text = String::from_utf8_lossy(&raw);
                        let line = text.lines().next().unwrap_or("");
                        if let Ok(mut log) = thread_requests.lock() {
                            log.push(line.to_string());
                        }
                        let (status, body) = if line.starts_with("GET /get ") {
                            ("200 OK", "GETBODY")
                        } else if line.starts_with("POST /post ") && text.ends_with("hello") {
                            ("200 OK", "POSTBODY")
                        } else if line.starts_with("GET /fetch ") {
                            ("200 OK", "FETCHBODY")
                        } else {
                            ("404 Not Found", "MISSING")
                        };
                        let response = format!(
                            "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.flush();
                        thread_served.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Self { port, stop, served, requests, thread: Some(thread) }
    }
}

impl Drop for HttpOrigin {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn http_client_and_fetch_builtins_match_vm_and_wbc() {
    let origin = HttpOrigin::start();
    let scratch = Scratch::new();
    let source = r##"fn main() {
    const base = "http://127.0.0.1:__PORT__";
    const get = Http.Get(base + "/get");
    Io.Println("get=" + Json.AsString(Json.Get(get, "body")));
    const post = Http.Post(base + "/post", "hello");
    Io.Println("post=" + Json.AsString(Json.Get(post, "body")));
    const fetch = Net.HttpFetch(base + "/fetch", r#"{}"#);
    Io.Println("fetch=" + Json.AsString(Json.Get(fetch, "Body")));
}
"##
    .replace("__PORT__", &origin.port.to_string());
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let expected = b"get=GETBODY\npost=POSTBODY\nfetch=FETCHBODY\n";
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(
        vm.stdout, expected,
        "VM HTTP requests observed: {:?}",
        origin.requests.lock().map(|log| log.clone()).unwrap_or_default(),
    );
    support::wbc_archive(&scratch.0, "main.wang", "http.wanglib");
    let wbc = cli(&scratch.0, &["run", "http.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(
        wbc.stdout, expected,
        "WBC HTTP requests observed: {:?}",
        origin.requests.lock().map(|log| log.clone()).unwrap_or_default(),
    );
    assert_eq!(origin.served.load(Ordering::SeqCst), 6);
}

#[test]
fn websocket_listener_and_handle_errors_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = r#"fn main() {
    const listener = WebsocketListen("127.0.0.1:0");
    const addr = Net.LocalAddr(listener);
    Io.Println("ws-listen=" + ToString(addr.Len() > 0));
    WebsocketDisconnect(listener);
    Io.Println("ws-closed");
}
"#;
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"ws-listen=true\nws-closed\n");
    support::wbc_archive(&scratch.0, "main.wang", "ws_listen.wanglib");
    let wbc = cli(&scratch.0, &["run", "ws_listen.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);

    let invalid = r#"fn main() {
    WebsocketAccept(999999);
}
"#;
    fs::write(scratch.0.join("invalid.wang"), invalid).unwrap();
    let vm_bad = cli(&scratch.0, &["run", "invalid.wang"]);
    assert!(!vm_bad.status.success(), "{vm_bad:?}");
    let vm_err = String::from_utf8_lossy(&vm_bad.stderr);
    assert!(vm_err.contains("unknown network handle 999999"), "{vm_err}");
    support::wbc_archive(&scratch.0, "invalid.wang", "ws_invalid.wanglib");
    let wbc_bad = cli(&scratch.0, &["run", "ws_invalid.wanglib"]);
    assert!(!wbc_bad.status.success(), "{wbc_bad:?}");
    let wbc_err = String::from_utf8_lossy(&wbc_bad.stderr);
    assert!(wbc_err.contains("unknown network handle 999999"), "{wbc_err}");
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn fetch_http(scratch: &Path, args: &[&str], port: u16) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(scratch)
        .env("WANG_HOME", scratch.join("wang-home"))
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut stream = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => break stream,
            Err(_) if Instant::now() < deadline => {
                if let Ok(Some(status)) = child.try_wait() {
                    let _ = child.kill();
                    panic!("HTTP server exited before accepting connections: {status}");
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("HTTP server did not start on port {port}: {error}");
            }
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
        .write_all(
            b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let _ = child.kill();
    let _ = child.wait();
    response
}

#[test]
fn http_serve_builtin_matches_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = |port: u16| {
        format!(
            r#"fn handle(request: string) -> string {{
    if (Http.Path(request) == "/health") {{
        return Http.Response(200, "text/plain", "ok");
    }}
    return Http.Response(404, "text/plain", "not found");
}}
fn main() {{
    Http.Serve({port}, "handle");
}}
"#
        )
    };
    let vm_port = free_port();
    fs::write(scratch.0.join("vm_server.wang"), source(vm_port)).unwrap();
    let vm_response = fetch_http(&scratch.0, &["run", "vm_server.wang"], vm_port);
    assert!(vm_response.starts_with("HTTP/1.1 200 OK"), "{vm_response:?}");
    assert!(vm_response.ends_with("ok"), "{vm_response:?}");

    let wbc_port = free_port();
    fs::write(scratch.0.join("wbc_server.wang"), source(wbc_port)).unwrap();
    support::wbc_archive(&scratch.0, "wbc_server.wang", "http_serve.wanglib");
    let wbc_response = fetch_http(&scratch.0, &["run", "http_serve.wanglib"], wbc_port);
    assert_eq!(vm_response, wbc_response);
}
