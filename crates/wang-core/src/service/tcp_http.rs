//! HTTP/1.1 and HTTP/2 share the service runtime. A connection is a Tokio
//! task; Wang only exchanges descriptors, bounded commands and receipts.
use super::{h3, http as common, num, s, Result, V};
use bytes::Bytes;
use futures_util::stream;
use http::{Method, Request, Response, Version};
use http_body_util::{combinators::UnsyncBoxBody, BodyExt, Full, StreamBody};
use hyper::{
    body::{Frame, Incoming},
    service::service_fn,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use serde_json::json;
use std::{
    collections::HashMap,
    convert::Infallible,
    future::Future,
    io,
    net::SocketAddr,
    pin::Pin,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc as sync, Arc, LazyLock, Mutex,
    },
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf},
    net::TcpListener,
    sync::{mpsc, watch, OwnedSemaphorePermit, Semaphore},
    time::{timeout, Sleep},
};
use tokio_rustls::TlsAcceptor;

const TCP_ID: u64 = 1 << 48;
const CHUNK: usize = 64 * 1024;
const MAX_TIMEOUT_MS: u64 = 300_000;
type Body = UnsyncBoxBody<Bytes, io::Error>;
static NEXT: AtomicU64 = AtomicU64::new(1);
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);
static ROUTES: LazyLock<Mutex<HashMap<u64, Route>>> = LazyLock::new(Default::default);

pub(super) fn is_request(id: u64) -> bool {
    (TCP_ID..2 * TCP_ID).contains(&id)
}
pub(super) fn is_listening() -> bool {
    LISTENER.lock().unwrap().is_some()
}

struct Listener {
    queue: Arc<super::pending::Pending>,
    stop: watch::Sender<bool>,
    released: sync::Receiver<()>,
}

impl Listener {
    fn close(self) {
        // Release the bind before acknowledging the stop. Admitted streams
        // may still finish within the connection's bounded graceful drain.
        self.queue.close();
        let _ = self.stop.send(true);
        let _ = self.released.recv_timeout(Duration::from_secs(2));
    }
}

struct Policy {
    pending: Arc<super::pending::Pending>,
    available: Arc<Semaphore>,
    max_streams: u32,
    deadline: Duration,
}

struct Command {
    op: &'static str,
    data: V,
    reply: sync::SyncSender<V>,
}

#[derive(Clone)]
struct Route {
    commands: mpsc::Sender<Command>,
    deadline: Duration,
}

struct Active {
    id: u64,
    admission: Option<super::pending::Admission>,
}
impl Drop for Active {
    fn drop(&mut self) {
        // Retire the route before removing its independently queued descriptor.
        ROUTES.lock().unwrap().remove(&self.id);
        drop(self.admission.take());
    }
}

fn limit(d: &V, key: &str, default: u64, min: u64, max: u64) -> Result<u64> {
    let n = d
        .get(key)
        .map_or(Some(default), V::as_u64)
        .ok_or("expected integer")?;
    if !(min..=max).contains(&n) {
        return Err("invalid HTTP transport limit".into());
    }
    Ok(n)
}

fn tls(d: &V) -> Result<Option<TlsAcceptor>> {
    if d.get("cert").is_none() && d.get("key").is_none() {
        return Ok(None);
    }
    let cert = CertificateDer::pem_file_iter(s(&d["cert"]))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(s(&d["key"]))?;
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_no_client_auth()
    .with_single_cert(cert, key)?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Some(TlsAcceptor::from(Arc::new(config))))
}

fn listen(d: &V) -> Result<V> {
    let addr: SocketAddr = s(&d["address"]).parse()?;
    let max_connections = limit(d, "maxConnections", 128, 1, 4096)? as usize;
    let max_streams = limit(d, "maxStreams", 64, 1, 1024)? as u32;
    let deadline = Duration::from_millis(limit(d, "timeoutMs", 30_000, 100, MAX_TIMEOUT_MS)?);
    let acceptor = tls(d)?;
    let rt = h3::runtime()?;
    let _enter = rt.enter();
    let socket = std::net::TcpListener::bind(addr)?;
    socket.set_nonblocking(true)?;
    let port = socket.local_addr()?.port();
    let listener = TcpListener::from_std(socket)?;
    let queue = super::pending::Pending::new(max_streams as usize);
    let policy = Arc::new(Policy {
        pending: queue.clone(),
        available: Arc::new(Semaphore::new(max_streams as usize)),
        max_streams,
        deadline,
    });
    let (stop, mut closing) = watch::channel(false);
    let (released_tx, released) = sync::sync_channel(1);
    let next = Listener {
        queue,
        stop,
        released,
    };
    rt.spawn(async move {
        let capacity=Arc::new(Semaphore::new(max_connections));
        loop{
            let incoming=tokio::select! {
                biased;
                _=closing.changed()=>break,
                accepted=listener.accept()=>accepted,
            };
            let Ok((socket,peer))=incoming else {
                tokio::time::sleep(Duration::from_millis(25)).await;
                continue;
            };
            let Ok(permit)=capacity.clone().try_acquire_owned() else {continue};
            let _=socket.set_nodelay(true);
            let acceptor=acceptor.clone();
            let policy=policy.clone();
            let mut stop=closing.clone();
            tokio::spawn(async move{
                let _permit=permit;
                let peer=peer.ip().to_string();
                if let Some(tls)=acceptor{
                    let hand=tokio::select!{
                        _=stop.changed()=>return,
                        hand=timeout(policy.deadline.min(Duration::from_secs(10)),tls.accept(socket))=>hand,
                    };
                    let Ok(Ok(tls))=hand else{return};
                    let protocol=match tls.get_ref().1.alpn_protocol(){
                        Some(b"h2")=>Version::HTTP_2,
                        Some(b"http/1.1")|None=>Version::HTTP_11,
                        _=>return,
                    };
                    connection(tls,Some(protocol),peer,policy,stop).await;
                }else{
                    connection(socket,None,peer,policy,stop).await;
                }
            });
        }
        drop(listener);
        let _=released_tx.send(());
    });
    let old = LISTENER.lock().unwrap().replace(next);
    if let Some(old) = old {
        old.close();
    }
    Ok(json!(port))
}

fn accept(d: &V) -> Result<V> {
    let wait = Duration::from_millis(d.as_u64().ok_or("timeout")?.min(MAX_TIMEOUT_MS));
    let queue = LISTENER
        .lock()
        .unwrap()
        .as_ref()
        .ok_or("listen")?
        .queue
        .clone();
    let start = Instant::now();
    while let Ok((id, desc)) = queue.recv_timeout(wait.saturating_sub(start.elapsed())) {
        if ROUTES.lock().unwrap().contains_key(&id) {
            return Ok(desc);
        }
        if start.elapsed() >= wait {
            break;
        }
    }
    Ok(V::Null)
}

pub(super) fn io(op: &str, d: &V) -> Result<V> {
    let op = match op {
        "tcp_listen" => return listen(d),
        "tcp_accept" => return accept(d),
        "tcp_close" => {
            let listener = LISTENER.lock().unwrap().take().ok_or("listen")?;
            listener.close();
            return Ok(json!(true));
        }
        "body" => "body",
        "form" => "form",
        "reply" => "reply",
        _ => return Err("unknown HTTP operation".into()),
    };
    let rid = num(&d["rid"]);
    if !is_request(rid) {
        return Err("wrong HTTP stream".into());
    }
    let route = ROUTES
        .lock()
        .unwrap()
        .get(&rid)
        .cloned()
        .ok_or("expired HTTP stream")?;
    let (reply, receipt) = sync::sync_channel(1);
    route
        .commands
        .try_send(Command {
            op,
            data: d.clone(),
            reply,
        })
        .map_err(|_| "stream busy")?;
    Ok(receipt.recv_timeout(route.deadline).unwrap_or(V::Null))
}

// Also cover a peer which connects but never sends the HTTP/2 preface.
// Progress on either side renews the idle deadline, not a total transfer cap.
struct Timed<S> {
    transport: S,
    idle: Duration,
    timer: Pin<Box<Sleep>>,
}
impl<S> Timed<S> {
    fn progress<T>(
        &mut self,
        cx: &mut Context<'_>,
        poll: Poll<io::Result<T>>,
        progressed: bool,
    ) -> Poll<io::Result<T>> {
        if progressed {
            self.timer
                .as_mut()
                .reset(tokio::time::Instant::now() + self.idle);
        } else if poll.is_pending() && self.timer.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(io::ErrorKind::TimedOut.into()));
        }
        poll
    }
}
impl<S: AsyncRead + Unpin> AsyncRead for Timed<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let n = buf.filled().len();
        let result = Pin::new(&mut self.transport).poll_read(cx, buf);
        self.progress(cx, result, buf.filled().len() != n)
    }
}
impl<S: AsyncWrite + Unpin> AsyncWrite for Timed<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.transport).poll_write(cx, buf);
        let written = matches!(result,Poll::Ready(Ok(n)) if n>0);
        self.progress(cx, result, written)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let result = Pin::new(&mut self.transport).poll_flush(cx);
        self.progress(cx, result, false)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let result = Pin::new(&mut self.transport).poll_shutdown(cx);
        self.progress(cx, result, false)
    }
}

async fn connection<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    transport: S,
    alpn: Option<Version>,
    peer: String,
    policy: Arc<Policy>,
    mut stop: watch::Receiver<bool>,
) {
    let idle = policy.deadline.saturating_mul(2);
    let grace = policy.deadline.min(Duration::from_secs(3));
    let socket = Timed {
        transport,
        idle,
        timer: Box::pin(tokio::time::sleep(idle)),
    };
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(policy.deadline)
        .max_headers(128)
        .max_buf_size(65536);
    builder
        .http2()
        .timer(TokioTimer::new())
        .max_concurrent_streams(policy.max_streams)
        .max_header_list_size(65536)
        .initial_stream_window_size(256 * 1024)
        .initial_connection_window_size(2 * 1024 * 1024)
        .max_send_buf_size(256 * 1024);
    let builder = match alpn {
        Some(Version::HTTP_2) => builder.http2_only(),
        Some(_) => builder.http1_only(),
        None => builder,
    };
    let svc = service_fn(move |req| {
        let policy = policy.clone();
        let peer = peer.clone();
        async move { Ok::<_, Infallible>(serve(req, peer, policy).await) }
    });
    let conn = builder.serve_connection(TokioIo::new(socket), svc);
    tokio::pin!(conn);
    tokio::select! {
        _=&mut conn=>{},
        _=stop.changed()=>{
            conn.as_mut().graceful_shutdown();
            let _=timeout(grace,&mut conn).await;
        }
    }
}

fn bytes(data: Vec<u8>) -> Body {
    Full::new(Bytes::from(data))
        .map_err(|e| match e {})
        .boxed_unsync()
}
fn empty(code: u16) -> Response<Body> {
    Response::builder()
        .status(code)
        .body(bytes(Vec::new()))
        .unwrap()
}

async fn serve(req: Request<Incoming>, peer: String, policy: Arc<Policy>) -> Response<Body> {
    let Ok(permit) = policy.available.clone().try_acquire_owned() else {
        return empty(503);
    };
    let Ok(seq) = NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
        (v < TCP_ID).then_some(v + 1)
    }) else {
        return empty(503);
    };
    let id = TCP_ID | seq;
    let (parts, mut incoming) = req.into_parts();
    let request = Request::from_parts(parts, ());
    let Ok(desc) = h3::describe(&request, &peer, id) else {
        return empty(400);
    };
    let head = request.method() == Method::HEAD;
    let length = desc["length"].as_u64();
    let encoding = desc["headers"]["accept-encoding"]
        .as_str()
        .map(str::to_string);
    let deadline = policy.deadline;
    let (commands, mut rx) = mpsc::channel(1);
    ROUTES
        .lock()
        .unwrap()
        .insert(id, Route { commands, deadline });
    let mut _active = Active { id, admission: None };
    let Ok(admission) = policy.pending.try_send((id, desc)) else {
        return empty(503);
    };
    _active.admission = Some(admission);
    let mut consumed = false;
    while let Ok(Some(cmd)) = timeout(deadline, rx.recv()).await {
        if cmd.op == "reply" {
            let response = timeout(
                deadline,
                prepare(cmd.data, encoding, head, permit, deadline),
            )
            .await;
            return match response {
                Ok(Some(reply)) => {
                    let _ = cmd.reply.send(V::Bool(true));
                    reply
                }
                _ => {
                    let _ = cmd.reply.send(V::Null);
                    empty(500)
                }
            };
        }
        if consumed {
            let _ = cmd.reply.send(V::Null);
            continue;
        }
        consumed = true;
        let result = timeout(deadline, async {
            if cmd.op == "form" {
                read_form(&mut incoming, length, cmd.data).await
            } else {
                read_json(
                    &mut incoming,
                    length,
                    num(&cmd.data["limit"]).min(common::MAX_JSON),
                )
                .await
            }
        })
        .await;
        let _ = cmd.reply.send(result.unwrap_or(V::Null));
    }
    empty(504)
}

async fn read_json(body: &mut Incoming, length: Option<u64>, limit: u64) -> V {
    if length.is_some_and(|len| len > limit) {
        return V::Null;
    }
    let mut data = Vec::new();
    while let Some(frame) = body.frame().await {
        let Ok(frame) = frame else { return V::Null };
        let Ok(chunk) = frame.into_data() else {
            continue;
        };
        if data.len() + chunk.len() > limit as usize {
            return V::Null;
        }
        data.extend_from_slice(&chunk);
    }
    if length.is_some_and(|n| n != data.len() as u64) {
        return V::Null;
    }
    if data.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&data).unwrap_or(V::Null)
    }
}

async fn read_form(body: &mut Incoming, length: Option<u64>, d: V) -> V {
    use futures_util::StreamExt;
    let Some(length) = length.filter(|len| *len <= common::MAX_FORM) else {
        return V::Null;
    };
    let chunks = body
        .into_data_stream()
        .map(|result| result.map_err(io::Error::other));
    common::receive_form_stream(chunks, length, &d)
        .await
        .unwrap_or(V::Null)
}

async fn prepare(
    d: V,
    encoding: Option<String>,
    head: bool,
    permit: OwnedSemaphorePermit,
    deadline: Duration,
) -> Option<Response<Body>> {
    let reply =
        tokio::task::spawn_blocking(move || common::prepare_reply(&d, encoding.as_deref()).ok())
            .await
            .ok()??;
    let size = match &reply.body {
        common::ResponseBody::Bytes(v) => v.len() as u64,
        common::ResponseBody::File(_, n) => *n,
    };
    let mut response = Response::builder().status(reply.status);
    for header in reply.headers {
        let key = header.field.as_str().as_str().to_ascii_lowercase();
        if matches!(
            key.as_str(),
            "connection" | "keep-alive" | "proxy-connection" | "transfer-encoding" | "upgrade"
        ) {
            continue;
        }
        response = response.header(key, header.value.as_str());
    }
    let no_body = matches!(reply.status, 204 | 304);
    if !no_body {
        response = response.header("content-length", size)
    }
    let body = if head || no_body || size == 0 {
        bytes(Vec::new())
    } else {
        match reply.body {
            common::ResponseBody::Bytes(data) => bytes(data),
            common::ResponseBody::File(file, len) => {
                let file = tokio::fs::File::from_std(file);
                let chunks = stream::try_unfold(
                    (file, len, permit),
                    move |(mut file, left, guard)| async move {
                        if left == 0 {
                            return Ok::<_, io::Error>(None);
                        }
                        let mut buffer = vec![0; left.min(CHUNK as u64) as usize];
                        timeout(deadline, file.read_exact(&mut buffer))
                            .await
                            .map_err(|_| io::ErrorKind::TimedOut)??;
                        let n = buffer.len() as u64;
                        Ok(Some((
                            Frame::data(Bytes::from(buffer)),
                            (file, left - n, guard),
                        )))
                    },
                );
                StreamBody::new(chunks).boxed_unsync()
            }
        }
    };
    response.body(body).ok()
}

#[cfg(test)]
#[path = "tcp_http_tests.rs"]
mod tests;
