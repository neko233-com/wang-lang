//! Trusted service I/O. The VM only sees opaque jobs and its own Net handles.
//! File work has a separate bounded queue so it cannot starve HTTP reactors.
use super::{archive::physical, json, random, s, Result, B64, V};
use crate::net::NetRegistry;
use base64::Engine;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Condvar, LazyLock, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
const CHUNK: usize = 64 * 1024;
const MAX_BYTES: usize = 1024 * 1024;
const JOBS: usize = 32;
struct Job {
    socket: bool,
    cancelled: AtomicBool,
    value: Mutex<Option<V>>,
    completed: OnceLock<Instant>,
    ready: Condvar,
}
type Task = Box<dyn FnOnce() + Send>;
static QUEUE: LazyLock<mpsc::SyncSender<Task>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::sync_channel::<Task>(JOBS);
    let queue = Arc::new(Mutex::new(rx));
    for _ in 0..2 {
        let receiver = queue.clone();
        let _ = std::thread::Builder::new()
            .name("wang-file-io".into())
            .spawn(move || loop {
                let work = receiver.lock().unwrap().recv();
                match work {
                    Ok(f) => f(),
                    Err(_) => break,
                }
            });
    }
    tx
});
static PENDING: LazyLock<Mutex<HashMap<String, Arc<Job>>>> = LazyLock::new(Default::default);

fn submit(socket: bool, task: impl FnOnce(&AtomicBool) -> Result<V> + Send + 'static) -> Result<V> {
    let key = hex::encode(random(16));
    let entry = Arc::new(Job {
        socket,
        cancelled: AtomicBool::new(false),
        value: Mutex::new(None),
        completed: OnceLock::new(),
        ready: Condvar::new(),
    });
    let mut slots = PENDING.lock().unwrap();
    if slots.len() >= JOBS {
        return Err("I/O queue full".into());
    }
    let runtime = super::h3::runtime()?;
    // One housekeeping task, never a separate sleeping task per completion.
    static SWEEPER: OnceLock<()> = OnceLock::new();
    SWEEPER.get_or_init(|| {
        runtime.spawn(async {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                PENDING.lock().unwrap().retain(|_, job| {
                    job.completed
                        .get()
                        .is_none_or(|t| t.elapsed() < Duration::from_secs(60))
                });
            }
        });
    });
    let queued = entry.clone();
    QUEUE
        .try_send(Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                task(&queued.cancelled)
                    .unwrap_or_else(|_| json!({"done":true,"ok":false,"error":"io"}))
            }))
            .unwrap_or_else(|_| json!({"done":true,"ok":false,"error":"worker"}));
            *queued.value.lock().unwrap() = Some(result);
            let _ = queued.completed.set(Instant::now());
            queued.ready.notify_all();
        }))
        .map_err(|_| "I/O queue unavailable")?;
    slots.insert(key.clone(), entry);
    Ok(json!({"done":false,"job":key}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn transfer_uses_the_requested_extent_and_reports_the_real_path() {
        // On macOS the system temporary directory starts with the /var
        // symlink. Resolve the trusted test root before exercising the same
        // no-symlink policy as production.
        let base = std::env::temp_dir();
        #[cfg(unix)]
        let base = base.canonicalize().unwrap();
        let root = base.join(format!("wang-send-{}", hex::encode(random(10))));
        fs::create_dir(&root).unwrap();
        let bytes = random(CHUNK * 3 + 13);
        fs::write(root.join("part"), &bytes).unwrap();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let output = TcpStream::connect(server.local_addr().unwrap()).unwrap();
        let (mut reader, _) = server.accept().unwrap();
        reader
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let peer = std::thread::spawn(move || {
            let mut data = Vec::new();
            reader.read_to_end(&mut data).unwrap();
            data
        });
        let mut data = json!({"root":root,"path":"part","offset":7,"length":CHUNK*3});
        let flag = AtomicBool::new(false);
        let info = transfer(&data, &output, &flag).unwrap();
        assert_eq!(info["bytes"], CHUNK * 3);
        assert_eq!(info["eof"], false);
        #[cfg(target_os = "linux")]
        assert_eq!(info["path"], "sendfile");
        #[cfg(not(target_os = "linux"))]
        assert_eq!(info["path"], "buffered");
        flag.store(true, Ordering::Release);
        assert_eq!(
            transfer(&data, &output, &flag).unwrap()["error"],
            "cancelled"
        );
        data["path"] = json!("../forbidden");
        assert!(transfer(&data, &output, &flag).is_err());
        drop(output);
        assert_eq!(peer.join().unwrap(), bytes[7..7 + CHUNK * 3]);
        fs::remove_file(root.join("part")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}

fn poll(q: &V, socket: bool, cancel: bool) -> Result<V> {
    let key = s(&q["job"]);
    let job = PENDING
        .lock()
        .unwrap()
        .get(key)
        .filter(|j| j.socket == socket)
        .cloned()
        .ok_or("unknown job")?;
    if cancel {
        job.cancelled.store(true, Ordering::Release);
    }
    let wait = q["waitMs"].as_u64().unwrap_or_default().min(30000);
    let (mut result, _) = job
        .ready
        .wait_timeout_while(
            job.value.lock().unwrap(),
            Duration::from_millis(wait),
            |value| value.is_none(),
        )
        .unwrap();
    if result.is_some() {
        if PENDING.lock().unwrap().remove(key).is_none() {
            return Err("job expired".into());
        }
        return Ok(result.take().unwrap());
    }
    if !PENDING.lock().unwrap().contains_key(key) {
        return Err("job retired".into());
    }
    Ok(json!({"done":false,"job":key}))
}

fn path(q: &V) -> Result<PathBuf> {
    let root = Path::new(s(&q["root"]));
    let rel = s(&q["path"]);
    if root.as_os_str().is_empty()
        || rel.is_empty()
        || rel.contains([':', '\\', '\0'])
        || rel
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == ".." || p.ends_with(['.', ' ']))
    {
        return Err("invalid path".into());
    }
    physical(root, true)?;
    let path = root.join(rel);
    physical(path.parent().ok_or("missing directory")?, true)?;
    Ok(path)
}

fn range(q: &V, size: u64) -> Result<(u64, u64)> {
    let offset = match q.get("offset") {
        None => 0,
        Some(n) => n.as_u64().ok_or("offset")?,
    };
    let available = size.checked_sub(offset).ok_or("offset outside file")?;
    let len = match q.get("length") {
        None => available,
        Some(n) => n.as_u64().ok_or("length")?,
    };
    if len > available {
        return Err("range outside file".into());
    }
    Ok((offset, len))
}

pub(super) fn file_io(q: &V) -> Result<V> {
    match s(&q["op"]) {
        "poll" | "cancel" => return poll(q, false, q["op"] == "cancel"),
        "read" | "write" | "stat" => {}
        _ => return Err("unknown AIO operation".into()),
    }
    if s(&q["base64"]).len() > MAX_BYTES.div_ceil(3) * 4 {
        return Err("write exceeds limit".into());
    }
    let q = q.clone();
    submit(false, move |cancel| {
        let path = path(&q)?;
        if cancel.load(Ordering::Acquire) {
            return Ok(json!({"done":true,"ok":false,"error":"cancelled"}));
        }
        if q["op"] == "write" {
            let data = B64.decode(q["base64"].as_str().ok_or("base64")?)?;
            if data.len() > MAX_BYTES {
                return Err("write exceeds limit".into());
            }
            let temp = path.with_file_name(format!(".wang-aio-{}", hex::encode(random(16))));
            let mut file = File::create_new(&temp)?;
            let result = (|| -> Result<()> {
                file.write_all(&data)?;
                file.sync_all()?;
                drop(file);
                if cancel.load(Ordering::Acquire) {
                    return Err("cancelled".into());
                }
                fs::hard_link(&temp, &path)?;
                Ok(())
            })();
            let _ = fs::remove_file(temp);
            result?;
            return Ok(json!({"done":true,"ok":true,"bytes":data.len()}));
        }
        physical(&path, false)?;
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        if q["op"] == "stat" {
            return Ok(json!({"done":true,"ok":true,"bytes":size}));
        }
        let (offset, len) = range(&q, size)?;
        if len > MAX_BYTES as u64 {
            return Err("read exceeds limit".into());
        }
        file.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0; len as usize];
        file.read_exact(&mut buf)?;
        Ok(
            json!({"done":true,"ok":true,"base64":B64.encode(buf),"bytes":len,"eof":offset+len==size}),
        )
    })
}

pub(super) fn io(q: &V, net: &NetRegistry) -> Result<V> {
    let mode = q.get("mode").map(s).unwrap_or("send");
    match mode {
        "poll" | "cancel" => return poll(q, true, mode == "cancel"),
        "start" | "send" => {}
        _ => return Err("unknown transfer mode".into()),
    }
    let socket = net
        .file_stream(q["handle"].as_i64().ok_or("TCP handle")?)
        .ok_or("unknown TCP handle")?
        .try_clone()?;
    if mode == "start" {
        let q = q.clone();
        return submit(true, move |cancel| transfer(&q, &socket, cancel));
    }
    transfer(q, &socket, &AtomicBool::new(false))
}

fn transfer(q: &V, mut socket: &TcpStream, cancel: &AtomicBool) -> Result<V> {
    let source = path(q)?;
    physical(&source, false)?;
    let mut file = File::open(source)?;
    let size = file.metadata()?.len();
    let (offset, len) = range(q, size)?;
    let expiry = Instant::now()
        + Duration::from_millis(q["timeoutMs"].as_u64().unwrap_or(30000).clamp(1, 300000));
    let old = socket.write_timeout()?;
    let mut done = 0u64;
    let mut route = "none";
    let result = (|| -> io::Result<()> {
        let mut buffer = Vec::new();
        while done < len {
            if cancel.load(Ordering::Acquire) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let Some(left) = expiry.checked_duration_since(Instant::now()) else {
                return Err(io::ErrorKind::TimedOut.into());
            };
            socket.set_write_timeout(Some(
                left.clamp(Duration::from_millis(1), Duration::from_millis(200)),
            ))?;
            let n = (len - done).min(CHUNK as u64) as usize;
            let mut pos = offset + done;
            let wrote = if buffer.is_empty() {
                #[cfg(target_os = "linux")]
                {
                    match rustix::fs::sendfile(socket, &file, Some(&mut pos), n) {
                        Ok(w) => {
                            route = "sendfile";
                            Ok(w)
                        }
                        Err(errno) => {
                            let e = io::Error::from(errno);
                            if matches!(
                                e.kind(),
                                io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput
                            ) {
                                buffer.resize(CHUNK, 0);
                                continue;
                            }
                            Err(e)
                        }
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    buffer.resize(CHUNK, 0);
                    continue;
                }
            } else {
                route = if route == "sendfile" || route == "mixed" {
                    "mixed"
                } else {
                    "buffered"
                };
                file.seek(SeekFrom::Start(pos))?;
                file.read_exact(&mut buffer[..n])?;
                socket.write(&buffer[..n])
            };
            match wrote {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => done += n as u64,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    })();
    socket.set_write_timeout(old)?;
    let reason = result.err().map(|err| match err.kind() {
        io::ErrorKind::Interrupted => "cancelled",
        io::ErrorKind::TimedOut => "timeout",
        _ => "transfer",
    });
    Ok(
        json!({"ok":reason.is_none(),"done":true,"path":route,"bytes":done,"eof":offset+done==size,"error":reason}),
    )
}
