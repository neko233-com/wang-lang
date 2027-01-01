//! One canonical bounded TLS record/verification engine, explicit domain ownership.
//! No socket, scheduler wait, external transport, replay or downgrade here.
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{
    ClientConfig, ClientConnection, Connection, RootCertStore, ServerConfig, ServerConnection,
};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

pub const WINDOW: usize = 16 * 1024;
const CONFIG_MAX: usize = 16 * 1024;
const TLS_LIMIT: usize = 64 * 1024;
// Cumulative accepted pre-verification ciphertext, not a total heap bound.
const PRETRUST_LIMIT: usize = 256 * 1024;
const HOST_CONFIG_MAX: usize = 8;
const HOST_SESSION_MAX: usize = 256;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ConfigId(i64);
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SessionId(i64);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsProtocol {
    Raw,
    Http1,
    Http2,
}
impl TlsProtocol {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Raw => b"",
            Self::Http1 => b"http/1.1",
            Self::Http2 => b"h2",
        }
    }
    fn negotiated(self) -> Option<&'static [u8]> {
        match self {
            Self::Raw => None,
            _ => Some(self.bytes()),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsError {
    Invalid,
    Capacity,
    Failed,
    Closed,
    Internal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsProgress {
    Again,
    Count(usize),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TlsStatus {
    pub handshaking: bool,
    pub wants_read: bool,
    pub wants_write: bool,
    pub peer_closed: bool,
    pub failed: bool,
}
pub type TlsResult<T> = Result<T, TlsError>;

/// Build the same explicit DER / ring / TLS1.3 client configuration used by
/// TlsDomain. Internal Rust sharing only; no new Wang-visible ABI.
pub fn build_explicit_client_config(ca: &[u8], protocol: TlsProtocol) -> TlsResult<ClientConfig> {
    validate_input(ca, CONFIG_MAX)?;
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(ca.to_vec()))
        .map_err(|_| TlsError::Invalid)?;
    let builder =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| TlsError::Internal)?;
    let mut config = builder.with_root_certificates(roots).with_no_client_auth();
    if protocol != TlsProtocol::Raw {
        config.alpn_protocols = vec![protocol.bytes().to_vec()];
    }
    config.enable_early_data = false;
    Ok(config)
}

// No wrap/reuse across domains. The map is still the authority, not a bare ID.
fn next_id() -> TlsResult<i64> {
    static NEXT: AtomicI64 = AtomicI64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| TlsError::Internal)
}
#[derive(Clone)]
enum Config {
    Client(Arc<ClientConfig>, TlsProtocol),
    Server(Arc<ServerConfig>, TlsProtocol),
}
struct Session {
    conn: Connection,
    protocol: TlsProtocol,
    failed: bool,
    peer_closed: bool,
    local_closed: bool,
    transport_eof: bool,
    pretrust_rx: usize,
}
type HeldSession = Arc<Mutex<Option<Session>>>;
#[derive(Default)]
struct Registry {
    configs: HashMap<ConfigId, Config>,
    sessions: HashMap<SessionId, HeldSession>,
    opening: usize,
}
/// One execution-root-owned domain. A host must separately bind logical socket
/// and task owner identities; this object cannot prove runtime affinity itself.
/// Per-session methods are synchronous bounded steps, never perform socket I/O.
pub struct TlsDomain {
    registry: Mutex<Registry>,
    config_cap: usize,
    session_cap: usize,
}
// Reserve admission before releasing the registry lock. Config drop may
// happen afterward: this admitted open owns an immutable config Arc already.
// Failure or unwind releases the reservation; poison fails closed.
struct OpenReservation<'a> {
    domain: &'a TlsDomain,
    active: bool,
}
impl Drop for OpenReservation<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Ok(mut reg) = self.domain.registry.lock() {
                reg.opening -= 1;
            }
        }
    }
}
impl TlsDomain {
    pub fn new(config_cap: usize, session_cap: usize) -> TlsResult<Self> {
        if config_cap == 0
            || config_cap > HOST_CONFIG_MAX
            || session_cap == 0
            || session_cap > HOST_SESSION_MAX
        {
            return Err(TlsError::Capacity);
        }
        Ok(Self {
            registry: Mutex::new(Registry::default()),
            config_cap,
            session_cap,
        })
    }
    fn add_config(&self, config: Config) -> TlsResult<ConfigId> {
        let mut reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
        if reg.configs.len() >= self.config_cap {
            return Err(TlsError::Capacity);
        }
        let id = ConfigId(next_id()?);
        reg.configs.insert(id, config);
        Ok(id)
    }
    pub fn client_config(&self, ca: &[u8], protocol: TlsProtocol) -> TlsResult<ConfigId> {
        let config = build_explicit_client_config(ca, protocol)?;
        self.add_config(Config::Client(Arc::new(config), protocol))
    }
    pub fn server_config(
        &self,
        cert: &[u8],
        key: &[u8],
        protocol: TlsProtocol,
    ) -> TlsResult<ConfigId> {
        validate_input(cert, CONFIG_MAX)?;
        validate_input(key, CONFIG_MAX)?;
        let builder =
            ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .map_err(|_| TlsError::Internal)?;
        let mut config = builder
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(cert.to_vec())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec())),
            )
            .map_err(|_| TlsError::Invalid)?;
        if protocol != TlsProtocol::Raw {
            config.alpn_protocols = vec![protocol.bytes().to_vec()];
        }
        config.max_early_data_size = 0;
        self.add_config(Config::Server(Arc::new(config), protocol))
    }
    pub fn config_drop(&self, id: ConfigId) -> TlsResult<()> {
        let mut reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
        reg.configs.remove(&id).map(|_| ()).ok_or(TlsError::Invalid)
    }
    pub fn open(&self, id: ConfigId, name: Option<&[u8]>) -> TlsResult<SessionId> {
        let config = {
            let mut reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
            if reg.sessions.len() + reg.opening >= self.session_cap {
                return Err(TlsError::Capacity);
            }
            let config = reg.configs.get(&id).cloned().ok_or(TlsError::Invalid)?;
            reg.opening += 1;
            config
        };
        let mut reservation = OpenReservation {
            domain: self,
            active: true,
        };
        let (mut conn, protocol) = match config {
            Config::Client(config, protocol) => {
                let name = name.ok_or(TlsError::Invalid)?;
                validate_input(name, 253)?;
                let name = std::str::from_utf8(name).map_err(|_| TlsError::Invalid)?;
                let name = ServerName::try_from(name.to_owned()).map_err(|_| TlsError::Invalid)?;
                let conn = ClientConnection::new(config, name).map_err(|_| TlsError::Failed)?;
                (Connection::Client(conn), protocol)
            }
            Config::Server(config, protocol) => {
                if name.is_some() {
                    return Err(TlsError::Invalid);
                }
                let conn = ServerConnection::new(config).map_err(|_| TlsError::Failed)?;
                (Connection::Server(conn), protocol)
            }
        };
        conn.set_buffer_limit(Some(TLS_LIMIT));
        let id = SessionId(next_id()?);
        let session = Arc::new(Mutex::new(Some(Session {
            conn,
            protocol,
            failed: false,
            peer_closed: false,
            local_closed: false,
            transport_eof: false,
            pretrust_rx: 0,
        })));
        let mut reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
        reg.opening -= 1;
        reservation.active = false;
        reg.sessions.insert(id, session);
        Ok(id)
    }
    fn held(&self, id: SessionId) -> TlsResult<HeldSession> {
        self.registry
            .lock()
            .map_err(|_| TlsError::Internal)?
            .sessions
            .get(&id)
            .cloned()
            .ok_or(TlsError::Invalid)
    }
    fn session<T>(
        &self,
        id: SessionId,
        f: impl FnOnce(&mut Session) -> TlsResult<T>,
    ) -> TlsResult<T> {
        let held = self.held(id)?;
        let mut slot = held.lock().map_err(|_| TlsError::Internal)?;
        let session = slot.as_mut().ok_or(TlsError::Closed)?;
        if session.failed {
            return Err(TlsError::Failed);
        }
        f(session)
    }
    pub fn status(&self, id: SessionId) -> TlsResult<TlsStatus> {
        let held = self.held(id)?;
        let slot = held.lock().map_err(|_| TlsError::Internal)?;
        let s = slot.as_ref().ok_or(TlsError::Closed)?;
        Ok(TlsStatus {
            handshaking: s.conn.is_handshaking(),
            wants_read: s.conn.wants_read(),
            wants_write: s.conn.wants_write(),
            peer_closed: s.peer_closed,
            failed: s.failed,
        })
    }
    pub fn feed(&self, id: SessionId, data: &[u8]) -> TlsResult<TlsProgress> {
        validate_input(data, WINDOW)?;
        self.session(id, |s| {
            if s.transport_eof {
                return Err(TlsError::Closed);
            }
            let pretrust = s.conn.is_handshaking();
            // Conservative refusal before read; never exceed configured accepted
            // pretrust bytes even if the presented final window straddles it.
            if pretrust && data.len() > PRETRUST_LIMIT - s.pretrust_rx {
                return fail(s);
            }
            let mut bytes = data;
            let count = match s.conn.read_tls(&mut bytes) {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(TlsProgress::Again),
                Err(_) => return fail(s),
            };
            if pretrust {
                s.pretrust_rx += count;
            }
            match s.conn.process_new_packets() {
                Ok(state) => s.peer_closed = state.peer_has_closed(),
                Err(_) => return fail(s),
            }
            if !s.conn.is_handshaking() && s.conn.alpn_protocol() != s.protocol.negotiated() {
                return fail(s);
            }
            Ok(if count == 0 {
                TlsProgress::Again
            } else {
                TlsProgress::Count(count)
            })
        })
    }
    pub fn drain(&self, id: SessionId, data: &mut [u8]) -> TlsResult<TlsProgress> {
        validate_input(data, WINDOW)?;
        self.session(id, |s| {
            if !s.conn.wants_write() {
                return Ok(TlsProgress::Again);
            }
            let mut bytes = data;
            let result = s.conn.write_tls(&mut bytes);
            match result {
                Err(e) if e.kind() == io::ErrorKind::WriteZero => Ok(TlsProgress::Again),
                _ => io_result(s, result, false),
            }
        })
    }
    pub fn write(&self, id: SessionId, data: &[u8]) -> TlsResult<TlsProgress> {
        validate_input(data, WINDOW)?;
        self.session(id, |s| {
            if s.local_closed {
                return Err(TlsError::Closed);
            }
            if s.conn.is_handshaking() {
                return Ok(TlsProgress::Again);
            }
            let result = s.conn.writer().write(data);
            io_result(s, result, false)
        })
    }
    pub fn read(&self, id: SessionId, data: &mut [u8]) -> TlsResult<TlsProgress> {
        validate_input(data, WINDOW)?;
        self.session(id, |s| {
            if s.conn.is_handshaking() {
                return Ok(TlsProgress::Again);
            }
            let result = s.conn.reader().read(data);
            io_result(s, result, true)
        })
    }
    pub fn close_notify(&self, id: SessionId) -> TlsResult<()> {
        self.session(id, |s| {
            if s.conn.is_handshaking() {
                return Err(TlsError::Invalid);
            }
            if !s.local_closed {
                s.conn.send_close_notify();
                s.local_closed = true;
            }
            Ok(())
        })
    }
    pub fn transport_eof(&self, id: SessionId) -> TlsResult<()> {
        self.session(id, |s| {
            if s.transport_eof {
                return Ok(());
            }
            // TCP EOF alone never authenticates completion; require close_notify.
            if !s.peer_closed || s.conn.is_handshaking() {
                return fail(s);
            }
            match s.conn.read_tls(&mut io::empty()) {
                Ok(0) => {
                    s.transport_eof = true;
                    Ok(())
                }
                _ => fail(s),
            }
        })
    }
    pub fn session_drop(&self, id: SessionId) -> TlsResult<()> {
        let held = self.held(id)?;
        // Keep the map entry counted until existing work has left this slot.
        // No other path holds registry while acquiring a session lock.
        let mut slot = held.lock().map_err(|_| TlsError::Internal)?;
        if slot.is_none() {
            return Err(TlsError::Closed);
        }
        let old = slot.take();
        // Drop the record engine before returning its capacity slot.
        drop(old);
        let mut reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
        reg.sessions.remove(&id).ok_or(TlsError::Invalid)?;
        drop(reg);
        drop(slot);
        Ok(())
    }
    pub fn live(&self) -> TlsResult<usize> {
        let reg = self.registry.lock().map_err(|_| TlsError::Internal)?;
        Ok(reg.configs.len() + reg.sessions.len())
    }
}
fn validate_input(data: &[u8], limit: usize) -> TlsResult<()> {
    if data.is_empty() || data.len() > limit {
        Err(TlsError::Invalid)
    } else {
        Ok(())
    }
}
fn fail<T>(s: &mut Session) -> TlsResult<T> {
    s.failed = true;
    Err(TlsError::Failed)
}
fn io_result(s: &mut Session, r: io::Result<usize>, empty_ok: bool) -> TlsResult<TlsProgress> {
    match r {
        Ok(0) if !empty_ok => Ok(TlsProgress::Again),
        Ok(n) => Ok(TlsProgress::Count(n)),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(TlsProgress::Again),
        Err(_) => fail(s),
    }
}

// Native C ABI remains the same symbols and integer conventions, independent
// bounded singleton 8 configs/16 sessions. Host-domain consumers disable the
// native-abi Cargo default and get no exported no_mangle proof_* symbols.
#[cfg(feature = "native-abi")]
mod native_abi {
    use super::*;
    use std::sync::OnceLock;
    const ERROR: i32 = -2;
    const AGAIN: i32 = -1;
    const ESTABLISHED: i32 = 2;
    const FAILED: i32 = 16;
    fn domain() -> &'static TlsDomain {
        static DOMAIN: OnceLock<TlsDomain> = OnceLock::new();
        DOMAIN.get_or_init(|| TlsDomain::new(8, 16).expect("constant native limits"))
    }
    // C callers supply valid live ranges for one synchronous call. IDs alone do
    // not prove ownership; registry/domain membership is still checked.
    unsafe fn input<'a>(p: *const u8, n: usize, limit: usize) -> Option<&'a [u8]> {
        if p.is_null() || n == 0 || n > limit {
            None
        } else {
            Some(std::slice::from_raw_parts(p, n))
        }
    }
    unsafe fn output<'a>(p: *mut u8, n: usize) -> Option<&'a mut [u8]> {
        if p.is_null() || n == 0 || n > WINDOW {
            None
        } else {
            Some(std::slice::from_raw_parts_mut(p, n))
        }
    }
    fn legacy_progress(r: TlsResult<TlsProgress>) -> i32 {
        match r {
            Ok(TlsProgress::Again) => AGAIN,
            Ok(TlsProgress::Count(n)) => n as i32,
            Err(_) => ERROR,
        }
    }
    fn legacy_unit(r: TlsResult<()>) -> i32 {
        if r.is_ok() {
            1
        } else {
            ERROR
        }
    }
    unsafe fn client(ca: *const u8, n: usize, protocol: TlsProtocol) -> i64 {
        let Some(ca) = input(ca, n, CONFIG_MAX) else {
            return i64::from(ERROR);
        };
        domain()
            .client_config(ca, protocol)
            .map(|id| id.0)
            .unwrap_or(i64::from(ERROR))
    }
    unsafe fn server(
        cert: *const u8,
        n: usize,
        key: *const u8,
        kn: usize,
        protocol: TlsProtocol,
    ) -> i64 {
        let (Some(cert), Some(key)) = (input(cert, n, CONFIG_MAX), input(key, kn, CONFIG_MAX))
        else {
            return i64::from(ERROR);
        };
        domain()
            .server_config(cert, key, protocol)
            .map(|id| id.0)
            .unwrap_or(i64::from(ERROR))
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_client(ca: *const u8, n: usize) -> i64 {
        client(ca, n, TlsProtocol::Http1)
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_h2_client(ca: *const u8, n: usize) -> i64 {
        client(ca, n, TlsProtocol::Http2)
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_raw_client(ca: *const u8, n: usize) -> i64 {
        client(ca, n, TlsProtocol::Raw)
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_server(c: *const u8, n: usize, k: *const u8, kn: usize) -> i64 {
        server(c, n, k, kn, TlsProtocol::Http1)
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_h2_server(
        c: *const u8,
        n: usize,
        k: *const u8,
        kn: usize,
    ) -> i64 {
        server(c, n, k, kn, TlsProtocol::Http2)
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_raw_server(
        c: *const u8,
        n: usize,
        k: *const u8,
        kn: usize,
    ) -> i64 {
        server(c, n, k, kn, TlsProtocol::Raw)
    }
    #[no_mangle]
    pub extern "C" fn proof_config_drop(id: i64) -> i32 {
        legacy_unit(domain().config_drop(ConfigId(id)))
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_open(config: i64, name: *const u8, n: usize) -> i64 {
        let name = if n == 0 {
            None
        } else {
            let Some(name) = input(name, n, 253) else {
                return i64::from(ERROR);
            };
            Some(name)
        };
        domain()
            .open(ConfigId(config), name)
            .map(|id| id.0)
            .unwrap_or(i64::from(ERROR))
    }
    #[no_mangle]
    pub extern "C" fn proof_status(id: i64) -> i32 {
        let Ok(s) = domain().status(SessionId(id)) else {
            return ERROR;
        };
        if s.failed {
            return FAILED;
        }
        (if s.handshaking { 1 } else { ESTABLISHED })
            | (if s.wants_read { 4 } else { 0 })
            | (if s.wants_write { 8 } else { 0 })
            | (if s.peer_closed { 32 } else { 0 })
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_feed(id: i64, p: *const u8, n: usize) -> i32 {
        let Some(data) = input(p, n, WINDOW) else {
            return ERROR;
        };
        legacy_progress(domain().feed(SessionId(id), data))
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_drain(id: i64, p: *mut u8, n: usize) -> i32 {
        let Some(data) = output(p, n) else {
            return ERROR;
        };
        legacy_progress(domain().drain(SessionId(id), data))
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_write(id: i64, p: *const u8, n: usize) -> i32 {
        let Some(data) = input(p, n, WINDOW) else {
            return ERROR;
        };
        legacy_progress(domain().write(SessionId(id), data))
    }
    #[no_mangle]
    pub unsafe extern "C" fn proof_read(id: i64, p: *mut u8, n: usize) -> i32 {
        let Some(data) = output(p, n) else {
            return ERROR;
        };
        legacy_progress(domain().read(SessionId(id), data))
    }
    #[no_mangle]
    pub extern "C" fn proof_close_notify(id: i64) -> i32 {
        legacy_unit(domain().close_notify(SessionId(id)))
    }
    #[no_mangle]
    pub extern "C" fn proof_transport_eof(id: i64) -> i32 {
        legacy_unit(domain().transport_eof(SessionId(id)))
    }
    #[no_mangle]
    pub extern "C" fn proof_drop(id: i64) -> i32 {
        legacy_unit(domain().session_drop(SessionId(id)))
    }
    #[no_mangle]
    pub extern "C" fn proof_live() -> i32 {
        domain().live().map(|n| n as i32).unwrap_or(ERROR)
    }
}
#[cfg(feature = "native-abi")]
pub use native_abi::*;

#[cfg(test)]
mod tests {
    use super::*;
    // Synthetic trust-empty config only for ownership/capacity pre-handshake
    // tests; no authenticated peer or trust success can occur with this config.
    fn test_config(d: &TlsDomain) -> ConfigId {
        let config =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_root_certificates(RootCertStore::empty())
                .with_no_client_auth();
        d.add_config(Config::Client(Arc::new(config), TlsProtocol::Raw))
            .unwrap()
    }
    #[test]
    fn bounded_reusable_config_and_foreign_stale_ids() {
        assert!(TlsDomain::new(0, 1).is_err());
        assert!(TlsDomain::new(1, 257).is_err());
        let x = TlsDomain::new(1, 32).unwrap();
        let y = TlsDomain::new(1, 32).unwrap();
        let c = test_config(&x);
        let other = test_config(&y);
        assert_ne!(c, other);
        assert_eq!(y.open(c, Some(b"localhost")), Err(TlsError::Invalid));
        assert!(x.open(c, None).is_err()); // reservation released after bad input
        let mut sessions = Vec::new();
        for _ in 0..32 {
            sessions.push(x.open(c, Some(b"localhost")).unwrap());
        }
        assert_eq!(x.open(c, Some(b"localhost")), Err(TlsError::Capacity));
        let first = sessions[0];
        assert_eq!(y.status(first), Err(TlsError::Invalid));
        assert_eq!(x.write(first, b"no early data"), Ok(TlsProgress::Again));
        x.config_drop(c).unwrap();
        assert_eq!(x.live(), Ok(32));
        assert!(x.status(first).unwrap().handshaking);
        for id in sessions {
            x.session_drop(id).unwrap();
        }
        assert_eq!(x.live(), Ok(0));
        assert_eq!(x.status(first), Err(TlsError::Invalid));
        let new = x.open(test_config(&x), Some(b"localhost")).unwrap();
        assert_ne!(new, first);
        x.session_drop(new).unwrap();
        y.config_drop(other).unwrap();
    }
    #[test]
    fn pretrust_budget_and_plain_eof_fail_closed() {
        let d = TlsDomain::new(1, 2).unwrap();
        let c = test_config(&d);
        let a = d.open(c, Some(b"localhost")).unwrap();
        let b = d.open(c, Some(b"localhost")).unwrap();
        // Exercise the exact limit condition without an artificial oversized
        // handshake or changing any production external API.
        d.session(a, |s| {
            s.pretrust_rx = PRETRUST_LIMIT - 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(d.feed(a, &[0, 0]), Err(TlsError::Failed));
        assert!(d.status(a).unwrap().failed);
        assert_eq!(d.transport_eof(b), Err(TlsError::Failed));
        assert!(d.status(b).unwrap().failed);
        d.session_drop(a).unwrap();
        d.session_drop(b).unwrap();
        d.config_drop(c).unwrap();
        assert_eq!(d.live(), Ok(0));
    }
}
