//! Isolated h2c transport proof, using mature h2. No network, TLS, Wang
//! linker integration, async runtime or background thread in this boundary.
use bytes::Bytes;
use h2::{client, server, Reason, RecvStream, SendStream};
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, Uri};
use std::{
    collections::{BTreeMap, VecDeque},
    future::Future,
    io,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::{Arc, Mutex, OnceLock},
    task::{Context, Poll, Waker},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

const WIRE: usize = 65536;
const HEADER: usize = 16384;
const DATA: usize = 16384;
const MAX_FIELDS: usize = 128;
const MAX_STREAMS: usize = 8;
const MAX_LIFETIME_STREAMS: usize = 128;
const MAX_SESSIONS: usize = 8;
const MAX_EVENTS: usize = 32;
const EVENT_BYTES: usize = 131072;
const AGAIN: i32 = -1;
const ERROR: i32 = -2;
const SMALL: i32 = -3;
const REQUEST: u8 = 1;
const RESPONSE: u8 = 2;
const BODY: u8 = 3;
const TRAILERS: u8 = 4;
const END: u8 = 5;
const RESET: u8 = 6;
const GOAWAY: u8 = 7;
const CLOSED: u8 = 8;

#[derive(Default)]
struct WireState {
    input: VecDeque<u8>,
    output: VecDeque<u8>,
    eof: bool,
}
#[derive(Clone, Default)]
struct Wire(Arc<Mutex<WireState>>);
impl AsyncRead for Wire {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let mut state = self.0.lock().map_err(|_| io::Error::other("wire lock"))?;
        if state.input.is_empty() && !state.eof {
            return Poll::Pending;
        }
        let n = out.remaining().min(state.input.len());
        let (a, b) = state.input.as_slices();
        let first = n.min(a.len());
        out.put_slice(&a[..first]);
        if n > first {
            out.put_slice(&b[..n - first]);
        }
        state.input.drain(..n);
        Poll::Ready(Ok(()))
    }
}
impl AsyncWrite for Wire {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        input: &[u8],
    ) -> Poll<io::Result<usize>> {
        let mut state = self.0.lock().map_err(|_| io::Error::other("wire lock"))?;
        let n = input.len().min(WIRE - state.output.len());
        if n == 0 && !input.is_empty() {
            return Poll::Pending;
        }
        state.output.extend(&input[..n]);
        Poll::Ready(Ok(n))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
impl Wire {
    fn feed(&self, data: &[u8]) -> i32 {
        let Ok(mut state) = self.0.lock() else {
            return ERROR;
        };
        if state.eof {
            return ERROR;
        }
        let n = data.len().min(WIRE - state.input.len());
        if n == 0 && !data.is_empty() {
            return AGAIN;
        }
        state.input.extend(&data[..n]);
        n as i32
    }
    fn drain(&self, out: &mut [u8]) -> i32 {
        let Ok(mut state) = self.0.lock() else {
            return ERROR;
        };
        let n = out.len().min(state.output.len());
        if n == 0 {
            return AGAIN;
        }
        let (a, b) = state.output.as_slices();
        let first = n.min(a.len());
        out[..first].copy_from_slice(&a[..first]);
        out[first..n].copy_from_slice(&b[..n - first]);
        state.output.drain(..n);
        n as i32
    }
    fn eof(&self) -> i32 {
        let Ok(mut s) = self.0.lock() else {
            return ERROR;
        };
        s.eof = true;
        1
    }
    fn status(&self) -> i32 {
        let Ok(s) = self.0.lock() else { return ERROR };
        (if !s.eof && s.input.len() < WIRE { 4 } else { 0 })
            | (if !s.output.is_empty() { 8 } else { 0 })
    }
}

type ClientHandshake = Pin<
    Box<
        dyn Future<
                Output = Result<
                    (client::SendRequest<Bytes>, client::Connection<Wire, Bytes>),
                    h2::Error,
                >,
            > + Send,
    >,
>;
enum Engine {
    ServerHandshake(Pin<Box<server::Handshake<Wire, Bytes>>>),
    ClientHandshake(ClientHandshake),
    Server(server::Connection<Wire, Bytes>),
    Client(
        client::SendRequest<Bytes>,
        Pin<Box<client::Connection<Wire, Bytes>>>,
    ),
}
struct Stream {
    recv: Option<RecvStream>,
    send: Option<SendStream<Bytes>>,
    responder: Option<server::SendResponse<Bytes>>,
    response: Option<Pin<Box<client::ResponseFuture>>>,
    send_end: bool,
    data_end: bool,
    trailers_done: bool,
    recv_end: bool,
    delivered: usize,
}
impl Stream {
    fn server(recv: RecvStream, responder: server::SendResponse<Bytes>) -> Self {
        Self {
            recv: Some(recv),
            send: None,
            responder: Some(responder),
            response: None,
            send_end: false,
            data_end: false,
            trailers_done: false,
            recv_end: false,
            delivered: 0,
        }
    }
    fn client(response: client::ResponseFuture, send: SendStream<Bytes>, end: bool) -> Self {
        Self {
            recv: None,
            send: Some(send),
            responder: None,
            response: Some(Box::pin(response)),
            send_end: end,
            data_end: false,
            trailers_done: false,
            recv_end: false,
            delivered: 0,
        }
    }
}
struct Event {
    kind: u8,
    stream: u32,
    code: u32,
    payload: Vec<u8>,
}
struct Events {
    queue: VecDeque<Event>,
    bytes: usize,
}
impl Events {
    fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            bytes: 0,
        }
    }
    fn room(&self, n: usize) -> bool {
        self.queue.len() < MAX_EVENTS && n + 16 <= EVENT_BYTES - self.bytes
    }
    fn push(&mut self, kind: u8, stream: u32, code: u32, payload: Vec<u8>) -> bool {
        if !self.room(payload.len()) {
            return false;
        }
        self.bytes += payload.len() + 16;
        self.queue.push_back(Event {
            kind,
            stream,
            code,
            payload,
        });
        true
    }
    fn remove_stream(&mut self, id: u32) {
        self.queue.retain(|e| e.stream != id);
        self.bytes = self.queue.iter().map(|e| e.payload.len() + 16).sum();
    }
}
struct Session {
    wire: Wire,
    scheme: &'static str,
    engine: Engine,
    streams: BTreeMap<u32, Stream>,
    events: Events,
    failed: bool,
    established: bool,
    closing: bool,
    closed: bool,
    last_error: u32,
    opened: usize,
}
fn context() -> Context<'static> {
    Context::from_waker(Waker::noop())
}
fn reason(e: &h2::Error) -> u32 {
    e.reason()
        .map(u32::from)
        .unwrap_or(u32::from(Reason::INTERNAL_ERROR))
}
impl Session {
    fn new(server_mode: bool, scheme: &'static str) -> Self {
        let wire = Wire::default();
        let engine = if server_mode {
            let mut b = server::Builder::new();
            b.initial_window_size(DATA as u32)
                .initial_connection_window_size(65535)
                .max_frame_size(DATA as u32)
                .max_header_list_size(HEADER as u32)
                .header_table_size(4096)
                .max_concurrent_streams(MAX_STREAMS as u32)
                .max_concurrent_reset_streams(16)
                .max_pending_accept_reset_streams(8)
                .max_local_error_reset_streams(Some(16))
                .max_send_buffer_size(DATA);
            Engine::ServerHandshake(Box::pin(b.handshake(wire.clone())))
        } else {
            let mut b = client::Builder::new();
            b.enable_push(false)
                .initial_window_size(DATA as u32)
                .initial_connection_window_size(65535)
                .max_frame_size(DATA as u32)
                .max_header_list_size(HEADER as u32)
                .header_table_size(4096)
                .max_concurrent_streams(MAX_STREAMS as u32)
                .max_concurrent_reset_streams(16)
                .max_pending_accept_reset_streams(8)
                .max_local_error_reset_streams(Some(16))
                .max_send_buffer_size(DATA);
            Engine::ClientHandshake(Box::pin(b.handshake(wire.clone())))
        };
        Self {
            wire,
            scheme,
            engine,
            streams: BTreeMap::new(),
            events: Events::new(),
            failed: false,
            established: false,
            closing: false,
            closed: false,
            last_error: 0,
            opened: 0,
        }
    }
    fn terminate(&mut self, error: Option<h2::Error>) {
        self.closed = true;
        self.closing = true;
        if let Some(e) = error {
            self.last_error = reason(&e);
            self.failed = !e.is_go_away();
            self.events.push(
                if e.is_go_away() { GOAWAY } else { CLOSED },
                0,
                self.last_error,
                vec![],
            );
        } else {
            self.events.push(CLOSED, 0, 0, vec![]);
        }
    }
    fn drive(&mut self) -> i32 {
        if self.closed {
            return self.status();
        }
        let mut cx = context();
        let mut transition = None;
        let mut terminal = None;
        let mut accepted = None;
        match &mut self.engine {
            Engine::ServerHandshake(f) => match f.as_mut().poll(&mut cx) {
                Poll::Ready(Ok(conn)) => transition = Some(Engine::Server(conn)),
                Poll::Ready(Err(e)) => terminal = Some(Some(e)),
                Poll::Pending => {}
            },
            Engine::ClientHandshake(f) => match f.as_mut().poll(&mut cx) {
                Poll::Ready(Ok((send, conn))) => {
                    transition = Some(Engine::Client(send, Box::pin(conn)))
                }
                Poll::Ready(Err(e)) => terminal = Some(Some(e)),
                Poll::Pending => {}
            },
            Engine::Server(conn) => match conn.poll_accept(&mut cx) {
                Poll::Ready(Some(Ok(x))) => accepted = Some(x),
                Poll::Ready(Some(Err(e))) => terminal = Some(Some(e)),
                Poll::Ready(None) => terminal = Some(None),
                Poll::Pending => {}
            },
            Engine::Client(_, conn) => match conn.as_mut().poll(&mut cx) {
                Poll::Ready(Ok(())) => terminal = Some(None),
                Poll::Ready(Err(e)) => terminal = Some(Some(e)),
                Poll::Pending => {}
            },
        }
        if let Some(e) = terminal {
            self.terminate(e);
            return self.status();
        }
        if let Some(engine) = transition {
            self.engine = engine;
            self.established = true;
        }
        if let Some((request, mut responder)) = accepted {
            let id = responder.stream_id().as_u32();
            if self.closing
                || self.opened >= MAX_LIFETIME_STREAMS
                || self.streams.len() >= MAX_STREAMS
                || !self.events.room(HEADER)
            {
                responder.send_reset(Reason::REFUSED_STREAM);
            } else if let Some(encoded) = request_headers(&request, self.scheme) {
                // Semantic end: the mature engine guarantees no buffered DATA or trailers.
                self.events.push(
                    REQUEST,
                    id,
                    u32::from(request.body().is_end_stream()),
                    encoded,
                );
                self.streams
                    .insert(id, Stream::server(request.into_body(), responder));
                self.opened += 1;
                if self.opened >= MAX_LIFETIME_STREAMS {
                    self.closing = true;
                    if let Engine::Server(conn) = &mut self.engine {
                        conn.graceful_shutdown();
                    }
                }
            } else {
                responder.send_reset(Reason::PROTOCOL_ERROR);
            }
        }
        // At most one response and one data/trailer event per stream per
        // call. h2 owns frame/HPACK/SETTINGS and flow-control machinery.
        let ids: Vec<u32> = self.streams.keys().copied().collect();
        for id in ids {
            if !self.events.room(HEADER) {
                break;
            }
            let mut reset = None;
            let s = self.streams.get_mut(&id).unwrap();
            if let Some(f) = &mut s.response {
                match f.as_mut().poll(&mut cx) {
                    Poll::Ready(Ok(response)) => {
                        if let Some(h) = response_headers(&response) {
                            self.events.push(
                                RESPONSE,
                                id,
                                u32::from(response.body().is_end_stream()),
                                h,
                            );
                            s.recv = Some(response.into_body());
                            s.response = None;
                        } else {
                            reset = Some(u32::from(Reason::PROTOCOL_ERROR));
                        }
                    }
                    Poll::Ready(Err(e)) => reset = Some(reason(&e)),
                    Poll::Pending => {}
                }
            }
            if reset.is_none() && !s.recv_end {
                if let Some(recv) = &mut s.recv {
                    if !s.data_end && self.events.room(DATA) {
                        match recv.poll_data(&mut cx) {
                            Poll::Ready(Some(Ok(data))) => {
                                if data.len() > DATA {
                                    reset = Some(u32::from(Reason::FRAME_SIZE_ERROR));
                                } else {
                                    self.events.push(BODY, id, 0, data.to_vec());
                                }
                            }
                            Poll::Ready(Some(Err(e))) => reset = Some(reason(&e)),
                            Poll::Ready(None) => s.data_end = true,
                            Poll::Pending => {}
                        }
                    }
                    if reset.is_none() && s.data_end && !s.trailers_done && self.events.room(HEADER)
                    {
                        match recv.poll_trailers(&mut cx) {
                            Poll::Ready(Ok(Some(headers))) => {
                                if let Some(h) = map_headers(&headers, vec![]) {
                                    self.events.push(TRAILERS, id, 0, h);
                                    s.trailers_done = true;
                                } else {
                                    reset = Some(u32::from(Reason::PROTOCOL_ERROR));
                                }
                            }
                            Poll::Ready(Ok(None)) => s.trailers_done = true,
                            Poll::Ready(Err(e)) => reset = Some(reason(&e)),
                            Poll::Pending => {}
                        }
                    }
                    // Guarantee END follows trailers; if queue just
                    // filled, publish on the next drain/drive.
                    if reset.is_none() && s.trailers_done && self.events.push(END, id, 0, vec![]) {
                        s.recv_end = true;
                    }
                }
            }
            if reset.is_none() && !s.send_end {
                if let Some(send) = &mut s.send {
                    if let Poll::Ready(r) = send.poll_reset(&mut cx) {
                        reset = Some(r.map(u32::from).unwrap_or_else(|e| reason(&e)));
                    }
                } else if let Some(responder) = &mut s.responder {
                    if let Poll::Ready(r) = responder.poll_reset(&mut cx) {
                        reset = Some(r.map(u32::from).unwrap_or_else(|e| reason(&e)));
                    }
                }
            }
            if let Some(code) = reset {
                self.reset_local(id, code, false);
            }
        }
        self.reap();
        self.status()
    }
    fn reap(&mut self) {
        self.streams.retain(|id, s| {
            !(s.send_end
                && s.recv_end
                && s.delivered == 0
                && !self.events.queue.iter().any(|e| e.stream == *id))
        });
    }
    fn reset_local(&mut self, id: u32, code: u32, send_reset: bool) -> i32 {
        let Some(mut stream) = self.streams.remove(&id) else {
            return ERROR;
        };
        // The application abandons already delivered and queued DATA on
        // reset. Release exactly that outstanding capacity (h2 may have
        // already released some on remote RST), before dropping unread
        // internal buffers. Never leak connection credit across resets.
        let discarded = stream.delivered
            + self
                .events
                .queue
                .iter()
                .filter(|e| e.stream == id && e.kind == BODY)
                .map(|e| e.payload.len())
                .sum::<usize>();
        if let Some(recv) = &mut stream.recv {
            let n = discarded.min(recv.flow_control().used_capacity());
            if n > 0 && recv.flow_control().release_capacity(n).is_err() {
                self.failed = true;
                self.closed = true;
                self.closing = true;
                self.last_error = u32::from(Reason::INTERNAL_ERROR);
                return ERROR;
            }
        }
        if send_reset {
            if let Some(s) = &mut stream.send {
                s.send_reset(Reason::from(code));
            } else if let Some(s) = &mut stream.responder {
                s.send_reset(Reason::from(code));
            }
        }
        // Discard buffered events for reset stream; never expose stale
        // data after reset. Internal unread flow is owned by h2 on drop.
        self.events.remove_stream(id);
        if !self.events.push(RESET, id, code, vec![]) {
            self.failed = true;
            self.closed = true;
            self.closing = true;
            self.last_error = u32::from(Reason::INTERNAL_ERROR);
            return ERROR;
        }
        1
    }
    fn status(&self) -> i32 {
        let wire = self.wire.status();
        if wire < 0 {
            return ERROR;
        }
        wire | (if self.established {
            2
        } else if !self.closed {
            1
        } else {
            0
        }) | (if self.failed { 16 } else { 0 })
            | (if self.closed { 32 } else { 0 })
            | (if self.closing { 64 } else { 0 })
            | (if !self.events.queue.is_empty() {
                128
            } else {
                0
            })
    }
    fn next_event(&mut self, out: &mut [u8]) -> i32 {
        self.next_event_with_end(out, false)
    }
    fn next_event_with_end(&mut self, out: &mut [u8], with_end: bool) -> i32 {
        let Some(event) = self.events.queue.front() else {
            return AGAIN;
        };
        let n = 16 + event.payload.len();
        if out.len() < n {
            return SMALL;
        }
        let event = self.events.queue.pop_front().unwrap();
        self.events.bytes -= n;
        out[..4].copy_from_slice(&[event.kind, 0, 0, 0]);
        out[4..8].copy_from_slice(&event.stream.to_be_bytes());
        // Legacy event call retains exact zero header code. The opt-in
        // extension adds bit0 only for REQUEST/RESPONSE; END events remain.
        let code = if !with_end && matches!(event.kind, REQUEST | RESPONSE) {
            0
        } else {
            event.code
        };
        out[8..12].copy_from_slice(&code.to_be_bytes());
        out[12..16].copy_from_slice(&(event.payload.len() as u32).to_be_bytes());
        out[16..n].copy_from_slice(&event.payload);
        if event.kind == BODY {
            if let Some(s) = self.streams.get_mut(&event.stream) {
                s.delivered += event.payload.len();
            }
        }
        self.reap();
        n as i32
    }
    fn consume(&mut self, id: u32, count: usize) -> i32 {
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        if count > s.delivered {
            return ERROR;
        }
        let Some(recv) = &mut s.recv else {
            return ERROR;
        };
        if count > 0 && recv.flow_control().release_capacity(count).is_err() {
            return ERROR;
        }
        s.delivered -= count;
        self.reap();
        1
    }
    fn request(&mut self, headers: &[u8], end: bool) -> i32 {
        if !self.established || self.closing || self.closed || self.opened >= MAX_LIFETIME_STREAMS {
            return ERROR;
        }
        if self.streams.len() >= MAX_STREAMS {
            return AGAIN;
        }
        let Some(request) = decode_request(headers, self.scheme) else {
            return ERROR;
        };
        let Engine::Client(sender, _) = &mut self.engine else {
            return ERROR;
        };
        match sender.poll_ready(&mut context()) {
            Poll::Pending => return AGAIN,
            Poll::Ready(Err(e)) => {
                self.closing = true;
                self.last_error = reason(&e);
                self.events.push(
                    if e.is_go_away() { GOAWAY } else { CLOSED },
                    0,
                    self.last_error,
                    vec![],
                );
                return ERROR;
            }
            Poll::Ready(Ok(())) => {}
        }
        match sender.send_request(request, end) {
            Ok((response, send)) => {
                let id = send.stream_id().as_u32();
                self.streams.insert(id, Stream::client(response, send, end));
                self.opened += 1;
                id as i32
            }
            Err(_) => ERROR,
        }
    }
    fn response(&mut self, id: u32, headers: &[u8], end: bool) -> i32 {
        let Some(response) = decode_response(headers) else {
            return ERROR;
        };
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        let Some(mut responder) = s.responder.take() else {
            return ERROR;
        };
        match responder.send_response(response, end) {
            Ok(send) => {
                s.send = Some(send);
                s.send_end = end;
                1
            }
            Err(_) => {
                self.reset_local(id, u32::from(Reason::INTERNAL_ERROR), false);
                ERROR
            }
        }
    }
    fn data(&mut self, id: u32, data: &[u8], end: bool) -> i32 {
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        if s.send_end {
            return ERROR;
        }
        let Some(send) = &mut s.send else {
            return ERROR;
        };
        if data.is_empty() {
            if !end {
                return ERROR;
            }
            if send.send_data(Bytes::new(), true).is_err() {
                return ERROR;
            }
            s.send_end = true;
            self.reap();
            return 0;
        }
        send.reserve_capacity(data.len());
        let n = send.capacity().min(data.len());
        if n == 0 {
            return AGAIN;
        }
        let sent_end = end && n == data.len();
        if send
            .send_data(Bytes::copy_from_slice(&data[..n]), sent_end)
            .is_err()
        {
            return ERROR;
        }
        if sent_end {
            s.send_end = true;
            self.reap();
        }
        n as i32
    }
    fn trailers(&mut self, id: u32, headers: &[u8]) -> i32 {
        let Some(fields) = decode_fields(headers) else {
            return ERROR;
        };
        let Some(map) = normal_headers(fields) else {
            return ERROR;
        };
        let Some(s) = self.streams.get_mut(&id) else {
            return ERROR;
        };
        if s.send_end {
            return ERROR;
        }
        let Some(send) = &mut s.send else {
            return ERROR;
        };
        if send.send_trailers(map).is_err() {
            return ERROR;
        }
        s.send_end = true;
        self.reap();
        1
    }
    fn goaway(&mut self) -> i32 {
        if self.closed || self.closing {
            return ERROR;
        }
        let Engine::Server(conn) = &mut self.engine else {
            return ERROR;
        };
        self.closing = true;
        conn.graceful_shutdown();
        1
    }
}

// Metadata encoding: u16 BE field count, then u16 BE name length and value
// length, exact bytes. No opaque serialized objects or borrowed pointers.
type Fields = Vec<(Vec<u8>, Vec<u8>)>;
fn field_valid(name: &[u8], value: &[u8]) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && value.len() <= 8192
        && !name
            .iter()
            .any(|x| x.is_ascii_uppercase() || *x <= 32 || *x >= 127)
        && !value.iter().any(|x| (*x < 32 && *x != 9) || *x == 127)
}
fn encode_fields(fields: Fields) -> Option<Vec<u8>> {
    if fields.len() > MAX_FIELDS {
        return None;
    }
    let mut output = Vec::new();
    output.extend_from_slice(&(fields.len() as u16).to_be_bytes());
    let mut budget = 0;
    for (name, value) in fields {
        if !field_valid(&name, &value) {
            return None;
        }
        budget += name.len() + value.len() + 32;
        if budget > HEADER || output.len() + 4 + name.len() + value.len() > HEADER {
            return None;
        }
        output.extend_from_slice(&(name.len() as u16).to_be_bytes());
        output.extend_from_slice(&(value.len() as u16).to_be_bytes());
        output.extend_from_slice(&name);
        output.extend_from_slice(&value);
    }
    Some(output)
}
fn decode_fields(input: &[u8]) -> Option<Fields> {
    if input.len() < 2 || input.len() > HEADER {
        return None;
    }
    let count = u16::from_be_bytes([input[0], input[1]]) as usize;
    if count > MAX_FIELDS {
        return None;
    }
    let mut fields = Vec::with_capacity(count);
    let mut p = 2;
    let mut budget = 0;
    for _ in 0..count {
        if input.len() - p < 4 {
            return None;
        }
        let n = u16::from_be_bytes([input[p], input[p + 1]]) as usize;
        let v = u16::from_be_bytes([input[p + 2], input[p + 3]]) as usize;
        p += 4;
        if input.len() - p < n + v {
            return None;
        }
        let name = &input[p..p + n];
        let value = &input[p + n..p + n + v];
        p += n + v;
        budget += n + v + 32;
        if budget > HEADER || !field_valid(name, value) {
            return None;
        }
        fields.push((name.to_vec(), value.to_vec()));
    }
    if p != input.len() {
        return None;
    }
    Some(fields)
}
fn normal_headers(fields: Fields) -> Option<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in fields {
        if name.starts_with(b":") {
            return None;
        }
        if [
            b"connection".as_slice(),
            b"proxy-connection",
            b"keep-alive",
            b"transfer-encoding",
            b"upgrade",
            b"proxy-authenticate",
            b"proxy-authorization",
        ]
        .contains(&name.as_slice())
        {
            return None;
        }
        if name == b"te" && !value.eq_ignore_ascii_case(b"trailers") {
            return None;
        }
        let name = HeaderName::from_bytes(&name).ok()?;
        let value = HeaderValue::from_bytes(&value).ok()?;
        if (name == http::header::CONTENT_LENGTH || name == http::header::HOST)
            && map.contains_key(&name)
        {
            return None;
        }
        map.append(name, value);
    }
    Some(map)
}
fn map_headers(map: &HeaderMap, mut fields: Fields) -> Option<Vec<u8>> {
    let mut ordinary = vec![];
    for (name, value) in map {
        ordinary.push((name.as_str().as_bytes().to_vec(), value.as_bytes().to_vec()));
        if ordinary.len() + fields.len() > MAX_FIELDS {
            return None;
        }
    }
    normal_headers(ordinary.clone())?;
    fields.extend(ordinary);
    encode_fields(fields)
}
fn pseudo(name: &str, value: &str) -> (Vec<u8>, Vec<u8>) {
    (name.as_bytes().to_vec(), value.as_bytes().to_vec())
}
fn request_headers(r: &Request<RecvStream>, expected_scheme: &str) -> Option<Vec<u8>> {
    if r.method() == Method::CONNECT {
        return None;
    }
    let scheme = r.uri().scheme_str()?;
    if scheme != expected_scheme {
        return None;
    }
    let authority = r.uri().authority()?.as_str();
    let path = r.uri().path_and_query()?.as_str();
    if authority.contains('@') || !path.starts_with('/') {
        return None;
    }
    map_headers(
        r.headers(),
        vec![
            pseudo(":method", r.method().as_str()),
            pseudo(":scheme", scheme),
            pseudo(":authority", authority),
            pseudo(":path", path),
        ],
    )
}
fn response_headers(r: &Response<RecvStream>) -> Option<Vec<u8>> {
    let status = r.status().as_u16();
    if !(200..=599).contains(&status) {
        return None;
    }
    map_headers(r.headers(), vec![pseudo(":status", r.status().as_str())])
}
fn decode_request(input: &[u8], expected_scheme: &str) -> Option<Request<()>> {
    let fields = decode_fields(input)?;
    let mut method = None;
    let mut scheme = None;
    let mut authority = None;
    let mut path = None;
    let mut normal = vec![];
    let mut regular = false;
    for (name, value) in fields {
        if name.starts_with(b":") {
            if regular {
                return None;
            }
            let slot = match name.as_slice() {
                b":method" => &mut method,
                b":scheme" => &mut scheme,
                b":authority" => &mut authority,
                b":path" => &mut path,
                _ => return None,
            };
            if slot.is_some() {
                return None;
            }
            *slot = Some(String::from_utf8(value).ok()?);
        } else {
            regular = true;
            normal.push((name, value));
        }
    }
    let method = Method::from_bytes(method?.as_bytes()).ok()?;
    if method == Method::CONNECT {
        return None;
    }
    if scheme?.as_str() != expected_scheme {
        return None;
    }
    let authority = authority?;
    let path = path?;
    if authority.contains('@') || !path.starts_with('/') {
        return None;
    }
    let uri = Uri::builder()
        .scheme(expected_scheme)
        .authority(authority.as_str())
        .path_and_query(path.as_str())
        .build()
        .ok()?;
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .version(http::Version::HTTP_2)
        .body(())
        .ok()?;
    *request.headers_mut() = normal_headers(normal)?;
    Some(request)
}
fn decode_response(input: &[u8]) -> Option<Response<()>> {
    let fields = decode_fields(input)?;
    let mut status = None;
    let mut normal = vec![];
    let mut regular = false;
    for (name, value) in fields {
        if name.starts_with(b":") {
            if regular || name != b":status" || status.is_some() {
                return None;
            }
            if value.len() != 3 || !value.iter().all(u8::is_ascii_digit) {
                return None;
            }
            let code = std::str::from_utf8(&value).ok()?.parse::<u16>().ok()?;
            if !(200..=599).contains(&code) {
                return None;
            }
            status = Some(code);
        } else {
            regular = true;
            normal.push((name, value));
        }
    }
    let mut response = Response::builder()
        .status(status?)
        .version(http::Version::HTTP_2)
        .body(())
        .ok()?;
    *response.headers_mut() = normal_headers(normal)?;
    Some(response)
}

struct Registry {
    next: i64,
    sessions: BTreeMap<i64, Session>,
}
static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| {
        Mutex::new(Registry {
            next: 1,
            sessions: BTreeMap::new(),
        })
    })
}
fn with_session(handle: i64, f: impl FnOnce(&mut Session) -> i32) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(mut registry) = registry().lock() else {
            return ERROR;
        };
        let Some(s) = registry.sessions.get_mut(&handle) else {
            return ERROR;
        };
        f(s)
    }))
    .unwrap_or(ERROR)
}
fn boolean(v: i32) -> Option<bool> {
    match v {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}
fn stream(v: i32) -> Option<u32> {
    if v > 0 {
        Some(v as u32)
    } else {
        None
    }
}
// FFI caller owns exact accessible windows for the duration of the call.
// Never keep pointer, and reject null nonempty or out-of-contract length.
unsafe fn input<'a>(p: *const u8, n: i32, max: usize) -> Option<&'a [u8]> {
    if n < 0 || n as usize > max {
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
    if n <= 0 || n as usize > max || p.is_null() {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts_mut(p, n as usize) })
}
#[no_mangle]
pub extern "C" fn wang_h2_open(server_mode: i32) -> i64 {
    open_scheme(server_mode, "http")
}
/// HTTPS pseudo-header mode only; caller owns authenticated TLS transport.
#[no_mangle]
pub extern "C" fn wang_h2_open_https(server_mode: i32) -> i64 {
    open_scheme(server_mode, "https")
}
fn open_scheme(server_mode: i32, scheme: &'static str) -> i64 {
    catch_unwind(AssertUnwindSafe(|| {
        let Some(server) = boolean(server_mode) else {
            return ERROR as i64;
        };
        let Ok(mut r) = registry().lock() else {
            return ERROR as i64;
        };
        if r.sessions.len() >= MAX_SESSIONS || r.next == i64::MAX {
            return ERROR as i64;
        }
        let id = r.next;
        r.next += 1;
        r.sessions.insert(id, Session::new(server, scheme));
        id
    }))
    .unwrap_or(ERROR as i64)
}
#[no_mangle]
pub extern "C" fn wang_h2_close(handle: i64) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(mut r) = registry().lock() else {
            return ERROR;
        };
        if r.sessions.remove(&handle).is_some() {
            1
        } else {
            ERROR
        }
    }))
    .unwrap_or(ERROR)
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_feed(handle: i64, p: *const u8, n: i32) -> i32 {
    let Some(data) = (unsafe { input(p, n, WIRE) }) else {
        return ERROR;
    };
    with_session(handle, |s| if s.closed { ERROR } else { s.wire.feed(data) })
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_drain(handle: i64, p: *mut u8, n: i32) -> i32 {
    let Some(out) = (unsafe { output(p, n, WIRE) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.wire.drain(out))
}
#[no_mangle]
pub extern "C" fn wang_h2_transport_eof(handle: i64) -> i32 {
    with_session(handle, |s| s.wire.eof())
}
#[no_mangle]
pub extern "C" fn wang_h2_drive(handle: i64) -> i32 {
    with_session(handle, |s| s.drive())
}
#[no_mangle]
pub extern "C" fn wang_h2_status(handle: i64) -> i32 {
    with_session(handle, |s| s.status())
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_next_event(handle: i64, p: *mut u8, n: i32) -> i32 {
    let Some(out) = (unsafe { output(p, n, HEADER + 16) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.next_event(out))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_next_event_with_end(handle: i64, p: *mut u8, n: i32) -> i32 {
    let Some(out) = (unsafe { output(p, n, HEADER + 16) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.next_event_with_end(out, true))
}
#[no_mangle]
pub extern "C" fn wang_h2_consume(handle: i64, id: i32, n: i32) -> i32 {
    let Some(id) = stream(id) else {
        return ERROR;
    };
    if n < 0 {
        return ERROR;
    }
    with_session(handle, |s| s.consume(id, n as usize))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_request(handle: i64, p: *const u8, n: i32, end: i32) -> i32 {
    let Some(end) = boolean(end) else {
        return ERROR;
    };
    let Some(headers) = (unsafe { input(p, n, HEADER) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.request(headers, end))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_response(
    handle: i64,
    id: i32,
    p: *const u8,
    n: i32,
    end: i32,
) -> i32 {
    let Some(id) = stream(id) else {
        return ERROR;
    };
    let Some(end) = boolean(end) else {
        return ERROR;
    };
    let Some(headers) = (unsafe { input(p, n, HEADER) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.response(id, headers, end))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_data(handle: i64, id: i32, p: *const u8, n: i32, end: i32) -> i32 {
    let Some(id) = stream(id) else {
        return ERROR;
    };
    let Some(end) = boolean(end) else {
        return ERROR;
    };
    let Some(data) = (unsafe { input(p, n, DATA) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.data(id, data, end))
}
#[no_mangle]
pub unsafe extern "C" fn wang_h2_trailers(handle: i64, id: i32, p: *const u8, n: i32) -> i32 {
    let Some(id) = stream(id) else {
        return ERROR;
    };
    let Some(headers) = (unsafe { input(p, n, HEADER) }) else {
        return ERROR;
    };
    with_session(handle, |s| s.trailers(id, headers))
}
#[no_mangle]
pub extern "C" fn wang_h2_reset(handle: i64, id: i32, code: i32) -> i32 {
    let Some(id) = stream(id) else {
        return ERROR;
    };
    if !(0..=13).contains(&code) {
        return ERROR;
    }
    with_session(handle, |s| {
        if !s.events.room(0) {
            AGAIN
        } else {
            s.reset_local(id, code as u32, true)
        }
    })
}
#[no_mangle]
pub extern "C" fn wang_h2_goaway(handle: i64) -> i32 {
    with_session(handle, |s| s.goaway())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn transfer(from: &Session, to: &Session) {
        let available = WIRE - to.wire.0.lock().unwrap().input.len();
        if available == 0 {
            return;
        }
        let mut out = [0u8; DATA];
        let n = from.wire.drain(&mut out[..available.min(DATA)]);
        if n > 0 {
            assert_eq!(to.wire.feed(&out[..n as usize]), n);
        }
    }
    fn step(a: &mut Session, b: &mut Session) {
        a.drive();
        transfer(a, b);
        b.drive();
        transfer(b, a);
        assert!(!a.failed && !b.failed, "a={} b={}", a.status(), b.status());
    }
    fn ready(a: &mut Session, b: &mut Session) {
        for _ in 0..20 {
            step(a, b);
        }
        assert!(a.established && b.established);
    }
    fn header(method: &str, path: &str) -> Vec<u8> {
        encode_fields(vec![
            pseudo(":method", method),
            pseudo(":scheme", "http"),
            pseudo(":authority", "localhost"),
            pseudo(":path", path),
        ])
        .unwrap()
    }
    fn open(a: &mut Session, b: &mut Session, method: &str, path: &str, end: bool) -> u32 {
        for _ in 0..100 {
            let id = a.request(&header(method, path), end);
            if id > 0 {
                return id as u32;
            }
            assert_eq!(id, AGAIN);
            step(a, b);
        }
        panic!("request readiness");
    }
    fn event(s: &mut Session) -> Option<Event> {
        let mut b = vec![0; HEADER + 16];
        let n = s.next_event(&mut b);
        if n == AGAIN {
            return None;
        }
        assert!(n >= 16);
        let u = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
        assert_eq!(u(12) as usize, n as usize - 16);
        Some(Event {
            kind: b[0],
            stream: u(4),
            code: u(8),
            payload: b[16..n as usize].to_vec(),
        })
    }
    fn collect(s: &mut Session) -> Vec<Event> {
        let mut result = vec![];
        while let Some(e) = event(s) {
            result.push(e);
        }
        result
    }
    fn send(a: &mut Session, b: &mut Session, id: u32, data: &[u8], end: bool) {
        let mut at = 0;
        for _ in 0..100 {
            let n = a.data(id, &data[at..], end);
            if n > 0 {
                at += n as usize;
                if at == data.len() {
                    return;
                }
            } else {
                assert_eq!(n, AGAIN);
            }
            step(a, b);
        }
        panic!("send capacity");
    }
    #[test]
    fn multiplex_credit_and_trailers() {
        let mut c = Session::new(false, "http");
        let mut s = Session::new(true, "http");
        ready(&mut c, &mut s);
        let a = open(&mut c, &mut s, "POST", "/blocked", false);
        let b = open(&mut c, &mut s, "GET", "/fast", true);
        assert_eq!((a, b), (1, 3));
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let requests = collect(&mut s);
        assert!(requests.iter().any(|e| e.kind == REQUEST && e.stream == a));
        assert!(requests.iter().any(|e| e.kind == REQUEST && e.stream == b));
        assert!(requests.iter().any(|e| e.kind == END && e.stream == b));
        let block = vec![7; DATA];
        send(&mut c, &mut s, a, &block, false);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        // No release before application sees the event and consumes bytes.
        assert_eq!(s.consume(a, 1), ERROR);
        let mut tiny = [0u8; 8];
        assert_eq!(s.next_event(&mut tiny), SMALL);
        let received = event(&mut s).unwrap();
        assert_eq!((received.kind, received.stream), (BODY, a));
        assert_eq!(received.payload, block);
        assert_eq!(s.consume(a, DATA + 1), ERROR);
        assert_eq!(c.data(a, &block, false), AGAIN);
        let ok = encode_fields(vec![pseudo(":status", "200")]).unwrap();
        assert_eq!(s.response(b, &ok, false), 1);
        send(&mut s, &mut c, b, b"fast", true);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let events = collect(&mut c);
        assert!(events.iter().any(|e| e.kind == RESPONSE && e.stream == b));
        assert!(events
            .iter()
            .any(|e| e.kind == BODY && e.stream == b && e.payload == b"fast"));
        assert!(events.iter().any(|e| e.kind == END && e.stream == b));
        assert_eq!(c.consume(b, 4), 1);
        assert_eq!(s.consume(a, DATA), 1);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        send(&mut c, &mut s, a, &block, true);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let events = collect(&mut s);
        assert!(events
            .iter()
            .any(|e| e.kind == BODY && e.stream == a && e.payload == block));
        assert!(events.iter().any(|e| e.kind == END && e.stream == a));
        assert_eq!(s.consume(a, DATA), 1);
        assert_eq!(s.response(a, &ok, false), 1);
        send(&mut s, &mut c, a, b"done", false);
        let trailers = encode_fields(vec![pseudo("grpc-status", "0")]).unwrap();
        assert_eq!(s.trailers(a, &trailers), 1);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let events = collect(&mut c);
        assert!(events
            .iter()
            .any(|e| e.kind == BODY && e.stream == a && e.payload == b"done"));
        assert!(events
            .iter()
            .any(|e| e.kind == TRAILERS && e.payload == trailers));
        assert!(events.iter().any(|e| e.kind == END && e.stream == a));
        assert_eq!(c.consume(a, 4), 1);
        assert!(c.streams.is_empty() && s.streams.is_empty());
    }
    #[test]
    fn reset_isolated_and_graceful() {
        let mut c = Session::new(false, "http");
        let mut s = Session::new(true, "http");
        ready(&mut c, &mut s);
        let a = open(&mut c, &mut s, "GET", "/reset", true);
        let b = open(&mut c, &mut s, "GET", "/survive", true);
        for _ in 0..10 {
            step(&mut c, &mut s);
        }
        collect(&mut s);
        assert_eq!(s.reset_local(a, u32::from(Reason::CANCEL), true), 1);
        let ok = encode_fields(vec![pseudo(":status", "200")]).unwrap();
        assert_eq!(s.response(b, &ok, true), 1);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let ev = collect(&mut c);
        assert!(ev.iter().any(|e| e.kind == RESET && e.stream == a));
        assert!(ev.iter().any(|e| e.kind == RESPONSE && e.stream == b));
        assert!(ev.iter().any(|e| e.kind == END && e.stream == b));
        assert_eq!(s.goaway(), 1);
        for _ in 0..30 {
            c.drive();
            transfer(&c, &s);
            s.drive();
            transfer(&s, &c);
        }
        assert!(c.request(&header("GET", "/late"), true) < 0);
    }
    #[test]
    fn repeated_reset_discards_credit_without_connection_leak() {
        let mut c = Session::new(false, "http");
        let mut s = Session::new(true, "http");
        ready(&mut c, &mut s);
        let data = vec![9; DATA];
        for i in 0..6 {
            let id = open(&mut c, &mut s, "POST", "/reset-credit", false);
            for _ in 0..10 {
                step(&mut c, &mut s);
            }
            collect(&mut s);
            send(&mut c, &mut s, id, &data, false);
            for _ in 0..10 {
                step(&mut c, &mut s);
            }
            if i % 2 == 0 {
                let e = event(&mut s).unwrap();
                assert_eq!(e.kind, BODY);
                assert_eq!(e.payload, data);
            }
            // Alternate delivered and queued data; neither can be released
            // later by stale stream id after discard.
            assert_eq!(s.reset_local(id, u32::from(Reason::CANCEL), true), 1);
            assert_eq!(s.consume(id, DATA), ERROR);
            for _ in 0..20 {
                step(&mut c, &mut s);
            }
            collect(&mut c);
            collect(&mut s);
        }
        let id = open(&mut c, &mut s, "POST", "/after-resets", false);
        for _ in 0..10 {
            step(&mut c, &mut s);
        }
        collect(&mut s);
        send(&mut c, &mut s, id, &data, true);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let ev = collect(&mut s);
        assert!(ev.iter().any(|e| e.kind == BODY && e.payload == data));
        assert_eq!(s.consume(id, DATA), 1);
    }
    #[test]
    fn header_end_semantics_are_opt_in_and_preserve_end_events() {
        let mut c = Session::new(false, "http");
        let mut s = Session::new(true, "http");
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let old = open(&mut c, &mut s, "GET", "/old", true);
        let head = open(&mut c, &mut s, "HEAD", "/head", true);
        let body = open(&mut c, &mut s, "POST", "/body", false);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let e = event(&mut s).unwrap();
        assert_eq!((e.kind, e.stream, e.code), (REQUEST, old, 0));
        let mut header_end = false;
        let mut body_open = false;
        let mut separate_end = false;
        let mut window = vec![0; HEADER + 16];
        loop {
            let n = s.next_event_with_end(&mut window, true);
            if n == AGAIN {
                break;
            }
            assert!(n >= 16);
            let id = u32::from_be_bytes(window[4..8].try_into().unwrap());
            let code = u32::from_be_bytes(window[8..12].try_into().unwrap());
            if window[0] == REQUEST && id == head {
                assert_eq!(code, 1);
                header_end = true;
            }
            if window[0] == REQUEST && id == body {
                assert_eq!(code, 0);
                body_open = true;
            }
            if window[0] == END && id == head {
                assert_eq!(code, 0);
                separate_end = true;
            }
        }
        assert!(header_end && body_open && separate_end);
        let ok = encode_fields(vec![pseudo(":status", "200")]).unwrap();
        assert_eq!(s.response(head, &ok, true), 1);
        for _ in 0..20 {
            step(&mut c, &mut s);
        }
        let mut response = false;
        let mut end = false;
        loop {
            let n = c.next_event_with_end(&mut window, true);
            if n == AGAIN {
                break;
            }
            assert!(n >= 16);
            let id = u32::from_be_bytes(window[4..8].try_into().unwrap());
            let code = u32::from_be_bytes(window[8..12].try_into().unwrap());
            if id == head && window[0] == RESPONSE {
                assert_eq!(code, 1);
                response = true;
            }
            if id == head && window[0] == END {
                assert_eq!(code, 0);
                end = true;
            }
        }
        assert!(response && end);
    }

    #[test]
    fn malformed_metadata_and_wire_caps() {
        let invalid = encode_fields(vec![
            pseudo(":method", "GET"),
            pseudo(":method", "POST"),
            pseudo(":scheme", "http"),
            pseudo(":authority", "localhost"),
            pseudo(":path", "/"),
        ])
        .unwrap();
        assert!(decode_request(&invalid, "http").is_none());
        assert!(
            decode_response(&encode_fields(vec![pseudo(":status", "0200")]).unwrap()).is_none()
        );
        assert!(decode_fields(&[0, 1, 0, 10, 0, 0]).is_none());
        assert!(normal_headers(vec![pseudo("connection", "close")]).is_none());
        let wire = Wire::default();
        let data = vec![0; WIRE];
        assert_eq!(wire.feed(&data), WIRE as i32);
        assert_eq!(wire.feed(&[1]), AGAIN);
        assert_eq!(wire.drain(&mut [0; 16]), AGAIN);
        let mut handles = vec![];
        for _ in 0..MAX_SESSIONS {
            let h = wang_h2_open(1);
            assert!(h > 0);
            handles.push(h);
        }
        assert_eq!(wang_h2_open(1), ERROR as i64);
        let first = handles[0];
        for h in handles {
            assert_eq!(wang_h2_close(h), 1);
        }
        assert_eq!(wang_h2_close(first), ERROR);
        assert_eq!(wang_h2_open(3), ERROR as i64);
    }
}
