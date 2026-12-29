// Real UDP API test via C ABI calls, same mature H3 implementation both sides.
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use wang_h3_proof::*;
const PAGE: usize = 8192;
const TOTAL: usize = 262144;
fn metadata(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut b = (fields.len() as u16).to_be_bytes().to_vec();
    for (n, v) in fields {
        b.extend_from_slice(&(n.len() as u16).to_be_bytes());
        b.extend_from_slice(&(v.len() as u16).to_be_bytes());
        b.extend_from_slice(n.as_bytes());
        b.extend_from_slice(v.as_bytes());
    }
    b
}
fn get_field(raw: &[u8], want: &str) -> String {
    let count = u16::from_be_bytes(raw[..2].try_into().unwrap()) as usize;
    let mut p = 2;
    for _ in 0..count {
        let n = u16::from_be_bytes(raw[p..p + 2].try_into().unwrap()) as usize;
        let v = u16::from_be_bytes(raw[p + 2..p + 4].try_into().unwrap()) as usize;
        p += 4;
        let k = &raw[p..p + n];
        p += n;
        let value = &raw[p..p + v];
        p += v;
        if k == want.as_bytes() {
            return std::str::from_utf8(value).unwrap().to_owned();
        }
    }
    String::new()
}
struct Event {
    kind: u8,
    code: u32,
    conn: i64,
    id: i64,
    data: Vec<u8>,
}
fn event(h: i64) -> Option<Event> {
    let mut b = vec![0u8; 16416];
    let n = unsafe { wang_h3_next_event(h, b.as_mut_ptr(), b.len() as i32) };
    if n == -1 {
        return None;
    }
    assert!(n >= 32);
    assert_eq!(&b[1..4], &[0; 3]);
    assert_eq!(&b[28..32], &[0; 4]);
    assert_eq!(
        u32::from_be_bytes(b[24..28].try_into().unwrap()) as usize,
        n as usize - 32
    );
    Some(Event {
        kind: b[0],
        code: u32::from_be_bytes(b[4..8].try_into().unwrap()),
        conn: i64::from_be_bytes(b[8..16].try_into().unwrap()),
        id: i64::from_be_bytes(b[16..24].try_into().unwrap()),
        data: b[32..n as usize].to_vec(),
    })
}
fn drive(a: i64, b: i64) {
    let x = wang_h3_drive(a, 1);
    let y = wang_h3_drive(b, 1);
    assert!(
        x >= 0 && y >= 0 && x & 4 == 0 && y & 4 == 0,
        "status {x}/{y}"
    );
}
fn listen(cert: &[u8], key: &[u8]) -> i64 {
    let addr = b"127.0.0.1:0";
    unsafe {
        wang_h3_listen(
            cert.as_ptr(),
            cert.len() as i32,
            key.as_ptr(),
            key.len() as i32,
            addr.as_ptr(),
            addr.len() as i32,
        )
    }
}
fn address(h: i64) -> String {
    let mut b = [0u8; 64];
    assert_eq!(unsafe { wang_h3_local_addr(h, b.as_mut_ptr(), 1) }, -3);
    let n = unsafe { wang_h3_local_addr(h, b.as_mut_ptr(), 64) };
    assert!(n > 0);
    std::str::from_utf8(&b[..n as usize]).unwrap().to_owned()
}
fn connect(ca: &[u8], name: &str, addr: &str) -> i64 {
    unsafe {
        wang_h3_connect(
            ca.as_ptr(),
            ca.len() as i32,
            name.as_ptr(),
            name.len() as i32,
            addr.as_ptr(),
            addr.len() as i32,
        )
    }
}
fn request(h: i64, conn: i64, authority: &str, method: &str, path: &str, end: bool) -> i64 {
    let m = metadata(&[
        (":method", method),
        (":scheme", "https"),
        (":authority", authority),
        (":path", path),
    ]);
    unsafe { wang_h3_request(h, conn, m.as_ptr(), m.len() as i32, i32::from(end)) }
}
fn response(h: i64, id: i64, end: bool) -> i32 {
    let m = metadata(&[(":status", "200")]);
    unsafe { wang_h3_response(h, id, m.as_ptr(), m.len() as i32, i32::from(end)) }
}
fn data(h: i64, id: i64, bytes: &[u8], end: bool) -> i32 {
    unsafe { wang_h3_data(h, id, bytes.as_ptr(), bytes.len() as i32, i32::from(end)) }
}
fn trailers(h: i64, id: i64, name: &str) -> i32 {
    let m = metadata(&[(name, "complete")]);
    unsafe { wang_h3_trailers(h, id, m.as_ptr(), m.len() as i32) }
}
fn pattern(at: usize) -> Vec<u8> {
    (at..at + PAGE).map(|x| (x % 251) as u8).collect()
}
fn verify(data: &[u8], at: &mut usize) {
    for x in data {
        assert!(*at < TOTAL);
        assert_eq!(*x, (*at % 251) as u8);
        *at += 1;
    }
}
fn positive(cert: &[u8], key: &[u8], ca: &[u8]) {
    let s = listen(cert, key);
    assert!(s > 0);
    let addr = address(s);
    let auth = format!("localhost:{}", addr.rsplit_once(':').unwrap().1);
    let c = connect(ca, "localhost", &addr);
    assert!(c > s);
    assert_eq!(wang_h3_drive(c, 6), -2);
    assert_eq!(wang_h3_status(-1), -2);
    assert_eq!(
        std::thread::spawn(move || wang_h3_status(s))
            .join()
            .unwrap(),
        -2
    );
    let mut sc = 0;
    let mut cc = 0;
    let until = Instant::now() + Duration::from_secs(12);
    let mut tiny = [0u8; 1];
    while Instant::now() < until && (sc == 0 || cc == 0) {
        drive(c, s);
        if let Some(e) = event(s) {
            assert_eq!(e.kind, 1);
            sc = e.conn;
        }
        if wang_h3_status(c) & 1 != 0 {
            assert_eq!(unsafe { wang_h3_next_event(c, tiny.as_mut_ptr(), 1) }, -3);
            let e = event(c).unwrap();
            assert_eq!(e.kind, 1);
            cc = e.conn;
        }
    }
    assert!(sc > 0 && cc > 0);
    let hold = request(c, cc, &auth, "POST", "/hold", false);
    let fast = request(c, cc, &auth, "GET", "/fast", true);
    assert!(hold > 0 && fast > hold);
    let mut hold_s = 0;
    let mut fast_s = 0;
    let mut upload = 0;
    let mut recv_at = 0;
    let mut consumed = 0;
    let mut response_at = 0;
    let mut got = 0;
    let mut upload_trailer = false;
    let mut server_trailer = false;
    let mut upload_end = false;
    let mut response_header = false;
    let mut response_trailer = false;
    let mut response_end = false;
    let mut fast_head = false;
    let mut fast_sent = false;
    let mut fast_done = false;
    let mut fast_got = false;
    let mut held = 0;
    while Instant::now() < until && !response_end {
        drive(c, s);
        if upload < TOTAL {
            let b = pattern(upload);
            let n = data(c, hold, &b, false);
            if n > 0 {
                assert_eq!(n, PAGE as i32);
                upload += PAGE;
            } else {
                assert_eq!(n, -1);
            }
        }
        if upload == TOTAL && !upload_trailer {
            let n = trailers(c, hold, "x-client-proof");
            if n == 1 {
                upload_trailer = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        while let Some(e) = event(s) {
            assert_eq!(e.conn, sc);
            match e.kind {
                2 => match get_field(&e.data, ":path").as_str() {
                    "/hold" => hold_s = e.id,
                    "/fast" => fast_s = e.id,
                    _ => panic!("route"),
                },
                4 => {
                    assert_eq!(e.id, hold_s);
                    verify(&e.data, &mut recv_at);
                    if !fast_done {
                        assert_eq!(held, 0);
                        held = e.data.len();
                        assert_eq!(wang_h3_consume(s, e.id, (held + 1) as i32), -2);
                    } else {
                        assert_eq!(wang_h3_consume(s, e.id, e.data.len() as i32), 1);
                        consumed += e.data.len();
                    }
                }
                5 => {
                    assert_eq!(e.id, hold_s);
                    assert_eq!(get_field(&e.data, "x-client-proof"), "complete");
                    server_trailer = true;
                }
                6 => {
                    if e.id == hold_s {
                        upload_end = true;
                    } else {
                        assert_eq!(e.id, fast_s);
                    }
                }
                _ => panic!("server event {} {}", e.kind, e.code),
            }
        }
        if fast_s > 0 && held > 0 && !fast_head {
            let n = response(s, fast_s, false);
            if n == 1 {
                fast_head = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        if fast_head && !fast_sent {
            let n = data(s, fast_s, b"fast", true);
            if n == 4 {
                fast_sent = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        if fast_done && held > 0 {
            assert_eq!(wang_h3_consume(s, hold_s, held as i32), 1);
            consumed += held;
            held = 0;
        }
        if upload_end && !response_header {
            assert!(server_trailer && recv_at == TOTAL && consumed == TOTAL);
            let n = response(s, hold_s, false);
            if n == 1 {
                response_header = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        if response_header && response_at < TOTAL {
            let n = data(s, hold_s, &pattern(response_at), false);
            if n > 0 {
                assert_eq!(n, PAGE as i32);
                response_at += PAGE;
            } else {
                assert_eq!(n, -1);
            }
        }
        if response_at == TOTAL && !response_trailer {
            let n = trailers(s, hold_s, "x-server-proof");
            if n == 1 {
                response_trailer = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        while let Some(e) = event(c) {
            assert_eq!(e.conn, cc);
            match e.kind {
                3 => {
                    assert_eq!(get_field(&e.data, ":status"), "200");
                }
                4 => {
                    if e.id == fast {
                        assert_eq!(e.data, b"fast");
                        fast_got = true;
                    } else {
                        assert_eq!(e.id, hold);
                        verify(&e.data, &mut got);
                    }
                    assert_eq!(wang_h3_consume(c, e.id, e.data.len() as i32), 1);
                }
                5 => {
                    assert_eq!(e.id, hold);
                    assert_eq!(get_field(&e.data, "x-server-proof"), "complete");
                }
                6 => {
                    if e.id == fast {
                        assert!(fast_got && held > 0 && upload < TOTAL);
                        fast_done = true;
                    } else {
                        assert_eq!(e.id, hold);
                        response_end = true;
                    }
                }
                _ => panic!("client event {} {}", e.kind, e.code),
            }
        }
    }
    assert!(response_end && fast_done && response_trailer && got == TOTAL && upload == TOTAL);
    // Cancel an accepted stream, then use the same connection.
    let reset = request(c, cc, &auth, "GET", "/reset", true);
    assert!(reset > fast);
    let mut reset_done = false;
    while Instant::now() < until && !reset_done {
        drive(c, s);
        while let Some(e) = event(s) {
            if e.kind == 2 {
                assert_eq!(get_field(&e.data, ":path"), "/reset");
                assert_eq!(wang_h3_cancel(s, e.id), 1);
                assert_eq!(wang_h3_cancel(s, e.id), -2);
            } else {
                assert!(e.kind == 6 || e.kind == 7);
            }
        }
        while let Some(e) = event(c) {
            if e.id == reset && e.kind == 7 {
                reset_done = true;
            } else {
                panic!("reset unexpected {}", e.kind);
            }
        }
    }
    assert!(reset_done);
    assert_eq!(wang_h3_consume(c, reset, 1), -2);
    let after = request(c, cc, &auth, "GET", "/after", true);
    assert!(after > reset);
    let mut after_done = false;
    let mut after_s = 0;
    let mut after_headers = false;
    let mut after_sent = false;
    let mut after_got = false;
    while Instant::now() < until && !after_done {
        drive(c, s);
        while let Some(e) = event(s) {
            if e.kind == 2 {
                assert_eq!(get_field(&e.data, ":path"), "/after");
                after_s = e.id;
            }
        }
        if after_s > 0 && !after_headers {
            let n = response(s, after_s, false);
            if n == 1 {
                after_headers = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        if after_headers && !after_sent {
            let n = data(s, after_s, b"after", true);
            if n == 5 {
                after_sent = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        while let Some(e) = event(c) {
            assert_eq!(e.id, after);
            if e.kind == 4 {
                assert_eq!(e.data, b"after");
                assert_eq!(wang_h3_consume(c, e.id, 5), 1);
                after_got = true;
            }
            if e.kind == 6 {
                after_done = true;
            }
        }
    }
    assert!(after_done && after_got);
    for _ in 0..10 {
        drive(c, s);
        while event(c).is_some() {}
        while event(s).is_some() {}
    }
    let mut cap_ids = vec![];
    for _ in 0..8 {
        let id = request(c, cc, &auth, "POST", "/cap", false);
        assert!(id > 0, "stream cap accepted {}", cap_ids.len());
        cap_ids.push(id);
    }
    assert!(cap_ids.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(request(c, cc, &auth, "POST", "/ninth", false), -1);
    let mut accepted = 0;
    let mut reset_ids = std::collections::BTreeSet::new();
    let cap_until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < cap_until && reset_ids.len() < 8 {
        drive(c, s);
        while let Some(e) = event(s) {
            if e.kind == 2 {
                assert_eq!(get_field(&e.data, ":path"), "/cap");
                accepted += 1;
                assert_eq!(wang_h3_cancel(s, e.id), 1);
            }
        }
        while let Some(e) = event(c) {
            if e.kind == 7 && cap_ids.contains(&e.id) {
                reset_ids.insert(e.id);
            }
        }
    }
    assert_eq!((accepted, reset_ids.len()), (8, 8));
    println!("H3 API eight retained streams/ninth would-block and eight cancellations PASS");
    assert_eq!(wang_h3_close_connection(c, cc), 1);
    assert_eq!(wang_h3_close_connection(c, cc), -2);
    assert_eq!(request(c, cc, &auth, "GET", "/stale", true), -2);
    assert_eq!(wang_h3_close(c), 1);
    assert_eq!(wang_h3_close(c), -2);
    assert_eq!(wang_h3_close(s), 1);
    println!("H3 C ABI actual 256KiB duplex held-credit fast, trailers, cancellation/recovery, owner/stale PASS");
    let mut endpoints = vec![];
    for _ in 0..4 {
        let e = listen(cert, key);
        assert!(e > 0);
        endpoints.push(e);
    }
    assert!(endpoints.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(listen(cert, key), -2);
    for h in endpoints {
        assert_eq!(wang_h3_close(h), 1);
    }
}
fn negative(cert: &[u8], key: &[u8], ca: &[u8], name: &str) {
    let s = listen(cert, key);
    let addr = address(s);
    let c = connect(ca, name, &addr);
    assert!(c > 0);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut failed = false;
    while Instant::now() < deadline && !failed {
        wang_h3_drive(s, 1);
        let status = wang_h3_drive(c, 1);
        while let Some(e) = event(s) {
            panic!("negative server app/connection event {}", e.kind);
        }
        while let Some(e) = event(c) {
            assert_eq!(e.kind, 9);
            failed = true;
        }
        if status & 4 != 0 {
            assert!(failed);
            break;
        }
    }
    assert!(failed);
    assert_eq!(wang_h3_close(c), 1);
    assert_eq!(wang_h3_close(s), 1);
}
fn connection_cap(cert: &[u8], key: &[u8], ca: &[u8]) {
    use quinn::crypto::rustls::QuicClientConfig;
    use rustls::pki_types::CertificateDer;
    use std::sync::{mpsc, Arc};
    let s = listen(cert, key);
    assert!(s > 0);
    let addr = address(s).parse::<std::net::SocketAddr>().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from(ca.to_vec())).unwrap();
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    let config = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls).unwrap()));
    let (tx, rx) = mpsc::channel();
    let spawn = |label: usize| {
        let config = config.clone();
        let tx = tx.clone();
        rt.spawn(async move {
            let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
            endpoint.set_default_client_config(config);
            let conn = match endpoint.connect(addr, "localhost").unwrap().await {
                Ok(c) => c,
                Err(_) => {
                    let _ = tx.send((label, false));
                    return;
                }
            };
            let Ok((mut driver, _send)) =
                h3::client::new(h3_quinn::Connection::new(conn.clone())).await
            else {
                let _ = tx.send((label, false));
                return;
            };
            let _ = tx.send((label, true));
            let _ = std::future::poll_fn(|cx| driver.poll_close(cx)).await;
        });
    };
    for n in 0..4 {
        spawn(n);
    }
    let end = Instant::now() + Duration::from_secs(5);
    let mut conns = std::collections::BTreeSet::new();
    let mut good = 0;
    while Instant::now() < end && (conns.len() < 4 || good < 4) {
        assert!(wang_h3_drive(s, 1) >= 0);
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(1)).await });
        while let Some(e) = event(s) {
            assert_eq!(e.kind, 1);
            conns.insert(e.conn);
        }
        while let Ok((_, ok)) = rx.try_recv() {
            assert!(ok);
            good += 1;
        }
    }
    assert_eq!((conns.len(), good), (4, 4));
    spawn(4);
    let until = Instant::now() + Duration::from_secs(3);
    let mut refused = false;
    while Instant::now() < until && !refused {
        wang_h3_drive(s, 1);
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(1)).await });
        assert!(event(s).is_none());
        if let Ok((n, ok)) = rx.try_recv() {
            assert_eq!(n, 4);
            assert!(!ok);
            refused = true;
        }
    }
    assert!(refused);
    assert_eq!(wang_h3_close(s), 1);
    drop(rt);
    println!("H3 API four authenticated connections / fifth refused PASS");
}
fn drain(cert: &[u8], key: &[u8], ca: &[u8]) {
    let s = listen(cert, key);
    let addr = address(s);
    let auth = format!("localhost:{}", addr.rsplit_once(':').unwrap().1);
    let c = connect(ca, "localhost", &addr);
    assert!(s > 0 && c > s);
    let until = Instant::now() + Duration::from_secs(8);
    let (mut sc, mut cc) = (0, 0);
    while Instant::now() < until && (sc == 0 || cc == 0) {
        drive(s, c);
        while let Some(e) = event(s) {
            assert_eq!(e.kind, 1);
            sc = e.conn;
        }
        while let Some(e) = event(c) {
            assert_eq!(e.kind, 1);
            cc = e.conn;
        }
    }
    assert!(sc > 0 && cc > 0);
    let active = request(c, cc, &auth, "GET", "/active", true);
    assert!(active > 0);
    let mut active_s = 0;
    while Instant::now() < until && active_s == 0 {
        drive(s, c);
        while let Some(e) = event(s) {
            if e.kind == 2 {
                active_s = e.id;
                assert_eq!(get_field(&e.data, ":path"), "/active");
            }
        }
    }
    assert!(active_s > 0);
    assert_eq!(wang_h3_begin_drain(c), -2);
    assert_eq!(wang_h3_begin_drain(s), 1);
    assert_eq!(wang_h3_begin_drain(s), 1);
    assert!(wang_h3_status(s) & 16 != 0);
    for _ in 0..20 {
        drive(s, c);
        while let Some(e) = event(s) {
            assert_ne!(e.kind, 2);
        }
    }
    let denied = request(c, cc, &auth, "GET", "/must-not", true);
    let late = connect(ca, "localhost", &addr);
    assert!(late > 0);
    let mut late_failed = false;
    let mut denied_done = denied < 0;
    let mut received = 0;
    let mut sent = 0;
    let mut header = false;
    let mut end = false;
    let mut trailer_sent = false;
    let mut trailer_seen = false;
    while Instant::now() < until && !(end && late_failed && denied_done) {
        drive(s, c);
        let late_status = wang_h3_drive(late, 1);
        while let Some(e) = event(late) {
            assert_eq!(e.kind, 9);
            late_failed = true;
        }
        if late_status & 4 != 0 {
            assert!(late_failed);
        }
        while let Some(e) = event(s) {
            assert_ne!(e.kind, 2, "admitted after drain");
        }
        if !header {
            let n = response(s, active_s, false);
            if n == 1 {
                header = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        if header && sent < 32768 {
            let n = data(s, active_s, &pattern(sent), false);
            if n > 0 {
                sent += n as usize;
            } else {
                assert_eq!(n, -1);
            }
        }
        if sent == 32768 && !trailer_sent {
            let n = trailers(s, active_s, "x-drain-proof");
            if n == 1 {
                trailer_sent = true;
            } else {
                assert_eq!(n, -1);
            }
        }
        while let Some(e) = event(c) {
            if e.id == denied && denied > 0 {
                assert_eq!(e.kind, 7);
                denied_done = true;
                continue;
            }
            assert_eq!(e.id, active);
            if e.kind == 4 {
                verify(&e.data, &mut received);
                assert_eq!(wang_h3_consume(c, e.id, e.data.len() as i32), 1);
            }
            if e.kind == 5 {
                assert_eq!(get_field(&e.data, "x-drain-proof"), "complete");
                trailer_seen = true;
            }
            if e.kind == 6 {
                end = true;
            }
        }
    }
    assert!(end && late_failed && denied_done && trailer_seen && received == 32768 && trailer_sent);
    assert_eq!(wang_h3_close(late), 1);
    assert_eq!(wang_h3_close_connection(c, cc), 1);
    assert_eq!(wang_h3_close(c), 1);
    let mut closed = false;
    while Instant::now() < until && !closed {
        wang_h3_drive(s, 1);
        while let Some(e) = event(s) {
            if e.kind == 8 {
                closed = true;
            }
        }
    }
    assert!(closed);
    assert_eq!(wang_h3_close(s), 1);
    println!("H3 begin drain rejects new conns/streams, mature GOAWAY, active 32KiB/trailer and cooperative peer close PASS");
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 2);
    let d = Path::new(&args[1]);
    let cert = fs::read(d.join("server.der")).unwrap();
    let key = fs::read(d.join("server-key.der")).unwrap();
    let ca = fs::read(d.join("ca.der")).unwrap();
    let wrong = fs::read(d.join("untrusted.der")).unwrap();
    positive(&cert, &key, &ca);
    connection_cap(&cert, &key, &ca);
    drain(&cert, &key, &ca);
    negative(&cert, &key, &wrong, "localhost");
    negative(&cert, &key, &ca, "wrong.invalid");
    println!("H3 API endpoint cap and CA/name negatives PASS");
}
