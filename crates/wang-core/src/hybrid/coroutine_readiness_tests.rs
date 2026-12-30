use std::{io::{Read,Write},net::{TcpListener,TcpStream},thread,time::Duration};
use super::*;
use crate::{driver::build_sources,hybrid::{build::build_lib2_project,container::Lib2Image,vm::HybridRegistry}};
fn accept(listener:&TcpListener)->TcpStream{
    let end=Instant::now()+Duration::from_secs(12);
    loop{
        match listener.accept(){
            Ok((socket,_))=>{socket.set_nonblocking(false).unwrap();socket.set_read_timeout(Some(Duration::from_secs(12))).unwrap();socket.set_write_timeout(Some(Duration::from_secs(12))).unwrap();return socket;},
            Err(error) if error.kind()==std::io::ErrorKind::WouldBlock=>{assert!(Instant::now()<end,"peer accept deadline");thread::sleep(Duration::from_millis(1));},
            Err(error)=>panic!("peer accept: {error}")
        }
    }
}
#[test]
fn exact_wbc_readiness_real_peer_128_requests_before_any_response(){
    let listener=TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address=listener.local_addr().unwrap();
    let source=include_str!("../../../../tests/fixtures/CheckedTcpReadinessPeer.wang").replace("__PEER_PORT__",&address.port().to_string());
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let (_,bytes,report)=build_lib2_project(project,"tcp-readiness").unwrap();
    assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
    let original=Lib2Image::decode(&bytes).unwrap();
    let mut missing=original.clone();missing.required_capabilities.retain(|c|c!="Net");
    assert!(missing.encode().is_err()||Lib2Image::decode(&missing.encode().unwrap()).is_err());
    let peer=thread::spawn(move ||{
        let mut control=accept(&listener);
        let mut sockets=Vec::new();
        for _ in 0..128{
            let mut socket=accept(&listener);let mut byte=[0];socket.read_exact(&mut byte).unwrap();assert_eq!(byte,[65]);sockets.push(socket);
        }
        let mut byte=[0];control.read_exact(&mut byte).unwrap();assert_eq!(byte,[65]);
        // The independent peer sends nothing until every real request and
        // every readiness admission is reported by the guest coordinator.
        thread::sleep(Duration::from_millis(100));
        for socket in &mut sockets{socket.write_all(b"Z").unwrap();}
        sockets.len()
    });
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".RunPeer")).unwrap();
    let before=wbc_suspension_count();
    let result=registry.call_export(&name,&[Value::I32(128)]);
    assert_eq!(result.unwrap(),Value::I64(128));
    assert_eq!(peer.join().unwrap(),128);
    assert_eq!(readiness::peak(),128);
    assert!(wbc_suspension_count()-before>=128);
    assert_eq!(readiness::live(),0);
    let workers=worker_ids().lock().unwrap().len();let peak=PEAK_WORKERS.load(Ordering::SeqCst);
    assert!((1..=WORKERS).contains(&workers));assert!((1..=WORKERS).contains(&peak));
    eprintln!("real peer admitted128 requests; peak128 armed sockets; at least128 actual WBC suspensions, zero live registrations; actual worker IDs={workers}, peak active={peak}");
}

fn settle(id:u64)->(WbcTaskState,Option<Value>){
    let end=Instant::now()+Duration::from_secs(4);
    loop {
        {let table=wbc_task_table().lock().unwrap();let task=table.get(&id).unwrap();if task.state!=WbcTaskState::Pending{return (task.state,task.result);}}
        assert!(Instant::now()<end,"readiness did not settle");
        thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn exact_readiness_timeout_cancel_close_duplicate_foreign_and_stale(){
    let _scope=resource::TransferScope::enter();
    let listener=TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address=listener.local_addr().unwrap().to_string();
    let owner=Arc::new(Mutex::new(crate::net::NetRegistry::new()));
    let foreign=Arc::new(Mutex::new(crate::net::NetRegistry::new()));
    let id=owner.lock().unwrap().tcp_connect(&address).unwrap();
    let mut peer=accept(&listener);
    let other=foreign.lock().unwrap().tcp_connect(&address).unwrap();
    let owner_domain=owner.lock().unwrap().socket_domain();let foreign_domain=foreign.lock().unwrap().socket_domain();
    let _other_peer=accept(&listener);
    assert_ne!(id,other,"registry generation must disjoint handles");
    let tokenid=next_task_id().unwrap();
    wbc_cancel_table().lock().unwrap().insert(tokenid,crate::value::CancellationState::new());
    let token=Value::Ref(resource::publish(WBC_CANCEL_HANDLE_BASE|tokenid));
    let _token_pin=resource::claim(token).unwrap();
    assert!(create_socket_readiness(&owner_domain,id,1,monotonic_ms()+1000,token).is_err(),"blocking handle");
    owner.lock().unwrap().tcp_nonblocking(id,true).unwrap();
    foreign.lock().unwrap().tcp_nonblocking(other,true).unwrap();
    assert!(create_socket_readiness(&foreign_domain,id,1,monotonic_ms()+1000,token).is_err(),"foreign handle");
    assert!(create_socket_readiness(&owner_domain,id,0,monotonic_ms()+1000,token).is_err(),"invalid interest");
    assert!(create_socket_readiness(&owner_domain,id,1,monotonic_ms()+1000,Value::Ref(0)).is_err(),"forged null token");
    let first=create_socket_readiness(&owner_domain,id,1,monotonic_ms()+1000,token).unwrap();
    let first_id=wbc_task_id(first).unwrap();let _first_pin=resource::claim(first).unwrap();
    assert!(create_socket_readiness(&owner_domain,id,1,monotonic_ms()+1000,token).is_err(),"duplicate registration");
    assert!(owner.lock().unwrap().tcp_nonblocking(id,false).is_err(),"cannot turn armed socket into blocking");
    peer.write_all(b"Z").unwrap();
    let (state,result)=settle(first_id);assert_eq!(state,WbcTaskState::Completed);
    assert!(matches!(result,Some(Value::I32(mask)) if mask&1!=0));
    let mut byte=[0];assert_eq!(owner.lock().unwrap().tcp_recv_into(id,&mut byte).unwrap(),1);assert_eq!(byte,[90]);
    let timed=create_socket_readiness(&owner_domain,id,1,monotonic_ms()+35,token).unwrap();let timed_id=wbc_task_id(timed).unwrap();let _timed_pin=resource::claim(timed).unwrap();
    assert_eq!(settle(timed_id),(WbcTaskState::Completed,Some(Value::I32(0))));
    let cancel_id=next_task_id().unwrap();
    wbc_cancel_table().lock().unwrap().insert(cancel_id,crate::value::CancellationState::with_timeout(35));
    let cancel=Value::Ref(resource::publish(WBC_CANCEL_HANDLE_BASE|cancel_id));let _cancel_pin=resource::claim(cancel).unwrap();
    let pending=create_socket_readiness(&owner_domain,id,1,monotonic_ms()+2000,cancel).unwrap();let pending_id=wbc_task_id(pending).unwrap();let _pending_pin=resource::claim(pending).unwrap();
    assert_eq!(settle(pending_id),(WbcTaskState::Cancelled,None));
    let closed=create_socket_readiness(&owner_domain,id,1,monotonic_ms()+2000,token).unwrap();let closed_id=wbc_task_id(closed).unwrap();let _closed_pin=resource::claim(closed).unwrap();
    assert_eq!(owner.lock().unwrap().try_close(id),Ok(true));
    assert_eq!(settle(closed_id),(WbcTaskState::Completed,Some(Value::I32(crate::net::SocketWait::CLOSED))));
    assert!(create_socket_readiness(&owner_domain,id,1,monotonic_ms()+1000,token).is_err(),"stale socket");
    assert_eq!(readiness::live(),0);
}

#[test]
fn exact_affine_socket_retry_uses_locally_admitted_timer_and_no_replay_on_cancel(){
    let listener=TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address=listener.local_addr().unwrap();
    let source=include_str!("../../../../tests/fixtures/CheckedLocalRetryPeer.wang").replace("__PEER_PORT__",&address.port().to_string());
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    assert!(project.uses_cooperative_deadlines());
    let (_,bytes,report)=build_lib2_project(project,"local-retry").unwrap();
    assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();
    assert!(image.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_TASK_COOPERATIVE_AFTER_MS));
    let before=wbc_suspension_count();
    let peer=thread::spawn(move ||{
        let wait_for_parks=|count,live|{
            let limit=Instant::now()+Duration::from_secs(2);
            while wbc_suspension_count()-before<count||readiness::live()<live{
                assert!(Instant::now()<limit,"peer did not observe exact readiness parks");
                thread::sleep(Duration::from_millis(1));
            }
        };
        let mut success=accept(&listener);let mut byte=[0];success.read_exact(&mut byte).unwrap();assert_eq!(byte,[65]);
        let mut cancel=accept(&listener);cancel.read_exact(&mut byte).unwrap();assert_eq!(byte,[65]);
        wait_for_parks(2,2); // Neither first response can beat registration.
        let first=Instant::now();
        success.write_all(b"R").unwrap();cancel.write_all(b"R").unwrap();
        success.read_exact(&mut byte).unwrap();assert_eq!(byte,[66]);
        let elapsed=first.elapsed();assert!(elapsed>=Duration::from_millis(140),"deadline shortened: {elapsed:?}");
        wait_for_parks(4,1); // The final response also waits for its parked consumer.
        success.write_all(b"Z").unwrap();
        assert_eq!(cancel.read(&mut byte).unwrap(),0,"cancelled operation replayed a request");
        elapsed
    });
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".RunRetry")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),Value::I64(23));
    let elapsed=peer.join().unwrap();
    assert!(wbc_suspension_count()-before>=4,"actual readiness and timer suspensions");
    assert_eq!(readiness::live(),0);
    eprintln!("actual independent peer retry elapsed {elapsed:?}; cancelled during local delay, no second request; exact owned class state and zero registrations");
}

#[test]
fn local_cooperative_timer_admission_requires_immediate_single_immutable_await(){
    for source in [
        "async fn Later(){Task.AfterMs(0);} fn main(){}",
        "async fn Later(){const t=Task.AfterMs(10);const alias=t;const result=await alias;} fn main(){}",
        "async fn Later(){var t=Task.AfterMs(10);const result=await t;} fn main(){}",
        "async fn Later(){const t=Task.AfterMs(10);const result=await t;t.Join();} fn main(){}",
        "const deadline=Task.AfterMs(10);fn main(){}",
    ]{
        let errors=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).err().expect(source);
        assert!(errors.iter().any(|d|d.code.as_deref()==Some("E_TASK_DEADLINE")),"{source}: {errors:?}");
    }
}
