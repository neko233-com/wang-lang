//! One-shot socket readiness registrations owned by the WBC event service.
//! No waiter owns a thread; the OS descriptor clone exists only while armed.
use super::*;
use crate::net::SocketWait;
use mio::{Events, Interest, Poll, Registry, Token, Waker};
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[cfg(test)]
static PEAK:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
pub(super) fn peak()->usize{PEAK.load(Ordering::Relaxed)}
#[cfg(test)]
pub(super) fn live()->usize{reactor().map_or(0,|r|r.registrations.lock().unwrap().len())}
struct Registration { socket: mio::net::TcpStream, lease: Arc<SocketWait>, interest: i32 }
struct Reactor {
    poll: Mutex<Poll>,
    registry: Registry,
    wake: Waker,
    registrations: Mutex<HashMap<u64, Registration>>,
    remove: Mutex<Vec<(u64,i32)>>,
    failed: AtomicBool,
}
static STATE:OnceLock<Option<Reactor>>=OnceLock::new();
fn reactor() -> Option<&'static Reactor> {
    STATE.get_or_init(|| {
        let poll=Poll::new().ok()?;
        let registry=poll.registry().try_clone().ok()?;
        let wake=Waker::new(&registry,Token(0)).ok()?;
        Some(Reactor{poll:Mutex::new(poll),registry,wake,registrations:Mutex::new(HashMap::new()),remove:Mutex::new(Vec::new()),failed:AtomicBool::new(false)})
    }).as_ref()
}
pub(super) fn prepare(){let _=reactor();}
pub(super) fn wake() { if let Some(Some(r))=STATE.get(){let _=r.wake.wake();} }
pub(super) fn retire(id:u64) {
    if let Some(Some(r))=STATE.get(){
        if r.failed.load(Ordering::Acquire){return;}
        if let Some(entry)=take(r,id){
            let status=entry.lease.status();
            drop(entry);
            r.remove.lock().unwrap().push((id,status));
            let _=r.wake.wake();
        }
    }
}
pub(super) fn register(id:u64, socket:TcpStream, lease:Arc<SocketWait>, interest:i32)->bool {
    let Some(r)=reactor() else{return false;};
    if r.failed.load(Ordering::Acquire){return false;}
    let mut entries=r.registrations.lock().unwrap();
    if entries.len()>=256 || lease.status()!=SocketWait::PENDING || entries.contains_key(&id){return false;}
    let mask=match interest {1=>Interest::READABLE,2=>Interest::WRITABLE,3=>Interest::READABLE.add(Interest::WRITABLE),_=>return false};
    let mut socket=mio::net::TcpStream::from_std(socket);
    if r.registry.register(&mut socket,Token(id as usize),mask).is_err(){return false;}
    entries.insert(id,Registration{socket,lease,interest});
    #[cfg(test)]
    PEAK.fetch_max(entries.len(),Ordering::Relaxed);
    let _=r.wake.wake();
    true
}
fn take(r:&Reactor,id:u64)->Option<Registration>{
    let mut entry=r.registrations.lock().unwrap().remove(&id)?;
    let _=r.registry.deregister(&mut entry.socket);
    entry.lease.mark_retired();
    Some(entry)
}
pub(super) fn remove_now(id:u64){if let Some(Some(r))=STATE.get(){let _=take(r,id);}}
/// None means the OS event mechanism is unavailable: the caller's existing
/// Condvar event epoch remains usable for timers and non-network frames.
pub(super) fn wait(timeout:Option<Duration>)->Option<Vec<(u64,i32)>> {
    let r=reactor()?;
    if r.failed.load(Ordering::Acquire){return None;}
    let mut events=Events::with_capacity(512);
    let result=r.poll.lock().unwrap().poll(&mut events,timeout);
    let mut ready=Vec::new();
    if let Err(error)=result {
        if error.kind()==std::io::ErrorKind::Interrupted{return Some(ready);}
        r.failed.store(true,Ordering::Release);
        let ids=r.registrations.lock().unwrap().keys().copied().collect::<Vec<_>>();
        for id in ids {if let Some(entry)=take(r,id){ready.push((id,entry.lease.claim(SocketWait::ERROR)));}}
        return Some(ready);
    }
    // Close/terminal commands are exact IDs; no full registry scan.
    let retired=std::mem::take(&mut *r.remove.lock().unwrap());
    ready.extend(retired);
    for event in events.iter() {
        let id=event.token().0 as u64;
        if id==0{continue;}
        if let Some(entry)=take(r,id){
            let mut mask=0;
            if event.is_readable() && entry.interest&1!=0{mask|=1;}
            if event.is_writable() && entry.interest&2!=0{mask|=2;}
            if event.is_read_closed()||event.is_write_closed(){mask|=4;}
            if event.is_error(){mask|=8;}
            if mask==0 {mask=SocketWait::ERROR;}
            ready.push((id,entry.lease.claim(mask)));
        }
    }
    Some(ready)
}
