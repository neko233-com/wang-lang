use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{
    ClientConfig, ClientConnection, Connection, RootCertStore, ServerConfig, ServerConnection,
};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex, OnceLock};

const ERROR: i32 = -2;
const AGAIN: i32 = -1;
const WINDOW: usize = 16 * 1024;
const CONFIG_MAX: usize = 16 * 1024;
const TLS_LIMIT: usize = 64 * 1024;
const ESTABLISHED: i32 = 2;
const FAILED: i32 = 16;
enum Config {
    Client(Arc<ClientConfig>, &'static [u8]),
    Server(Arc<ServerConfig>, &'static [u8]),
}
struct Session {
    conn: Connection,
    protocol: &'static [u8],
    failed: bool,
    peer_closed: bool,
    local_closed: bool,
    transport_eof: bool,
}
#[derive(Default)]
struct Registry {
    next: i64,
    configs: HashMap<i64, Config>,
    sessions: HashMap<i64, Session>,
}
impl Registry {
    fn next_id(&mut self) -> Option<i64> {
        self.next = self.next.checked_add(1)?;
        Some(self.next)
    }
}
fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(Registry::default()))
}
fn add_config(config: Config) -> i64 {
    let Ok(mut reg) = registry().lock() else {
        return i64::from(ERROR);
    };
    if reg.configs.len() >= 8 {
        return i64::from(ERROR);
    }
    let Some(id) = reg.next_id() else {
        return i64::from(ERROR);
    };
    reg.configs.insert(id, config);
    id
}
// Safety: C callers must provide valid readable/writable ranges for the
// duration of each synchronous call. IDs themselves are registry-validated.
unsafe fn input<'a>(p: *const u8, n: usize, limit: usize) -> Option<&'a [u8]> {
    if p.is_null() || n == 0 || n > limit {
        return None;
    }
    Some(std::slice::from_raw_parts(p, n))
}
unsafe fn output<'a>(p: *mut u8, n: usize) -> Option<&'a mut [u8]> {
    if p.is_null() || n == 0 || n > WINDOW {
        return None;
    }
    Some(std::slice::from_raw_parts_mut(p, n))
}
#[no_mangle]
pub unsafe extern "C" fn proof_client(ca: *const u8, n: usize) -> i64 {
    client_config(ca, n, b"http/1.1")
}
/// Exact H2 ALPN; no fallback, same authenticated trust semantics.
#[no_mangle]
pub unsafe extern "C" fn proof_h2_client(ca: *const u8, n: usize) -> i64 {
    client_config(ca, n, b"h2")
}
/// Exact raw TLS transport for protocols that do not negotiate ALPN.
#[no_mangle]
pub unsafe extern "C" fn proof_raw_client(ca: *const u8, n: usize) -> i64 {
    client_config(ca, n, b"")
}
unsafe fn client_config(ca: *const u8, n: usize, protocol: &'static [u8]) -> i64 {
    let Some(ca) = input(ca, n, CONFIG_MAX) else {
        return i64::from(ERROR);
    };
    let mut roots = RootCertStore::empty();
    if roots.add(CertificateDer::from(ca.to_vec())).is_err() {
        return i64::from(ERROR);
    }
    let Ok(builder) =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
    else {
        return i64::from(ERROR);
    };
    let mut config = builder.with_root_certificates(roots).with_no_client_auth();
    if !protocol.is_empty() { config.alpn_protocols = vec![protocol.to_vec()]; }
    config.enable_early_data = false;
    add_config(Config::Client(Arc::new(config), protocol))
}
#[no_mangle]
pub unsafe extern "C" fn proof_server(cert: *const u8, n: usize, key: *const u8, kn: usize) -> i64 {
    server_config(cert, n, key, kn, b"http/1.1")
}
/// Exact H2 ALPN; never negotiates plaintext or HTTP/1.1.
#[no_mangle]
pub unsafe extern "C" fn proof_h2_server(
    cert: *const u8,
    n: usize,
    key: *const u8,
    kn: usize,
) -> i64 {
    server_config(cert, n, key, kn, b"h2")
}
/// Raw server is used by the assertion-enabled isolated record proof only.
#[no_mangle]
pub unsafe extern "C" fn proof_raw_server(cert: *const u8, n: usize, key: *const u8, kn: usize) -> i64 {
    server_config(cert, n, key, kn, b"")
}
unsafe fn server_config(
    cert: *const u8,
    n: usize,
    key: *const u8,
    kn: usize,
    protocol: &'static [u8],
) -> i64 {
    let (Some(cert), Some(key)) = (input(cert, n, CONFIG_MAX), input(key, kn, CONFIG_MAX)) else {
        return i64::from(ERROR);
    };
    let Ok(builder) =
        ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
    else {
        return i64::from(ERROR);
    };
    let Ok(mut config) = builder.with_no_client_auth().with_single_cert(
        vec![CertificateDer::from(cert.to_vec())],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec())),
    ) else {
        return i64::from(ERROR);
    };
    if !protocol.is_empty() { config.alpn_protocols = vec![protocol.to_vec()]; }
    config.max_early_data_size = 0;
    add_config(Config::Server(Arc::new(config), protocol))
}
#[no_mangle]
pub extern "C" fn proof_config_drop(id: i64) -> i32 {
    let Ok(mut reg) = registry().lock() else {
        return ERROR;
    };
    if reg.configs.remove(&id).is_some() {
        1
    } else {
        ERROR
    }
}
#[no_mangle]
pub unsafe extern "C" fn proof_open(config: i64, name: *const u8, n: usize) -> i64 {
    let Ok(mut reg) = registry().lock() else {
        return i64::from(ERROR);
    };
    if reg.sessions.len() >= 16 {
        return i64::from(ERROR);
    }
    let (mut conn, protocol) = match reg.configs.get(&config) {
        Some(Config::Client(c, protocol)) => {
            let Some(name) = input(name, n, 253) else {
                return i64::from(ERROR);
            };
            let Ok(name) = std::str::from_utf8(name) else {
                return i64::from(ERROR);
            };
            let Ok(name) = ServerName::try_from(name.to_owned()) else {
                return i64::from(ERROR);
            };
            let Ok(conn) = ClientConnection::new(c.clone(), name) else {
                return i64::from(ERROR);
            };
            (Connection::Client(conn), *protocol)
        }
        Some(Config::Server(c, protocol)) => {
            if n != 0 {
                return i64::from(ERROR);
            }
            let Ok(conn) = ServerConnection::new(c.clone()) else {
                return i64::from(ERROR);
            };
            (Connection::Server(conn), *protocol)
        }
        None => return i64::from(ERROR),
    };
    conn.set_buffer_limit(Some(TLS_LIMIT));
    let Some(id) = reg.next_id() else {
        return i64::from(ERROR);
    };
    reg.sessions.insert(
        id,
        Session {
            conn,
            protocol,
            failed: false,
            peer_closed: false,
            local_closed: false,
            transport_eof: false,
        },
    );
    id
}
fn session(id: i64, f: impl FnOnce(&mut Session) -> i32) -> i32 {
    let Ok(mut reg) = registry().lock() else {
        return ERROR;
    };
    let Some(s) = reg.sessions.get_mut(&id) else {
        return ERROR;
    };
    if s.failed {
        return ERROR;
    }
    f(s)
}
fn fail(s: &mut Session) -> i32 {
    s.failed = true;
    ERROR
}
fn io_result(s: &mut Session, r: io::Result<usize>, empty_ok: bool) -> i32 {
    match r {
        Ok(0) if empty_ok => 0,
        Ok(0) => AGAIN,
        Ok(n) => n as i32,
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => AGAIN,
        Err(_) => fail(s),
    }
}
#[no_mangle]
pub extern "C" fn proof_status(id: i64) -> i32 {
    let Ok(reg) = registry().lock() else {
        return ERROR;
    };
    let Some(s) = reg.sessions.get(&id) else {
        return ERROR;
    };
    if s.failed {
        return FAILED;
    }
    (if s.conn.is_handshaking() {
        1
    } else {
        ESTABLISHED
    }) | (if s.conn.wants_read() { 4 } else { 0 })
        | (if s.conn.wants_write() { 8 } else { 0 })
        | (if s.peer_closed { 32 } else { 0 })
}
#[no_mangle]
pub unsafe extern "C" fn proof_feed(id: i64, p: *const u8, n: usize) -> i32 {
    let Some(mut bytes) = input(p, n, WINDOW) else {
        return ERROR;
    };
    session(id, |s| {
        if s.transport_eof {
            return ERROR;
        }
        let count = match s.conn.read_tls(&mut bytes) {
            Ok(v) => v,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return AGAIN,
            Err(_) => return fail(s),
        };
        match s.conn.process_new_packets() {
            Ok(state) => s.peer_closed = state.peer_has_closed(),
            Err(_) => return fail(s),
        }
        if !s.conn.is_handshaking() && s.conn.alpn_protocol() != if s.protocol.is_empty() { None } else { Some(s.protocol) } {
            return fail(s);
        }
        if count == 0 {
            AGAIN
        } else {
            count as i32
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn proof_drain(id: i64, p: *mut u8, n: usize) -> i32 {
    let Some(mut bytes) = output(p, n) else {
        return ERROR;
    };
    session(id, |s| {
        if !s.conn.wants_write() {
            return AGAIN;
        }
        let result = s.conn.write_tls(&mut bytes);
        match result {
            Err(e) if e.kind() == io::ErrorKind::WriteZero => AGAIN,
            _ => io_result(s, result, false),
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn proof_write(id: i64, p: *const u8, n: usize) -> i32 {
    let Some(bytes) = input(p, n, WINDOW) else {
        return ERROR;
    };
    session(id, |s| {
        if s.local_closed {
            return ERROR;
        }
        if s.conn.is_handshaking() {
            return AGAIN;
        }
        let result = s.conn.writer().write(bytes);
        io_result(s, result, false)
    })
}
#[no_mangle]
pub unsafe extern "C" fn proof_read(id: i64, p: *mut u8, n: usize) -> i32 {
    let Some(bytes) = output(p, n) else {
        return ERROR;
    };
    session(id, |s| {
        if s.conn.is_handshaking() {
            return AGAIN;
        }
        let result = s.conn.reader().read(bytes);
        io_result(s, result, true)
    })
}
#[no_mangle]
pub extern "C" fn proof_close_notify(id: i64) -> i32 {
    session(id, |s| {
        if s.conn.is_handshaking() {
            return ERROR;
        }
        if !s.local_closed {
            s.conn.send_close_notify();
            s.local_closed = true;
        }
        1
    })
}
#[no_mangle]
pub extern "C" fn proof_transport_eof(id: i64) -> i32 {
    session(id, |s| {
        if s.transport_eof {
            return 1;
        }
        // TCP EOF without authenticated TLS close_notify is truncation.
        if !s.peer_closed || s.conn.is_handshaking() {
            return fail(s);
        }
        match s.conn.read_tls(&mut io::empty()) {
            Ok(0) => {
                s.transport_eof = true;
                1
            }
            _ => fail(s),
        }
    })
}
#[no_mangle]
pub extern "C" fn proof_drop(id: i64) -> i32 {
    let Ok(mut reg) = registry().lock() else {
        return ERROR;
    };
    if reg.sessions.remove(&id).is_some() {
        1
    } else {
        ERROR
    }
}
#[no_mangle]
pub extern "C" fn proof_live() -> i32 {
    registry()
        .lock()
        .map(|r| (r.sessions.len() + r.configs.len()) as i32)
        .unwrap_or(ERROR)
}
