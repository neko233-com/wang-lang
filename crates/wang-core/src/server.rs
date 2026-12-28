//! The source VM and WBC TCP server use one readiness loop per listener.
//! Each connection is an async task; idle clients hold no worker thread.
use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{oneshot, Semaphore};
use tokio::task::JoinSet;

const MAX_FRAME: usize = 16 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 65536;
const FRAME_BUDGET: usize = 64 * 1024 * 1024;

#[derive(Default)]
struct Counts {
    active: AtomicUsize,
    failed: AtomicUsize,
}

struct Active(Arc<Counts>);
impl Drop for Active {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
    }
}

struct ServerInner {
    listener: Option<TcpListener>,
    worker: Option<thread::JoinHandle<()>>,
    stop: Option<oneshot::Sender<Duration>>,
    addr: String,
    counts: Arc<Counts>,
}

pub struct ServerRegistry {
    servers: HashMap<i64, ServerInner>,
    next: i64,
}

impl Default for ServerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerRegistry {
    pub fn new() -> Self {
        Self {
            servers: HashMap::new(),
            next: 1,
        }
    }
    pub fn bind(&mut self, addr: &str) -> Result<i64, String> {
        let sock = TcpListener::bind(addr).map_err(|e| format!("bind {addr}: {e}"))?;
        let addr = sock.local_addr().map_err(|e| e.to_string())?.to_string();
        let id = self.next;
        self.next += 1;
        self.servers.insert(
            id,
            ServerInner {
                listener: Some(sock),
                addr,
                worker: None,
                stop: None,
                counts: Arc::default(),
            },
        );
        Ok(id)
    }

    fn get(&self, id: i64) -> Result<&ServerInner, String> {
        self.servers
            .get(&id)
            .ok_or_else(|| format!("unknown server handle {id}"))
    }

    pub fn start(&mut self, id: i64, mode: &str) -> Result<(), String> {
        let inner = self
            .servers
            .get_mut(&id)
            .ok_or_else(|| format!("unknown server handle {id}"))?;
        let sock = inner
            .listener
            .take()
            .ok_or_else(|| format!("server {id} already started"))?;
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let listener = {
            let _enter = rt.enter();
            // Register the same socket we made nonblocking. A duplicated
            // Winsock listener may block the reactor on its next accept.
            tokio::net::TcpListener::from_std(sock)
                .map_err(|e| e.to_string())?
        };
        let counts = inner.counts.clone();
        let (tx, rx) = oneshot::channel();
        let add = mode == "add";
        let worker = thread::Builder::new()
            .name(format!("wang-rpc-{id}"))
            .spawn(move || {
                rt.block_on(serve(listener, add, counts, rx));
            })
            .map_err(|e| e.to_string())?;
        inner.stop = Some(tx);
        inner.worker = Some(worker);
        Ok(())
    }
    pub fn shutdown(&mut self, id: i64, drain_ms: i64) -> Result<i64, String> {
        let inner = self
            .servers
            .get_mut(&id)
            .ok_or_else(|| format!("unknown server handle {id}"))?;
        let start = Instant::now();
        inner.listener.take();
        if let Some(tx) = inner.stop.take() {
            let _ = tx.send(Duration::from_millis(drain_ms.max(0) as u64));
        }
        if let Some(worker) = inner.worker.take() {
            worker.join().map_err(|_| "TCP reactor failed".to_owned())?;
        }
        Ok(start.elapsed().as_micros() as i64)
    }
    pub fn count(&self, id: i64) -> Result<i64, String> {
        Ok(self.get(id)?.counts.active.load(Ordering::SeqCst) as i64)
    }
    pub fn failures(&self, id: i64) -> Result<i64, String> {
        Ok(self.get(id)?.counts.failed.load(Ordering::SeqCst) as i64)
    }
    pub fn addr(&self, id: i64) -> Result<String, String> {
        Ok(self.get(id)?.addr.clone())
    }
}

async fn serve(
    listener: tokio::net::TcpListener,
    add: bool,
    counts: Arc<Counts>,
    mut stop: oneshot::Receiver<Duration>,
) {
    let mut clients = JoinSet::new();
    let budget = Arc::new(Semaphore::new(FRAME_BUDGET));
    let grace = loop {
        tokio::select! {
            biased;
            request=&mut stop=>break request.unwrap_or_default(),
            _=clients.join_next(), if !clients.is_empty()=>{},
            conn=listener.accept()=>{
                match conn {
                    Ok((socket,_))=>{
                        if clients.len()>=MAX_CONNECTIONS {
                            counts.failed.fetch_add(1,Ordering::Relaxed);
                            continue;
                        }
                        let _=socket.set_nodelay(true);
                        counts.active.fetch_add(1,Ordering::SeqCst);
                        let active=Active(counts.clone());
                        let available=budget.clone();
                        clients.spawn(async move{
                            let _active=active;
                            let _=serve_conn(socket, add, available).await;
                        });
                    }
                    Err(_)=>{
                        counts.failed.fetch_add(1,Ordering::Relaxed);
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                }
            }
        }
    };
    drop(listener);
    if !grace.is_zero() {
        let _ = tokio::time::timeout(grace, async {
            while clients.join_next().await.is_some() {}
        })
        .await;
    }
    clients.shutdown().await;
}

async fn serve_conn(
    mut socket: tokio::net::TcpStream,
    add: bool,
    budget: Arc<Semaphore>,
) -> std::io::Result<()> {
    loop {
        let n = socket.read_u32_le().await? as usize;
        if !(1..=MAX_FRAME).contains(&n) {
            return Ok(());
        }
        // Acquire before allocation. Hold through the write, so slow readers
        // cannot hide unbounded buffered responses outside the budget.
        let _permit = budget
            .acquire_many(n as u32)
            .await
            .map_err(|_| std::io::ErrorKind::BrokenPipe)?;
        let mut data = vec![0; n];
        tokio::time::timeout(Duration::from_secs(60), async {
            socket.read_exact(&mut data).await?;
            if add {
                if data.len() < 16 {
                    data.clear();
                } else {
                    let sum = unpack_i64(&data).wrapping_add(unpack_i64(&data[8..]));
                    data.truncate(8);
                    data.copy_from_slice(&sum.to_le_bytes());
                }
            }
            socket.write_u32_le(data.len() as u32).await?;
            socket.write_all(&data).await
        })
        .await??;
    }
}

/// Length-prefixed frame: `u32 LE payload_len | payload`. Used by the Wang
/// RPC client; no intermediate string is produced.
pub fn frame_encode(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Read a `u32 LE` frame length from the first 4 bytes. Returns -1 on a short
/// header.
pub fn frame_len(buf: &[u8]) -> i64 {
    if buf.len() < 4 {
        return -1;
    }
    u32::from_le_bytes(buf[0..4].try_into().unwrap()) as i64
}

/// Pack two i64 as 16 bytes of little-endian pair (RPC params for `add`).
pub fn pack_i64_pair(a: i64, b: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    out.extend_from_slice(&a.to_le_bytes());
    out.extend_from_slice(&b.to_le_bytes());
    out
}

/// Read the first i64 little-endian from a reply buffer; 0 on a short buffer.
pub fn unpack_i64(buf: &[u8]) -> i64 {
    if buf.len() < 8 {
        return 0;
    }
    i64::from_le_bytes(buf[0..8].try_into().unwrap())
}

impl Drop for ServerRegistry {
    fn drop(&mut self) {
        for id in self.servers.keys().copied().collect::<Vec<_>>() {
            let _ = self.shutdown(id, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn many_idle_connections_and_a_partial_body_drain_together() {
        let mut registry = ServerRegistry::new();
        let id = registry.bind("127.0.0.1:0").unwrap();
        registry.start(id, "echo").unwrap();
        assert!(registry.start(id, "echo").is_err());
        let addr = registry.addr(id).unwrap();
        let mut peers = Vec::new();
        for _ in 0..128 {
            let mut c = std::net::TcpStream::connect(&addr).unwrap();
            c.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
            c.write_all(&[1, 0, 0, 0, 7]).unwrap();
            let mut buf = [0; 5];
            c.read_exact(&mut buf).unwrap();
            assert_eq!(buf, [1, 0, 0, 0, 7]);
            peers.push(c);
        }
        assert_eq!(registry.count(id), Ok(128));
        peers[0].write_all(&[3, 0, 0, 0, 7]).unwrap();
        registry.shutdown(id, 5).unwrap();
        assert_eq!(registry.count(id), Ok(0));
        assert_eq!(registry.failures(id), Ok(0));
        assert!(std::net::TcpStream::connect(addr).is_err());
    }
}
