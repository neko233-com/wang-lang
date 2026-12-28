//! Trusted CLI service primitives. VM values stay in-process without a plugin ABI.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use hmac::{Hmac, Mac};
use notify::Watcher;
use rand::RngCore;
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::Duration,
};
use subtle::ConstantTimeEq;
use wait_timeout::ChildExt;
mod archive;
mod encoding;
mod h3;
mod http;
mod pending;
mod sendfile;
mod sql;
mod tcp_http;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn s(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn num(v: &V) -> u64 {
    v.as_u64().unwrap_or_default()
}
fn canonical(p: impl AsRef<Path>) -> Result<PathBuf> {
    Ok(dunce::canonicalize(p)?)
}
fn random(len: usize) -> Vec<u8> {
    let mut v = vec![0; len];
    rand::rngs::OsRng.fill_bytes(&mut v);
    v
}
fn hmac(k: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(k).unwrap();
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}
fn hexkey(v: &V) -> Result<Vec<u8>> {
    Ok(hex::decode(s(v))?)
}
static KV: LazyLock<Mutex<HashMap<String, V>>> = LazyLock::new(Default::default);
static WATCH: LazyLock<Mutex<HashMap<String, notify::RecommendedWatcher>>> =
    LazyLock::new(Default::default);
static EVENTS: LazyLock<Mutex<std::collections::BTreeSet<(String, String)>>> =
    LazyLock::new(Default::default);
static DIRS: LazyLock<Mutex<HashMap<String, fs::ReadDir>>> = LazyLock::new(Default::default);
fn file_info(path: &Path) -> Result<V> {
    let m = fs::symlink_metadata(path)?;
    let mt = m
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_micros();
    Ok(
        json!({"path":path,"name":path.file_name().and_then(|x|x.to_str()),"ext":path.extension().and_then(|e|e.to_str()).unwrap_or("").to_ascii_lowercase(),
 "kind":if m.is_symlink(){"link"}else if m.is_file(){"file"}else if m.is_dir(){"dir"}else{"other"},
 "size":m.len(),"mtime":mt as f64/1000.0}),
    )
}
fn execute(d: &V) -> Result<V> {
    use std::process::{Command, Stdio};
    let mut c = Command::new(s(&d["bin"]));
    c.args(d["args"].as_array().ok_or("args")?.iter().map(s))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear();
    for k in [
        "PATH",
        "SystemRoot",
        "TMPDIR",
        "TEMP",
        "TMP",
        "HOME",
        "USERPROFILE",
    ] {
        if let Ok(v) = std::env::var(k) {
            c.env(k, v);
        }
    }
    if let Some(dir) = d["tmp"].as_str() {
        for key in ["TEMP", "TMP", "TMPDIR"] {
            c.env(key, dir);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let mut child = c.spawn()?;
    let out = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut buf = vec![];
        out.take(2_097_152).read_to_end(&mut buf).map(|_| buf)
    });
    let status = match child.wait_timeout(Duration::from_millis(num(&d["timeout"]).max(1000)))? {
        Some(status) => status,
        None => {
            let _ = child.kill();
            child.wait()?
        }
    };
    let bytes = reader.join().map_err(|_| "thread")??;
    if !status.success() {
        return Err("process".into());
    }
    Ok(serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes).trim())))
}
fn dispatch(op: &str, d: &V) -> Result<V> {
    let path = Path::new(s(d));
    let k = s(&d["key"]);
    let v = &d["value"];
    match op {
        "listen" if d.is_object() => return tcp_http::io("tcp_listen", d),
        "tcp_listen" | "tcp_accept" | "tcp_close" => return tcp_http::io(op, d),
        "body" | "form" | "reply" if tcp_http::is_request(num(&d["rid"])) => {
            return tcp_http::io(op, d)
        }
        "listen" | "accept" | "body" | "form" | "reply" => return http::io(op, d),
        "archive" => return archive::io(d),
        "aio" => return sendfile::file_io(d),
        "h3_listen" | "h3_accept" | "h3_close" | "quic_listen" | "quic_accept"
        | "quic_read" | "quic_write" | "quic_close" | "quic_shutdown" => return h3::io(op, d),
        "quic_exchange" => return crate::httpc::quic_exchange(d).map_err(Into::into),
        "open" | "schema" | "migration" | "sql" | "backup" => return sql::io(op, d),
        "get" => return Ok(KV.lock().unwrap().get(s(d)).cloned().unwrap_or(V::Null)),
        "set" => {
            KV.lock().unwrap().insert(k.to_owned(), v.clone());
        }
        "acquire" => {
            let mut lock = KV.lock().unwrap();
            let n = lock.get(k).and_then(V::as_u64).unwrap_or(0);
            if n >= num(v) {
                return Ok(json!(false));
            }
            lock.insert(k.into(), json!(n + 1));
        }
        "release" => {
            let mut lock = KV.lock().unwrap();
            let n = lock.get(s(d)).and_then(V::as_u64).unwrap_or(0);
            lock.insert(s(d).into(), json!(n.saturating_sub(1)));
        }
        "parse" => return Ok(serde_json::from_str(s(d))?),
        "int" => return Ok(json!(s(d).parse::<i64>()?)),
        "env" => return Ok(json!(std::env::var(s(d))?)),
        "dotenv" => {
            let mut env = json!({});
            for row in dotenvy::from_path_iter(path)? {
                let (k, v) = row?;
                env[k] = json!(v)
            }
            return Ok(env);
        }
        "json" => return Ok(serde_json::from_reader(fs::File::open(path)?)?),
        "path" => return Ok(json!(canonical(path)?.to_string_lossy().replace('\\', "/"))),
        "stat" => {
            return Ok(match file_info(path) {
                Ok(x) => x,
                Err(e)
                    if e.downcast_ref::<std::io::Error>()
                        .is_some_and(|x| x.kind() == std::io::ErrorKind::NotFound) =>
                {
                    json!({"kind":"missing"})
                }
                Err(e) => return Err(e),
            })
        }
        "mkdir" => fs::create_dir_all(path)?,
        "rmdir" => fs::remove_dir(path)?,
        "unlink" => fs::remove_file(path)?,
        "link" => fs::hard_link(k, s(v))?,
        "rename" => fs::rename(k, s(v))?,
        "dir" => {
            let id = hex::encode(random(12));
            DIRS.lock().unwrap().insert(id.clone(), fs::read_dir(path)?);
            return Ok(json!(id));
        }
        "next" => {
            let mut lock = DIRS.lock().unwrap();
            let iter = lock.get_mut(s(d)).ok_or("dir")?;
            let mut a = vec![];
            for _ in 0..128 {
                if let Some(p) = iter.next() {
                    let entry = match p {
                        Ok(entry) => entry,
                        Err(e) => {
                            lock.remove(s(d));
                            return Err(e.into());
                        }
                    };
                    a.push(json!(entry.file_name().to_string_lossy()))
                } else {
                    lock.remove(s(d));
                    return Ok(json!({"items":a,"end":true}));
                }
            }
            return Ok(json!({"items":a,"end":false}));
        }
        "watch" => {
            let mut lock = WATCH.lock().unwrap();
            if lock.contains_key(s(d)) {
                return Ok(json!(true));
            }
            let root = path.to_owned();
            let mut w =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    let mut q = EVENTS.lock().unwrap();
                    let r = root.to_string_lossy().to_string();
                    if let Ok(evt) = event {
                        if evt.kind.is_access() {
                            return;
                        }
                        for p in evt.paths {
                            if q.len() >= 8192 {
                                q.clear();
                                q.insert((String::new(), String::new()));
                                break;
                            }
                            if let Ok(child) = p.strip_prefix(&root) {
                                q.insert((r.clone(), child.to_string_lossy().replace('\\', "/")));
                            } else {
                                q.insert((r.clone(), String::new()));
                            }
                        }
                    } else {
                        q.insert((r, String::new()));
                    }
                })?;
            w.watch(path, notify::RecursiveMode::Recursive)?;
            lock.insert(s(d).to_string(), w);
        }
        "unwatch" => {
            WATCH.lock().unwrap().remove(s(d));
        }
        "events" => {
            let mut q = EVENTS.lock().unwrap();
            let mut rows = vec![];
            while rows.len() < 256 {
                if let Some((root, rel)) = q.pop_first() {
                    rows.push(json!({"root":root,"rel":rel}))
                } else {
                    break;
                }
            }
            return Ok(V::Array(rows));
        }
        "exec" => return execute(d),
        "secret" => {
            if !path.exists() {
                let mut opts = fs::OpenOptions::new();
                opts.create_new(true).write(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    opts.mode(0o600);
                }
                opts.open(path)?.write_all(&random(32))?;
            }
            let data = fs::read(path)?;
            if data.len() != 32 {
                return Err("length".into());
            }
            return Ok(json!(hex::encode(data)));
        }
        "random" => return Ok(json!(B64.encode(random(32)))),
        "hex" => return Ok(json!(hex::encode(s(d)))),
        "base64" => return Ok(json!(B64.encode(s(d)))),
        "decode" => return Ok(serde_json::from_slice(&B64.decode(s(d))?)?),
        "hmac" => {
            return Ok(json!(hex::encode(hmac(
                &hexkey(&d["key"])?,
                s(v).as_bytes()
            ))))
        }
        "sign" => return Ok(json!(B64.encode(hmac(&hexkey(&d["key"])?, s(v).as_bytes())))),
        "equal" => return Ok(json!(bool::from(k.as_bytes().ct_eq(s(v).as_bytes())))),
        "scrypt" => {
            let mut out = [0; 32];
            scrypt::scrypt(
                k.as_bytes(),
                &hexkey(v)?,
                &scrypt::Params::new(15, 8, 1, 32).map_err(|_| "params")?,
                &mut out,
            )
            .map_err(|_| "kdf")?;
            return Ok(json!(hex::encode(out)));
        }
        "sha" => return Ok(json!(hex::encode(Sha256::digest(s(d))))),
        "zip" => {
            let mut z = zip::ZipWriter::new(fs::File::create_new(k)?);
            for item in v.as_array().ok_or("files")? {
                let name = s(&item["name"]);
                if name.contains("..") || name.starts_with('/') || name.contains(['\\', ':']) {
                    return Err("name".into());
                }
                z.start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )?;
                std::io::copy(&mut fs::File::open(s(&item["path"]))?, &mut z)?;
            }
            z.finish()?;
        }
        _ => return Err("unknown".into()),
    }
    Ok(json!(true))
}

use std::sync::atomic::{AtomicBool, Ordering};
static TRUSTED: AtomicBool = AtomicBool::new(false);
/// Only invoked by the explicitly trusted, standalone CLI service process.
pub fn enable_for_process() {
    TRUSTED.store(true, Ordering::Release);
}
fn operation(name: &str) -> Option<&'static str> {
    Some(match name {
        "Sys.HttpListen" => "listen",
        "Sys.HttpAccept" => "accept",
        "Sys.HttpBody" => "body",
        "Sys.HttpForm" => "form",
        "Sys.HttpReply" => "reply",
        "Sys.Http2Listen" => "tcp_listen",
        "Sys.Http2Accept" => "tcp_accept",
        "Sys.Http2Close" => "tcp_close",
        "Sys.SendFile" => "sendfile",
        "Sys.Aio" => "aio",
        "Sys.Http3Listen" => "h3_listen",
        "Sys.Http3Accept" => "h3_accept",
        "Sys.Http3Close" => "h3_close",
        "Sys.QuicListen" => "quic_listen",
        "Sys.QuicAccept" => "quic_accept",
        "Sys.QuicRead" => "quic_read",
        "Sys.QuicWrite" => "quic_write",
        "Sys.QuicClose" => "quic_close",
        "Sys.QuicShutdown" => "quic_shutdown",
        "Sys.QuicExchange" => "quic_exchange",
        "Sys.ServiceArchive" => "archive",
        "Sys.SqlOpen" => "open",
        "Sys.SqlBatch" => "schema",
        "Sys.SqlMigration" => "migration",
        "Sys.SqlQuery" => "sql",
        "Sys.SqlBackup" => "backup",
        "Sys.ServiceGet" => "get",
        "Sys.ServiceSet" => "set",
        "Sys.ServiceAcquire" => "acquire",
        "Sys.ServiceRelease" => "release",
        "Sys.ServiceParse" => "parse",
        "Sys.ServiceInt" => "int",
        "Sys.ServiceEnv" => "env",
        "Sys.ServiceDotenv" => "dotenv",
        "Sys.ServiceJson" => "json",
        "Sys.ServiceCanonical" => "path",
        "Sys.ServiceStat" => "stat",
        "Sys.ServiceMkdir" => "mkdir",
        "Sys.ServiceRmdir" => "rmdir",
        "Sys.ServiceUnlink" => "unlink",
        "Sys.ServiceLink" => "link",
        "Sys.ServiceRename" => "rename",
        "Sys.ServiceDir" => "dir",
        "Sys.ServiceNext" => "next",
        "Sys.ServiceWatch" => "watch",
        "Sys.ServiceUnwatch" => "unwatch",
        "Sys.ServiceEvents" => "events",
        "Sys.ServiceExec" => "exec",
        "Sys.ServiceSecret" => "secret",
        "Sys.ServiceRandom" => "random",
        "Sys.ServiceHex" => "hex",
        "Sys.ServiceBase64" => "base64",
        "Sys.ServiceDecode" => "decode",
        "Sys.ServiceHmac" => "hmac",
        "Sys.ServiceSign" => "sign",
        "Sys.ServiceEqual" => "equal",
        "Sys.ServiceScrypt" => "scrypt",
        "Sys.ServiceSha" => "sha",
        "Sys.ServiceZip" => "zip",
        _ => return None,
    })
}
pub fn known(name: &str) -> bool {
    operation(name).is_some()
}
pub(crate) fn send_file(data: &V, net: &crate::net::NetRegistry) -> Option<V> {
    if !TRUSTED.load(Ordering::Acquire) { return None; }
    Some(sendfile::io(data, net).unwrap_or(V::Null))
}
pub(crate) fn invoke(name: &str, data: &V) -> Option<V> {
    if !TRUSTED.load(Ordering::Acquire) {
        return None;
    }
    Some(dispatch(operation(name)?, data).unwrap_or(V::Null))
}
