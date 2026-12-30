//! Local TLS HTTPS Git smart-HTTP fixture with a private test CA. Exercises
//! real `https://` package acquisition over loopback `git upload-pack --stateless-rpc`.
#![cfg(unix)]

#[allow(dead_code)]
mod support;

use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

const CA_PEM: &[u8] = include_bytes!("fixtures/https/ca.pem");
const SERVER_DER: &[u8] = include_bytes!("fixtures/https/server.der");
const SERVER_KEY_DER: &[u8] = include_bytes!("fixtures/https/server.key.der");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("git-https-fixture"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
    auth_denials: Arc<AtomicUsize>,
    auth_accepts: Arc<AtomicUsize>,
    requests: Arc<AtomicUsize>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read_request(
    stream: &mut rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
) -> Option<(String, String, HashMap<String, String>, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = match stream.read(&mut chunk) { Ok(n) => n, Err(e) => { eprintln!("HTTPS DEBUG read err: {e}"); return None; } };
        if n == 0 || buf.len() > 64 * 1024 {
            eprintln!("HTTPS DEBUG eof/oversize n={n} len={}", buf.len());
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let body_start = header_end + 4;
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buf[body_start..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Some((method, target, headers, body))
}

fn handle_request(
    root: &Path,
    method: &str,
    target: &str,
    headers: &HashMap<String, String>,
    body: &[u8],
) -> Result<(String, Vec<u8>), String> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (repo_rel, action) = if let Some(rel) = path.strip_prefix('/').and_then(|p| p.strip_suffix("/info/refs")) {
        (rel, "info/refs")
    } else if let Some(rel) = path.strip_prefix('/').and_then(|p| p.strip_suffix("/git-upload-pack")) {
        (rel, "git-upload-pack")
    } else {
        return Err(format!("unsupported smart HTTP path {path}"));
    };
    let repo = root.join(repo_rel);
    let run_git = |args: &[&str], input: Option<&[u8]>| -> Result<Vec<u8>, String> {
        let mut cmd = Command::new("git");
        cmd.current_dir(root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", root.join("empty.gitconfig"))
            .env("GIT_CONFIG_COUNT", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(args);
        if let Some(protocol) = headers.get("git-protocol") {
            cmd.env("GIT_PROTOCOL", protocol);
        }
        if input.is_some() {
            cmd.stdin(Stdio::piped());
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("spawn git upload-pack: {e}"))?;
        if let Some(input) = input {
            child.stdin.take().unwrap().write_all(input).map_err(|e| e.to_string())?;
        }
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!("git upload-pack failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        Ok(output.stdout)
    };
    let (content_type, response_body) = if method == "GET" && action == "info/refs" && query == "service=git-upload-pack" {
        let mut advert = Vec::new();
        let service = "# service=git-upload-pack\n";
        advert.extend_from_slice(format!("{:04x}{}", 4 + service.len(), service).as_bytes());
        advert.extend_from_slice(b"0000");
        advert.extend_from_slice(&run_git(
            &["upload-pack", "--stateless-rpc", "--advertise-refs", repo.to_str().unwrap()],
            None,
        )?);
        ("application/x-git-upload-pack-advertisement", advert)
    } else if method == "POST" && action == "git-upload-pack" {
        // Git may compress a longer shallow-fetch negotiation request. The
        // small local fixture accepts only identity/gzip and bounds expansion.
        let mut decoded = Vec::new();
        let rpc = match headers.get("content-encoding").map(String::as_str) {
            None | Some("identity") => body,
            Some("gzip") => {
                flate2::read::GzDecoder::new(body).take(1_048_577)
                    .read_to_end(&mut decoded).map_err(|_| "invalid fixture gzip RPC")?;
                if decoded.len() > 1_048_576 { return Err("fixture gzip RPC exceeds limit".into()); }
                decoded.as_slice()
            }
            Some(_) => return Err("unsupported fixture RPC encoding".into()),
        };
        let output = run_git(&["upload-pack", "--stateless-rpc", repo.to_str().unwrap()], Some(rpc))?;
        ("application/x-git-upload-pack-result", output)
    } else {
        return Err(format!("unsupported request {method} {target}"));
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response_body.len()
    );
    Ok((head, response_body))
}

fn start_server(root: PathBuf) -> Server {
    start_server_with_auth(root, Arc::new(AtomicBool::new(false)))
}

fn start_server_with_auth(root: PathBuf, require_auth: Arc<AtomicBool>) -> Server {
    start_server_options(root, require_auth, None)
}

fn start_server_options(root: PathBuf, require_auth: Arc<AtomicBool>, redirect: Option<String>) -> Server {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cert = CertificateDer::from(SERVER_DER.to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(SERVER_KEY_DER.to_vec()));
    let config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("tls versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .expect("server tls config");
    let config = Arc::new(config);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let auth_denials = Arc::new(AtomicUsize::new(0));
    let denial_count = Arc::clone(&auth_denials);
    let auth_accepts = Arc::new(AtomicUsize::new(0));
    let accept_count = Arc::clone(&auth_accepts);
    let requests = Arc::new(AtomicUsize::new(0));
    let request_count = Arc::clone(&requests);
    let thread = thread::spawn(move || {
        while !stop_thread.load(Ordering::SeqCst) {
            let (tcp, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(_) => continue,
            };
            let _ = tcp.set_nonblocking(false);
            let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));
            let Ok(conn) = rustls::ServerConnection::new(Arc::clone(&config)) else { continue };
            let mut stream = rustls::StreamOwned::new(conn, tcp);
            let Some((method, target, headers, body)) = read_request(&mut stream) else { continue };
            request_count.fetch_add(1, Ordering::SeqCst);
            if headers.contains_key("authorization") {
                accept_count.fetch_add(1, Ordering::SeqCst);
            }
            // Synthetic fixture credential only. Never log Authorization headers.
            if require_auth.load(Ordering::SeqCst)
                && headers.get("authorization").map(String::as_str) != Some("Basic Zml4dHVyZTp3YW5nLWZpeHR1cmUtc2VjcmV0")
            {
                denial_count.fetch_add(1, Ordering::SeqCst);
                let _ = stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"fixture\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = stream.flush();
                continue;
            }
            if let Some(location) = &redirect {
                let response = format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
                continue;
            }
            let Ok((response_head, response_body)) = handle_request(&root, &method, &target, &headers, &body) else { continue };
            let _ = stream.write_all(response_head.as_bytes());
            let _ = stream.write_all(&response_body);
            let _ = stream.flush();
        }
    });
    Server { port, stop, thread: Some(thread), auth_denials, auth_accepts, requests }
}

fn wang(app: &Path, home: &Path, extra_env: &[(&str, &str)], args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wang"));
    cmd.current_dir(app)
        .env("WANG_HOME", home)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", app.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT", "0");
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    cmd.args(args).output().unwrap()
}

fn write_app(app: &Path, url: &str) {
    fs::create_dir_all(app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!("[package]\nname='app'\nentry='main.wang'\n[dependencies]\nFixtureLib = {{ git = '{url}', branch = 'main' }}\n"),
    )
    .unwrap();
    fs::write(app.join("main.wang"), "import FixtureLib;\nfn main() { Io.Println(FixtureLib.answer()); }\n").unwrap();
}

#[test]
fn https_origin_installs_verifies_tls_and_updates_over_local_fixture() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin = scratch.0.join("origin");
    fs::create_dir_all(&origin).unwrap();
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    fs::write(
        origin.join("wang.toml"),
        "[package]\nname='library'\nentry='lib.wang'\n",
    )
    .unwrap();
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 7; }\n").unwrap();
    git(&origin, &["add", "wang.toml", "lib.wang"]);
    git(&origin, &["commit", "-qm", "v1"]);
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    git(
        &scratch.0,
        &["clone", "-q", "--bare", origin.to_str().unwrap(), served.join("repo.git").to_str().unwrap()],
    );
    let server = start_server(served.clone());
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let ca = ca.to_str().unwrap();
    let url = format!("https://127.0.0.1:{}/repo.git", server.port);
    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    write_app(&app, &url);

    // Missing CA must fail before any lock is written.
    let untrusted = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "https")], &["get", ".", "--update"]);
    assert!(!untrusted.status.success(), "{untrusted:?}");
    assert!(!app.join("wang.lock").exists());
    // GIT_SSL_NO_VERIFY is scrubbed; it must not disable certificate checks.
    let bypass = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_NO_VERIFY", "1")],
        &["get", ".", "--update"],
    );
    assert!(!bypass.status.success(), "{bypass:?}");
    assert!(!app.join("wang.lock").exists());

    let trusted = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(trusted.status.success(), "{trusted:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"7\n");

    // Advance the origin and refresh the served bare repository.
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 9; }\n").unwrap();
    git(&origin, &["add", "lib.wang"]);
    git(&origin, &["commit", "-qm", "v2"]);
    let bare = served.join("repo.git");
    git(
        &scratch.0,
        &["--git-dir", bare.to_str().unwrap(), "fetch", "-q", "--no-tags", "origin", "+refs/heads/main:refs/heads/main"],
    );
    let advanced = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(advanced.status.success(), "{advanced:?}");
    assert_ne!(fs::read_to_string(app.join("wang.lock")).unwrap(), lock);
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"9\n");
}

#[test]
fn https_origin_selects_stable_requirement_tag_and_updates_within_range() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin = scratch.0.join("origin");
    fs::create_dir_all(&origin).unwrap();
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    fs::write(
        origin.join("wang.toml"),
        "[package]\nname='library'\nentry='lib.wang'\n",
    )
    .unwrap();
    let release = |answer: i32, tag: &str| {
        fs::write(origin.join("lib.wang"), format!("pub fn answer() -> int {{ return {answer}; }}\n")).unwrap();
        git(&origin, &["add", "wang.toml", "lib.wang"]);
        git(&origin, &["commit", "-qm", tag]);
        git(&origin, &["tag", tag]);
    };
    release(7, "v1.0.0");
    release(12, "v1.2.0");
    release(19, "v2.0.0");
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    git(
        &scratch.0,
        &["clone", "-q", "--bare", origin.to_str().unwrap(), served.join("repo.git").to_str().unwrap()],
    );
    let server = start_server(served.clone());
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let ca = ca.to_str().unwrap();
    let url = format!("https://127.0.0.1:{}/repo.git", server.port);
    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!("[package]\nname='app'\nentry='main.wang'\n[dependencies]\nFixtureLib = {{ git = '{url}', require = '^1.0.0' }}\n"),
    )
    .unwrap();
    fs::write(app.join("main.wang"), "import FixtureLib;\nfn main() { Io.Println(FixtureLib.answer()); }\n").unwrap();

    // Tag discovery obeys the same TLS verification: missing CA fails before
    // a lock is written, and an inherited no-verify switch is scrubbed.
    let untrusted = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_NO_VERIFY", "1")],
        &["get", ".", "--update"],
    );
    assert!(!untrusted.status.success(), "{untrusted:?}");
    assert!(!app.join("wang.lock").exists());
    let trusted = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(trusted.status.success(), "{trusted:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(lock.contains("tag = \"v1.2.0\""), "{lock}");
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"12\n");

    // Publish a new stable tag within the requirement to the served bare repo.
    release(18, "v1.3.0");
    let bare = served.join("repo.git");
    git(
        &scratch.0,
        &["--git-dir", bare.to_str().unwrap(), "fetch", "-q", "--tags", "origin", "+refs/heads/main:refs/heads/main"],
    );
    let advanced = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(advanced.status.success(), "{advanced:?}");
    let updated = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(updated.contains("tag = \"v1.3.0\""), "{updated}");
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"18\n");
}

#[test]
fn https_transitive_requirement_selection_and_offline_lock_rebuild() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    let server = start_server(served.clone());
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let ca = ca.to_str().unwrap();
    let base = format!("https://127.0.0.1:{}", server.port);

    let shared_origin = scratch.0.join("shared-origin");
    fs::create_dir_all(&shared_origin).unwrap();
    git(
        &scratch.0,
        &["init", "-q", "--initial-branch=main", "--template=", shared_origin.to_str().unwrap()],
    );
    fs::write(
        shared_origin.join("wang.toml"),
        "[package]\nname='shared'\nentry='lib.wang'\n",
    )
    .unwrap();
    let release = |answer: i32, tag: &str| {
        fs::write(
            shared_origin.join("lib.wang"),
            format!("pub fn answer() -> int {{ return {answer}; }}\n"),
        )
        .unwrap();
        git(&shared_origin, &["add", "wang.toml", "lib.wang"]);
        git(&shared_origin, &["commit", "-qm", tag]);
        git(&shared_origin, &["tag", tag]);
    };
    release(100, "v1.0.0");
    release(120, "v1.2.0");
    release(200, "v2.0.0");
    git(
        &scratch.0,
        &[
            "clone", "-q", "--bare", shared_origin.to_str().unwrap(),
            served.join("shared.git").to_str().unwrap(),
        ],
    );

    let parent_origin = scratch.0.join("parent-origin");
    fs::create_dir_all(&parent_origin).unwrap();
    git(
        &scratch.0,
        &["init", "-q", "--initial-branch=main", "--template=", parent_origin.to_str().unwrap()],
    );
    fs::write(
        parent_origin.join("wang.toml"),
        format!(
            "[package]\nname='parent'\nentry='lib.wang'\n[dependencies]\nShared = {{ git = '{base}/shared.git', require = '^1.0.0' }}\n"
        ),
    )
    .unwrap();
    fs::write(
        parent_origin.join("lib.wang"),
        "import Shared;\npub fn answer() -> int { return Shared.answer() + 1; }\n",
    )
    .unwrap();
    git(&parent_origin, &["add", "wang.toml", "lib.wang"]);
    git(&parent_origin, &["commit", "-qm", "parent v1"]);
    git(
        &scratch.0,
        &[
            "clone", "-q", "--bare", parent_origin.to_str().unwrap(),
            served.join("parent.git").to_str().unwrap(),
        ],
    );

    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!(
            "[package]\nname='app'\nentry='main.wang'\n[dependencies]\nParent = {{ git = '{base}/parent.git', branch = 'main' }}\n"
        ),
    )
    .unwrap();
    fs::write(
        app.join("main.wang"),
        "import Parent;\nfn main() { Io.Println(Parent.answer()); }\n",
    )
    .unwrap();

    let first = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(first.status.success(), "{first:?}");
    let lock = fs::read(app.join("wang.lock")).unwrap();
    let lock_text = String::from_utf8_lossy(&lock);
    assert!(lock_text.contains("tag = \"v1.2.0\""), "{lock_text}");
    assert!(!lock_text.contains("v2.0.0"), "{lock_text}");
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"121\n");

    // The lock alone is enough for ordinary offline get/run/check from the installed cache.
    let offline = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["get", "."]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock);
    let check = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["check", "."]);
    assert!(check.status.success(), "{check:?}");

    // Publish a new tag in the transitive HTTPS dependency and update explicitly.
    release(130, "v1.3.0");
    let bare = served.join("shared.git");
    git(
        &scratch.0,
        &[
            "--git-dir", bare.to_str().unwrap(),
            "fetch", "-q", "--tags", "origin", "+refs/heads/main:refs/heads/main",
        ],
    );
    let advanced = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--update"],
    );
    assert!(advanced.status.success(), "{advanced:?}");
    let updated = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(updated.contains("tag = \"v1.3.0\""), "{updated}");
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"131\n");
}

#[test]
fn https_subpackage_first_install_and_offline_lock_reuse() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    let server = start_server(served.clone());
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let ca = ca.to_str().unwrap();
    let base = format!("https://127.0.0.1:{}", server.port);

    let studio_origin = scratch.0.join("studio-origin");
    fs::create_dir_all(studio_origin.join("libs/render")).unwrap();
    git(
        &scratch.0,
        &["init", "-q", "--initial-branch=main", "--template=", studio_origin.to_str().unwrap()],
    );
    fs::write(
        studio_origin.join("libs/render/wang.toml"),
        "[package]\nname='render'\nentry='lib.wang'\n",
    )
    .unwrap();
    fs::write(
        studio_origin.join("libs/render/lib.wang"),
        "pub fn answer() -> int { return 42; }\n",
    )
    .unwrap();
    git(&studio_origin, &["add", "libs/render/wang.toml", "libs/render/lib.wang"]);
    git(&studio_origin, &["commit", "-qm", "render v1"]);
    let commit = git(&studio_origin, &["rev-parse", "HEAD"]);
    git(
        &scratch.0,
        &[
            "clone", "-q", "--bare", studio_origin.to_str().unwrap(),
            served.join("studio.git").to_str().unwrap(),
        ],
    );

    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!(
            "[package]\nname='app'\nentry='main.wang'\n[dependencies]\nRender = {{ git_package = {{ origin = '{base}/studio.git', branch = 'main', subdir = 'libs/render' }} }}\n"
        ),
    )
    .unwrap();
    fs::write(
        app.join("main.wang"),
        "import Render;\nfn main() { Io.Println(Render.answer()); }\n",
    )
    .unwrap();

    let untrusted = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_NO_VERIFY", "1")],
        &["get", ".", "--install", "Render", "--commit", &commit],
    );
    assert!(!untrusted.status.success(), "{untrusted:?}");
    assert!(!app.join("wang.lock").exists());

    let installed = wang(
        &app,
        &home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca)],
        &["get", ".", "--install", "Render", "--commit", &commit],
    );
    assert!(installed.status.success(), "{installed:?}");
    let lock = fs::read(app.join("wang.lock")).unwrap();
    let text = String::from_utf8_lossy(&lock);
    assert!(text.contains("version = 3"), "{text}");
    assert!(text.contains("subdir = \"libs/render\""), "{text}");
    let run = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "."]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"42\n");
    let offline = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["get", "."]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock);
    let check = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["check", "."]);
    assert!(check.status.success(), "{check:?}");
}

#[test]
fn private_https_auth_denial_preserves_lock_and_ignores_inherited_git_config() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin = scratch.0.join("origin");
    fs::create_dir_all(&origin).unwrap();
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    fs::write(origin.join("wang.toml"), "[package]\nname='library'\nentry='lib.wang'\n").unwrap();
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 7; }\n").unwrap();
    git(&origin, &["add", "wang.toml", "lib.wang"]);
    git(&origin, &["commit", "-qm", "v1"]);
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    let bare = served.join("repo.git");
    git(&scratch.0, &["clone", "-q", "--bare", origin.to_str().unwrap(), bare.to_str().unwrap()]);
    let private = Arc::new(AtomicBool::new(true));
    let server = start_server_with_auth(served, Arc::clone(&private));
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let url = format!("https://127.0.0.1:{}/repo.git", server.port);
    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    write_app(&app, &url);

    // No user keychain/helper is consulted. The fixture deliberately supplies
    // synthetic inherited credentials via untrusted configuration and askpass.
    // The Wang subprocess must scrub these, refuse non-interactively, and
    // preserve existing state instead of leaking the credentials in errors.
    let marker = scratch.0.join("helper-ran");
    let helper = scratch.0.join("askpass.sh");
    fs::write(&helper, "#!/bin/sh\nprintf 'ran' > \"$WANG_FIXTURE_MARKER\"\nprintf 'username=fixture\\npassword=wang-fixture-secret\\n'\n").unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
    let config = scratch.0.join("inherited.gitconfig");
    fs::write(&config, "[http]\nextraHeader = Authorization: Basic Zml4dHVyZTp3YW5nLWZpeHR1cmUtc2VjcmV0\n").unwrap();
    let extra = [
        ("GIT_ALLOW_PROTOCOL", "https"),
        ("GIT_SSL_CAINFO", ca.to_str().unwrap()),
        ("GIT_CONFIG_GLOBAL", config.to_str().unwrap()),
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", "http.extraHeader"),
        ("GIT_CONFIG_VALUE_0", "Authorization: Basic Zml4dHVyZTp3YW5nLWZpeHR1cmUtc2VjcmV0"),
        ("GIT_ASKPASS", helper.to_str().unwrap()),
        ("SSH_ASKPASS", helper.to_str().unwrap()),
        ("WANG_FIXTURE_MARKER", marker.to_str().unwrap()),
    ];
    let verify_denial = |output: Output| {
        assert!(!output.status.success(), "{output:?}");
        for bytes in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(bytes);
            assert!(!text.contains("wang-fixture-secret"));
            assert!(!text.contains("Zml4dHVyZTp3YW5nLWZpeHR1cmUtc2VjcmV0"));
        }
        assert!(!marker.exists(), "untrusted inherited askpass executed");
    };
    verify_denial(wang(&app, &home, &extra, &["get", ".", "--update"]));
    assert!(!app.join("wang.lock").exists(), "authentication denial wrote a new lock");
    let cold_denials = server.auth_denials.load(Ordering::SeqCst);
    assert!(cold_denials > 0, "server never returned an authentication challenge");

    // Public baseline creates an actual lock; the same origin then becomes
    // private while publishing a new commit. Denied update cannot move the pin.
    private.store(false, Ordering::SeqCst);
    let ordinary = [("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca.to_str().unwrap())];
    let initial = wang(&app, &home, &ordinary, &["get", ".", "--update"]);
    assert!(initial.status.success(), "{initial:?}");
    let lock = fs::read(app.join("wang.lock")).unwrap();
    let source = fs::read(app.join("wang.toml")).unwrap();
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 9; }\n").unwrap();
    git(&origin, &["add", "lib.wang"]);
    git(&origin, &["commit", "-qm", "v2"]);
    git(&scratch.0, &["--git-dir", bare.to_str().unwrap(), "fetch", "-q", "--no-tags", "origin", "+refs/heads/main:refs/heads/main"]);
    private.store(true, Ordering::SeqCst);
    verify_denial(wang(&app, &home, &extra, &["get", ".", "--update"]));
    assert!(server.auth_denials.load(Ordering::SeqCst) > cold_denials);
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock);
    assert_eq!(fs::read(app.join("wang.toml")).unwrap(), source);
    let offline = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(offline.stdout, b"7\n");
}

#[test]
fn explicit_private_https_scope_install_update_and_refuse_credential_spill() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    const VALUE: &str = "Basic Zml4dHVyZTp3YW5nLWZpeHR1cmUtc2VjcmV0";
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin = scratch.0.join("origin");
    fs::create_dir_all(origin.join("libs/render")).unwrap();
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    fs::write(origin.join("wang.toml"), "[package]\nname='library'\nentry='lib.wang'\n").unwrap();
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 7; }\n").unwrap();
    fs::write(origin.join("libs/render/wang.toml"), "[package]\nname='render'\nentry='lib.wang'\n").unwrap();
    fs::write(origin.join("libs/render/lib.wang"), "pub fn answer() -> int { return 42; }\n").unwrap();
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-qm", "v1"]);
    git(&origin, &["tag", "v1.0.0"]);
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    let bare = served.join("repo.git");
    git(&scratch.0, &["clone", "-q", "--bare", origin.to_str().unwrap(), bare.to_str().unwrap()]);
    let server = start_server_with_auth(served.clone(), Arc::new(AtomicBool::new(true)));
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let url = format!("https://127.0.0.1:{}/repo.git", server.port);
    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    write_app(&app, &url);
    let auth = scratch.0.join("auth.txt");
    let save_auth = |contents: &str| {
        fs::write(&auth, contents).unwrap();
        fs::set_permissions(&auth, fs::Permissions::from_mode(0o600)).unwrap();
    };
    let call = |app: &Path, home: &Path, auth_file: &Path, args: &[&str]| wang(app, home,
        &[("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca.to_str().unwrap()),
          ("WANG_GIT_HTTPS_AUTH_FILE", auth_file.to_str().unwrap()),
          ("GIT_TRACE_CURL", "1"), ("GIT_TRACE_REDACT", "0")], args);
    let no_secret = |output: &Output| {
        for bytes in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(bytes);
            assert!(!text.contains("wang-fixture-secret"));
            assert!(!text.contains(VALUE));
            assert!(!text.contains(auth.to_str().unwrap()));
        }
    };
    let deny = |output: Output| {
        assert!(!output.status.success(), "{output:?}");
        no_secret(&output);
    };

    // Exact scoping must not match a sibling or longer path sharing the host.
    save_auth(&format!("{url}/other\n{VALUE}\n"));
    deny(call(&app, &home, &auth, &["get", ".", "--update"]));
    assert!(server.auth_denials.load(Ordering::SeqCst) > 0);
    assert_eq!(server.auth_accepts.load(Ordering::SeqCst), 0);
    assert!(!app.join("wang.lock").exists());
    // A sibling repository on the same TLS host must not receive this header.
    save_auth(&format!("{url}\n{VALUE}\n"));
    let sibling = scratch.0.join("sibling");
    let sibling_url = format!("https://127.0.0.1:{}/sibling.git", server.port);
    write_app(&sibling, &sibling_url);
    deny(call(&sibling, &scratch.0.join("sibling-home"), &auth, &["get", ".", "--update"]));
    assert_eq!(server.auth_accepts.load(Ordering::SeqCst), 0);
    assert!(!sibling.join("wang.lock").exists());
    let before = server.requests.load(Ordering::SeqCst);
    // Reject malformed/duplicate entries and the legacy credential-bearing URL.
    save_auth(&format!("{url}\n{VALUE}\n{url}\n{VALUE}\n"));
    deny(call(&app, &home, &auth, &["get", ".", "--update"]));
    save_auth(&format!("{url}\n{VALUE}\nInjected: x\n"));
    deny(call(&app, &home, &auth, &["get", ".", "--update"]));
    save_auth(&format!("{url}\n{VALUE}\n"));
    fs::set_permissions(&auth, fs::Permissions::from_mode(0o644)).unwrap();
    deny(call(&app, &home, &auth, &["get", ".", "--update"]));
    fs::set_permissions(&auth, fs::Permissions::from_mode(0o600)).unwrap();
    let alias = scratch.0.join("auth-link");
    symlink(&auth, &alias).unwrap();
    deny(call(&app, &home, &alias, &["get", ".", "--update"]));
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
    let bad_app = scratch.0.join("bad-app");
    let bad_origin = format!("https://fixture:wang-fixture-secret@127.0.0.1:{}/repo.git", server.port);
    write_app(&bad_app, &bad_origin);
    deny(call(&bad_app, &scratch.0.join("bad-home"), &auth, &["get", ".", "--update"]));
    assert!(!bad_app.join("wang.lock").exists());
    assert_eq!(server.requests.load(Ordering::SeqCst), before);

    // Actual private clone and offline pin.
    let initial = call(&app, &home, &auth, &["get", ".", "--update"]);
    no_secret(&initial);
    assert!(initial.status.success(), "{initial:?}");
    assert!(server.auth_accepts.load(Ordering::SeqCst) > 0);
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(!lock.contains(VALUE));
    assert!(lock.contains(&url));
    let offline = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(offline.stdout, b"7\n");

    // A wrong credential cannot advance a pinned branch.
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 9; }\n").unwrap();
    git(&origin, &["add", "lib.wang"]);
    git(&origin, &["commit", "-qm", "v2"]);
    git(&origin, &["tag", "v1.1.0"]);
    let commit = git(&origin, &["rev-parse", "HEAD"]);
    git(&scratch.0, &["--git-dir", bare.to_str().unwrap(), "fetch", "-q", "--tags", "origin", "+refs/heads/main:refs/heads/main"]);
    save_auth(&format!("{url}\nBasic d3Jvbmc=\n"));
    deny(call(&app, &home, &auth, &["get", ".", "--update"]));
    assert_eq!(fs::read_to_string(app.join("wang.lock")).unwrap(), lock);
    let offline = wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "main.wang"]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(offline.stdout, b"7\n");
    save_auth(&format!("{url}\n{VALUE}\n"));
    let updated = call(&app, &home, &auth, &["get", ".", "--update"]);
    no_secret(&updated);
    assert!(updated.status.success(), "{updated:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(lock.contains(&commit));
    assert!(!lock.contains(VALUE));

    // Tag discovery and independent explicit immutable subpackage install.
    let tagged = scratch.0.join("tagged");
    write_app(&tagged, &url);
    fs::write(tagged.join("wang.toml"), format!("[package]\nname='app'\nentry='main.wang'\n[dependencies]\nFixtureLib={{ git='{url}', require='^1.0.0' }}\n")).unwrap();
    let tagged_home = scratch.0.join("tagged-home");
    let fetched = call(&tagged, &tagged_home, &auth, &["get", ".", "--update"]);
    no_secret(&fetched);
    assert!(fetched.status.success(), "{fetched:?}");
    assert!(fs::read_to_string(tagged.join("wang.lock")).unwrap().contains("v1.1.0"));
    let render = scratch.0.join("render");
    write_app(&render, &url);
    fs::write(render.join("wang.toml"), format!("[package]\nname='app'\nentry='main.wang'\n[dependencies]\nFixtureLib={{ git_package={{ origin='{url}', branch='main', subdir='libs/render' }} }}\n")).unwrap();
    let render_home = scratch.0.join("render-home");
    let installed = call(&render, &render_home, &auth, &["get", ".", "--install", "FixtureLib", "--commit", &commit]);
    no_secret(&installed);
    assert!(installed.status.success(), "{installed:?}");
    let run = wang(&render, &render_home, &[("GIT_ALLOW_PROTOCOL", "none")], &["run", "."]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"42\n");
    // The scoped header belongs only to the child process, never the local
    // checkout config/lock. Inspect the owned tiny cache trees, not real homes.
    fn configs(path: &Path, count: &mut usize) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() { configs(&path, count); }
            else if kind.is_file() && path.file_name().is_some_and(|name| name == "config")
                && path.parent().and_then(Path::file_name).is_some_and(|name| name == ".git")
            {
                *count += 1;
                let config = fs::read_to_string(path).unwrap();
                assert!(!config.to_ascii_lowercase().contains("extraheader"));
                assert!(!config.contains(VALUE));
                assert!(!config.contains("wang-fixture-secret"));
                assert!(!config.contains("auth.txt"));
            }
        }
    }
    let mut config_count = 0;
    for cache in [&home, &tagged_home, &render_home] { configs(cache, &mut config_count); }
    assert!(config_count >= 3);

    // Authenticated redirect must not contact the second origin at all.
    let sink = start_server(served.clone());
    let location = format!("https://127.0.0.1:{}/repo.git/info/refs?service=git-upload-pack", sink.port);
    let redirect = start_server_options(served, Arc::new(AtomicBool::new(true)), Some(location));
    let redirect_url = format!("https://127.0.0.1:{}/redirect.git", redirect.port);
    save_auth(&format!("{redirect_url}\n{VALUE}\n"));
    let redirected = scratch.0.join("redirected");
    write_app(&redirected, &redirect_url);
    deny(call(&redirected, &scratch.0.join("redirected-home"), &auth, &["get", ".", "--update"]));
    assert!(redirect.auth_accepts.load(Ordering::SeqCst) > 0);
    assert_eq!(sink.requests.load(Ordering::SeqCst), 0);
    assert!(!redirected.join("wang.lock").exists());
}

#[test]
fn https_monorepo_required_ranges_share_highest_compatible_exact_checkout() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin = scratch.0.join("origin");
    fs::create_dir_all(origin.join("libs/render")).unwrap();
    fs::create_dir_all(origin.join("libs/input")).unwrap();
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    for name in ["render", "input"] {
        fs::write(origin.join(format!("libs/{name}/wang.toml")),
            format!("[package]\nname='{name}'\nentry='lib.wang'\n")).unwrap();
    }
    let release = |answer: i32, tag: &str| {
        fs::write(origin.join("libs/render/lib.wang"), format!("pub fn answer() -> int {{ return {answer}; }}\n")).unwrap();
        fs::write(origin.join("libs/input/lib.wang"), format!("pub fn answer() -> int {{ return {}; }}\n", answer + 1)).unwrap();
        git(&origin, &["add", "."]);
        git(&origin, &["commit", "-qm", tag]);
        git(&origin, &["tag", tag]);
        git(&origin, &["rev-parse", "HEAD"])
    };
    release(10, "v1.0.0");
    let earlier = release(20, "v1.2.0");
    let common = release(23, "v1.2.3");
    let newer = release(50, "v1.5.0");
    release(90, "v2.0.0");
    let served = scratch.0.join("served");
    fs::create_dir_all(&served).unwrap();
    git(&scratch.0, &["clone", "-q", "--bare", origin.to_str().unwrap(), served.join("monorepo.git").to_str().unwrap()]);
    let server = start_server(served);
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let url = format!("https://127.0.0.1:{}/monorepo.git", server.port);
    let app = scratch.0.join("app");
    let home = scratch.0.join("home");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    let manifest = |render: &str, input: &str| format!(
        "[package]\nname='app'\nentry='main.wang'\n[dependencies]\nRender={{git_package={{origin='{url}', require='{render}', subdir='libs/render'}}}}\nInput={{git_package={{origin='{url}', require='{input}', subdir='libs/input'}}}}\n");
    let good = manifest("^1.0.0", "~1.2.0");
    fs::write(app.join("wang.toml"), &good).unwrap();
    fs::write(app.join("main.wang"), "import Render;\nimport Input;\nfn main() { Io.Println(Render.answer()+Input.answer()); }\n").unwrap();
    let env = [("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca.to_str().unwrap())];
    // Merely requiring a version does not grant network access to ordinary
    // get/check/run in the installed Git member graph.
    let no_pin = wang(&app, &home, &env, &["get", "."]);
    assert!(!no_pin.status.success(), "{no_pin:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst), 0);
    assert!(!app.join("wang.lock").exists());
    let wrong = wang(&app, &home, &env, &["get", ".", "--install", "Render", "--commit", &newer]);
    assert!(!wrong.status.success(), "{wrong:?}");
    assert!(!app.join("wang.lock").exists());
    let installed = wang(&app, &home, &env, &["get", ".", "--install", "Render", "--commit", &common]);
    assert!(installed.status.success(), "{installed:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(lock.contains("version = 3"));
    assert_eq!(lock.matches("tag = \"v1.2.3\"").count(), 2);
    assert_eq!(lock.matches(&common).count(), 2);
    assert!(lock.contains("subdir = \"libs/render\""));
    assert!(lock.contains("subdir = \"libs/input\""));
    assert_eq!(fs::read_dir(home.join("pkg/installed-v1")).unwrap().count(), 1);
    let request_count = server.requests.load(Ordering::SeqCst);
    let offline = [("GIT_ALLOW_PROTOCOL", "none")];
    // One exact shared checkout serves both source packages.
    let run = wang(&app, &home, &offline, &["run", "."]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"47\n");
    for args in [&["get", "."][..], &["check", "."][..]] {
        let result = wang(&app, &home, &offline, args);
        assert!(result.status.success(), "{result:?}");
    }
    // Re-installing a pinned peer with its exact same commit stays offline.
    let again = wang(&app, &home, &offline, &["get", ".", "--install", "Input", "--commit", &common]);
    assert!(again.status.success(), "{again:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst), request_count);
    assert_eq!(fs::read_to_string(app.join("wang.lock")).unwrap(), lock);
    // Independently compatible but inconsistent peers in a pre-existing
    // lock cannot silently select different revisions on ordinary loads.
    let split_lock = lock.replacen("v1.2.3", "v1.2.0", 1).replacen(&common, &earlier, 1);
    fs::write(app.join("wang.lock"), &split_lock).unwrap();
    let split = wang(&app, &home, &offline, &["get", "."]);
    assert!(!split.status.success(), "{split:?}");
    assert!(String::from_utf8_lossy(&split.stderr).contains("E_GIT_VERSION_CONFLICT"));
    assert_eq!(fs::read_to_string(app.join("wang.lock")).unwrap(), split_lock);
    fs::write(app.join("wang.lock"), &lock).unwrap();
    fs::write(app.join("wang.toml"), manifest("^2.0.0", "~1.2.0")).unwrap();
    let conflict = wang(&app, &home, &env, &["get", ".", "--install", "Render", "--commit", &common]);
    assert!(!conflict.status.success(), "{conflict:?}");
    assert_eq!(fs::read_to_string(app.join("wang.lock")).unwrap(), lock);
    assert_eq!(server.requests.load(Ordering::SeqCst), request_count);
    // An unpinned incompatible group has no common remote version and
    // cannot publish a new lock or a new installed checkout.
    let incompatible = scratch.0.join("incompatible");
    fs::create_dir_all(&incompatible).unwrap();
    fs::write(incompatible.join("empty.gitconfig"), "").unwrap();
    fs::write(incompatible.join("wang.toml"), manifest("^2.0.0", "~1.2.0")).unwrap();
    fs::copy(app.join("main.wang"), incompatible.join("main.wang")).unwrap();
    let rejected = wang(&incompatible, &home, &env, &["get", ".", "--install", "Render", "--commit", &common]);
    assert!(!rejected.status.success(), "{rejected:?}");
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("E_GIT_VERSION_NO_MATCH"));
    assert!(!incompatible.join("wang.lock").exists());
    assert_eq!(fs::read_dir(home.join("pkg/installed-v1")).unwrap().count(), 1);
}

#[test]
fn https_explicit_reachable_branch_installs_only_proven_bounded_history() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let served = scratch.0.join("served");
    fs::create_dir(&served).unwrap();
    let server = start_server(served.clone());
    let url = format!("https://127.0.0.1:{}/repo.git", server.port);
    let ca = scratch.0.join("ca.pem");
    fs::write(&ca, CA_PEM).unwrap();
    let env = [("GIT_ALLOW_PROTOCOL", "https"), ("GIT_SSL_CAINFO", ca.to_str().unwrap())];
    let offline = [("GIT_ALLOW_PROTOCOL", "none")];
    let origin = scratch.0.join("origin");
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", origin.to_str().unwrap()]);
    fs::write(origin.join("wang.toml"), "[package]\nname='root'\nentry='lib.wang'\n").unwrap();
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 7; }\n").unwrap();
    let member = origin.join("libs/render");
    fs::create_dir_all(&member).unwrap();
    fs::write(member.join("wang.toml"), format!("[package]\nname='render'\nentry='lib.wang'\n[dependencies]\nRootLib={{git='{url}', branch='main'}}\n")).unwrap();
    fs::write(member.join("lib.wang"), "import RootLib;\npub fn render() -> int { return RootLib.answer(); }\n").unwrap();
    git(&origin, &["add", "wang.toml", "lib.wang", "libs"]);
    git(&origin, &["commit", "-qm", "ancestor"]);
    let ancestor = git(&origin, &["rev-parse", "HEAD"]);
    git(&origin, &["checkout", "-qb", "side"]);
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 99; }\n").unwrap();
    git(&origin, &["commit", "-qam", "unrelated side commit"]);
    let side = git(&origin, &["rev-parse", "HEAD"]);
    git(&origin, &["checkout", "-q", "main"]);
    fs::write(origin.join("lib.wang"), "pub fn answer() -> int { return 9; }\n").unwrap();
    git(&origin, &["commit", "-qam", "current named tip"]);
    let tip = git(&origin, &["rev-parse", "HEAD"]);
    git(&origin, &["tag", "stable", &tip]);

    // Generate a shallow-limit fixture with no new tree blobs and only one
    // Git process, not hundreds of checkouts or real project data.
    let mut fast = Command::new("git");
    fast.current_dir(&origin).env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", scratch.0.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT", "0").arg("fast-import").arg("--quiet")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = fast.spawn().unwrap();
    let mut stream = String::new();
    for mark in 1..=513 {
        let parent = if mark == 1 { tip.clone() } else { format!(":{}", mark - 1) };
        stream.push_str(&format!("commit refs/heads/deep\nmark :{mark}\ncommitter fixture <fixture@example.invalid> 1700000000 +0000\ndata 1\nx\nfrom {parent}\n\n"));
    }
    stream.push_str("done\n");
    child.stdin.take().unwrap().write_all(stream.as_bytes()).unwrap();
    let imported = child.wait_with_output().unwrap();
    assert!(imported.status.success(), "fast-import failed: {imported:?}");
    git(&scratch.0, &["clone", "-q", "--bare", origin.to_str().unwrap(), served.join("repo.git").to_str().unwrap()]);

    let app_for = |name: &str, selector: &str| {
        let app = scratch.0.join(name);
        fs::create_dir(&app).unwrap();
        fs::write(app.join("wang.toml"), format!("[package]\nname='{name}'\nentry='main.wang'\n[dependencies]\nRender={{git_package={{origin='{url}', {selector}, subdir='libs/render'}}}}\n")).unwrap();
        fs::write(app.join("main.wang"), "import Render;\nfn main() { Io.Println(Render.render()); }\n").unwrap();
        app
    };
    let install = |app: &Path, home: &Path, commit: &str, reachable: bool| {
        let mut args = vec!["get", ".", "--install", "Render", "--commit", commit];
        if reachable { args.push("--reachable"); }
        wang(app, home, &env, &args)
    };
    let app = app_for("historical", "branch='main'");
    let home = scratch.0.join("historical-home");
    let refused = install(&app, &home, &ancestor, false);
    assert!(!refused.status.success() && String::from_utf8_lossy(&refused.stderr).contains("exact named Git ref does not match"), "{refused:?}");
    assert!(!app.join("wang.lock").exists());
    let installed = install(&app, &home, &ancestor, true);
    assert!(installed.status.success(), "{installed:?}");
    let lock_path = app.join("wang.lock");
    let lock = fs::read(&lock_path).unwrap();
    let text = toml::from_str::<toml::Value>(std::str::from_utf8(&lock).unwrap()).unwrap();
    assert_eq!(text["version"].as_integer(), Some(3));
    let rows = text["packages"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row["commit"].as_str()==Some(ancestor.as_str())));
    assert_eq!(rows.iter().find(|row| row["name"].as_str()==Some("Render")).unwrap()["subdir"].as_str(), Some("libs/render"));
    let generation = fs::read_dir(home.join("pkg/installed-v1")).unwrap().next().unwrap().unwrap().path();
    let cache = generation.join("repo");
    assert_eq!(git(&cache, &["rev-parse", "HEAD"]), ancestor);
    assert_eq!(git(&cache, &["rev-parse", "refs/wang/install-selected"]), tip);
    assert_eq!(git(&cache, &["config", "--local", "--get", "wang.install-history-mode"]), "reachable-branch-v1");
    let before = server.requests.load(Ordering::SeqCst);
    let run = wang(&app, &home, &offline, &["run", "."]);
    assert!(run.status.success(), "{run:?}"); assert_eq!(run.stdout, b"7\n");
    assert!(wang(&app, &home, &offline, &["get", "."]).status.success());
    assert_eq!(fs::read(&lock_path).unwrap(), lock);
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
    // An existing application lock cannot be silently advanced by reachable.
    let conflict = install(&app, &home, &tip, true);
    assert!(!conflict.status.success() && String::from_utf8_lossy(&conflict.stderr).contains("conflicting wang.lock pins"), "{conflict:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
    assert_eq!(fs::read(&lock_path).unwrap(), lock);

    // Cache provenance tampering is rejected offline, without changing the lock.
    git(&cache, &["config", "--local", "wang.install-history-mode", "wrong"]);
    assert!(!wang(&app, &home, &offline, &["check", "."]).status.success());
    git(&cache, &["config", "--local", "wang.install-history-mode", "reachable-branch-v1"]);
    git(&cache, &["update-ref", "refs/wang/install-selected", &ancestor]);
    assert!(!wang(&app, &home, &offline, &["check", "."]).status.success());
    git(&cache, &["update-ref", "refs/wang/install-selected", &tip]);
    let graft = cache.join(".git/info/grafts");
    fs::create_dir_all(graft.parent().unwrap()).unwrap();
    fs::write(&graft, "").unwrap();
    assert!(!wang(&app, &home, &offline, &["check", "."]).status.success());
    fs::remove_file(graft).unwrap();
    let inherited_graft = scratch.0.join("inherited-graft");
    fs::write(&inherited_graft, format!("{tip}\n")).unwrap();
    assert!(wang(&app, &home, &[("GIT_ALLOW_PROTOCOL", "none"), ("GIT_GRAFT_FILE", inherited_graft.to_str().unwrap())], &["check", "."]).status.success());
    assert!(wang(&app, &home, &offline, &["check", "."]).status.success());
    assert_eq!(fs::read(&lock_path).unwrap(), lock);
    assert_eq!(server.requests.load(Ordering::SeqCst), before);

    // Each negative case has a genuinely cold cache. No published checkout
    // or lock should survive a failed historical acquisition.
    let unrelated_app = app_for("unrelated", "branch='main'");
    let unrelated_home = scratch.0.join("unrelated-home");
    let unrelated = install(&unrelated_app, &unrelated_home, &side, true);
    assert!(!unrelated.status.success() && String::from_utf8_lossy(&unrelated.stderr).contains("E_GIT_INSTALL_UNREACHABLE"), "{unrelated:?}");
    assert!(!unrelated_app.join("wang.lock").exists());
    assert!(fs::read_dir(unrelated_home.join("pkg")).unwrap().all(|entry| entry.unwrap().file_name()=="empty-gitconfig"));
    let deep_app = app_for("deep_history", "branch='deep'");
    let deep_home = scratch.0.join("deep-home");
    let deep = install(&deep_app, &deep_home, &ancestor, true);
    assert!(!deep.status.success() && String::from_utf8_lossy(&deep.stderr).contains("E_GIT_INSTALL_HISTORY_LIMIT"), "{deep:?}");
    assert!(!deep_app.join("wang.lock").exists());
    assert!(fs::read_dir(deep_home.join("pkg")).unwrap().all(|entry| entry.unwrap().file_name()=="empty-gitconfig"));
    let tag_app = app_for("tag_scope", "tag='stable'");
    let tag_home = scratch.0.join("tag-home");
    let before = server.requests.load(Ordering::SeqCst);
    let tag = install(&tag_app, &tag_home, &tip, true);
    assert!(!tag.status.success() && String::from_utf8_lossy(&tag.stderr).contains("requires an explicit named branch"), "{tag:?}");
    assert!(!tag_app.join("wang.lock").exists());
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
}

#[test]
fn https_explicit_multi_source_cold_root_and_member_graph_is_atomic() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let served = scratch.0.join("served"); fs::create_dir(&served).unwrap();
    let server = start_server(served.clone());
    let base_url = format!("https://127.0.0.1:{}/base.git", server.port);
    let jobs_url = format!("https://127.0.0.1:{}/jobs.git", server.port);
    let base = scratch.0.join("base");
    git(&scratch.0, &["init", "-q", "--initial-branch=main", "--template=", base.to_str().unwrap()]);
    fs::write(base.join("wang.toml"), "[package]\nname='base'\nentry='Lib.wang'\n").unwrap();
    fs::write(base.join("Lib.wang"), "pub fn answer() -> int { return 42; }\n").unwrap();
    git(&base, &["add", "wang.toml", "Lib.wang"]); git(&base, &["commit", "-qm", "reviewed"]);
    let base_pin=git(&base,&["rev-parse","HEAD"]);
    git(&base,&["checkout","-qb","side"]);
    fs::write(base.join("Lib.wang"),"pub fn answer() -> int { return 99; }\n").unwrap();
    git(&base,&["commit","-qam","unrelated"]); let side=git(&base,&["rev-parse","HEAD"]);
    git(&base,&["checkout","-q","main"]);
    fs::write(base.join("Lib.wang"),"pub fn answer() -> int { return 77; }\n").unwrap();
    git(&base,&["commit","-qam","later"]); let tip=git(&base,&["rev-parse","HEAD"]);
    git(&scratch.0,&["clone","-q","--bare",base.to_str().unwrap(),served.join("base.git").to_str().unwrap()]);
    let jobs=scratch.0.join("jobs");
    git(&scratch.0,&["init","-q","--initial-branch=main","--template=",jobs.to_str().unwrap()]);
    fs::write(jobs.join("wang.toml"),"[package]\nname='jobsroot'\nentry='Lib.wang'\n").unwrap();
    fs::write(jobs.join("Lib.wang"),"pub fn root() -> int { return 0; }\n").unwrap();
    let child=jobs.join("redis"); fs::create_dir(&child).unwrap();
    fs::write(child.join("wang.toml"),format!("[package]\nname='child'\nentry='Lib.wang'\n[dependencies]\nBase={{git='{base_url}',branch='main'}}\n")).unwrap();
    fs::write(child.join("wang.lock"),format!("version = 2\n[[packages]]\nname='Base'\ngit='{base_url}'\nselector='branch'\ntag='main'\ncommit='{base_pin}'\n")).unwrap();
    fs::write(child.join("Lib.wang"),"import Base;\npub fn value() -> int { return Base.answer(); }\n").unwrap();
    git(&jobs,&["add","wang.toml","Lib.wang","redis"]); git(&jobs,&["commit","-qm","child exact dependency"]);
    let jobs_pin=git(&jobs,&["rev-parse","HEAD"]);
    git(&scratch.0,&["clone","-q","--bare",jobs.to_str().unwrap(),served.join("jobs.git").to_str().unwrap()]);
    let ca=scratch.0.join("ca.pem"); fs::write(&ca,CA_PEM).unwrap();
    let env=[("GIT_ALLOW_PROTOCOL","https"),("GIT_SSL_CAINFO",ca.to_str().unwrap())]; let offline=[("GIT_ALLOW_PROTOCOL","none")];
    let app_for=|name:&str| { let app=scratch.0.join(name); fs::create_dir(&app).unwrap();
        fs::write(app.join("wang.toml"),format!("[package]\nname='{name}'\nentry='Main.wang'\n[dependencies]\nBase={{git='{base_url}',branch='main'}}\nJobs={{git_package={{origin='{jobs_url}',branch='main',subdir='redis'}}}}\n")).unwrap();
        fs::write(app.join("Main.wang"),"import Jobs;\nfn main() { Io.Println(Jobs.value()); }\n").unwrap(); app };
    let app=app_for("cold"); let home=scratch.0.join("cold-home");
    let install=|app:&Path, home:&Path, base_commit:&str| wang(app,home,&env,&["get",".","--install","Jobs","--commit",&jobs_pin,"--install","Base","--commit",base_commit,"--reachable"]);
    let missing=wang(&app,&home,&env,&["get",".","--install","Jobs","--commit",&jobs_pin]);
    assert!(!missing.status.success() && String::from_utf8_lossy(&missing.stderr).contains("E_GIT_PACKAGE_PATH"),"{missing:?}");
    assert!(!app.join("wang.lock").exists());
    let before=server.requests.load(Ordering::SeqCst);
    let duplicate=wang(&app,&home,&env,&["get",".","--install","Jobs","--commit",&jobs_pin,"--install","Jobs","--commit",&jobs_pin]);
    assert!(!duplicate.status.success() && String::from_utf8_lossy(&duplicate.stderr).contains("duplicate exact install alias"),"{duplicate:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let invalid=wang(&app,&home,&env,&["get",".","--install","Jobs","--commit",&jobs_pin,"--install","Missing","--commit",&base_pin]);
    assert!(!invalid.status.success()); assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let refused=install(&app,&home,&side);
    assert!(!refused.status.success() && String::from_utf8_lossy(&refused.stderr).contains("E_GIT_INSTALL_UNREACHABLE"),"{refused:?}");
    assert!(!app.join("wang.lock").exists()); assert!(!home.join("pkg/installed-v1").exists());
    let wrong=install(&app,&home,&tip); assert!(!wrong.status.success() && String::from_utf8_lossy(&wrong.stderr).contains("conflicting wang.lock pins"),"{wrong:?}");
    assert!(!app.join("wang.lock").exists()); assert!(!home.join("pkg/installed-v1").exists());
    let installed=install(&app,&home,&base_pin); assert!(installed.status.success(),"{installed:?}");
    let lock=fs::read(app.join("wang.lock")).unwrap(); let parsed=toml::from_str::<toml::Value>(std::str::from_utf8(&lock).unwrap()).unwrap();
    assert_eq!(parsed["version"].as_integer(),Some(3)); let rows=parsed["packages"].as_array().unwrap(); assert_eq!(rows.len(),2);
    assert_eq!(rows.iter().find(|r|r["name"].as_str()==Some("Base")).unwrap()["commit"].as_str(),Some(base_pin.as_str()));
    assert_eq!(rows.iter().find(|r|r["name"].as_str()==Some("Jobs")).unwrap()["commit"].as_str(),Some(jobs_pin.as_str()));
    assert_eq!(fs::read_dir(home.join("pkg/installed-v1")).unwrap().count(),2);
    let before=server.requests.load(Ordering::SeqCst);
    let run=wang(&app,&home,&offline,&["run","."]); assert!(run.status.success(),"{run:?}"); assert_eq!(run.stdout,b"42\n");
    // The test is not the main manifest entry. Follow its real nested file
    // path and relative helper with the exact owned root/member graph.
    fs::create_dir_all(app.join("tests/nested")).unwrap();
    fs::write(app.join("tests/Helper.wang"), "pub fn local_value() -> int { return 1; }\n").unwrap();
    fs::write(app.join("tests/nested/Installed.test.wang"), "import Jobs; import Base; import \"../Helper.wang\" as Helper;\n@Test fn InstalledExact() { AssertEq(Jobs.value()+Helper.local_value(),43); AssertEq(Base.answer(),42); }\n").unwrap();
    let ordinary_file=wang(&app,&home,&offline,&["check","tests/nested/Installed.test.wang"]);
    assert!(!ordinary_file.status.success() && String::from_utf8_lossy(&ordinary_file.stderr).contains("E_GIT_PACKAGE_SCOPE"),"{ordinary_file:?}");
    fs::write(app.join("tests/nested/Tool.wang"), "import Jobs; import \"../Helper.wang\" as Helper;\nfn main(){Io.Println(Jobs.value()+Helper.local_value());}\n").unwrap();
    let tool=wang(&app,&home,&offline,&["run","tests/nested/Tool.wang"]);
    assert!(tool.status.success(),"{tool:?}");
    assert_eq!(tool.stdout,b"43\n");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(),lock);
    assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let listed=wang(&app,&home,&offline,&["test","tests/nested","--list","--json"]);
    assert!(listed.status.success(),"{listed:?}");
    let doc:serde_json::Value=serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(doc["total"].as_u64(),Some(1)); assert_eq!(doc["tests"][0]["function"].as_str(),Some("InstalledExact"));
    for args in [vec!["test","tests","--strict","-j","1"],
        vec!["test","tests/nested/Installed.test.wang","--strict","--native","-j","1"],
        vec!["test","tests","--strict","--wbc","-j","1"],
        vec!["test","tests","--strict","--result-json","-j","1"]] {
        let result=wang(&app,&home,&offline,&args); assert!(result.status.success(),"{args:?}: {result:?}");
    }
    // Two actual native TestFile entries share local + exact installed
    // syntax within one worker, never a checked graph or a lock grant.
    let second_test=app.join("tests/nested/Second.test.wang");
    fs::write(&second_test, "import Jobs; import Base; import \"../Helper.wang\" as Helper;\n@Test fn SecondExact() { AssertEq(Jobs.value()+Helper.local_value(),43); AssertEq(Base.answer(),42); }\n").unwrap();
    let native_batch=|reuse| wang(&app,&home,&[("GIT_ALLOW_PROTOCOL","none"),("WANG_AOT_TIMING","1"),("WANG_TEST_SYNTAX_REUSE",reuse)],&["test","tests/nested","--strict","--native","--verbose","-j","1"]);
    let disabled=native_batch("0"); let enabled=native_batch("1");
    assert!(disabled.status.success() && enabled.status.success(),"{disabled:?} / {enabled:?}");
    assert_eq!(disabled.stdout,enabled.stdout);
    let traces=|result:&Output| String::from_utf8_lossy(&result.stderr).lines()
        .filter(|line|line.starts_with("[timing] test-syntax "))
        .map(|line|line.split_whitespace().find_map(|field|field.strip_prefix("hits=").and_then(|v|v.parse::<u64>().ok())).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(traces(&disabled),[0,0]);
    assert_eq!(traces(&enabled),[0,3],"{enabled:?}");
    let result_batch=|wbc:bool,reuse:&str| {
        let mut args=vec!["test","tests/nested","--strict","--result-json","-j","1"];
        if wbc { args.push("--wbc"); }
        wang(&app,&home,&[("GIT_ALLOW_PROTOCOL","none"),("WANG_AOT_TIMING","1"),("WANG_TEST_SYNTAX_REUSE",reuse)],&args)
    };
    let comparable=|output:&Output| {
        let mut doc:serde_json::Value=serde_json::from_slice(&output.stdout).unwrap();
        for file in doc["files"].as_array_mut().unwrap() {
            for case in file["cases"].as_array_mut().unwrap() {
                assert!(case.as_object_mut().unwrap().remove("elapsed_ms").is_some());
            }
        }
        doc
    };
    for wbc in [false,true] {
        let cold=result_batch(wbc,"0");let warm=result_batch(wbc,"1");
        assert!(cold.status.success()&&warm.status.success(),"{cold:?}/{warm:?}");
        let before=comparable(&cold);let after=comparable(&warm);
        assert_eq!(before["counts"]["passed"].as_u64(),Some(2));
        assert_eq!(before,after);
        assert_eq!(traces(&cold),[0,0]);assert_eq!(traces(&warm),[0,3],"{warm:?}");
    }
    fs::write(app.join("tests/Helper.wang"),"pub fn local_value() -> int { return @; }\n").unwrap();
    let cold_bad=native_batch("0"); let cache_bad=native_batch("1");
    assert!(!cold_bad.status.success() && !cache_bad.status.success(),"{cold_bad:?}/{cache_bad:?}");
    assert_eq!(cold_bad.stdout,cache_bad.stdout);
    let diagnostics=|result:&Output| String::from_utf8_lossy(&result.stderr).lines().filter(|line|!line.starts_with("[timing]")).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(diagnostics(&cold_bad),diagnostics(&cache_bad));
    for wbc in [false,true] {
        let cold=result_batch(wbc,"0");let warm=result_batch(wbc,"1");
        assert!(!cold.status.success()&&!warm.status.success(),"{cold:?}/{warm:?}");
        assert_eq!(comparable(&cold),comparable(&warm));
    }
    fs::write(app.join("tests/Helper.wang"),"pub fn local_value() -> int { return 1; }\n").unwrap();
    fs::remove_file(&second_test).unwrap();
    // An explicit file argument must not turn a redirected source into a
    // new package owner or permit an import outside the application tree.
    let outside=scratch.0.join("Outside.test.wang"); fs::write(&outside,"@Test fn Outside() { Assert(false); }\n").unwrap();
    std::os::unix::fs::symlink(&outside,app.join("tests/Link.test.wang")).unwrap();
    let link=wang(&app,&home,&offline,&["test","tests/Link.test.wang","--strict","-j","1"]);
    assert!(!link.status.success() && (String::from_utf8_lossy(&link.stdout).contains("E_GIT_PACKAGE_PATH") || String::from_utf8_lossy(&link.stderr).contains("E_GIT_PACKAGE_PATH")),"{link:?}");
    fs::remove_file(app.join("tests/Link.test.wang")).unwrap();
    fs::write(app.join("tests/OutsideImport.test.wang"),"import \"../../Outside.test.wang\" as Outside;\n@Test fn Rejected() {}\n").unwrap();
    let escape=wang(&app,&home,&offline,&["test","tests/OutsideImport.test.wang","--strict","-j","1"]);
    assert!(!escape.status.success() && (String::from_utf8_lossy(&escape.stdout).contains("E_GIT_PACKAGE_PATH") || String::from_utf8_lossy(&escape.stderr).contains("E_GIT_PACKAGE_PATH")),"{escape:?}");
    fs::remove_file(app.join("tests/OutsideImport.test.wang")).unwrap();
    fs::write(app.join("tests/Undeclared.test.wang"),"import NotADeclaredGitPackage;\n@Test fn Rejected() {}\n").unwrap();
    let undeclared=wang(&app,&home,&offline,&["test","tests/Undeclared.test.wang","--strict","-j","1"]);
    assert!(!undeclared.status.success(),"{undeclared:?}");
    fs::remove_file(app.join("tests/Undeclared.test.wang")).unwrap();
    let tampered=String::from_utf8(lock.clone()).unwrap().replace(&base_pin,&tip);
    assert_ne!(tampered.as_bytes(),lock.as_slice()); fs::write(app.join("wang.lock"),&tampered).unwrap();
    let wrong_lock=wang(&app,&home,&offline,&["test","tests/nested/Installed.test.wang","--strict","-j","1"]);
    assert!(!wrong_lock.status.success(),"{wrong_lock:?}"); assert_eq!(fs::read(app.join("wang.lock")).unwrap(),tampered.as_bytes());
    fs::write(app.join("wang.lock"),&lock).unwrap();
    assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let get=wang(&app,&home,&offline,&["get","."]); assert!(get.status.success(),"{get:?}");
    let repeat=wang(&app,&home,&offline,&["get",".","--install","Jobs","--commit",&jobs_pin,"--install","Base","--commit",&base_pin,"--reachable"]); assert!(repeat.status.success(),"{repeat:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst),before); assert_eq!(fs::read(app.join("wang.lock")).unwrap(),lock);
    let conflict=install(&app,&home,&tip); assert!(!conflict.status.success());
    assert_eq!(server.requests.load(Ordering::SeqCst),before); assert_eq!(fs::read(app.join("wang.lock")).unwrap(),lock);
}

#[cfg(unix)]
#[test]
fn exact_file_member_cached_reinstall_is_offline_after_origin_moves() {
    let scratch=Scratch::new(); fs::write(scratch.0.join("empty.gitconfig"),"").unwrap();
    let origin=scratch.0.join("source");
    git(&scratch.0,&["init","-q","--initial-branch=main","--template=",origin.to_str().unwrap()]);
    let child=origin.join("member"); fs::create_dir(&child).unwrap();
    fs::write(child.join("wang.toml"),"[package]\nname='member'\nentry='Lib.wang'\n").unwrap();
    fs::write(child.join("Lib.wang"),"pub fn answer() -> int { return 12; }\n").unwrap();
    git(&origin,&["add","member"]); git(&origin,&["commit","-qm","reviewed"]);
    let pin=git(&origin,&["rev-parse","HEAD"]);
    let canonical=origin.canonicalize().unwrap(); let url=format!("file://{}",canonical.display());
    let app=scratch.0.join("application"); fs::create_dir(&app).unwrap();
    fs::write(app.join("wang.toml"),format!("[package]\nname='application'\nentry='Main.wang'\n[dependencies]\nMember={{git_package={{origin='{url}',branch='main',subdir='member'}}}}\n")).unwrap();
    fs::write(app.join("Main.wang"),"import Member;\nfn main() { Io.Println(Member.answer()); }\n").unwrap();
    let home=scratch.0.join("home"); let offline=[("GIT_ALLOW_PROTOCOL","none")];
    let args=["get",".","--install","Member","--commit",pin.as_str()];
    let refused=wang(&app,&home,&offline,&args); assert!(!refused.status.success()); assert!(!app.join("wang.lock").exists());
    let installed=wang(&app,&home,&[("GIT_ALLOW_PROTOCOL","file")],&args); assert!(installed.status.success(),"{installed:?}");
    let lock=fs::read(app.join("wang.lock")).unwrap();
    fs::rename(&origin,scratch.0.join("moved-source")).unwrap();
    let repeated=wang(&app,&home,&offline,&args); assert!(repeated.status.success(),"{repeated:?}");
    let run=wang(&app,&home,&offline,&["run","."]); assert!(run.status.success(),"{run:?}"); assert_eq!(run.stdout,b"12\n");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(),lock);
    let cold=scratch.0.join("cold"); let still_refused=wang(&app,&cold,&[("GIT_ALLOW_PROTOCOL","file")],&args); assert!(!still_refused.status.success());
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(),lock);
}

#[test]
fn https_explicit_root_only_exact_v3_opt_in_preserves_legacy_v2() {
    let scratch=Scratch::new(); fs::write(scratch.0.join("empty.gitconfig"),"").unwrap();
    let served=scratch.0.join("served"); fs::create_dir(&served).unwrap(); let server=start_server(served.clone());
    let url=format!("https://127.0.0.1:{}/root.git",server.port);
    let origin=scratch.0.join("origin"); git(&scratch.0,&["init","-q","--initial-branch=main","--template=",origin.to_str().unwrap()]);
    fs::write(origin.join("wang.toml"),"[package]\nname='rootlib'\nentry='Lib.wang'\n").unwrap();
    fs::write(origin.join("Lib.wang"),"pub fn answer() -> int { return 17; }\n").unwrap();
    git(&origin,&["add","wang.toml","Lib.wang"]); git(&origin,&["commit","-qm","reviewed"]);
    let old=git(&origin,&["rev-parse","HEAD"]);
    git(&origin,&["checkout","-qb","side"]); fs::write(origin.join("Lib.wang"),"pub fn answer() -> int { return 99; }\n").unwrap(); git(&origin,&["commit","-qam","side"]); let side=git(&origin,&["rev-parse","HEAD"]);
    git(&origin,&["checkout","-q","main"]); fs::write(origin.join("Lib.wang"),"pub fn answer() -> int { return 19; }\n").unwrap(); git(&origin,&["commit","-qam","current"]); let tip=git(&origin,&["rev-parse","HEAD"]);
    git(&scratch.0,&["clone","-q","--bare",origin.to_str().unwrap(),served.join("root.git").to_str().unwrap()]);
    let ca=scratch.0.join("ca.pem"); fs::write(&ca,CA_PEM).unwrap(); let env=[("GIT_ALLOW_PROTOCOL","https"),("GIT_SSL_CAINFO",ca.to_str().unwrap())]; let offline=[("GIT_ALLOW_PROTOCOL","none")];
    let app_for=|name:&str,selector:&str| { let app=scratch.0.join(name); fs::create_dir(&app).unwrap();
        fs::write(app.join("wang.toml"),format!("[package]\nname='{name}'\nentry='Main.wang'\n[dependencies]\nFixtureLib={{git='{url}'{selector}}}\n")).unwrap();
        fs::write(app.join("Main.wang"),"import FixtureLib;\nfn main() { Io.Println(FixtureLib.answer()); }\n").unwrap(); app };
    let legacy=app_for("legacy",",branch='main'"); let legacy_home=scratch.0.join("legacy-home");
    let ordinary=wang(&legacy,&legacy_home,&env,&["get",".","--update"]); assert!(ordinary.status.success(),"{ordinary:?}");
    let legacy_lock=fs::read(legacy.join("wang.lock")).unwrap(); let parsed=toml::from_str::<toml::Value>(std::str::from_utf8(&legacy_lock).unwrap()).unwrap(); assert_eq!(parsed["version"].as_integer(),Some(2)); assert_eq!(parsed["packages"][0]["commit"].as_str(),Some(tip.as_str()));
    let run=wang(&legacy,&legacy_home,&offline,&["run","."]); assert!(run.status.success(),"{run:?}"); assert_eq!(run.stdout,b"19\n");
    let legacy_get=wang(&legacy,&legacy_home,&offline,&["get","."]); assert!(legacy_get.status.success(),"{legacy_get:?}"); assert_eq!(fs::read(legacy.join("wang.lock")).unwrap(),legacy_lock);
    let rejected=wang(&legacy,&legacy_home,&env,&["get",".","--install","FixtureLib","--commit",&old,"--reachable"]); assert!(!rejected.status.success()); assert_eq!(fs::read(legacy.join("wang.lock")).unwrap(),legacy_lock);
    let migrated=wang(&legacy,&legacy_home,&env,&["get",".","--install","FixtureLib","--commit",&tip]); assert!(migrated.status.success(),"{migrated:?}");
    let migration_lock=fs::read(legacy.join("wang.lock")).unwrap(); let parsed=toml::from_str::<toml::Value>(std::str::from_utf8(&migration_lock).unwrap()).unwrap(); assert_eq!(parsed["version"].as_integer(),Some(3)); assert_eq!(parsed["packages"][0]["commit"].as_str(),Some(tip.as_str()));
    assert!(wang(&legacy,&legacy_home,&offline,&["get","."]).status.success()); assert_eq!(fs::read(legacy.join("wang.lock")).unwrap(),migration_lock);
    let unqualified=app_for("unqualified",""); let unqualified_home=scratch.0.join("unqualified-home"); let before=server.requests.load(Ordering::SeqCst);
    let refused=wang(&unqualified,&unqualified_home,&env,&["get",".","--install","FixtureLib","--commit",&old]); assert!(!refused.status.success()); assert!(!unqualified.join("wang.lock").exists()); assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let ambiguous=app_for("ambiguous",",branch='main',tag='stable'"); let ambiguous_home=scratch.0.join("ambiguous-home");
    let refused=wang(&ambiguous,&ambiguous_home,&env,&["get",".","--install","FixtureLib","--commit",&old]); assert!(!refused.status.success()); assert!(!ambiguous.join("wang.lock").exists()); assert_eq!(server.requests.load(Ordering::SeqCst),before);
    let exact=app_for("exact",",branch='main'"); let home=scratch.0.join("exact-home");
    let wrong=wang(&exact,&home,&env,&["get",".","--install","FixtureLib","--commit",&side,"--reachable"]); assert!(!wrong.status.success() && String::from_utf8_lossy(&wrong.stderr).contains("E_GIT_INSTALL_UNREACHABLE"),"{wrong:?}"); assert!(!exact.join("wang.lock").exists());
    let installed=wang(&exact,&home,&env,&["get",".","--install","FixtureLib","--commit",&old,"--reachable"]); assert!(installed.status.success(),"{installed:?}");
    let lock=fs::read(exact.join("wang.lock")).unwrap(); let parsed=toml::from_str::<toml::Value>(std::str::from_utf8(&lock).unwrap()).unwrap(); assert_eq!(parsed["version"].as_integer(),Some(3)); assert_eq!(parsed["packages"][0]["commit"].as_str(),Some(old.as_str())); assert!(parsed["packages"][0].get("subdir").is_none());
    let before=server.requests.load(Ordering::SeqCst);
    let check=wang(&exact,&home,&offline,&["check","."]); assert!(check.status.success(),"{check:?}");
    let run=wang(&exact,&home,&offline,&["run","."]); assert!(run.status.success(),"{run:?}"); assert_eq!(run.stdout,b"17\n");
    fs::create_dir_all(exact.join("tests/nested")).unwrap();
    fs::write(exact.join("tests/nested/Root.test.wang"),"import FixtureLib;\n@Test fn HistoricalExact() { AssertEq(FixtureLib.answer(),17); }\n").unwrap();
    let test=wang(&exact,&home,&offline,&["test","tests/nested/Root.test.wang","--strict","-j","1"]);
    assert!(test.status.success(),"{test:?}");
    assert!(wang(&exact,&home,&offline,&["get","."]).status.success());
    assert!(wang(&exact,&home,&offline,&["get",".","--install","FixtureLib","--commit",&old,"--reachable"]).status.success());
    let update=wang(&exact,&home,&env,&["get",".","--update"]); assert!(!update.status.success()&&String::from_utf8_lossy(&update.stderr).contains("E_GIT_PACKAGE_OFFLINE"),"{update:?}");
    let conflict=wang(&exact,&home,&env,&["get",".","--install","FixtureLib","--commit",&tip,"--reachable"]); assert!(!conflict.status.success());
    assert_eq!(server.requests.load(Ordering::SeqCst),before); assert_eq!(fs::read(exact.join("wang.lock")).unwrap(),lock);
}

#[test]
fn exact_nested_monorepo_owner_prefix_matches_both_entry_shadow_orders() {
    let scratch=Scratch::new(); fs::write(scratch.0.join("empty.gitconfig"), "").unwrap();
    let origin=scratch.0.join("source");
    git(&scratch.0,&["init","-q","--initial-branch=main","--template=",origin.to_str().unwrap()]);
    fs::create_dir_all(origin.join("parent/child")).unwrap();
    let parent_manifest=origin.join("parent/wang.toml");
    fs::write(&parent_manifest,"[package]\nname='parent'\nentry='Lib.wang'\n").unwrap();
    fs::write(origin.join("parent/Lib.wang"),"pub fn answer() -> int { return 10; }\n").unwrap();
    fs::write(origin.join("parent/child/wang.toml"),"[package]\nname='child'\nentry='Lib.wang'\n").unwrap();
    fs::write(origin.join("parent/child/Lib.wang"),"pub fn answer() -> int { return 20; }\n").unwrap();
    git(&origin,&["add","."]); git(&origin,&["commit","-qm","valid owners"]);
    let good=git(&origin,&["rev-parse","HEAD"]);
    let url=format!("file://{}",origin.canonicalize().unwrap().display());
    let app=|name:&str,parent_first:bool| {
        let dir=scratch.0.join(name); fs::create_dir(&dir).unwrap();
        fs::write(dir.join("empty.gitconfig"),"").unwrap();
        let (a,b)=if parent_first { ("parent","parent/child") } else { ("parent/child","parent") };
        fs::write(dir.join("wang.toml"),format!("[package]\nname='app'\nentry='Main.wang'\n[dependencies]\nA={{git_package={{origin='{url}',branch='main',subdir='{a}'}}}}\nZ={{git_package={{origin='{url}',branch='main',subdir='{b}'}}}}\n")).unwrap();
        fs::write(dir.join("Main.wang"),"import A; import Z; fn main() { Io.Println(A.answer()+Z.answer()); }\n").unwrap();dir
    };
    let acquire=[("GIT_ALLOW_PROTOCOL","file")]; let offline=[("GIT_ALLOW_PROTOCOL","none")];
    let home=scratch.0.join("home");
    let valid=app("valid",true);
    let result=wang(&valid,&home,&acquire,&["get",".","--install","A","--commit",&good]);
    assert!(result.status.success(),"{result:?}");
    let original=fs::read(valid.join("wang.lock")).unwrap();
    assert_eq!(fs::read_dir(home.join("pkg/installed-v1")).unwrap().count(),1);
    let run=wang(&valid,&home,&offline,&["run","."]);
    assert!(run.status.success(),"{run:?}");assert_eq!(run.stdout,b"30\n");
    // Same exact nested pin is allowed, but a parent's entry must not fall
    // under its separately admitted child. Both declaration orders fail
    // with the original distinct diagnostic before any new lock publication.
    fs::write(&parent_manifest,"[package]\nname='parent'\nentry='child/Lib.wang'\n").unwrap();
    git(&origin,&["add","."]);git(&origin,&["commit","-qm","shadowed entry"]);
    let bad=git(&origin,&["rev-parse","HEAD"]);
    for (name,parent_first,diagnostic) in [("parent-first",true,"conflicting installed package ownership"),
        ("child-first",false,"uses another package's entry")] {
        let candidate=app(name,parent_first);
        let result=wang(&candidate,&home,&acquire,&["get",".","--install","A","--commit",&bad]);
        assert!(!result.status.success(),"{result:?}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(diagnostic),"{result:?}");
        assert!(!candidate.join("wang.lock").exists());
        assert_eq!(fs::read(valid.join("wang.lock")).unwrap(),original);
        assert_eq!(fs::read_dir(home.join("pkg/installed-v1")).unwrap().count(),1);
    }
    let run=wang(&valid,&home,&offline,&["run","."]);
    assert!(run.status.success(),"{run:?}");assert_eq!(run.stdout,b"30\n");
}
