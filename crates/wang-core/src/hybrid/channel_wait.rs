//! Exact channel readiness leases. The registry is separate from the data
//! mutex; notification releases both before touching the task table.
use std::collections::BTreeMap;
use std::sync::{Arc,Mutex,Weak,atomic::{AtomicBool,Ordering}};
type Registry=Mutex<BTreeMap<u64,Weak<ChannelWaitLease>>>;
#[derive(Debug,Default)]
pub(super) struct ChannelWaiters(Arc<Registry>);
#[derive(Debug)]
pub struct ChannelWaitLease { id:u64,target:u64,ready:AtomicBool,registry:Arc<Registry> }
impl PartialEq for ChannelWaitLease { fn eq(&self,other:&Self)->bool{std::ptr::eq(self,other)} }
impl ChannelWaitLease {
 pub(super) fn id(&self)->u64{self.id}
 pub(super) fn target(&self)->u64{self.target}
 pub(super) fn ready(&self)->bool{self.ready.load(Ordering::Acquire)}
 pub(super) fn unregister(&self){
  let mut rows=self.registry.lock().expect("channel wait registry poisoned");
  if rows.get(&self.id).is_some_and(|w|std::ptr::eq(w.as_ptr(),self)){rows.remove(&self.id);}
 }
}
impl Drop for ChannelWaitLease{fn drop(&mut self){self.unregister();}}
impl ChannelWaiters {
 pub(super) fn register(&self,id:u64,target:u64)->Option<Arc<ChannelWaitLease>>{
  let mut rows=self.0.lock().expect("channel wait registry poisoned");
  if rows.len()>=crate::ir::MAX_RESUMABLE_TASKS||rows.contains_key(&id){return None;}
  let lease=Arc::new(ChannelWaitLease{id,target,ready:AtomicBool::new(false),registry:self.0.clone()});
  rows.insert(id,Arc::downgrade(&lease));Some(lease)
 }
 // Readiness is not an item reservation. Notify all exact waiters on this
 // channel (bounded by admitted frames) so a cancelled or racing receiver
 // cannot strand an existing queued item. Each retries under the data lock.
 pub(super) fn notify(&self)->Vec<Arc<ChannelWaitLease>>{
  let mut rows=self.0.lock().expect("channel wait registry poisoned");
  std::mem::take(&mut *rows).into_values().filter_map(|w|w.upgrade()).map(|lease|{
   lease.ready.store(true,Ordering::Release);lease
  }).collect()
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn exact_lease_readiness_cancel_and_stale_replacement(){
  let rows=ChannelWaiters::default();let a=rows.register(1,8).unwrap();let b=rows.register(2,8).unwrap();
  assert!(rows.register(1,8).is_none());a.unregister();
  let c=rows.register(1,8).unwrap();drop(a);
  let woke=rows.notify();assert_eq!(woke.len(),2);assert!(b.ready()&&c.ready());
  let d=rows.register(1,8).unwrap();drop(woke);drop(c);assert!(!d.ready());assert_eq!(rows.notify().len(),1);
 }
}
