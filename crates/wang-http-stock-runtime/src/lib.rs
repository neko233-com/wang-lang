//! Private typed local HTTPS provider boundary for a maintainer-only native
//! profile. No public language opcode or current secure-provider ABI change.
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering}},
    thread::{self, ThreadId},
    time::Duration,
};
use wang_http_client_runtime::{HttpRequest, Proto, stock_local_http1::{LocalRoute, ResultDomain, ResultId}};
const SLOTS: usize = 8;
const URL_LIMIT: usize = 2048;
const DER_LIMIT: usize = 16384;
const RESULT_LIMIT: usize = 6 * (4 * 1024 * 1024 + 64 * 1024) + 8192;
const INVALID_SIZE: u64 = u64::MAX;
enum Slot {
    Empty,
    Running { token: u64, thread: ThreadId },
    Done { token: u64, thread: ThreadId, domain: ResultDomain, id: ResultId },
}
fn slots() -> &'static Mutex<[Slot; SLOTS]> {
    static S: OnceLock<Mutex<[Slot; SLOTS]>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(std::array::from_fn(|_| Slot::Empty)))
}
fn token() -> Option<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1)).ok()
}
struct Reservation { index: usize, token: u64, thread: ThreadId, published: bool }
impl Reservation {
    fn reserve() -> Option<Self> {
        let mut rows = slots().lock().ok()?;
        let index = rows.iter().position(|r| matches!(r, Slot::Empty))?;
        let token = token()?;
        let thread = thread::current().id();
        rows[index] = Slot::Running { token, thread };
        Some(Self { index, token, thread, published: false })
    }
    fn publish(mut self, domain: ResultDomain, id: ResultId) -> Option<u64> {
        let size = domain.size(id)?;
        if size == 0 || size > RESULT_LIMIT { return None; }
        {
            let mut rows = slots().lock().ok()?;
            if !matches!(&rows[self.index], Slot::Running { token, thread }
                if *token == self.token && *thread == self.thread) { return None; }
            rows[self.index] = Slot::Done { token: self.token, thread: self.thread, domain, id };
        }
        self.published = true;
        Some(self.token)
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        if self.published { return; }
        if let Ok(mut rows) = slots().lock() {
            if matches!(&rows[self.index], Slot::Running { token, thread }
                if *token == self.token && *thread == self.thread) { rows[self.index] = Slot::Empty; }
        }
    }
}
fn begin(url: &[u8], port: u16, ca: &[u8], timeout_ms: u32, limit: u32) -> Option<u64> {
    if url.is_empty() || url.len() > URL_LIMIT || port == 0 || ca.len() > DER_LIMIT ||
        timeout_ms == 0 || timeout_ms > 60000 || limit == 0 || limit > 4 * 1024 * 1024 { return None; }
    let source = std::str::from_utf8(url).ok()?;
    let endpoint = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let mut request = HttpRequest::get(source);
    request.proto = Proto::Http11;
    request.timeout = Duration::from_millis(u64::from(timeout_ms));
    request.max_response_bytes = limit as usize;
    let route = if ca.is_empty() {
        LocalRoute::Plain { endpoint }
    } else {
        LocalRoute::Tls { endpoint, trusted_name: "127.0.0.1", ca_der: ca }
    };
    let reservation = Reservation::reserve()?;
    let mut domain = ResultDomain::new().ok()?;
    // No global registry lock while synchronously dispatching. Exactly one call.
    let id = domain.start_local(&request, route).ok()?;
    reservation.publish(domain, id)
}
fn size(token: u64) -> Option<usize> {
    if token == 0 { return None; }
    let owner = thread::current().id();
    let rows = slots().lock().ok()?;
    rows.iter().find_map(|row| match row {
        Slot::Done { token: t, thread, domain, id } if *t == token && *thread == owner => domain.size(*id),
        _ => None,
    })
}
fn copy(token: u64, offset: usize, out: &mut [u8]) -> bool {
    if token == 0 || out.len() > RESULT_LIMIT { return false; }
    let owner = thread::current().id();
    let Ok(rows) = slots().lock() else { return false; };
    rows.iter().any(|row| match row {
        Slot::Done { token: t, thread, domain, id } if *t == token && *thread == owner => domain.copy(*id, offset, out),
        _ => false,
    })
}
fn drop_result(token: u64) -> bool {
    let owner = thread::current().id();
    let Ok(mut rows) = slots().lock() else { return false; };
    let Some(index) = rows.iter().position(|row| matches!(row,
        Slot::Done { token: t, thread, .. } if *t == token && *thread == owner)) else { return false; };
    rows[index] = Slot::Empty;
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn wang_http_provider_version_v1() -> u32 { 1 }
// Safety: trusted private C shim passes valid owned readable byte views for
// the entire call. Null is permitted only for an empty optional DER view.
// These functions never expose Rust pointers or a Rust allocator to Wang.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wang_http_begin_v1(url: *const u8, url_len: u64, port: u16,
    ca: *const u8, ca_len: u64, timeout_ms: u32, limit: u32) -> u64 {
    let (Ok(n), Ok(c)) = (usize::try_from(url_len), usize::try_from(ca_len)) else { return 0; };
    if n == 0 || n > URL_LIMIT || url.is_null() || c > DER_LIMIT || (c != 0 && ca.is_null()) ||
        (url as usize).checked_add(n).is_none() || (c != 0 && (ca as usize).checked_add(c).is_none()) { return 0; }
    let u = unsafe { std::slice::from_raw_parts(url, n) };
    let d = if c == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(ca, c) } };
    std::panic::catch_unwind(|| begin(u, port, d, timeout_ms, limit)).ok().flatten().unwrap_or(0)
}
#[unsafe(no_mangle)]
pub extern "C" fn wang_http_result_size_v1(token: u64) -> u64 {
    size(token).map(|n| n as u64).unwrap_or(INVALID_SIZE)
}
// Safety: nonempty output is valid writable private-owned storage, not
// aliased to any registry or input. Invalid size/offset/token never writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wang_http_result_copy_v1(token: u64, offset: u64,
    out: *mut u8, out_len: u64) -> u32 {
    let (Ok(off), Ok(n)) = (usize::try_from(offset), usize::try_from(out_len)) else { return 0; };
    if n > RESULT_LIMIT || (n != 0 && (out.is_null() || (out as usize).checked_add(n).is_none())) { return 0; }
    if n == 0 { return u32::from(copy(token, off, &mut [])); }
    let output = unsafe { std::slice::from_raw_parts_mut(out, n) };
    u32::from(copy(token, off, output))
}
#[unsafe(no_mangle)]
pub extern "C" fn wang_http_result_drop_v1(token: u64) -> u32 { u32::from(drop_result(token)) }

#[cfg(test)]
mod tests {
use super::*;
use std::{ io::{Read, Write}, net::{TcpListener, TcpStream}, sync::Arc, time::Instant };
use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose};
use rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig, ServerConnection, StreamOwned};
fn authority() -> (rcgen::Certificate, KeyPair) {
    let mut p = CertificateParams::default();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate().unwrap();
    (p.self_signed(&key).unwrap(), key)
}
fn tls_identity() -> (Vec<u8>, Arc<ServerConfig>) {
    let (ca, signer) = authority();
    let mut server = CertificateParams::new(vec!["127.0.0.1".into()]).unwrap();
    server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    server.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    let key = KeyPair::generate().unwrap();
    let leaf = server.signed_by(&key, &ca, &signer).unwrap();
    let mut config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13]).unwrap()
        .with_no_client_auth().with_single_cert(vec![leaf.der().clone()],
            PrivatePkcs8KeyDer::from(key.serialize_der()).into()).unwrap();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    (ca.der().to_vec(), Arc::new(config))
}
fn listener() -> (TcpListener, SocketAddrV4) {
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    socket.set_nonblocking(true).unwrap();
    let std::net::SocketAddr::V4(endpoint) = socket.local_addr().unwrap() else { panic!("IPv4"); };
    (socket, endpoint)
}
fn accept_until(listener: &TcpListener, duration: Duration) -> Option<TcpStream> {
    let deadline = Instant::now()+duration;
    loop {
        match listener.accept() {
            Ok((conn,_)) => { conn.set_nonblocking(false).unwrap();conn.set_read_timeout(Some(Duration::from_secs(2))).unwrap();conn.set_write_timeout(Some(Duration::from_secs(2))).unwrap();return Some(conn); }
            Err(e) if e.kind()==std::io::ErrorKind::WouldBlock => { if Instant::now()>=deadline{return None;} thread::sleep(Duration::from_millis(5)); }
            Err(e) => panic!("accept: {e}"),
        }
    }
}
fn checked_request(stream: &mut (impl Read+Write), post: bool) {
    let mut head=Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte=[0u8;1];stream.read_exact(&mut byte).unwrap();head.push(byte[0]);assert!(head.len()<=4096);
    }
    let header=String::from_utf8(head).unwrap().to_ascii_lowercase();
    if post {
        assert!(header.starts_with("post /binary http/1.1\r\n"));
        assert!(header.contains("\r\ncontent-length: 4\r\n"));
        let mut body=[0;4];stream.read_exact(&mut body).unwrap();assert_eq!(body,[0,255,128,127]);
    } else { assert!(header.starts_with("get /binary http/1.1\r\n")); }
    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nX-Trace: yes\r\nConnection: close\r\n\r\n").unwrap();
    stream.write_all(&[0,255,128,195]).unwrap();stream.flush().unwrap();
}

#[test]
fn bounded_slots_rollback_and_never_reuse() {
    let rows: Vec<_> = (0..SLOTS).map(|_| Reservation::reserve().unwrap()).collect();
    assert!(Reservation::reserve().is_none());
    let ids: Vec<_> = rows.iter().map(|r|r.token).collect();
    assert!(ids.windows(2).all(|w|w[0]<w[1]));
    drop(rows);
    let next=Reservation::reserve().unwrap();
    assert!(next.token>*ids.last().unwrap());
    assert!(size(next.token).is_none());
    assert!(!drop_result(next.token));
    drop(next);
    let all: Vec<_>=(0..SLOTS).map(|_| Reservation::reserve().unwrap()).collect();
    drop(all);
}
#[test]
fn typed_local_tls_single_dispatch_copy_retire() {
    let (ca,config)=tls_identity(); let (listener,ep)=listener();
    let peer=thread::spawn(move || {
        let conn=accept_until(&listener,Duration::from_secs(3)).expect("one local peer");
        let mut tls=StreamOwned::new(ServerConnection::new(config).unwrap(),conn);
        while tls.conn.is_handshaking() { tls.conn.complete_io(&mut tls.sock).unwrap(); }
        assert_eq!(tls.conn.alpn_protocol(),Some(b"http/1.1".as_slice()));
        checked_request(&mut tls,false);tls.conn.send_close_notify();let _=tls.flush();drop(tls);
        assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
    });
    let url=format!("https://127.0.0.1:{}/binary",ep.port());
    let n=unsafe { wang_http_begin_v1(url.as_ptr(),url.len() as u64,ep.port(),ca.as_ptr(),ca.len() as u64,2000,1024) };
    assert_ne!(n,0);
    let count=wang_http_result_size_v1(n); assert!(count>0 && count<4096);
    assert_eq!(thread::spawn(move || (wang_http_result_size_v1(n),wang_http_result_drop_v1(n))).join().unwrap(),(INVALID_SIZE,0));
    let mut guard=[0xA5;4];
    assert_eq!(unsafe{wang_http_result_copy_v1(n,count,guard.as_mut_ptr(),4)},0);
    assert_eq!(guard,[0xA5;4]);
    let mut bytes=vec![0;count as usize];
    assert_eq!(unsafe{wang_http_result_copy_v1(n,0,bytes.as_mut_ptr(),count)},1);
    let v:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["Ok"],true);assert_eq!(v["Status"],200);assert_eq!(v["Version"],"HTTP/1.1");
    assert_eq!(v["Headers"]["x-trace"],"yes");assert_eq!(v["Body"].as_str().unwrap(),String::from_utf8_lossy(&[0,255,128,195]));
    assert_eq!(wang_http_result_size_v1(n),count);
    assert_eq!(wang_http_result_drop_v1(n),1);
    assert_eq!(wang_http_result_size_v1(n),INVALID_SIZE);
    assert_eq!(wang_http_result_drop_v1(n),0);
    assert_eq!(unsafe{wang_http_result_copy_v1(n,0,guard.as_mut_ptr(),4)},0);assert_eq!(guard,[0xA5;4]);
    peer.join().unwrap();
}
#[test]
fn invalid_typed_admission_does_not_dispatch() {
    let (listener,ep)=listener();
    let bad=format!("https://127.0.0.1:{}/binary",ep.port());
    assert_eq!(unsafe{wang_http_begin_v1(bad.as_ptr(),bad.len() as u64,ep.port(),std::ptr::null(),0,1000,1024)},0);
    let wrong=format!("http://localhost:{}/binary",ep.port());
    assert_eq!(unsafe{wang_http_begin_v1(wrong.as_ptr(),wrong.len() as u64,ep.port(),std::ptr::null(),0,1000,1024)},0);
    assert_eq!(unsafe{wang_http_begin_v1(std::ptr::null(),1,ep.port(),std::ptr::null(),0,1000,1024)},0);
    assert_eq!(unsafe{wang_http_begin_v1(wrong.as_ptr(),u64::MAX,ep.port(),std::ptr::null(),0,1000,1024)},0);
    assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
}
}
