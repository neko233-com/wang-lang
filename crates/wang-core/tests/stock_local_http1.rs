//! Exact small synthetic loopback peer tests; no external endpoints or keys on disk.
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose};
use rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig, ServerConnection, StreamOwned};
use serde_json::Value;
use wang_http_client_runtime::{HttpRequest, Proto};
use wang_http_client_runtime::stock_local_http1::{LocalRoute, ResultDomain, ResultId, StartError};

fn authority() -> (rcgen::Certificate, KeyPair) {
    let mut p = CertificateParams::default();
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let key = KeyPair::generate().unwrap();
    (p.self_signed(&key).unwrap(), key)
}
fn tls_identity() -> (Vec<u8>, Arc<ServerConfig>) {
    let (ca, signer) = authority();
    let mut server = CertificateParams::new(vec!["localhost".into()]).unwrap();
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
fn request(scheme: &str, name: &str, endpoint: SocketAddrV4) -> HttpRequest {
    let mut req=HttpRequest::get(format!("{scheme}://{name}:{}/binary",endpoint.port()));
    req.proto=Proto::Http11;req.max_response_bytes=1024;req.timeout=Duration::from_secs(2);req
}
fn json(domain: &ResultDomain, id: ResultId) -> Value {
    let mut bytes=vec![0;domain.size(id).unwrap()];
    assert!(domain.copy(id,0,&mut bytes));serde_json::from_slice(&bytes).unwrap()
}
fn success(value: &Value) {
    assert_eq!(value["Ok"],true);assert_eq!(value["Status"],200);assert_eq!(value["Version"],"HTTP/1.1");
    assert_eq!(value["Headers"]["x-trace"],"yes");assert_eq!(value["Error"],"");
    assert_eq!(value["Body"].as_str().unwrap(),String::from_utf8_lossy(&[0,255,128,195]));
}
#[test]
fn tls_explicit_root_exact_one_dispatch_and_owned_result() {
    let (ca,config)=tls_identity();let (listener,ep)=listener();
    let peer=thread::spawn(move || {
        let conn=accept_until(&listener,Duration::from_secs(3)).expect("one local peer");
        let mut tls=StreamOwned::new(ServerConnection::new(config).unwrap(),conn);
        while tls.conn.is_handshaking() { tls.conn.complete_io(&mut tls.sock).unwrap(); }
        assert_eq!(tls.conn.alpn_protocol(),Some(b"http/1.1".as_slice()));
        checked_request(&mut tls,true);tls.conn.send_close_notify();let _=tls.flush();drop(tls);
        assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
    });
    let mut req=request("https","localhost",ep);req.method="POST".into();req.body=Some(vec![0,255,128,127]);
    let mut owner=ResultDomain::new().unwrap();let mut other=ResultDomain::new().unwrap();
    let route=||LocalRoute::Tls{endpoint:ep,trusted_name:"localhost",ca_der:&ca};
    let id=owner.start_local(&req,route()).unwrap();success(&json(&owner,id));
    assert_eq!(owner.start_local(&req,route()),Err(StartError::Busy));
    assert_eq!(other.size(id),None);assert!(!other.retire(id));
    let mut guard=[0xA5;4];assert!(!owner.copy(id,usize::MAX,&mut guard));assert_eq!(guard,[0xA5;4]);
    assert!(!owner.copy(id,owner.size(id).unwrap(),&mut guard));assert_eq!(guard,[0xA5;4]);
    let mut full=vec![0;owner.size(id).unwrap()];let (a,b)=full.split_at_mut(3);
    assert!(owner.copy(id,0,a));assert!(owner.copy(id,3,b));assert_eq!(serde_json::from_slice::<Value>(&full).unwrap(),json(&owner,id));
    assert!(owner.retire(id));assert_eq!(owner.size(id),None);assert!(!owner.retire(id));assert!(!owner.copy(id,0,&mut guard));assert_eq!(guard,[0xA5;4]);
    peer.join().unwrap();
}
#[test]
fn tls_wrong_root_and_name_never_dispatch_application_data() {
    let (ca,config)=tls_identity();let (wrong,_)=authority();let wrong=wrong.der().to_vec();
    let mut owner=ResultDomain::new().unwrap();
    for (name,root) in [("localhost",wrong.as_slice()),("wrong.example.test",ca.as_slice())] {
        let (listener,ep)=listener();let config=config.clone();
        let peer=thread::spawn(move || {
            let mut conn=accept_until(&listener,Duration::from_secs(3)).expect("one local TLS attempt");
            let mut tls=ServerConnection::new(config).unwrap();
            let deadline=Instant::now()+Duration::from_secs(3);
            loop {
                assert!(Instant::now()<deadline, "TLS refusal deadline");
                if !tls.is_handshaking(){panic!("unexpected authenticated handshake");}
                match tls.complete_io(&mut conn) { Err(_) => break, Ok((0,0)) => panic!("TLS handshake stalled"), Ok(_) => {} }
            }
            assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
        });
        let req=request("https",name,ep);
        let id=owner.start_local(&req,LocalRoute::Tls{endpoint:ep,trusted_name:name,ca_der:root}).unwrap();
        let v=json(&owner,id);assert_eq!(v["Ok"],false);assert_eq!(v["Status"],0);assert!(v["Version"].is_null());
        assert_eq!(v["Body"],"");assert_eq!(v["Error"],"local HTTP transport failed");
        assert!(owner.retire(id));peer.join().unwrap();
    }
}
#[test]
fn local_plain_admission_and_stale_result() {
    let (listener,ep)=listener();let mut owner=ResultDomain::new().unwrap();
    let mut req=request("http","127.0.0.1",ep);
    let plain=||LocalRoute::Plain{endpoint:ep};
    req.proto=Proto::Auto;assert_eq!(owner.start_local(&req,plain()),Err(StartError::Unsupported));
    req.proto=Proto::Http3;assert_eq!(owner.start_local(&req,plain()),Err(StartError::Unsupported));
    req.proto=Proto::Http11;req.max_response_bytes=4*1024*1024+1;
    assert_eq!(owner.start_local(&req,plain()),Err(StartError::Invalid));
    req.max_response_bytes=1024;req.headers.push(("Host".into(),"ignored".into()));
    assert_eq!(owner.start_local(&req,plain()),Err(StartError::Unsupported));req.headers.clear();
    let mut bad=request("https","127.0.0.2",ep);
    assert_eq!(owner.start_local(&bad,LocalRoute::Tls{endpoint:ep,trusted_name:"127.0.0.2",ca_der:&[1]}),Err(StartError::Invalid));
    bad.url="https://localhost:1/".into();assert_eq!(owner.start_local(&bad,LocalRoute::Tls{endpoint:ep,trusted_name:"localhost",ca_der:&[1]}),Err(StartError::Invalid));
    bad.url=format!("https://unknown.example.test:{}/binary",ep.port());
    assert_eq!(owner.start_local(&bad,LocalRoute::Tls{endpoint:ep,trusted_name:"localhost",ca_der:&[1]}),Err(StartError::Invalid));
    assert!(accept_until(&listener,Duration::from_millis(120)).is_none());
    let peer=thread::spawn(move || {
        for _ in 0..3 { let mut conn=accept_until(&listener,Duration::from_secs(3)).unwrap();checked_request(&mut conn,false); }
        assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
    });
    let first=owner.start_local(&req,plain()).unwrap();success(&json(&owner,first));assert!(owner.retire(first));
    let second=owner.start_local(&req,plain()).unwrap();assert_ne!(first,second);assert_eq!(owner.size(first),None);assert!(!owner.retire(first));
    success(&json(&owner,second));assert!(owner.retire(second));
    req.max_response_bytes=3;
    let third=owner.start_local(&req,plain()).unwrap();let v=json(&owner,third);
    assert_eq!(v["Ok"],false);assert_eq!(v["Error"],"response exceeds maxResponseBytes");assert_eq!(v["Body"],"");assert!(owner.retire(third));peer.join().unwrap();
}

#[test]
fn local_redirect_refuses_before_second_request() {
    let (listener,ep)=listener();
    let peer=thread::spawn(move || {
        let mut conn=accept_until(&listener,Duration::from_secs(3)).unwrap();
        let mut head=Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut b=[0;1];conn.read_exact(&mut b).unwrap();head.push(b[0]);assert!(head.len()<=4096);
        }
        let response=format!("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{}/binary\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",ep.port());
        conn.write_all(response.as_bytes()).unwrap();drop(conn);
        assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
    });
    let req=request("http","127.0.0.1",ep);let mut owner=ResultDomain::new().unwrap();
    let id=owner.start_local(&req,LocalRoute::Plain{endpoint:ep}).unwrap();
    let v=json(&owner,id);assert_eq!(v["Ok"],false);assert_eq!(v["Error"],"unsupported redirect response");
    assert!(owner.retire(id));peer.join().unwrap();
}

#[test]
fn local_non_utf8_response_header_uses_raw_byte_budget() {
    let mut owner=ResultDomain::new().unwrap();
    for oversized in [false,true] {
        let (listener,ep)=listener();
        let peer=thread::spawn(move || {
            let mut conn=accept_until(&listener,Duration::from_secs(3)).unwrap();
            let mut head=Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                let mut b=[0;1];conn.read_exact(&mut b).unwrap();head.push(b[0]);assert!(head.len()<=4096);
            }
            let mut wire=b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n".to_vec();
            if oversized {
                // Eight small raw obs-text fields total 65536 value bytes,
                // before the names and ordinary response framing headers.
                for i in 0..8 {
                    wire.extend_from_slice(format!("X-Obs-{i}: ").as_bytes());wire.extend_from_slice(&[0x80;8192]);wire.extend_from_slice(b"\r\n");
                }
            } else { wire.extend_from_slice(b"X-Obs-0: \x80\r\n"); }
            wire.extend_from_slice(b"\r\n");conn.write_all(&wire).unwrap();drop(conn);
            assert!(accept_until(&listener,Duration::from_millis(250)).is_none());
        });
        let req=request("http","127.0.0.1",ep);
        let id=owner.start_local(&req,LocalRoute::Plain{endpoint:ep}).unwrap();
        let v=json(&owner,id);
        if oversized {
            assert_eq!(v["Ok"],false);assert_eq!(v["Error"],"response header limit");assert_eq!(v["Body"],"");
        } else {
            assert_eq!(v["Ok"],true);assert_eq!(v["Headers"]["x-obs-0"],"");
        }
        assert!(owner.retire(id));peer.join().unwrap();
    }
}
