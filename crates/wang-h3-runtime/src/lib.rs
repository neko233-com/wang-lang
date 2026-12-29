// Isolated opt-in H3 C ABI. The caller drives one current-thread runtime;
// no hidden OS workers, no public binds and no automatic retry.
mod metadata;
#[allow(dead_code)]
mod transport;
use bytes::{Buf, Bytes};
use h3::error::Code;
use std::{
    collections::{BTreeMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex, OnceLock},
    thread::ThreadId,
    time::Duration,
};
use tokio::{
    runtime::{Builder, Runtime},
    sync::{mpsc, watch, Notify, Semaphore},
    time::sleep,
};
const AGAIN: i32 = -1;
const ERROR: i32 = -2;
const SMALL: i32 = -3;
const MAX_ENDPOINTS: usize = 4;
const MAX_CONN: usize = 4;
const MAX_STREAMS: usize = 8;
const MAX_LIFETIME: usize = 128;
const MAX_EVENTS: usize = 32;
const MAX_EVENT_BYTES: usize = 131072;
const DATA: usize = 8192;
const HEADER: usize = metadata::MAX;
const EVENT_HEADER: usize = 32;
const CONNECTED: u8 = 1;
const REQUEST: u8 = 2;
const RESPONSE: u8 = 3;
const BODY: u8 = 4;
const TRAILERS: u8 = 5;
const END: u8 = 6;
const RESET: u8 = 7;
const CLOSED: u8 = 8;
const FAILED: u8 = 9;
const CANCEL_CODE: u32 = 0x10c;
const INTERNAL_CODE: u32 = 0x102;
type Shared = Arc<Mutex<State>>;
type ClientSend = h3::client::SendRequest<h3_quinn::OpenStreams, Bytes>;
type ClientHalfSend = h3::client::RequestStream<h3_quinn::SendStream<Bytes>, Bytes>;
type ClientHalfRecv = h3::client::RequestStream<h3_quinn::RecvStream, Bytes>;
type ServerHalfSend = h3::server::RequestStream<h3_quinn::SendStream<Bytes>, Bytes>;
type ServerHalfRecv = h3::server::RequestStream<h3_quinn::RecvStream, Bytes>;
struct Event {
    kind: u8,
    conn: i64,
    stream: i64,
    code: u32,
    payload: Vec<u8>,
}
impl Event {
    fn bytes(&self) -> usize {
        EVENT_HEADER + self.payload.len()
    }
}
enum SendCmd {
    Headers(http::Response<()>, bool),
    Data(Bytes, bool),
    Trailers(http::HeaderMap),
}
struct OpenCmd {
    id: i64,
    request: http::Request<()>,
    end: bool,
    rx: mpsc::Receiver<SendCmd>,
    cancel: watch::Receiver<bool>,
    credit: Arc<Notify>,
}
struct Connection {
    transport: quinn::Connection,
    requests: Option<mpsc::Sender<OpenCmd>>,
    drain: Option<watch::Sender<bool>>,
    opened: usize,
}
struct Stream {
    conn: i64,
    tx: mpsc::Sender<SendCmd>,
    cancel: watch::Sender<bool>,
    credit: Arc<Notify>,
    pending: usize,
    delivered: usize,
    ended: bool,
    response: bool,
    send_done: bool,
    recv_done: bool,
    cancelled: bool,
}
struct State {
    next: i64,
    connections: BTreeMap<i64, Connection>,
    streams: BTreeMap<i64, Stream>,
    events: VecDeque<Event>,
    event_bytes: usize,
    space: Arc<Notify>,
    failed: bool,
    closed: bool,
    accepting: bool,
}
impl State {
    fn new() -> Self {
        Self {
            next: 1,
            connections: BTreeMap::new(),
            streams: BTreeMap::new(),
            events: VecDeque::new(),
            event_bytes: 0,
            space: Arc::new(Notify::new()),
            failed: false,
            closed: false,
            accepting: true,
        }
    }
    fn id(&mut self) -> Option<i64> {
        let id = self.next;
        self.next = self.next.checked_add(1)?;
        Some(id)
    }
    fn room(&self, event: &Event) -> bool {
        self.events.len() < MAX_EVENTS && event.bytes() <= MAX_EVENT_BYTES - self.event_bytes
    }
    fn push(&mut self, event: Event) -> bool {
        if !self.room(&event) {
            return false;
        }
        self.event_bytes += event.bytes();
        self.events.push_back(event);
        true
    }
    fn add_conn(
        &mut self,
        t: quinn::Connection,
        drain: Option<watch::Sender<bool>>,
        requests: Option<mpsc::Sender<OpenCmd>>,
    ) -> Option<i64> {
        if self.closed
            || self.failed
            || (drain.is_some() && !self.accepting)
            || self.connections.len() >= MAX_CONN
        {
            return None;
        }
        let id = self.id()?;
        self.connections.insert(
            id,
            Connection {
                transport: t,
                requests,
                drain,
                opened: 0,
            },
        );
        Some(id)
    }
    fn add_stream(
        &mut self,
        conn: i64,
        ended: bool,
        response: bool,
    ) -> Option<(
        i64,
        mpsc::Receiver<SendCmd>,
        watch::Receiver<bool>,
        Arc<Notify>,
    )> {
        if self.closed || self.failed {
            return None;
        }
        let c = self.connections.get(&conn)?;
        if c.drain.is_some() && !self.accepting {
            return None;
        }
        if c.opened >= MAX_LIFETIME
            || self.streams.values().filter(|s| s.conn == conn).count() >= MAX_STREAMS
        {
            return None;
        }
        let id = self.id()?;
        let (tx, rx) = mpsc::channel(2);
        let (cancel, cancel_rx) = watch::channel(false);
        let credit = Arc::new(Notify::new());
        self.streams.insert(
            id,
            Stream {
                conn,
                tx,
                cancel,
                credit: credit.clone(),
                pending: 0,
                delivered: 0,
                ended,
                response,
                send_done: false,
                recv_done: false,
                cancelled: false,
            },
        );
        Some((id, rx, cancel_rx, credit))
    }
    fn cancel_stream(&mut self, id: i64, code: u32) -> i32 {
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        if s.cancelled {
            return ERROR;
        }
        s.cancelled = true;
        s.pending = 0;
        s.delivered = 0;
        let conn = s.conn;
        let _ = s.cancel.send(true);
        s.credit.notify_waiters();
        self.events.retain(|e| e.stream != id);
        self.event_bytes = self.events.iter().map(Event::bytes).sum();
        self.space.notify_waiters();
        if !self.push(Event {
            kind: RESET,
            conn,
            stream: id,
            code,
            payload: vec![],
        }) {
            self.failed = true;
            return ERROR;
        }
        1
    }
    fn close_conn(&mut self, conn: i64, code: u32) -> i32 {
        let Some(c) = self.connections.remove(&conn) else {
            return ERROR;
        };
        c.transport
            .close(0u32.into(), b"endpoint connection closed");
        let ids: Vec<_> = self
            .streams
            .iter()
            .filter_map(|(id, s)| (s.conn == conn).then_some(*id))
            .collect();
        for id in ids {
            if let Some(s) = self.streams.remove(&id) {
                let _ = s.cancel.send(true);
                s.credit.notify_waiters();
            }
        }
        self.events.retain(|e| e.conn != conn);
        self.event_bytes = self.events.iter().map(Event::bytes).sum();
        self.space.notify_waiters();
        if !self.push(Event {
            kind: CLOSED,
            conn,
            stream: 0,
            code,
            payload: vec![],
        }) {
            self.failed = true;
            return ERROR;
        }
        1
    }
    fn reap(&mut self, id: i64) {
        if self
            .streams
            .get(&id)
            .is_some_and(|s| s.send_done && s.recv_done && s.pending == 0 && s.delivered == 0)
            && !self.events.iter().any(|e| e.stream == id)
        {
            self.streams.remove(&id);
        }
    }
    fn next_event(&mut self, out: &mut [u8]) -> i32 {
        let Some(e) = self.events.front() else {
            return AGAIN;
        };
        let n = e.bytes();
        if out.len() < n {
            return SMALL;
        }
        let Some(e) = self.events.pop_front() else {
            return ERROR;
        };
        self.event_bytes -= n;
        out[..4].copy_from_slice(&[e.kind, 0, 0, 0]);
        out[4..8].copy_from_slice(&e.code.to_be_bytes());
        out[8..16].copy_from_slice(&e.conn.to_be_bytes());
        out[16..24].copy_from_slice(&e.stream.to_be_bytes());
        out[24..28].copy_from_slice(&(e.payload.len() as u32).to_be_bytes());
        out[28..32].fill(0);
        out[32..n].copy_from_slice(&e.payload);
        if e.kind == BODY {
            if let Some(s) = self.streams.get_mut(&e.stream) {
                s.delivered += e.payload.len();
            }
        }
        self.space.notify_waiters();
        self.reap(e.stream);
        n as i32
    }
    fn consume(&mut self, id: i64, count: usize) -> i32 {
        if self.failed || self.closed {
            return ERROR;
        }
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        if s.cancelled || count == 0 || count > s.delivered || count > s.pending {
            return ERROR;
        }
        s.delivered -= count;
        s.pending -= count;
        if s.pending == 0 {
            s.credit.notify_one();
        }
        self.reap(id);
        1
    }
    fn begin_drain(&mut self) -> i32 {
        if self.failed || self.closed {
            return ERROR;
        }
        self.accepting = false;
        for c in self.connections.values() {
            if let Some(drain) = &c.drain {
                let _ = drain.send(true);
            }
        }
        1
    }
    fn status(&self) -> i32 {
        (if self.events.is_empty() { 0 } else { 1 })
            | (if self.connections.is_empty() { 0 } else { 2 })
            | (if self.failed { 4 } else { 0 })
            | (if self.closed { 8 } else { 0 })
            | (if !self.accepting { 16 } else { 0 })
    }
}
async fn publish(state: &Shared, event: Event) -> bool {
    let mut event = Some(event);
    loop {
        {
            let Ok(mut s) = state.lock() else {
                return false;
            };
            if s.failed || s.closed {
                return false;
            }
            let Some(e) = event.as_ref() else {
                return false;
            };
            if e.conn > 0 && !s.connections.contains_key(&e.conn) {
                return false;
            }
            if e.stream > 0 && !s.streams.get(&e.stream).is_some_and(|x| !x.cancelled) {
                return false;
            }
            if s.room(e) {
                if e.kind == BODY {
                    let Some(stream) = s.streams.get_mut(&e.stream) else {
                        return false;
                    };
                    if stream.pending != 0 {
                        return false;
                    }
                    stream.pending = e.payload.len();
                }
                return event.take().is_some_and(|value| s.push(value));
            }
        }
        // Space wait is caller-driven; short timer avoids missed notification
        // races and never creates an OS worker. Event and task caps remain fixed.
        sleep(Duration::from_millis(1)).await;
    }
}
fn fail(state: &Shared, code: u32) {
    if let Ok(mut s) = state.lock() {
        s.failed = true;
        let _ = s.push(Event {
            kind: FAILED,
            conn: 0,
            stream: 0,
            code,
            payload: vec![],
        });
    }
}
fn abort(state: &Shared, id: i64, code: u32) {
    if let Ok(mut s) = state.lock() {
        let _ = s.cancel_stream(id, code);
    }
}
fn side_done(state: &Shared, id: i64, send: bool) {
    if let Ok(mut s) = state.lock() {
        if let Some(x) = s.streams.get_mut(&id) {
            if send {
                x.send_done = true;
            } else {
                x.recv_done = true;
            }
        }
        s.reap(id);
    }
}
fn finish_connection(state: &Shared, id: i64) {
    if let Ok(mut s) = state.lock() {
        let _ = s.close_conn(id, 0);
    }
}
async fn cancelled(rx: &mut watch::Receiver<bool>) {
    while !*rx.borrow() {
        if rx.changed().await.is_err() {
            return;
        }
    }
}
async fn credit_wait(
    state: &Shared,
    id: i64,
    credit: &Notify,
    cancel: &mut watch::Receiver<bool>,
) -> bool {
    loop {
        {
            let Ok(s) = state.lock() else {
                return false;
            };
            match s.streams.get(&id) {
                Some(x) if !x.cancelled => {
                    if x.pending == 0 {
                        return true;
                    }
                }
                _ => return false,
            }
        }
        tokio::select! {_ = credit.notified()=>{},_ = cancelled(cancel)=>return false}
    }
}
macro_rules! send_headers {
    (server,$stream:ident,$r:expr) => {
        $stream.send_response($r).await.map_err(|_| ())
    };
    (client,$stream:ident,$r:expr) => {{
        let _ = $r;
        Err(())
    }};
}
macro_rules! send_actor {
    ($name:ident,$ty:ty,$role:ident) => {
        async fn $name(
            mut stream: $ty,
            mut rx: mpsc::Receiver<SendCmd>,
            mut cancel: watch::Receiver<bool>,
            state: Shared,
            id: i64,
            initial_end: bool,
        ) {
            if initial_end {
                let done =
                    tokio::select! {_ = cancelled(&mut cancel)=>false,r=stream.finish()=>r.is_ok()};
                if !done {
                    stream.stop_stream(Code::H3_REQUEST_CANCELLED);
                    abort(&state, id, CANCEL_CODE);
                }
                side_done(&state, id, true);
                return;
            }
            loop {
                let cmd = tokio::select! {_ = cancelled(&mut cancel)=>None,c=rx.recv()=>c};
                let Some(cmd) = cmd else {
                    stream.stop_stream(Code::H3_REQUEST_CANCELLED);
                    break;
                };
                let operation = async {
                    match cmd {
                        SendCmd::Headers(r, end) => {
                            send_headers!($role, stream, r)?;
                            if end {
                                stream.finish().await.map_err(|_| ())?;
                            }
                            Ok::<bool, ()>(end)
                        }
                        SendCmd::Data(b, end) => {
                            if !b.is_empty() {
                                stream.send_data(b).await.map_err(|_| ())?;
                            }
                            if end {
                                stream.finish().await.map_err(|_| ())?;
                            }
                            Ok(end)
                        }
                        SendCmd::Trailers(h) => {
                            stream.send_trailers(h).await.map_err(|_| ())?;
                            stream.finish().await.map_err(|_| ())?;
                            Ok(true)
                        }
                    }
                };
                let result = tokio::select! {_ = cancelled(&mut cancel)=>None,r=operation=>Some(r)};
                match result {
                    Some(Ok(true)) => break,
                    Some(Ok(false)) => {}
                    _ => {
                        stream.stop_stream(Code::H3_REQUEST_CANCELLED);
                        abort(&state, id, INTERNAL_CODE);
                        break;
                    }
                }
            }
            side_done(&state, id, true);
        }
    };
}
send_actor!(client_send, ClientHalfSend, client);
send_actor!(server_send, ServerHalfSend, server);
macro_rules! recv_body{($stream:ident,$state:ident,$conn:ident,$id:ident,$credit:ident,$cancel:ident)=>{
 'receive: loop{
  let value=tokio::select!{_ = cancelled(&mut $cancel)=>None,r=$stream.recv_data()=>Some(r)};
  match value{
   Some(Ok(Some(mut data)))=>{
    if data.remaining()>16384{$stream.stop_sending(Code::H3_REQUEST_CANCELLED);abort(&$state,$id,INTERNAL_CODE);break 'receive;}
    while data.has_remaining(){
     let part=data.copy_to_bytes(DATA.min(data.remaining())).to_vec();
     if !publish(&$state,Event{kind:BODY,conn:$conn,stream:$id,code:0,payload:part}).await||!credit_wait(&$state,$id,&$credit,&mut $cancel).await{$stream.stop_sending(Code::H3_REQUEST_CANCELLED);break 'receive;}
    }
   }
   Some(Ok(None))=>{
    let trailers=tokio::select!{_ = cancelled(&mut $cancel)=>None,r=$stream.recv_trailers()=>Some(r)};
    match trailers{
     Some(Ok(Some(h)))=>{if let Some(bytes)=metadata::trailers_bytes(&h){if !publish(&$state,Event{kind:TRAILERS,conn:$conn,stream:$id,code:0,payload:bytes}).await{break 'receive;}}else{abort(&$state,$id,INTERNAL_CODE);break 'receive;}},
     Some(Ok(None))=>{},
     _=>{abort(&$state,$id,CANCEL_CODE);break 'receive;}
    }
    let _=publish(&$state,Event{kind:END,conn:$conn,stream:$id,code:0,payload:vec![]}).await;break 'receive;
   }
   _=>{$stream.stop_sending(Code::H3_REQUEST_CANCELLED);abort(&$state,$id,CANCEL_CODE);break 'receive;}
  }
 }
 side_done(&$state,$id,false);
}}
async fn server_recv(
    mut stream: ServerHalfRecv,
    state: Shared,
    conn: i64,
    id: i64,
    credit: Arc<Notify>,
    mut cancel: watch::Receiver<bool>,
) {
    recv_body!(stream, state, conn, id, credit, cancel);
}
async fn client_recv(
    mut stream: ClientHalfRecv,
    state: Shared,
    conn: i64,
    id: i64,
    credit: Arc<Notify>,
    mut cancel: watch::Receiver<bool>,
) {
    let got = tokio::select! {_ = cancelled(&mut cancel)=>None,r=stream.recv_response()=>Some(r)};
    let Some(Ok(response)) = got else {
        stream.stop_sending(Code::H3_REQUEST_CANCELLED);
        abort(&state, id, CANCEL_CODE);
        side_done(&state, id, false);
        return;
    };
    let Some(bytes) = metadata::response_bytes(&response) else {
        stream.stop_sending(Code::H3_REQUEST_CANCELLED);
        abort(&state, id, INTERNAL_CODE);
        side_done(&state, id, false);
        return;
    };
    if !publish(
        &state,
        Event {
            kind: RESPONSE,
            conn,
            stream: id,
            code: 0,
            payload: bytes,
        },
    )
    .await
    {
        stream.stop_sending(Code::H3_REQUEST_CANCELLED);
        side_done(&state, id, false);
        return;
    }
    recv_body!(stream, state, conn, id, credit, cancel);
}
async fn client_stream(mut send: ClientSend, cmd: OpenCmd, state: Shared, conn: i64) {
    let OpenCmd {
        id,
        request,
        end,
        rx,
        mut cancel,
        credit,
    } = cmd;
    let got =
        tokio::select! {_ = cancelled(&mut cancel)=>None,r=send.send_request(request)=>Some(r)};
    let Some(Ok(stream)) = got else {
        abort(&state, id, INTERNAL_CODE);
        side_done(&state, id, true);
        side_done(&state, id, false);
        return;
    };
    let (send, recv) = stream.split();
    tokio::spawn(client_send(
        send,
        rx,
        cancel.clone(),
        state.clone(),
        id,
        end,
    ));
    tokio::spawn(client_recv(recv, state, conn, id, credit, cancel));
}
async fn client_conn(connection: quinn::Connection, state: Shared) {
    if transport::check_alpn(&connection).is_err() {
        connection.close(0u32.into(), b"ALPN refused");
        fail(&state, INTERNAL_CODE);
        return;
    }
    let mut builder = h3::client::builder();
    builder.max_field_section_size(HEADER as u64);
    let Ok((mut driver, send)) = builder
        .build(h3_quinn::Connection::new(connection.clone()))
        .await
    else {
        fail(&state, INTERNAL_CODE);
        return;
    };
    let (tx, mut rx) = mpsc::channel(MAX_STREAMS);
    let id = {
        let Ok(mut s) = state.lock() else {
            return;
        };
        s.add_conn(connection.clone(), None, Some(tx))
    };
    let Some(id) = id else {
        connection.close(0u32.into(), b"connection cap");
        return;
    };
    if !publish(
        &state,
        Event {
            kind: CONNECTED,
            conn: id,
            stream: 0,
            code: 0,
            payload: vec![],
        },
    )
    .await
    {
        return;
    }
    let driving =
        tokio::spawn(async move { std::future::poll_fn(|cx| driver.poll_close(cx)).await });
    loop {
        let cmd = tokio::select! {_ = connection.closed()=>None,c=rx.recv()=>c};
        let Some(cmd) = cmd else {
            break;
        };
        tokio::spawn(client_stream(send.clone(), cmd, state.clone(), id));
    }
    driving.abort();
    finish_connection(&state, id);
}
async fn server_conn(connection: quinn::Connection, state: Shared) {
    if transport::check_alpn(&connection).is_err() {
        connection.close(0u32.into(), b"ALPN refused");
        return;
    }
    let mut builder = h3::server::builder();
    builder.max_field_section_size(HEADER as u64);
    let Ok(mut engine) = builder
        .build(h3_quinn::Connection::new(connection.clone()))
        .await
    else {
        return;
    };
    let (drain_tx, mut drain_rx) = watch::channel(false);
    let id = {
        let Ok(mut s) = state.lock() else {
            return;
        };
        s.add_conn(connection.clone(), Some(drain_tx), None)
    };
    let Some(conn) = id else {
        connection.close(0u32.into(), b"connection cap");
        return;
    };
    if !publish(
        &state,
        Event {
            kind: CONNECTED,
            conn,
            stream: 0,
            code: 0,
            payload: vec![],
        },
    )
    .await
    {
        return;
    }
    let resolving = Arc::new(Semaphore::new(MAX_STREAMS));
    let mut draining = false;
    let mut graceful_end = false;
    loop {
        let next = if !draining {
            tokio::select! {
                _=cancelled(&mut drain_rx)=>{
                    draining=true;
                    if engine.shutdown(0).await.is_err(){break;}
                    continue;
                }
                next=engine.accept()=>next,
            }
        } else {
            engine.accept().await
        };
        let resolver = match next {
            Ok(Some(r)) => r,
            Ok(None) => {
                graceful_end = draining;
                break;
            }
            Err(_) => break,
        };
        let Ok(permit) = resolving.clone().try_acquire_owned() else {
            drop(resolver);
            continue;
        };
        let state = state.clone();
        // QUIC max concurrent bidirectional streams bounds not-yet-resolved tasks.
        tokio::spawn(async move {
            let _permit = permit;
            let Ok((request, mut stream)) = resolver.resolve_request().await else {
                return;
            };
            let Some(bytes) = metadata::request_bytes(&request) else {
                stream.stop_sending(Code::H3_REQUEST_CANCELLED);
                stream.stop_stream(Code::H3_REQUEST_REJECTED);
                return;
            };
            let made = {
                let Ok(mut s) = state.lock() else {
                    return;
                };
                let made = s.add_stream(conn, false, false);
                if made.is_some() {
                    if let Some(c) = s.connections.get_mut(&conn) {
                        c.opened += 1;
                    }
                }
                made
            };
            let Some((id, rx, cancel, credit)) = made else {
                stream.stop_sending(Code::H3_REQUEST_REJECTED);
                stream.stop_stream(Code::H3_REQUEST_REJECTED);
                return;
            };
            if !publish(
                &state,
                Event {
                    kind: REQUEST,
                    conn,
                    stream: id,
                    code: 0,
                    payload: bytes,
                },
            )
            .await
            {
                abort(&state, id, CANCEL_CODE);
                side_done(&state, id, true);
                side_done(&state, id, false);
                return;
            }
            let (send, recv) = stream.split();
            tokio::spawn(server_send(
                send,
                rx,
                cancel.clone(),
                state.clone(),
                id,
                false,
            ));
            tokio::spawn(server_recv(recv, state, conn, id, credit, cancel));
        });
    }
    // GOAWAY does not prove every QUIC byte acknowledged. Retain the
    // transport until the peer cooperatively closes; gateway bounds force.
    if graceful_end {
        let _ = connection.closed().await;
    }
    finish_connection(&state, conn);
}
struct Endpoint {
    runtime: Runtime,
    udp: quinn::Endpoint,
    state: Shared,
    owner: ThreadId,
    local: SocketAddr,
    server: bool,
}
struct Registry {
    next: i64,
    endpoints: BTreeMap<i64, Endpoint>,
}
fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| {
        Mutex::new(Registry {
            next: 1,
            endpoints: BTreeMap::new(),
        })
    })
}
fn add_endpoint(runtime: Runtime, udp: quinn::Endpoint, state: Shared, server: bool) -> i64 {
    let Ok(local) = udp.local_addr() else {
        return ERROR as i64;
    };
    let Ok(mut r) = registry().lock() else {
        return ERROR as i64;
    };
    if r.endpoints.len() >= MAX_ENDPOINTS || r.next == i64::MAX {
        return ERROR as i64;
    }
    let id = r.next;
    r.next += 1;
    r.endpoints.insert(
        id,
        Endpoint {
            runtime,
            udp,
            state,
            owner: std::thread::current().id(),
            local,
            server,
        },
    );
    id
}
fn runtime() -> Option<Runtime> {
    Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .ok()
}
fn with_endpoint<T>(h: i64, default: T, f: impl FnOnce(&mut Endpoint) -> T) -> T {
    let Ok(mut r) = registry().lock() else {
        return default;
    };
    let Some(ep) = r.endpoints.get_mut(&h) else {
        return default;
    };
    if ep.owner != std::thread::current().id() {
        return default;
    }
    f(ep)
}
fn with_state<T: Copy>(h: i64, default: T, f: impl FnOnce(&mut State) -> T) -> T {
    with_endpoint(h, default, |ep| match ep.state.lock() {
        Ok(mut s) => f(&mut s),
        Err(_) => default,
    })
}
unsafe fn input<'a>(p: *const u8, n: i32, max: usize, empty: bool) -> Option<&'a [u8]> {
    if n < 0 || n as usize > max || (!empty && n == 0) {
        return None;
    }
    if n == 0 {
        return Some(&[]);
    }
    if p.is_null() {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(p, n as usize) })
}
unsafe fn output<'a>(p: *mut u8, n: i32, max: usize) -> Option<&'a mut [u8]> {
    if p.is_null() || n <= 0 || n as usize > max {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts_mut(p, n as usize) })
}
fn text(p: *const u8, n: i32, max: usize) -> Option<String> {
    let b = unsafe { input(p, n, max, false) }?;
    if b.contains(&0) {
        return None;
    }
    Some(std::str::from_utf8(b).ok()?.to_string())
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_listen(
    cert: *const u8,
    cn: i32,
    key: *const u8,
    kn: i32,
    addr: *const u8,
    an: i32,
) -> i64 {
    let (Some(cert), Some(key), Some(addr)) = (
        unsafe { input(cert, cn, HEADER, false) },
        unsafe { input(key, kn, HEADER, false) },
        text(addr, an, 32),
    ) else {
        return ERROR as i64;
    };
    let (Ok(config), Ok(addr), Some(rt)) = (
        transport::server_config_der(cert.to_vec(), key.to_vec(), Some(b"h3")),
        transport::loopback_address(&addr, true),
        runtime(),
    ) else {
        return ERROR as i64;
    };
    let udp = {
        let _enter = rt.enter();
        quinn::Endpoint::server(config, addr)
    };
    let Ok(udp) = udp else {
        return ERROR as i64;
    };
    let state = Arc::new(Mutex::new(State::new()));
    let accept = udp.clone();
    let state2 = state.clone();
    rt.spawn(async move {
        let slots = Arc::new(Semaphore::new(MAX_CONN));
        while let Some(incoming) = accept.accept().await {
            if !state2
                .lock()
                .is_ok_and(|s| s.accepting && !s.failed && !s.closed)
            {
                incoming.refuse();
                continue;
            }
            let Ok(permit) = slots.clone().try_acquire_owned() else {
                incoming.refuse();
                continue;
            };
            let state = state2.clone();
            tokio::spawn(async move {
                let _permit = permit;
                if let Ok(Ok(conn)) = tokio::time::timeout(Duration::from_secs(3), incoming).await {
                    server_conn(conn, state).await;
                }
            });
        }
    });
    add_endpoint(rt, udp, state, true)
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_connect(
    ca: *const u8,
    cn: i32,
    name: *const u8,
    nn: i32,
    addr: *const u8,
    an: i32,
) -> i64 {
    let (Some(ca), Some(name), Some(addr)) = (
        unsafe { input(ca, cn, HEADER, false) },
        text(name, nn, 253),
        text(addr, an, 32),
    ) else {
        return ERROR as i64;
    };
    let (Ok(config), Ok(addr), Some(rt)) = (
        transport::client_config_der(ca.to_vec()),
        transport::loopback_address(&addr, false),
        runtime(),
    ) else {
        return ERROR as i64;
    };
    let udp = {
        let _enter = rt.enter();
        quinn::Endpoint::client("127.0.0.1:0".parse().unwrap())
    };
    let Ok(mut udp) = udp else {
        return ERROR as i64;
    };
    udp.set_default_client_config(config);
    let state = Arc::new(Mutex::new(State::new()));
    let state2 = state.clone();
    let c = udp.clone();
    rt.spawn(async move {
        match c.connect(addr, &name) {
            Ok(connect) => match tokio::time::timeout(Duration::from_secs(3), connect).await {
                Ok(Ok(conn)) => client_conn(conn, state2).await,
                _ => fail(&state2, INTERNAL_CODE),
            },
            Err(_) => fail(&state2, INTERNAL_CODE),
        }
    });
    add_endpoint(rt, udp, state, false)
}
#[no_mangle]
pub extern "C" fn wang_h3_drive(h: i64, millis: i32) -> i32 {
    if !(0..=5).contains(&millis) {
        return ERROR;
    }
    with_endpoint(h, ERROR, |ep| {
        ep.runtime.block_on(async {
            if millis == 0 {
                tokio::task::yield_now().await;
            } else {
                sleep(Duration::from_millis(millis as u64)).await;
            }
        });
        ep.state.lock().map(|s| s.status()).unwrap_or(ERROR)
    })
}
#[no_mangle]
pub extern "C" fn wang_h3_status(h: i64) -> i32 {
    with_state(h, ERROR, |s| s.status())
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_local_addr(h: i64, p: *mut u8, n: i32) -> i32 {
    let Some(out) = (unsafe { output(p, n, 64) }) else {
        return ERROR;
    };
    with_endpoint(h, ERROR, |ep| {
        let a = ep.local.to_string();
        if a.len() > out.len() {
            return SMALL;
        }
        out[..a.len()].copy_from_slice(a.as_bytes());
        a.len() as i32
    })
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_next_event(h: i64, p: *mut u8, n: i32) -> i32 {
    let Some(out) = (unsafe { output(p, n, HEADER + EVENT_HEADER) }) else {
        return ERROR;
    };
    with_state(h, ERROR, |s| s.next_event(out))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_request(h: i64, conn: i64, p: *const u8, n: i32, end: i32) -> i64 {
    let Some(request) = (unsafe { input(p, n, HEADER, false) }).and_then(metadata::request) else {
        return ERROR as i64;
    };
    if !(0..=1).contains(&end) {
        return ERROR as i64;
    }
    with_state(h, ERROR as i64, |s| {
        if s.failed
            || s.closed
            || s.connections
                .get(&conn)
                .is_some_and(|c| c.opened >= MAX_LIFETIME)
        {
            return ERROR as i64;
        }
        let Some(tx) = s.connections.get(&conn).and_then(|c| c.requests.clone()) else {
            return ERROR as i64;
        };
        let Some((id, rx, cancel, credit)) = s.add_stream(conn, end == 1, true) else {
            return AGAIN as i64;
        };
        let cmd = OpenCmd {
            id,
            request,
            end: end == 1,
            rx,
            cancel,
            credit,
        };
        match tx.try_send(cmd) {
            Ok(()) => {
                if let Some(c) = s.connections.get_mut(&conn) {
                    c.opened += 1;
                }
                id
            }
            Err(e) => {
                s.streams.remove(&id);
                if matches!(e, mpsc::error::TrySendError::Full(_)) {
                    AGAIN as i64
                } else {
                    ERROR as i64
                }
            }
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_response(h: i64, id: i64, p: *const u8, n: i32, end: i32) -> i32 {
    let Some(response) = (unsafe { input(p, n, HEADER, false) }).and_then(metadata::response)
    else {
        return ERROR;
    };
    if !(0..=1).contains(&end) {
        return ERROR;
    }
    with_state(h, ERROR, |s| {
        if s.failed || s.closed {
            return ERROR;
        }
        let Some(stream) = s.streams.get_mut(&id) else {
            return ERROR;
        };
        if stream.cancelled || stream.ended || stream.response {
            return ERROR;
        }
        match stream.tx.try_send(SendCmd::Headers(response, end == 1)) {
            Ok(()) => {
                stream.response = true;
                stream.ended = end == 1;
                1
            }
            Err(e) => {
                if matches!(e, mpsc::error::TrySendError::Full(_)) {
                    AGAIN
                } else {
                    ERROR
                }
            }
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_data(h: i64, id: i64, p: *const u8, n: i32, end: i32) -> i32 {
    let Some(data) = (unsafe { input(p, n, DATA, true) }) else {
        return ERROR;
    };
    if !(0..=1).contains(&end) || (n == 0 && end == 0) {
        return ERROR;
    }
    with_state(h, ERROR, |s| {
        if s.failed || s.closed {
            return ERROR;
        }
        let Some(stream) = s.streams.get_mut(&id) else {
            return ERROR;
        };
        if stream.cancelled || stream.ended || !stream.response {
            return ERROR;
        }
        match stream
            .tx
            .try_send(SendCmd::Data(Bytes::copy_from_slice(data), end == 1))
        {
            Ok(()) => {
                stream.ended = end == 1;
                n
            }
            Err(e) => {
                if matches!(e, mpsc::error::TrySendError::Full(_)) {
                    AGAIN
                } else {
                    ERROR
                }
            }
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn wang_h3_trailers(h: i64, id: i64, p: *const u8, n: i32) -> i32 {
    let Some(trailers) = (unsafe { input(p, n, HEADER, false) }).and_then(metadata::trailers)
    else {
        return ERROR;
    };
    with_state(h, ERROR, |s| {
        if s.failed || s.closed {
            return ERROR;
        }
        let Some(stream) = s.streams.get_mut(&id) else {
            return ERROR;
        };
        if stream.cancelled || stream.ended || !stream.response {
            return ERROR;
        }
        match stream.tx.try_send(SendCmd::Trailers(trailers)) {
            Ok(()) => {
                stream.ended = true;
                1
            }
            Err(e) => {
                if matches!(e, mpsc::error::TrySendError::Full(_)) {
                    AGAIN
                } else {
                    ERROR
                }
            }
        }
    })
}
#[no_mangle]
pub extern "C" fn wang_h3_consume(h: i64, id: i64, n: i32) -> i32 {
    if n <= 0 {
        return ERROR;
    }
    with_state(h, ERROR, |s| s.consume(id, n as usize))
}
#[no_mangle]
pub extern "C" fn wang_h3_cancel(h: i64, id: i64) -> i32 {
    with_state(h, ERROR, |s| s.cancel_stream(id, CANCEL_CODE))
}
#[no_mangle]
pub extern "C" fn wang_h3_close_connection(h: i64, id: i64) -> i32 {
    with_state(h, ERROR, |s| s.close_conn(id, 0))
}
#[no_mangle]
pub extern "C" fn wang_h3_begin_drain(h: i64) -> i32 {
    with_endpoint(h, ERROR, |ep| {
        if !ep.server {
            return ERROR;
        }
        ep.state
            .lock()
            .map(|mut s| s.begin_drain())
            .unwrap_or(ERROR)
    })
}
#[no_mangle]
pub extern "C" fn wang_h3_close(h: i64) -> i32 {
    let Ok(mut r) = registry().lock() else {
        return ERROR;
    };
    if !r
        .endpoints
        .get(&h)
        .is_some_and(|ep| ep.owner == std::thread::current().id())
    {
        return ERROR;
    }
    let Some(ep) = r.endpoints.remove(&h) else {
        return ERROR;
    };
    drop(r);
    if let Ok(mut s) = ep.state.lock() {
        s.closed = true;
        for x in s.streams.values() {
            let _ = x.cancel.send(true);
        }
    }
    ep.udp.close(0u32.into(), b"closed by owner");
    ep.runtime.block_on(async {
        let _ = tokio::time::timeout(Duration::from_millis(5), ep.udp.wait_idle()).await;
    });
    1
}
