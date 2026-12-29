// Independent network harness only: exercises the isolated C ABI over one
// fixed numeric loopback H2C socket. Not a gateway or Wang runtime integration.
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};
use wang_h2_static_proof::*;
const CHUNK: usize = 16384;
const TOTAL: usize = 262144;
const AGAIN: i32 = -1;
const REQUEST: u8 = 1;
const RESPONSE: u8 = 2;
const BODY: u8 = 3;
const TRAILERS: u8 = 4;
const END: u8 = 5;
const RESET: u8 = 6;
const GOAWAY: u8 = 7;
const CLOSED: u8 = 8;
type Result<T> = std::result::Result<T, String>;
fn require(ok: bool, msg: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.to_string())
    }
}
fn meta(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut b = vec![];
    b.extend_from_slice(&(fields.len() as u16).to_be_bytes());
    for (name, value) in fields {
        b.extend_from_slice(&(name.len() as u16).to_be_bytes());
        b.extend_from_slice(&(value.len() as u16).to_be_bytes());
        b.extend_from_slice(name.as_bytes());
        b.extend_from_slice(value.as_bytes());
    }
    b
}
fn value(b: &[u8], want: &str) -> Option<String> {
    if b.len() < 2 {
        return None;
    }
    let count = u16::from_be_bytes([b[0], b[1]]) as usize;
    let mut p = 2;
    for _ in 0..count {
        if b.len() - p < 4 {
            return None;
        }
        let n = u16::from_be_bytes([b[p], b[p + 1]]) as usize;
        let v = u16::from_be_bytes([b[p + 2], b[p + 3]]) as usize;
        p += 4;
        if b.len() - p < n + v {
            return None;
        }
        if &b[p..p + n] == want.as_bytes() {
            return String::from_utf8(b[p + n..p + n + v].to_vec()).ok();
        }
        p += n + v;
    }
    None
}
fn pattern(offset: usize, out: &mut [u8]) {
    for (i, x) in out.iter_mut().enumerate() {
        *x = ((offset + i) % 251) as u8;
    }
}
fn matches(offset: usize, data: &[u8]) -> bool {
    data.iter()
        .enumerate()
        .all(|(i, x)| *x == ((offset + i) % 251) as u8)
}
struct Event {
    kind: u8,
    id: i32,
    data: Vec<u8>,
}
struct Link {
    socket: TcpStream,
    handle: i64,
    input: [u8; CHUNK],
    output: [u8; CHUNK],
    input_start: usize,
    input_end: usize,
    output_start: usize,
    output_end: usize,
    eof: bool,
}
impl Link {
    fn new(socket: TcpStream, server: bool) -> Result<Self> {
        socket.set_nonblocking(true).map_err(|e| e.to_string())?;
        socket.set_nodelay(true).map_err(|e| e.to_string())?;
        let h = wang_h2_open(i32::from(server));
        require(h > 0, "session open")?;
        Ok(Self {
            socket,
            handle: h,
            input: [0; CHUNK],
            output: [0; CHUNK],
            input_start: 0,
            input_end: 0,
            output_start: 0,
            output_end: 0,
            eof: false,
        })
    }
    fn pump(&mut self) -> Result<bool> {
        let mut progress = false;
        let s = wang_h2_drive(self.handle);
        require(s >= 0 && s & 16 == 0, "H2 drive failed")?;
        if self.output_start == self.output_end {
            let n = unsafe { wang_h2_drain(self.handle, self.output.as_mut_ptr(), CHUNK as i32) };
            if n > 0 {
                self.output_start = 0;
                self.output_end = n as usize;
            } else {
                require(n == AGAIN, "drain")?;
            }
        }
        if self.output_start < self.output_end {
            match self
                .socket
                .write(&self.output[self.output_start..self.output_end])
            {
                Ok(n) if n > 0 => {
                    self.output_start += n;
                    progress = true;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                e => return Err(format!("wire write {e:?}")),
            }
        }
        if self.input_start == self.input_end && !self.eof {
            match self.socket.read(&mut self.input) {
                Ok(0) => {
                    self.eof = true;
                    wang_h2_transport_eof(self.handle);
                    progress = true;
                }
                Ok(n) => {
                    self.input_start = 0;
                    self.input_end = n;
                    progress = true;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                e => return Err(format!("wire read {e:?}")),
            }
        }
        if self.input_start < self.input_end {
            let n = unsafe {
                wang_h2_feed(
                    self.handle,
                    self.input[self.input_start..self.input_end].as_ptr(),
                    (self.input_end - self.input_start) as i32,
                )
            };
            if n > 0 {
                self.input_start += n as usize;
                progress = true;
            } else {
                require(n == AGAIN, "feed failure")?;
            }
        }
        let s = wang_h2_drive(self.handle);
        require(s >= 0 && s & 16 == 0, "H2 drive/EOF failed")?;
        Ok(progress)
    }
    fn event(&mut self) -> Result<Option<Event>> {
        let mut out = [0u8; CHUNK + 16];
        let n = unsafe { wang_h2_next_event(self.handle, out.as_mut_ptr(), out.len() as i32) };
        if n == AGAIN {
            return Ok(None);
        }
        require(n >= 16, "event status")?;
        let id = u32::from_be_bytes(out[4..8].try_into().unwrap()) as i32;
        let len = u32::from_be_bytes(out[12..16].try_into().unwrap()) as usize;
        require(n as usize == 16 + len, "event size")?;
        Ok(Some(Event {
            kind: out[0],
            id,
            data: out[16..n as usize].to_vec(),
        }))
    }
    fn respond(&self, id: i32, end: bool) -> Result<()> {
        let headers = meta(&[
            (":status", "200"),
            ("content-type", "application/octet-stream"),
        ]);
        require(
            unsafe {
                wang_h2_response(
                    self.handle,
                    id,
                    headers.as_ptr(),
                    headers.len() as i32,
                    i32::from(end),
                )
            } == 1,
            "response",
        )
    }
    fn send(&self, id: i32, data: &[u8], end: bool) -> Result<usize> {
        let n = unsafe {
            wang_h2_data(
                self.handle,
                id,
                data.as_ptr(),
                data.len() as i32,
                i32::from(end),
            )
        };
        if n == AGAIN {
            return Ok(0);
        }
        require(n >= 0 && n as usize <= data.len(), "send status")?;
        Ok(n as usize)
    }
    fn consume(&self, id: i32, n: usize) -> Result<()> {
        require(
            wang_h2_consume(self.handle, id, n as i32) == 1,
            "consume credit",
        )
    }
    fn trailers(&self, id: i32) -> Result<()> {
        let h = meta(&[("x-wang-proof", "complete")]);
        require(
            unsafe { wang_h2_trailers(self.handle, id, h.as_ptr(), h.len() as i32) } == 1,
            "trailers",
        )
    }
    fn open(&self, method: &str, path: &str, authority: &str, end: bool) -> i32 {
        let h = meta(&[
            (":method", method),
            (":scheme", "http"),
            (":authority", authority),
            (":path", path),
        ]);
        unsafe { wang_h2_request(self.handle, h.as_ptr(), h.len() as i32, i32::from(end)) }
    }
    fn closed(&self) -> bool {
        wang_h2_status(self.handle) & 32 != 0
            && self.output_start == self.output_end
            && wang_h2_status(self.handle) & 8 == 0
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        wang_h2_close(self.handle);
    }
}

struct Exchange {
    path: String,
    received: usize,
    held: usize,
    recv_end: bool,
    header: bool,
    sent: usize,
    done: bool,
}
fn server() -> Result<()> {
    let ln = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    println!("ready {}", ln.local_addr().map_err(|e| e.to_string())?);
    // Owned fixed loopback socket. Outer fixture also enforces a hard cap.
    ln.set_nonblocking(true).map_err(|e| e.to_string())?;
    let until = Instant::now() + Duration::from_secs(5);
    let socket = loop {
        match ln.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            e => return Err(format!("accept {e:?}")),
        }
        if Instant::now() >= until {
            return Err("accept timeout".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    drop(ln);
    let mut link = Link::new(socket, true)?;
    let until = Instant::now() + Duration::from_secs(15);
    let mut streams = BTreeMap::<i32, Exchange>::new();
    let mut held_printed = false;
    let mut fast_sent = false;
    let mut hold_done = false;
    let mut reset_count = 0;
    let mut final_sent = false;
    let mut shutdown = false;
    let mut window = [0u8; CHUNK];
    while Instant::now() < until {
        let mut progress = link.pump()?;
        while let Some(event) = link.event()? {
            progress = true;
            match event.kind {
                REQUEST => {
                    let path = value(&event.data, ":path").ok_or("missing path")?;
                    require(
                        ["/hold", "/fast", "/reset", "/shutdown"].contains(&path.as_str()),
                        "unexpected path",
                    )?;
                    if path == "/reset" {
                        require(wang_h2_reset(link.handle, event.id, 8) == 1, "reset")?;
                        reset_count += 1;
                    } else {
                        streams.insert(
                            event.id,
                            Exchange {
                                path,
                                received: 0,
                                held: 0,
                                recv_end: false,
                                header: false,
                                sent: 0,
                                done: false,
                            },
                        );
                    }
                }
                BODY => {
                    let t = streams.get_mut(&event.id).ok_or("unknown data stream")?;
                    require(
                        t.path == "/hold" && matches(t.received, &event.data),
                        "bad request bytes",
                    )?;
                    t.received += event.data.len();
                    require(t.received <= TOTAL, "request size")?;
                    if !fast_sent {
                        t.held += event.data.len();
                        // Before peer SETTINGS ACK, initial HTTP/2 credit may be 65,535.
                        require(t.held <= 65535, "held connection window exceeded")?;
                        if !held_printed && t.held > 0 {
                            println!("held");
                            held_printed = true;
                        }
                    } else {
                        link.consume(event.id, event.data.len())?;
                    }
                }
                END => {
                    if let Some(t) = streams.get_mut(&event.id) {
                        t.recv_end = true;
                    }
                }
                RESET => {
                    if let Some(t) = streams.remove(&event.id) {
                        require(t.path != "/hold", "held reset")?;
                    }
                }
                CLOSED | GOAWAY => {}
                _ => return Err(format!("unexpected server event {}", event.kind)),
            }
        }
        for (&id, t) in &mut streams {
            if fast_sent && t.held > 0 {
                link.consume(id, t.held)?;
                t.held = 0;
                progress = true;
            }
            if !t.recv_end || t.done {
                continue;
            }
            if t.path == "/hold" {
                require(t.received == TOTAL, "hold request incomplete")?;
            }
            if !t.header {
                link.respond(id, false)?;
                t.header = true;
                progress = true;
            }
            let want = if t.path == "/hold" {
                TOTAL
            } else if t.path == "/fast" {
                4
            } else {
                3
            };
            if t.sent < want {
                let amount = CHUNK.min(want - t.sent);
                if t.path == "/hold" {
                    pattern(t.sent, &mut window[..amount]);
                } else {
                    let data = if t.path == "/fast" {
                        b"fast".as_slice()
                    } else {
                        b"bye".as_slice()
                    };
                    window[..amount].copy_from_slice(&data[t.sent..t.sent + amount]);
                }
                let n = link.send(id, &window[..amount], t.path != "/hold")?;
                t.sent += n;
                progress |= n > 0;
            }
            if t.sent == want && !t.done {
                if t.path == "/hold" {
                    link.trailers(id)?;
                    hold_done = true;
                }
                if t.path == "/fast" {
                    fast_sent = true;
                }
                if t.path == "/shutdown" {
                    final_sent = true;
                }
                t.done = true;
                progress = true;
            }
        }
        streams.retain(|_, x| !x.done);
        if final_sent && !shutdown {
            require(wang_h2_goaway(link.handle) == 1, "GOAWAY")?;
            shutdown = true;
            progress = true;
        }
        if link.closed() {
            require(
                held_printed && fast_sent && hold_done && reset_count == 1 && final_sent,
                "server incomplete",
            )?;
            println!("server exact multiplex/credit/256KiB/trailers/reset/GOAWAY");
            return Ok(());
        }
        if !progress {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Err("server timeout".into())
}
fn client(address: &str) -> Result<()> {
    require(address.starts_with("127.0.0.1:"), "fixed loopback only")?;
    let socket = TcpStream::connect(address).map_err(|e| e.to_string())?;
    let mut link = Link::new(socket, false)?;
    let until = Instant::now() + Duration::from_secs(15);
    let (mut echo_id, mut fast_id) = (-1, -1);
    let (mut sent, mut received) = (0, 0);
    let mut fast_bytes = Vec::with_capacity(4);
    let (mut echo_end, mut fast_end, mut trailer, mut echo_header, mut fast_header) =
        (false, false, false, false, false);
    let mut window = [0u8; CHUNK];
    while Instant::now() < until {
        let mut progress = link.pump()?;
        if wang_h2_status(link.handle) & 2 != 0 {
            if echo_id < 0 {
                let id = link.open("POST", "/echo", address, false);
                if id > 0 {
                    echo_id = id;
                    progress = true;
                } else {
                    require(id == AGAIN, "open echo")?;
                }
            }
            if echo_id > 0 && fast_id < 0 {
                let id = link.open("GET", "/fast", address, true);
                if id > 0 {
                    fast_id = id;
                    progress = true;
                } else {
                    require(id == AGAIN, "open fast")?;
                }
            }
        }
        if echo_id > 0 && sent < TOTAL {
            let n = CHUNK.min(TOTAL - sent);
            pattern(sent, &mut window[..n]);
            let w = link.send(echo_id, &window[..n], sent + n == TOTAL)?;
            sent += w;
            progress |= w > 0;
        }
        while let Some(event) = link.event()? {
            progress = true;
            match event.kind {
                RESPONSE => {
                    require(
                        value(&event.data, ":status").as_deref() == Some("200"),
                        "bad status",
                    )?;
                    if event.id == echo_id {
                        echo_header = true;
                    } else if event.id == fast_id {
                        fast_header = true;
                    } else {
                        return Err("unknown response".into());
                    }
                }
                BODY => {
                    if event.id == echo_id {
                        require(matches(received, &event.data), "bad reverse bytes")?;
                        received += event.data.len();
                        require(received <= TOTAL, "reverse size")?;
                    } else if event.id == fast_id {
                        require(
                            fast_bytes.len() + event.data.len() <= 4,
                            "fast response too large",
                        )?;
                        fast_bytes.extend_from_slice(&event.data);
                    } else {
                        return Err("unknown body".into());
                    }
                    link.consume(event.id, event.data.len())?;
                }
                TRAILERS => {
                    require(
                        event.id == echo_id
                            && value(&event.data, "x-wang-proof").as_deref() == Some("complete"),
                        "trailers",
                    )?;
                    trailer = true;
                }
                END => {
                    if event.id == echo_id {
                        echo_end = true;
                    } else if event.id == fast_id {
                        fast_end = true;
                    } else {
                        return Err("unknown end".into());
                    }
                }
                CLOSED | GOAWAY => {}
                _ => return Err(format!("unexpected client event {}", event.kind)),
            }
        }
        if echo_end && fast_end {
            require(
                echo_header
                    && fast_header
                    && trailer
                    && sent == TOTAL
                    && received == TOTAL
                    && fast_bytes == b"fast",
                "client incomplete",
            )?;
            println!("client two multiplex streams exact 256KiB each way and trailers");
            return Ok(());
        }
        if link.closed() {
            return Err("premature close".into());
        }
        if !progress {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Err("client timeout".into())
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("server") if args.len() == 2 => server(),
        Some("client") if args.len() == 3 => client(&args[2]),
        _ => Err("usage: peer server|client 127.0.0.1:PORT".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
