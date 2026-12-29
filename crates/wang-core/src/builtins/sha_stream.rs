// Root-owned SHA-256 sessions using the existing sha2 provider. Logical
// handles are monotonically assigned from a distinct process-wide namespace;
// the registry itself is scoped to the owning VM root and its workers.
use sha2::{Digest,Sha256};
use std::{collections::HashMap,sync::atomic::{AtomicI64,Ordering}};
const CAP:usize=64;
const TOTAL:u64=1<<40;
const WINDOW:usize=1<<20;
const FIRST:i64=1_i64<<59;
const LIMIT:i64=1_i64<<60;
static NEXT:AtomicI64=AtomicI64::new(FIRST);
#[derive(Debug)]
struct Slot{expected:u64,accepted:u64,hash:Sha256}
#[derive(Debug,Default)]
pub(super) struct ShaStreams{slots:HashMap<i64,Slot>}
impl ShaStreams{
 pub(super) fn begin(&mut self,total:i64)->Result<i64,&'static str>{
  if total<0||total as u64>TOTAL{return Err("InvalidRange")}
  if self.slots.len()>=CAP{return Err("CapacityExceeded")}
  let id=NEXT.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|x|(x<LIMIT).then_some(x+1)).map_err(|_|"CapacityExceeded")?;
  self.slots.insert(id,Slot{expected:total as u64,accepted:0,hash:Sha256::new()});Ok(id)
 }
 pub(super) fn append(&mut self,id:i64,offset:i64,data:&[u8])->Result<i64,&'static str>{
  let s=self.slots.get_mut(&id).ok_or("InvalidHandle")?;
  if offset<0||offset as u64!=s.accepted||data.is_empty()||data.len()>WINDOW||data.len() as u64>s.expected-s.accepted{return Err("InvalidRange")}
  s.hash.update(data);s.accepted+=data.len() as u64;Ok(s.accepted as i64)
 }
 pub(super) fn finish(&mut self,id:i64)->Result<String,&'static str>{
  let s=self.slots.remove(&id).ok_or("InvalidHandle")?;
  if s.expected!=s.accepted{return Err("Incomplete")}
  Ok(hex::encode(s.hash.finalize()))
 }
 pub(super) fn abort(&mut self,id:i64)->Result<bool,&'static str>{self.slots.remove(&id).map(|_|true).ok_or("InvalidHandle")}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn sha_root_sessions(){
  let mut a=ShaStreams::default();let mut b=ShaStreams::default();let id=a.begin(3).unwrap();
  assert_eq!(b.append(id,0,b"a"),Err("InvalidHandle"));
  assert_eq!(a.append(id,1,b"a"),Err("InvalidRange"));assert_eq!(a.append(id,0,b"a"),Ok(1));assert_eq!(a.append(id,1,b"bc"),Ok(3));
  assert_eq!(a.finish(id).unwrap(),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  assert_eq!(a.finish(id),Err("InvalidHandle"));let other=b.begin(1).unwrap();assert_ne!(id,other);assert_eq!(b.finish(other),Err("Incomplete"));assert_eq!(b.abort(other),Err("InvalidHandle"));
  let max=a.begin(TOTAL as i64).unwrap();assert_eq!(a.abort(max),Ok(true));assert_eq!(a.begin(TOTAL as i64+1),Err("InvalidRange"));
  let ids:Vec<_>=(0..CAP).map(|_|a.begin(0).unwrap()).collect();assert_eq!(a.begin(0),Err("CapacityExceeded"));for id in ids{assert_eq!(a.abort(id),Ok(true));}
 }
 #[test]fn sha_boundaries_and_exact_window(){
  let mut a=ShaStreams::default();let pattern:Vec<u8>=(0..WINDOW+1).map(|i|(i*131+17) as u8).collect();
  for size in [0,1,55,56,63,64,65,127,128,129,1025,WINDOW+1]{
   for step in [1,7,55,56,63,64,65,128,255,WINDOW]{
    let id=a.begin(size as i64).unwrap();let mut at=0;
    if size==WINDOW+1{assert_eq!(a.append(id,0,&pattern),Err("InvalidRange"));}
    for chunk in pattern[..size].chunks(step){at=a.append(id,at,chunk).unwrap();}
    assert_eq!(a.finish(id).unwrap(),hex::encode(Sha256::digest(&pattern[..size])));
   }
  }
 }
}
