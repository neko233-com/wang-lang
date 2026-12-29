use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

fn parse_checked_ipv4_bind_literal(text: &str) -> Option<std::net::SocketAddrV4> {
    use std::net::{Ipv4Addr, SocketAddrV4};
    let bytes = text.as_bytes();
    if !(9..=21).contains(&bytes.len()) { return None; }
    let mut pos = 0usize;
    let mut ipv4 = [0u8; 4];
    for (part, octet) in ipv4.iter_mut().enumerate() {
        let start = pos;
        let mut value = 0u16;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            value = value * 10 + u16::from(bytes[pos] - b'0');
            pos += 1;
            if value > 255 || pos - start > 3 { return None; }
        }
        if pos == start || (pos - start > 1 && bytes[start] == b'0') { return None; }
        if bytes.get(pos) != Some(&(if part == 3 { b':' } else { b'.' })) { return None; }
        *octet = value as u8;
        pos += 1;
    }
    let start = pos;
    let mut port = 0u32;
    while pos < bytes.len() {
        let ch = bytes[pos];
        if !ch.is_ascii_digit() || pos - start >= 5 { return None; }
        pos += 1;
        port = port * 10 + u32::from(ch - b'0');
        if port > 65535 { return None; }
    }
    if pos == start { return None; }
    Some(SocketAddrV4::new(Ipv4Addr::from(ipv4), port as u16))
}
fn checked_socket_bind_kind(error: std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::AddrInUse => "AddressInUse",
        ErrorKind::AddrNotAvailable => "AddressUnavailable",
        ErrorKind::PermissionDenied => "PermissionDenied",
        _ => "IoError",
    }
}


// Winsock copies the available prefix, discards the datagram tail and
// returns WSAEMSGSIZE. Unix instead returns the number of bytes copied.
fn recv_datagram(socket: &UdpSocket, dst: &mut [u8]) -> std::io::Result<usize> {
    match socket.recv_from(dst) {
        Ok((n, _)) => Ok(n),
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(10040) => Ok(dst.len()),
        Err(e) => Err(e),
    }
}

pub enum NetHandle {
    TcpListener(TcpListener),
    TcpStream(TcpStream),
    TcpPending { stream: TcpStream, deadline: std::time::Instant, failed: bool },
    Udp(UdpSocket),
    WsListener(TcpListener),
    Ws(Box<WebSocket<MaybeTlsStream<TcpStream>>>),
}

pub struct NetRegistry {
    next: i64,
    handles: HashMap<i64, NetHandle>,
    nonblocking: std::collections::HashSet<i64>,
    write_shutdown: std::collections::HashSet<i64>,
    udp_ipv4: std::collections::HashSet<i64>,
}

impl Default for NetRegistry {
    fn default() -> Self { Self::new() }
}

impl NetRegistry {
    pub(crate) fn file_stream(&self, id: i64) -> Option<&TcpStream> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpStream(stream)) => Some(stream),
            _ => None,
        }
    }
    pub fn new() -> Self {
        Self {
            next: 1,
            handles: HashMap::new(),
            nonblocking: Default::default(),
            write_shutdown: Default::default(),
            udp_ipv4: Default::default(),
        }
    }

    fn insert(&mut self, handle: NetHandle) -> i64 {
        let id = self.next;
        self.next += 1;
        self.handles.insert(id, handle);
        id
    }

    /// Exactly-once retirement from this registry, not a guarantee that
    /// a concurrent in-flight OS operation has already drained.
    pub fn try_close(&mut self,id:i64)->Result<bool,&'static str>{
        let handle=self.handles.remove(&id).ok_or("InvalidHandle")?;
        self.nonblocking.remove(&id);
        self.write_shutdown.remove(&id);
        self.udp_ipv4.remove(&id);
        drop(handle);
        Ok(true)
    }
    pub fn close(&mut self, id: i64) -> Result<(), String> {
        self.try_close(id).map(|_|()).map_err(|_|format!("unknown network handle {}", id))
    }

    /// Explicitly change this VM-owned socket. Never reinterpret a timeout on
    /// an ordinary blocking socket as a nonblocking "try again" result.
    pub(crate) fn tcp_nonblocking(&mut self, id: i64, enabled: bool) -> Result<(), String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpListener(listener)) => listener.set_nonblocking(enabled),
            Some(NetHandle::TcpStream(stream)) => stream.set_nonblocking(enabled),
            _ => return Err(format!("expected a TCP handle, got {id}")),
        }.map_err(|e|e.to_string())?;
        if enabled { self.nonblocking.insert(id); } else { self.nonblocking.remove(&id); }
        Ok(())
    }

    pub(crate) fn try_tcp_listen(&mut self,address:&str)->Result<i64,&'static str> {
        let address = parse_checked_ipv4_bind_literal(address).ok_or("InvalidAddress")?;
        if self.next <= 0 || self.next == i64::MAX { return Err("IoError"); }
        self.handles.try_reserve(1).map_err(|_| "IoError")?;
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, Some(socket2::Protocol::TCP)).map_err(checked_socket_bind_kind)?;
        #[cfg(unix)]
        socket.set_reuse_address(true).map_err(checked_socket_bind_kind)?;
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawSocket;
            use windows_sys::Win32::Networking::WinSock::{setsockopt,SOL_SOCKET,SO_EXCLUSIVEADDRUSE,WSAGetLastError};
            let yes=1i32;
            // Windows SO_REUSEADDR can let another socket steal this address.
            // Explicit exclusive bind before bind/listen, fail closed on error.
            if unsafe { setsockopt(socket.as_raw_socket() as usize,SOL_SOCKET,SO_EXCLUSIVEADDRUSE,(&yes as *const i32).cast::<u8>(),4) } != 0 {
                return Err(checked_socket_bind_kind(std::io::Error::from_raw_os_error(unsafe { WSAGetLastError() })));
            }
        }
        socket.bind(&std::net::SocketAddr::V4(address).into()).map_err(checked_socket_bind_kind)?;
        socket.listen(64).map_err(checked_socket_bind_kind)?;
        let listener:TcpListener=socket.into();
        if !listener.local_addr().map_err(checked_socket_bind_kind)?.is_ipv4() { return Err("IoError"); }
        Ok(self.insert(NetHandle::TcpListener(listener)))
    }

    pub fn tcp_listen(&mut self, addr: &str) -> Result<i64, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("bind {}: {}", addr, e))?;
        Ok(self.insert(NetHandle::TcpListener(listener)))
    }

    pub fn tcp_accept(&mut self, id: i64) -> Result<i64, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpListener(listener)) => {
                let (stream, _) = match listener.accept() {
                    Ok(pair) => pair,
                    Err(e) if self.nonblocking.contains(&id) && e.kind()==std::io::ErrorKind::WouldBlock => return Ok(-1),
                    Err(e) => return Err(format!("accept on handle {}: {}", id, e)),
                };
                // Winsock may inherit the listener flag. Keep new handles
                // blocking until the caller explicitly opts them in.
                if self.nonblocking.contains(&id) {
                    stream.set_nonblocking(false).map_err(|e|e.to_string())?;
                }
                Ok(self.insert(NetHandle::TcpStream(stream)))
            }
            Some(_) => Err(format!("handle {} is not a TCP listener", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    /// Recoverable bounded connection to a literal IPv4 endpoint.
    /// DNS is deliberately excluded from this deadline contract.
    pub(crate) fn tcp_open_timeout(&mut self, addr: &str, timeout_ms: i32) -> Result<i64, String> {
        if !addr.rsplit_once(':').is_some_and(|(_, port)| (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit())) {
            return Err("expected literal IPv4:decimal-port".to_owned());
        }
        let address: std::net::SocketAddrV4 = addr.parse()
            .map_err(|_| "expected literal IPv4:port".to_owned())?;
        if address.port() == 0 || !(1..=60_000).contains(&timeout_ms) {
            return Err("invalid connect timeout or port".to_owned());
        }
        let stream = TcpStream::connect_timeout(&address.into(), Duration::from_millis(timeout_ms as u64))
            .map_err(|e| format!("connect {addr}: {e}"))?;
        let _ = stream.set_nodelay(true);
        Ok(self.insert(NetHandle::TcpStream(stream)))
    }

    /// Start a literal IPv4 connect without waiting for handshake completion.
    #[cfg(any(unix, windows))]
    pub(crate) fn tcp_open_start(&mut self, addr: &str, timeout: i32) -> i64 {
        if !(1..=60_000).contains(&timeout) ||
            !addr.rsplit_once(':').is_some_and(|(_, port)| (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit())) {
            return -2;
        }
        let Ok(address) = addr.parse::<std::net::SocketAddrV4>() else { return -2; };
        if address.port() == 0 { return -2; }
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout as u64);
        let Ok(socket) = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, Some(socket2::Protocol::TCP)) else { return -2; };
        if socket.set_nonblocking(true).is_err() { return -2; }
        if let Err(e) = socket.connect(&std::net::SocketAddr::V4(address).into()) {
            let raw = e.raw_os_error().unwrap_or(0);
            #[cfg(unix)]
            let pending = matches!(raw, libc::EINPROGRESS | libc::EALREADY | libc::EINTR) || e.kind() == std::io::ErrorKind::WouldBlock;
            #[cfg(windows)]
            let pending = matches!(raw, 10035 | 10036 | 10037);
            if !pending { return -2; }
        }
        let stream: TcpStream = socket.into();
        self.insert(NetHandle::TcpPending { stream, deadline, failed: false })
    }
    #[cfg(not(any(unix, windows)))]
    pub(crate) fn tcp_open_start(&mut self, _addr: &str, _timeout: i32) -> i64 { -2 }

    /// Nonblocking completion. Failure retains the logical owning handle.
    #[cfg(any(unix, windows))]
    pub(crate) fn tcp_open_finish(&mut self, id: i64) -> i32 {
        let Some(handle) = self.handles.get_mut(&id) else { return -2; };
        if matches!(handle, NetHandle::TcpStream(_)) { return 1; }
        let NetHandle::TcpPending { stream, deadline, failed } = handle else { return -2; };
        if *failed { return -2; }
        if std::time::Instant::now() >= *deadline { *failed = true; return -2; }
        #[cfg(unix)]
        let status = {
            use std::os::fd::AsRawFd;
            let mut fd = libc::pollfd { fd: stream.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
            unsafe { libc::poll(&mut fd, 1, 0) }
        };
        #[cfg(windows)]
        let status = {
            use std::os::windows::io::AsRawSocket;
            use windows_sys::Win32::Networking::WinSock::{WSAPOLLFD, WSAPoll, POLLOUT};
            let mut fd = WSAPOLLFD { fd: stream.as_raw_socket() as usize, events: POLLOUT, revents: 0 };
            unsafe { WSAPoll(&mut fd, 1, 0) }
        };
        if std::time::Instant::now() >= *deadline { *failed = true; return -2; }
        if status == 0 { return 0; }
        #[cfg(unix)]
        if status < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { return 0; }
        if status < 0 || !matches!(stream.take_error(), Ok(None)) || stream.peer_addr().is_err() {
            *failed = true; return -2;
        }
        let _ = stream.set_nodelay(true);
        // Move without duplicating the underlying connection. The placeholder
        // can only exist inside this exclusive mutable registry borrow.
        let old = self.handles.remove(&id).expect("pending handle");
        let NetHandle::TcpPending { stream, .. } = old else { unreachable!() };
        self.handles.insert(id, NetHandle::TcpStream(stream));
        self.nonblocking.insert(id);
        1
    }
    #[cfg(not(any(unix, windows)))]
    pub(crate) fn tcp_open_finish(&mut self, _id: i64) -> i32 { -2 }

    /// Half-close only the send direction. Retain the logical handle and
    /// its receive direction, with a sticky idempotent success state.
    pub(crate) fn tcp_shutdown_write(&mut self, id: i64) -> i32 {
        let Some(NetHandle::TcpStream(stream)) = self.handles.get(&id) else { return -2; };
        if self.write_shutdown.contains(&id) { return 1; }
        if stream.shutdown(std::net::Shutdown::Write).is_err() { return -2; }
        self.write_shutdown.insert(id);
        1
    }

    /// Bounded advisory readiness for caller-owned 16-byte records.
    #[cfg(any(unix, windows))]
    pub(crate) fn tcp_poll(&self, window: &mut [u8], timeout_ms: i32) -> i32 {
        self.socket_poll(window, timeout_ms, false)
    }
    #[cfg(any(unix, windows))]
    pub(crate) fn udp_poll(&self, window: &mut [u8], timeout_ms: i32) -> i32 {
        self.socket_poll(window, timeout_ms, true)
    }
    #[cfg(any(unix, windows))]
    fn socket_poll(&self, window: &mut [u8], timeout_ms: i32, udp: bool) -> i32 {
        #[cfg(unix)]
        use std::os::fd::AsRawFd;
        #[cfg(windows)]
        use std::os::windows::io::AsRawSocket;
        #[cfg(unix)]
        use libc::{pollfd as PollFd, POLLIN, POLLOUT, POLLERR, POLLHUP, POLLNVAL};
        #[cfg(windows)]
        use windows_sys::Win32::Networking::WinSock::{
            WSAPOLLFD as PollFd, POLLRDNORM as POLLIN, POLLOUT, POLLERR, POLLHUP, POLLNVAL,
        };
        if window.len() % 16 != 0 || window.len() > 16 * 256 || !(0..=1000).contains(&timeout_ms) {
            return -2;
        }
        #[cfg(unix)]
        let blank = PollFd { fd: -1, events: 0, revents: 0 };
        #[cfg(windows)]
        let blank = PollFd { fd: usize::MAX, events: 0, revents: 0 };
        let mut fds = [blank; 256];
        // The OS may coalesce duplicate descriptors; merge each logical ID
        // into one poll entry, then fan out to each record's interests.
        let mut unique_slots = [0usize; 512];
        let mut ids = [0i64; 256];
        let mut record_slots = [0usize; 256];
        let mut used = 0usize;
        let mut ready_count = 0i32;
        for (i, record) in window.chunks_exact_mut(16).enumerate() {
            let handle = i64::from_le_bytes(record[..8].try_into().unwrap());
            let interests = u32::from_le_bytes(record[8..12].try_into().unwrap());
            record[12..16].fill(0);
            if handle == 0 || interests == 0 { continue; }
            let raw = match self.handles.get(&handle) {
                #[cfg(unix)]
                Some(NetHandle::TcpStream(s)) if !udp => Some(s.as_raw_fd()),
                #[cfg(unix)]
                Some(NetHandle::Udp(s)) if udp && self.udp_ipv4.contains(&handle) => Some(s.as_raw_fd()),
                #[cfg(unix)]
                Some(NetHandle::TcpListener(s)) if !udp => Some(s.as_raw_fd()),
                #[cfg(unix)]
                Some(NetHandle::TcpPending { stream, failed: false, .. }) if !udp && interests == 2 => Some(stream.as_raw_fd()),
                #[cfg(windows)]
                Some(NetHandle::TcpStream(s)) if !udp => Some(s.as_raw_socket() as usize),
                #[cfg(windows)]
                Some(NetHandle::Udp(s)) if udp && self.udp_ipv4.contains(&handle) => Some(s.as_raw_socket() as usize),
                #[cfg(windows)]
                Some(NetHandle::TcpListener(s)) if !udp => Some(s.as_raw_socket() as usize),
                #[cfg(windows)]
                Some(NetHandle::TcpPending { stream, failed: false, .. }) if !udp && interests == 2 => Some(stream.as_raw_socket() as usize),
                _ => None,
            };
            if let Some(fd) = raw.filter(|_| interests & !3 == 0) {
                let mut bucket = handle as usize & 511;
                while unique_slots[bucket] != 0 && ids[unique_slots[bucket] - 1] != handle {
                    bucket = (bucket + 1) & 511;
                }
                let events = (if interests & 1 != 0 { POLLIN } else { 0 })
                    | (if interests & 2 != 0 { POLLOUT } else { 0 });
                if unique_slots[bucket] == 0 {
                    fds[used] = PollFd { fd, events, revents: 0 };
                    ids[used] = handle;
                    used += 1;
                    unique_slots[bucket] = used;
                } else {
                    fds[unique_slots[bucket] - 1].events |= events;
                }
                record_slots[i] = unique_slots[bucket];
            } else {
                record[12] = 16;
                ready_count += 1;
            }
        }
        if used == 0 { return ready_count; }
        let wait = if ready_count > 0 { 0 } else { timeout_ms };
        #[cfg(unix)]
        let status = {
            let start = std::time::Instant::now();
            loop {
                let remaining = wait.saturating_sub(start.elapsed().as_millis().min(i32::MAX as u128) as i32).max(0);
                // Registry is borrowed for the duration; descriptors cannot
                // be removed/reused by another operation in this VM.
                let result = unsafe { libc::poll(fds.as_mut_ptr(), used as libc::nfds_t, remaining) };
                if result >= 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                    break result;
                }
                if remaining == 0 { break 0; }
            }
        };
        #[cfg(windows)]
        let status = unsafe { windows_sys::Win32::Networking::WinSock::WSAPoll(fds.as_mut_ptr(), used as u32, wait) };
        if status < 0 { return -2; }
        if status == 0 { return ready_count; }
        for (i, record) in window.chunks_exact_mut(16).enumerate() {
            let index = record_slots[i];
            if index == 0 { continue; }
            let event = fds[index - 1].revents;
            let interests = u32::from_le_bytes(record[8..12].try_into().unwrap());
            let ready = (if event & POLLIN != 0 { 1u32 } else { 0 })
                | (if event & POLLOUT != 0 { 2 } else { 0 })
                | (if event & POLLHUP != 0 { 4 } else { 0 })
                | (if event & POLLERR != 0 { 8 } else { 0 })
                | (if event & POLLNVAL != 0 { 16 } else { 0 });
            let ready = ready & (interests | 28);
            record[12..16].copy_from_slice(&ready.to_le_bytes());
            if ready != 0 { ready_count += 1; }
        }
        ready_count
    }
    #[cfg(not(any(unix, windows)))]
    pub(crate) fn tcp_poll(&self, _window: &mut [u8], _timeout_ms: i32) -> i32 { -2 }
    #[cfg(not(any(unix, windows)))]
    pub(crate) fn udp_poll(&self, _window: &mut [u8], _timeout_ms: i32) -> i32 { -2 }

    pub fn tcp_connect(&mut self, addr: &str) -> Result<i64, String> {
        let stream = TcpStream::connect(addr).map_err(|e| format!("connect {}: {}", addr, e))?;
        let _ = stream.set_nodelay(true);
        Ok(self.insert(NetHandle::TcpStream(stream)))
    }

    pub fn tcp_send(&mut self, id: i64, data: &str) -> Result<i32, String> {
        self.tcp_send_bytes(id, data.as_bytes())
    }

    /// Byte-exact send. Protocol clients (Postgres, MySQL, Kafka) frame their
    /// own bytes and cannot go through `&str`.
    pub fn tcp_send_bytes(&mut self, id: i64, data: &[u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                if data.is_empty() { return Ok(0); }
                if self.write_shutdown.contains(&id) { return Err(format!("send direction closed on handle {id}")); }
                if self.nonblocking.contains(&id) {
                    return match stream.write(&data[..data.len().min(i32::MAX as usize)]) {
                        Ok(n) => Ok(n as i32),
                        Err(e) if e.kind()==std::io::ErrorKind::WouldBlock => Ok(-1),
                        Err(e) => Err(format!("send on handle {id}: {e}")),
                    };
                }
                stream
                    .write_all(data)
                    .map_err(|e| format!("send on handle {}: {}", id, e))?;
                stream.flush().map_err(|e| e.to_string())?;
                Ok(data.len() as i32)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn tcp_recv(&mut self, id: i64, max: i32) -> Result<String, String> {
        let bytes = self.tcp_recv_bytes(id, max)?;
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }

    /// Read directly into a caller-supplied buffer slice. No intermediate
    /// `Vec<u8>` or string is allocated. Returns the number of bytes read;
    /// 0 means the peer closed the connection cleanly.
    pub fn tcp_recv_into(&mut self, id: i64, dst: &mut [u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                match stream.read(dst) {
                    Ok(n)=>Ok(n as i32),
                    Err(e) if self.nonblocking.contains(&id) && e.kind()==std::io::ErrorKind::WouldBlock => Ok(-1),
                    Err(e)=>Err(format!("recv on handle {id}: {e}")),
                }
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    /// Byte-exact receive. Unlike `tcp_recv`, invalid UTF-8 is preserved.
    pub fn tcp_recv_bytes(&mut self, id: i64, max: i32) -> Result<Vec<u8>, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                let mut buf = vec![0u8; max.clamp(1, 16 * 1024 * 1024) as usize];
                let n = stream
                    .read(&mut buf)
                    .map_err(|e| format!("recv on handle {}: {}", id, e))?;
                buf.truncate(n);
                Ok(buf)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub(crate) fn try_udp_bind(&mut self,address:&str)->Result<i64,&'static str> {
        let address = parse_checked_ipv4_bind_literal(address).ok_or("InvalidAddress")?;
        if self.next <= 0 || self.next == i64::MAX { return Err("IoError"); }
        self.handles.try_reserve(1).map_err(|_| "IoError")?;
        self.udp_ipv4.try_reserve(1).map_err(|_| "IoError")?;
        let socket = UdpSocket::bind(address).map_err(checked_socket_bind_kind)?;
        if !socket.local_addr().map_err(checked_socket_bind_kind)?.is_ipv4() { return Err("IoError"); }
        let id = self.insert(NetHandle::Udp(socket));
        self.udp_ipv4.insert(id);
        Ok(id)
    }

    pub fn udp_bind(&mut self, addr: &str) -> Result<i64, String> {
        let socket = UdpSocket::bind(addr).map_err(|e| format!("bind udp {}: {}", addr, e))?;
        let ipv4 = socket.local_addr().map_err(|e| e.to_string())?.is_ipv4();
        let id = self.insert(NetHandle::Udp(socket));
        if ipv4 { self.udp_ipv4.insert(id); }
        Ok(id)
    }

    pub(crate) fn udp_nonblocking(&mut self, id: i64, enabled: bool) -> Result<(), String> {
        let Some(NetHandle::Udp(socket)) = self.handles.get(&id) else { return Err(format!("expected an IPv4 UDP handle, got {id}")); };
        if !self.udp_ipv4.contains(&id) { return Err(format!("expected an IPv4 UDP handle, got {id}")); }
        socket.set_nonblocking(enabled).map_err(|e| e.to_string())?;
        if enabled { self.nonblocking.insert(id); } else { self.nonblocking.remove(&id); }
        Ok(())
    }
    /// Fixed peer descriptor: network-order IPv4 octets, big-endian port,
    /// two zero reserved bytes. No text lookup or implicit address reuse.
    pub(crate) fn udp_try_send_to(&self, id: i64, data: &[u8], peer: &[u8;8]) -> i32 {
        let Some(NetHandle::Udp(socket)) = self.handles.get(&id) else { return -2; };
        if !self.udp_ipv4.contains(&id) || !self.nonblocking.contains(&id) || data.len() > 65_507 || peer[6..] != [0, 0] { return -2; }
        let port = u16::from_be_bytes([peer[4], peer[5]]);
        if port == 0 { return -2; }
        let address = std::net::SocketAddrV4::new(std::net::Ipv4Addr::new(peer[0], peer[1], peer[2], peer[3]), port);
        match socket.send_to(data, address) {
            Ok(n) if n == data.len() => n as i32,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => -1,
            _ => -2,
        }
    }
    /// Return -3 for a consumed truncated datagram, without modifying peer.
    /// The payload window may contain a prefix in that case and is not usable.
    pub(crate) fn udp_try_recv_from(&self, id: i64, data: &mut [u8], peer: &mut [u8;8]) -> i32 {
        let Some(NetHandle::Udp(socket)) = self.handles.get(&id) else { return -2; };
        if !self.udp_ipv4.contains(&id) || !self.nonblocking.contains(&id) || data.len() > 65_507 { return -2; }
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let mut address: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
            let mut probe = [0u8; 1];
            // macOS may mark a zero-size iovec truncated even for an empty
            // packet. Receive into a private one-byte probe when capacity is
            // zero; any positive count still means consumed truncation.
            let (base, capacity) = if data.is_empty() { (probe.as_mut_ptr(), 1) } else { (data.as_mut_ptr(), data.len()) };
            let mut iov = libc::iovec { iov_base: base.cast(), iov_len: capacity };
            let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
            msg.msg_name = (&mut address as *mut libc::sockaddr_storage).cast();
            msg.msg_namelen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            let n = loop {
                let n = unsafe { libc::recvmsg(socket.as_raw_fd(), &mut msg, 0) };
                if n >= 0 { break n; }
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted { continue; }
                return if error.kind() == std::io::ErrorKind::WouldBlock { -1 } else { -2 };
            };
            if msg.msg_flags & libc::MSG_TRUNC != 0 || n as usize > data.len() { return -3; }
            if address.ss_family as i32 != libc::AF_INET || (msg.msg_namelen as usize) < std::mem::size_of::<libc::sockaddr_in>() { return -2; }
            let address = unsafe { &*((&address as *const libc::sockaddr_storage).cast::<libc::sockaddr_in>()) };
            peer[..4].copy_from_slice(&address.sin_addr.s_addr.to_ne_bytes());
            peer[4..6].copy_from_slice(&address.sin_port.to_ne_bytes());
            peer[6..].fill(0);
            n as i32
        }
        #[cfg(windows)]
        {
            let capacity = data.len();
            let mut probe = [0u8; 1];
            let window = if capacity == 0 { &mut probe[..] } else { data };
            match socket.recv_from(window) {
                Ok((n, _)) if n > capacity => -3,
                Ok((n, std::net::SocketAddr::V4(address))) => {
                    peer[..4].copy_from_slice(&address.ip().octets());
                    peer[4..6].copy_from_slice(&address.port().to_be_bytes());
                    peer[6..].fill(0);
                    n as i32
                }
                Err(e) if e.raw_os_error() == Some(10040) => -3, // WSAEMSGSIZE consumed.
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => -1,
                _ => -2,
            }
        }
        #[cfg(not(any(unix, windows)))]
        { let _ = (socket, data, peer); -2 }
    }

    pub fn udp_send(&mut self, id: i64, addr: &str, data: &str) -> Result<i32, String> {
        self.udp_send_slice(id, addr, data.as_bytes())
    }

    /// Byte-exact UDP send from a caller-supplied slice; no copy.
    pub fn udp_send_slice(&mut self, id: i64, addr: &str, data: &[u8]) -> Result<i32, String> {
        match self.handles.get(&id) {
            Some(NetHandle::Udp(socket)) => {
                socket
                    .send_to(data, addr)
                    .map_err(|e| format!("udp send to {}: {}", addr, e))?;
                Ok(data.len() as i32)
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn udp_recv(&mut self, id: i64, max: i32) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::Udp(socket)) => {
                let mut buf = vec![0u8; max.clamp(1, 65535) as usize];
                let n = recv_datagram(socket, &mut buf)
                    .map_err(|e| format!("udp recv on handle {}: {}", id, e))?;
                Ok(String::from_utf8_lossy(&buf[..n]).to_string())
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    /// Receive a datagram directly into a caller-supplied slice; no intermediate
    /// `Vec<u8>`. Returns the number of bytes received.
    pub fn udp_recv_into(&mut self, id: i64, dst: &mut [u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Udp(socket)) => {
                let n = recv_datagram(socket, dst)
                    .map_err(|e| format!("udp recv on handle {}: {}", id, e))?;
                Ok(n as i32)
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn set_timeout(&mut self, id: i64, ms: i32) -> Result<(), String> {
        let duration = Some(Duration::from_millis(ms.max(0) as u64));
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => stream
                .set_read_timeout(if ms <= 0 { None } else { duration })
                .map_err(|e| e.to_string())?,
            Some(NetHandle::Udp(socket)) => socket
                .set_read_timeout(if ms <= 0 { None } else { duration })
                .map_err(|e| e.to_string())?,
            Some(_) => return Err(format!("handle {} does not support timeouts", id)),
            None => return Err(format!("unknown network handle {}", id)),
        }
        Ok(())
    }

    pub fn local_addr(&self, id: i64) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpListener(l)) => l.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::WsListener(l)) => l.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::TcpStream(s)) => s.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Udp(u)) => u.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Ws(_)) => Ok(String::new()),
            Some(NetHandle::TcpPending { .. }) => Err("TCP connect not finished".to_owned()),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn peer_addr(&self, id: i64) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpStream(s)) => s.peer_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Udp(u)) => u.peer_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::TcpListener(_)) | Some(NetHandle::WsListener(_)) | Some(NetHandle::Ws(_)) => Ok(String::new()),
            Some(NetHandle::TcpPending { .. }) => Err("TCP connect not finished".to_owned()),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_listen(&mut self, addr: &str) -> Result<i64, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("bind ws {}: {}", addr, e))?;
        Ok(self.insert(NetHandle::WsListener(listener)))
    }

    pub fn ws_accept(&mut self, id: i64) -> Result<i64, String> {
        match self.handles.get(&id) {
            Some(NetHandle::WsListener(listener)) => {
                let (stream, _) = listener
                    .accept()
                    .map_err(|e| format!("ws accept on handle {}: {}", id, e))?;
                let _ = stream.set_nodelay(true);
                let socket = tungstenite::accept(MaybeTlsStream::Plain(stream))
                    .map_err(|e| format!("websocket accept on handle {}: {}", id, e))?;
                Ok(self.insert(NetHandle::Ws(Box::new(socket))))
            }
            Some(_) => Err(format!("handle {} is not a WebSocket listener", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_connect(&mut self, url: &str) -> Result<i64, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (socket, _response) =
            tungstenite::connect(url).map_err(|e| format!("websocket connect {}: {}", url, e))?;
        Ok(self.insert(NetHandle::Ws(Box::new(socket))))
    }

    pub fn ws_send(&mut self, id: i64, data: &str) -> Result<(), String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Ws(socket)) => socket
                .send(Message::Text(data.to_string()))
                .map_err(|e| format!("websocket send: {}", e)),
            Some(_) => Err(format!("handle {} is not a websocket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_recv(&mut self, id: i64) -> Result<String, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Ws(socket)) => loop {
                match socket.read() {
                    Ok(Message::Text(text)) => return Ok(text),
                    Ok(Message::Binary(data)) => {
                        return Ok(String::from_utf8_lossy(&data).to_string())
                    }
                    Ok(Message::Close(_)) => return Ok(String::new()),
                    Ok(Message::Ping(data)) => {
                        let _ = socket.send(Message::Pong(data));
                    }
                    Ok(_) => continue,
                    Err(e) => return Err(format!("websocket recv: {}", e)),
                }
            },
            Some(_) => Err(format!("handle {} is not a websocket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }
}

impl Drop for NetRegistry {
    fn drop(&mut self) {
        self.handles.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn websocket_client_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let message = socket.read().unwrap();
            socket.send(message).unwrap();
        });

        let mut registry = NetRegistry::new();
        let handle = registry.ws_connect(&format!("ws://{}", addr)).unwrap();
        registry.ws_send(handle, "ping").unwrap();
        assert_eq!(registry.ws_recv(handle).unwrap(), "ping");
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn websocket_server_roundtrip() {
        let mut registry = NetRegistry::new();
        let listener = registry.ws_listen("127.0.0.1:0").unwrap();
        let addr = registry.local_addr(listener).unwrap();
        let client = thread::spawn(move || {
            let (mut socket, _) = tungstenite::connect(format!("ws://{}", addr)).unwrap();
            socket.send(Message::Text("hello".to_string())).unwrap();
            let reply = socket.read().unwrap();
            assert_eq!(reply, Message::Text("hello".to_string()));
        });

        let handle = registry.ws_accept(listener).unwrap();
        assert_eq!(registry.ws_recv(handle).unwrap(), "hello");
        registry.ws_send(handle, "hello").unwrap();
        registry.close(handle).unwrap();
        registry.close(listener).unwrap();
        client.join().unwrap();
    }

    #[test]
    fn tcp_byte_into_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 5];
            let n = stream.read(&mut buf).unwrap();
            let _ = stream.write_all(&buf[..n]);
        });

        let mut registry = NetRegistry::new();
        let handle = registry.tcp_connect(&format!("{}", addr)).unwrap();
        let n = registry.tcp_send_bytes(handle, b"hello").unwrap();
        assert_eq!(n, 5);

        let mut dst = [0u8; 16];
        let m = registry.tcp_recv_into(handle, &mut dst).unwrap();
        assert_eq!(m, 5);
        assert_eq!(&dst[..5], b"hello");
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn tcp_recv_into_partial_window() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4];
            let n = stream.read(&mut buf).unwrap();
            let _ = stream.write_all(&buf[..n]);
        });

        let mut registry = NetRegistry::new();
        let handle = registry.tcp_connect(&format!("{}", addr)).unwrap();
        registry.tcp_send_bytes(handle, b"abcd").unwrap();

        let mut dst = [0u8; 8];
        let n = registry.tcp_recv_into(handle, &mut dst[2..4]).unwrap();
        assert_eq!(n, 2);
        assert_eq!(&dst[2..4], b"ab");
        assert_eq!(dst[0], 0);
        assert_eq!(dst[4], 0);
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn udp_truncation_preserves_prefix_and_message_boundary() {
        let mut registry = NetRegistry::new();
        let h = registry.udp_bind("127.0.0.1:0").unwrap();
        registry.set_timeout(h, 2000).unwrap();
        let addr = registry.local_addr(h).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        for msg in [b"abcdef".as_slice(), b"xyz", b"done"] {
            tx.send_to(msg, &addr).unwrap();
        }
        let mut window = [9; 4];
        assert_eq!(registry.udp_recv_into(h, &mut window[1..3]).unwrap(), 2);
        assert_eq!(window, [9, b'a', b'b', 9]);
        assert_eq!(registry.udp_recv(h, 1).unwrap(), "x");
        assert_eq!(registry.udp_recv(h, 10).unwrap(), "done");
    }

    #[test]
    fn udp_byte_into_roundtrip() {
        let mut registry = NetRegistry::new();
        let server = registry.udp_bind("127.0.0.1:0").unwrap();
        let addr = registry.local_addr(server).unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client.send_to(b"ping", addr).unwrap();

        let mut dst = [0u8; 16];
        let m = registry.udp_recv_into(server, &mut dst).unwrap();
        assert_eq!(m, 4);
        assert_eq!(&dst[..4], b"ping");
        registry.close(server).unwrap();
    }
}

#[cfg(test)]
mod checked_udp_bind_tests {
    use super::*;
    #[test]
    fn exact_numeric_ipv4_port_grammar() {
        for accepted in ["0.0.0.0:0","127.0.0.1:0","127.0.0.1:00000","255.255.255.255:65535"] {
            assert!(parse_checked_ipv4_bind_literal(accepted).is_some(),"{accepted}");
        }
        for rejected in ["","localhost:0","[::1]:0","127.0.0.01:0","127.0.0.256:0","127.0.0.1:65536","127.0.0.1:000000","127.0.0.1:+1","127.0.0.1:","127.0.0.1:0\0","127.0.0.1: 0","127.0.0.1:0 ","udp://127.0.0.1:0"] {
            assert!(parse_checked_ipv4_bind_literal(rejected).is_none(),"{rejected:?}");
        }
    }
    #[test]
    fn repeated_occupied_bind_does_not_publish_handle() {
        let mut registry = NetRegistry::new();
        let first = registry.try_udp_bind("127.0.0.1:0").unwrap();
        let bound = match registry.handles.get(&first).unwrap() { NetHandle::Udp(s) => s.local_addr().unwrap().to_string(), _=>panic!("wrong registry kind") };
        let next=registry.next;
        for _ in 0..32 {
            // WSAEACCES can mean externally exclusive bind; do not infer the cause.
            let error=registry.try_udp_bind(&bound).unwrap_err();assert!(error=="AddressInUse"||cfg!(windows)&&error=="PermissionDenied","{error}");
        }
        assert_eq!(registry.next,next);assert_eq!(registry.handles.len(),1);assert_eq!(registry.udp_ipv4.len(),1);
        let second=registry.try_udp_bind("127.0.0.1:0").unwrap();assert!(second>first);
        registry.close(first).unwrap();let third=registry.try_udp_bind(&bound).unwrap();assert!(third>second);
        registry.close(second).unwrap();registry.close(third).unwrap();assert!(registry.handles.is_empty()&&registry.udp_ipv4.is_empty());
    }
}

#[cfg(test)]
mod checked_tcp_listen_tests {
    use super::*;
    #[test]
    fn repeated_occupied_listener_does_not_publish_handle() {
        let mut registry=NetRegistry::new();
        for invalid in ["","localhost:0","[::1]:0","127.0.0.1:0\0","127.0.0.01:0"] { assert_eq!(registry.try_tcp_listen(invalid),Err("InvalidAddress")); }
        let first=registry.try_tcp_listen("127.0.0.1:0").unwrap();
        let bound=match registry.handles.get(&first).unwrap(){ NetHandle::TcpListener(s)=>s.local_addr().unwrap().to_string(), _=>panic!("wrong registry kind") };
        let next=registry.next;
        for _ in 0..32 { let error=registry.try_tcp_listen(&bound).unwrap_err();assert!(error=="AddressInUse"||cfg!(windows)&&error=="PermissionDenied","{error}"); }
        assert_eq!(registry.next,next);assert_eq!(registry.handles.len(),1);
        // Check independent real admission after all occupied failures, without relying on a receive timeout.
        let client=TcpStream::connect(&bound).unwrap();let peer=registry.tcp_accept(first).unwrap();assert!(peer>first);
        drop(client);registry.close(peer).unwrap();registry.close(first).unwrap();
        let second=registry.try_tcp_listen("127.0.0.1:0").unwrap();
        let empty=match registry.handles.get(&second).unwrap(){ NetHandle::TcpListener(s)=>s.local_addr().unwrap().to_string(), _=>panic!("wrong registry kind") };
        registry.close(second).unwrap();let third=registry.try_tcp_listen(&empty).unwrap();assert!(third>second);registry.close(third).unwrap();assert!(registry.handles.is_empty());
    }
    #[cfg(windows)]
    #[test]
    fn checked_listener_windows_exclusive_rejects_reuse_address() {
        let mut registry=NetRegistry::new();let id=registry.try_tcp_listen("127.0.0.1:0").unwrap();
        let bound=match registry.handles.get(&id).unwrap(){NetHandle::TcpListener(s)=>s.local_addr().unwrap(),_=>panic!("wrong registry kind")};
        let intruder=socket2::Socket::new(socket2::Domain::IPV4,socket2::Type::STREAM,Some(socket2::Protocol::TCP)).unwrap();
        intruder.set_reuse_address(true).unwrap();assert!(intruder.bind(&bound.into()).is_err());registry.close(id).unwrap();
    }
}
