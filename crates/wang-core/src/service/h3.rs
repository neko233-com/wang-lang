//! One bounded Tokio dispatcher for HTTP/3 and native QUIC bidirectional streams.
//! Wang service calls exchange descriptors and completion receipts only. No VM
//! value crosses an async task boundary, and no peer owns a dedicated thread.
use super::{http as h1, num, s, Result, B64, V};
use base64::Engine;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use quinn::{Connection, Endpoint};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use serde_json::json;
use std::{
    collections::HashMap,
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc as sync, Arc, LazyLock, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::AsyncReadExt,
    runtime::{Builder, Runtime},
    sync::{mpsc, Notify, Semaphore},
    time::timeout,
};

const CHUNK: usize = 64 * 1024;
const MAX_CHUNK: usize = 1024 * 1024;
const H3_ID: u64 = 1 << 50;
const QUIC_ID: u64 = 1 << 49;
const MAX_ACCEPT_MS: u64 = 300_000;

type H3Stream = h3::server::RequestStream<h3_quinn::BidiStream<Bytes>, Bytes>;
type StreamResult<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
static NEXT: AtomicU64 = AtomicU64::new(1);
static H3: Mutex<Option<Listener>> = Mutex::new(None);
static QUIC: Mutex<Option<Listener>> = Mutex::new(None);
static ROUTES: LazyLock<Mutex<HashMap<u64, Route>>> = LazyLock::new(Default::default);

pub(super) fn runtime() -> Result<&'static Runtime> {
    static RT: OnceLock<io::Result<Runtime>> = OnceLock::new();
    RT.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_name("wang-quic")
            .build()
    })
    .as_ref()
    .map_err(|_| "QUIC runtime unavailable".into())
}

pub(super) fn is_request(id: u64) -> bool {
    id & H3_ID != 0
}

struct Listener {
    endpoint: Endpoint,
    queue: Arc<super::pending::Pending>,
}

#[derive(Clone)]
struct Policy {
    native: bool,
    timeout: Duration,
    streams: Arc<Semaphore>,
    pending: Arc<super::pending::Pending>,
}

struct Command {
    op: &'static str,
    data: V,
    reply: sync::SyncSender<V>,
}

#[derive(Clone)]
struct Route {
    read: mpsc::Sender<Command>,
    write: mpsc::Sender<Command>,
    activity: Option<Arc<Notify>>,
    timeout: Duration,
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
    let n = match d.get(key) {
        Some(value) => value.as_u64().ok_or("expected integer")?,
        None => default,
    };
    if !(min..=max).contains(&n) {
        return Err("invalid transport limit".into());
    }
    Ok(n)
}

fn tls(d: &V, native: bool, streams: u64, idle: Duration) -> Result<quinn::ServerConfig> {
    let cert = CertificateDer::pem_file_iter(s(&d["cert"]))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(s(&d["key"]))?;
    let mut crypto = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_no_client_auth()
    .with_single_cert(cert, key)?;
    let alpn = if native {
        let value = d.get("alpn").map(s).unwrap_or("wang/1");
        if value.is_empty()
            || value.len() > 255
            || value == "h3"
            || !value.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err("invalid QUIC ALPN".into());
        }
        value
    } else {
        "h3"
    };
    crypto.alpn_protocols = vec![alpn.as_bytes().to_vec()];
    let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(crypto)?;
    let mut server = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    let mut transport = quinn::TransportConfig::default();
    transport
        .max_idle_timeout(Some(quinn::IdleTimeout::try_from(idle + Duration::from_secs(2))?))
        .max_concurrent_bidi_streams((streams as u32).into())
        .max_concurrent_uni_streams(if native { 0u32.into() } else { 8u32.into() })
        .stream_receive_window((256u32 * 1024).into())
        .receive_window((2u32 * 1024 * 1024).into())
        .send_window(2 * 1024 * 1024);
    server.transport_config(Arc::new(transport));
    Ok(server)
}

fn listen(d: &V, native: bool) -> Result<V> {
    let addr: SocketAddr = s(&d["address"]).parse()?;
    let max_connections = limit(d, "maxConnections", 128, 1, 4096)? as usize;
    let max_streams = limit(d, "maxStreams", 64, 1, 1024)?;
    let deadline = Duration::from_millis(limit(d, "timeoutMs", 30_000, 100, MAX_ACCEPT_MS)?);
    let config = tls(d, native, max_streams, deadline)?;
    let rt = runtime()?;
    let _enter = rt.enter();
    let endpoint = Endpoint::server(config, addr)?;
    let port = endpoint.local_addr()?.port();
    let queue = super::pending::Pending::new(max_streams as usize);
    let policy = Policy {
        native,
        timeout: deadline,
        streams: Arc::new(Semaphore::new(max_streams as usize)),
        pending: queue.clone(),
    };
    let listener = Listener {
        endpoint: endpoint.clone(),
        queue,
    };
    let old = slot(native).lock().unwrap().replace(listener);
    if let Some(old) = old {
        old.queue.close();
        old.endpoint.close(0u32.into(), b"replaced");
    }
    rt.spawn(async move {
        let capacity = Arc::new(Semaphore::new(max_connections));
        while let Some(incoming) = endpoint.accept().await {
            let Ok(permit) = capacity.clone().try_acquire_owned() else {
                incoming.refuse();
                continue;
            };
            let policy = policy.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let Ok(Ok(connection)) =
                    timeout(policy.timeout.min(Duration::from_secs(10)), incoming).await
                else {
                    return;
                };
                if policy.native {
                    native_connection(connection, policy).await;
                } else {
                    http_connection(connection, policy).await;
                }
            });
        }
    });
    Ok(json!(port))
}

fn slot(native: bool) -> &'static Mutex<Option<Listener>> {
    if native {
        &QUIC
    } else {
        &H3
    }
}

fn accept(d: &V, native: bool) -> Result<V> {
    let wait = Duration::from_millis(d.as_u64().ok_or("timeout")?.min(MAX_ACCEPT_MS));
    let queue = slot(native)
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
    let (op, write, raw) = match op {
        "h3_listen" | "quic_listen" => return listen(d, op == "quic_listen"),
        "h3_accept" | "quic_accept" => return accept(d, op == "quic_accept"),
        "h3_close" | "quic_shutdown" => {
            let listener = slot(op == "quic_shutdown")
                .lock()
                .unwrap()
                .take()
                .ok_or("listen")?;
            listener.queue.close();
            listener.endpoint.close(0u32.into(), b"shutdown");
            return Ok(json!(true));
        }
        "body" => ("body", false, false),
        "form" => ("form", false, false),
        "reply" => ("reply", true, false),
        "quic_read" => ("read", false, true),
        "quic_write" => ("write", true, true),
        "quic_close" => ("close", true, true),
        _ => return Err("unknown transport operation".into()),
    };
    let id = num(&d[if raw { "sid" } else { "rid" }]);
    if raw != (id & QUIC_ID != 0) || raw == is_request(id) {
        return Err("wrong stream".into());
    }
    if op == "write" && s(&d["base64"]).len() > MAX_CHUNK.div_ceil(3) * 4 {
        return Err("write limit".into());
    }
    let route = ROUTES
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .ok_or("expired stream")?;
    let (tx, rx) = sync::sync_channel(1);
    let sender = if write { route.write } else { route.read };
    sender
        .try_send(Command {
            op,
            data: d.clone(),
            reply: tx,
        })
        .map_err(|_| "stream busy")?;
    if let Some(activity) = route.activity { activity.notify_one(); }
    Ok(rx.recv_timeout(route.timeout).unwrap_or(V::Null))
}

async fn http_connection(connection: Connection, policy: Policy) {
    let peer = connection.remote_address().ip().to_string();
    let backend = h3_quinn::Connection::new(connection.clone());
    let Ok(Ok(mut h3)) = timeout(
        policy.timeout,
        h3::server::builder()
            .max_field_section_size(65536)
            .build::<_, Bytes>(backend),
    )
    .await
    else {
        return;
    };
    while let Ok(Some(resolver)) = h3.accept().await {
        let Ok(permit) = policy.streams.clone().try_acquire_owned() else {
            // Dropping a resolver resets just this stream.
            drop(resolver);
            continue;
        };
        let policy = policy.clone();
        let peer = peer.clone();
        let conn = connection.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let Ok(Ok((request, stream))) =
                timeout(policy.timeout, resolver.resolve_request()).await
            else {
                return;
            };
            tokio::select! {
                _ = conn.closed() => (),
                _ = serve_http(request, stream, peer, policy) => (),
            }
        });
    }
}

pub(super) fn describe(request: &::http::Request<()>, peer: &str, id: u64) -> Result<V> {
    let protocol = match request.version() {
        ::http::Version::HTTP_3 => "HTTP/3",
        ::http::Version::HTTP_2 => "HTTP/2",
        ::http::Version::HTTP_11 => "HTTP/1.1",
        ::http::Version::HTTP_10 => "HTTP/1.0",
        _ => return Err("unsupported HTTP version".into()),
    };
    let uri = request.uri();
    if uri.path().is_empty()
        || uri
            .path_and_query()
            .is_some_and(|v| v.as_str().len() > 16384)
    {
        return Err("invalid request uri".into());
    }
    let mut headers = Vec::new();
    for (key, value) in request.headers() {
        if matches!(
            request.version(),
            ::http::Version::HTTP_2 | ::http::Version::HTTP_3
        ) && matches!(
            key.as_str(),
            "connection" | "keep-alive" | "proxy-connection" | "transfer-encoding" | "upgrade"
        ) {
            return Err("invalid HTTP header".into());
        }
        headers.push(
            tiny_http::Header::from_bytes(key.as_str().as_bytes(), value.as_bytes())
                .map_err(|_| "invalid header")?,
        );
    }
    let mut headers = h1::request_headers(&headers)?;
    if let Some(authority) = uri.authority() {
        if headers["host"]
            .as_str()
            .is_some_and(|h| !h.eq_ignore_ascii_case(authority.as_str()))
        {
            return Err("conflicting authority".into());
        }
        headers["host"] = json!(authority.as_str());
    }
    let query: HashMap<_, _> = url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
        .into_owned()
        .collect();
    let length = headers["content-length"]
        .as_str()
        .and_then(|n| n.parse::<u64>().ok());
    Ok(
        json!({"rid":id,"peer":peer,"method":request.method().as_str(),"headers":headers,
        "path":uri.path(),"query":query,"length":length,"protocol":protocol}),
    )
}

async fn empty(stream: &mut H3Stream, status: u16) {
    if let Ok(response) = ::http::Response::builder().status(status).body(()) {
        let _ = timeout(Duration::from_secs(1), async {
            let _ = stream.send_response(response).await;
            let _ = stream.finish().await;
        }).await;
    }
}

async fn serve_http(
    request: ::http::Request<()>,
    mut stream: H3Stream,
    peer: String,
    policy: Policy,
) {
    let id = H3_ID | NEXT.fetch_add(1, Ordering::Relaxed);
    let Ok(desc) = describe(&request, &peer, id) else {
        empty(&mut stream, 400).await;
        return;
    };
    let length = desc["length"].as_u64();
    let encoding = desc["headers"]["accept-encoding"]
        .as_str()
        .map(str::to_string);
    let (tx, mut rx) = mpsc::channel(1);
    ROUTES.lock().unwrap().insert(
        id,
        Route {
            read: tx.clone(),
            write: tx,
            activity: None,
            timeout: policy.timeout,
        },
    );
    let mut _active = Active { id, admission: None };
    let Ok(admission) = policy.pending.try_send((id, desc)) else {
        empty(&mut stream, 503).await;
        return;
    };
    _active.admission = Some(admission);
    let mut consumed = false;
    while let Ok(Some(cmd)) = timeout(policy.timeout, rx.recv()).await {
        if cmd.op == "reply" {
            let result = timeout(
                policy.timeout,
                send_http(
                    &mut stream,
                    cmd.data,
                    encoding,
                    request.method() == ::http::Method::HEAD,
                ),
            )
            .await;
            let _ = cmd.reply.send(if matches!(result, Ok(Ok(()))) {
                json!(true)
            } else {
                V::Null
            });
            return;
        }
        if consumed {
            let _ = cmd.reply.send(V::Null);
            continue;
        }
        consumed = true;
        let result = timeout(policy.timeout, async {
            if cmd.op == "form" {
                read_form(&mut stream, length, cmd.data).await
            } else {
                read_json(
                    &mut stream,
                    length,
                    num(&cmd.data["limit"]).min(h1::MAX_JSON),
                )
                .await
            }
        })
        .await;
        let _ = cmd.reply.send(result.unwrap_or(V::Null));
    }
    empty(&mut stream, 504).await;
}

async fn read_json(stream: &mut H3Stream, length: Option<u64>, limit: u64) -> V {
    if length.is_some_and(|size| size > limit) {
        return V::Null;
    }
    let mut bytes = BytesMut::with_capacity(length.unwrap_or(0).min(CHUNK as u64) as usize);
    loop {
        match stream.recv_data().await {
            Ok(Some(chunk)) => {
                if bytes.len() + chunk.remaining() > limit as usize {
                    return V::Null;
                }
                bytes.put(chunk);
            }
            Ok(None) => break,
            Err(_) => return V::Null,
        }
    }
    if length.is_some_and(|n| n != bytes.len() as u64) {
        return V::Null;
    }
    if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(V::Null)
    }
}

async fn read_form(stream: &mut H3Stream, length: Option<u64>, d: V) -> V {
    let Some(length) = length.filter(|n| *n <= h1::MAX_FORM) else {
        return V::Null;
    };
    let chunks = futures_util::stream::try_unfold(stream, |stream| async move {
        let bytes = match stream.recv_data().await {
            Ok(Some(mut data)) => data.copy_to_bytes(data.remaining()),
            Ok(None) => return Ok(None),
            Err(_) => return Err(io::Error::from(io::ErrorKind::InvalidData)),
        };
        Ok(Some((bytes, stream)))
    });
    h1::receive_form_stream(chunks, length, &d)
        .await
        .unwrap_or(V::Null)
}

async fn send_http(
    stream: &mut H3Stream,
    d: V,
    encoding: Option<String>,
    head: bool,
) -> StreamResult<()> {
    let Some(reply) =
        tokio::task::spawn_blocking(move || h1::prepare_reply(&d, encoding.as_deref()).ok())
            .await?
    else {
        empty(stream, 500).await;
        return Err("invalid response".into());
    };
    let size = match &reply.body {
        h1::ResponseBody::File(_, n) => *n,
        h1::ResponseBody::Bytes(bytes) => bytes.len() as u64,
    };
    let mut response = ::http::Response::builder().status(reply.status);
    for header in reply.headers {
        let name = header.field.as_str().as_str().to_ascii_lowercase();
        if !matches!(
            name.as_str(),
            "connection" | "keep-alive" | "proxy-connection" | "upgrade"
        ) {
            response = response.header(name, header.value.as_str());
        }
    }
    let no_body = matches!(reply.status, 204 | 304);
    if !no_body {
        response = response.header("content-length", size);
    }
    stream.send_response(response.body(())?).await?;
    if !head && !no_body {
        match reply.body {
            h1::ResponseBody::Bytes(bytes) if !bytes.is_empty() => {
                stream.send_data(bytes.into()).await?
            }
            h1::ResponseBody::File(file, mut left) => {
                let mut file = tokio::fs::File::from_std(file);
                while left > 0 {
                    let mut bytes = vec![0; left.min(CHUNK as u64) as usize];
                    file.read_exact(&mut bytes).await?;
                    left -= bytes.len() as u64;
                    stream.send_data(bytes.into()).await?;
                }
            }
            _ => (),
        }
    }
    stream.finish().await?;
    Ok(())
}

async fn native_connection(connection: Connection, policy: Policy) {
    let peer = connection.remote_address().ip().to_string();
    let connection_id = NEXT.fetch_add(1, Ordering::Relaxed);
    while let Ok((send, recv)) = connection.accept_bi().await {
        let Ok(permit) = policy.streams.clone().try_acquire_owned() else {
            drop((send, recv));
            continue;
        };
        let id = QUIC_ID | NEXT.fetch_add(1, Ordering::Relaxed);
        let desc = json!({"sid":id,"connection":connection_id,"peer":peer});
        let (read, incoming) = mpsc::channel(1);
        let (write, outgoing) = mpsc::channel(1);
        let activity = Arc::new(Notify::new());
        ROUTES.lock().unwrap().insert(
            id,
            Route {
                read,
                write,
                activity: Some(activity.clone()),
                timeout: policy.timeout,
            },
        );
        let mut active = Active { id, admission: None };
        let Ok(admission) = policy.pending.try_send((id, desc)) else {
            continue;
        };
        active.admission = Some(admission);
        let conn = connection.clone();
        let deadline = policy.timeout;
        tokio::spawn(async move {
            let _permit = permit;
            let _active = active;
            tokio::select! {
                _ = conn.closed() => (),
                // Activity in either direction keeps a full-duplex stream live.
                _ = async { while timeout(deadline, activity.notified()).await.is_ok() {} } => (),
                _ = read_side(recv, incoming, deadline) => (),
                _ = write_side(send, outgoing, deadline) => (),
            }
        });
    }
}

async fn read_side(
    mut stream: quinn::RecvStream,
    mut queue: mpsc::Receiver<Command>,
    wait: Duration,
) {
    let mut eof = false;
    while let Some(cmd) = queue.recv().await {
        let max = num(&cmd.data["limit"]).min(MAX_CHUNK as u64) as usize;
        if max == 0 {
            let _ = cmd.reply.send(V::Null);
            continue;
        }
        let data = if eof {
            Bytes::new()
        } else {
            match timeout(wait, stream.read_chunk(max, true)).await {
                Ok(Ok(Some(chunk))) => chunk.bytes,
                Ok(Ok(None)) => {
                    eof = true;
                    Bytes::new()
                }
                _ => return,
            }
        };
        let _ = cmd.reply.send(json!({"base64":B64.encode(data),"eof":eof}));
    }
}

async fn write_side(
    mut stream: quinn::SendStream,
    mut queue: mpsc::Receiver<Command>,
    wait: Duration,
) {
    while let Some(cmd) = queue.recv().await {
        if cmd.op == "close" {
            let _ = cmd.reply.send(if stream.finish().is_ok() {
                json!(true)
            } else {
                V::Null
            });
            return;
        }
        let Some(data) = cmd.data["base64"]
            .as_str()
            .and_then(|text| B64.decode(text).ok())
            .filter(|bytes| bytes.len() <= MAX_CHUNK)
        else {
            let _ = cmd.reply.send(V::Null);
            continue;
        };
        if !matches!(timeout(wait, stream.write_all(&data)).await, Ok(Ok(()))) {
            return;
        }
        let _ = cmd.reply.send(json!(true));
    }
}

#[cfg(test)]
#[path = "h3_tests.rs"]
mod tests;
