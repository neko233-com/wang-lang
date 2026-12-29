#![allow(dead_code)]
#[derive(Debug)] struct SysErr{kind:&'static str,message:String,path:String}
mod held_byte_writer;
use std::{fs,path::Path,os::unix::fs::PermissionsExt};
fn main(){
 let root=Path::new("/fixture/rust");
 fs::create_dir(root).unwrap();fs::set_permissions(root,fs::Permissions::from_mode(0o700)).unwrap();
 let mut writers=held_byte_writer::HeldByteWriters::new(root);
 let id=writers.open(root,"asset",4).unwrap();assert_eq!(writers.append(root,id,0,&[0,255]).unwrap(),2);assert!(!root.join("asset").exists());assert_eq!(writers.append(root,id,2,&[128,127]).unwrap(),4);
 let r=writers.commit(root,id).unwrap();assert!(r.committed&&r.visibility_known&&r.path_stable&&!r.durable);assert_eq!(r.accepted_bytes,4);assert_eq!(fs::read(root.join("asset")).unwrap(),[0,255,128,127]);assert!(matches!(writers.open(root,"asset",1),Err(e) if e.kind=="AlreadyExists"));
 let id=writers.open(root,"empty",0).unwrap();assert!(writers.commit(root,id).unwrap().committed);
 let id=writers.open(root,"race",1).unwrap();writers.append(root,id,0,b"a").unwrap();fs::write(root.join("race"),b"b").unwrap();assert!(matches!(writers.commit(root,id),Err(e) if e.kind=="AlreadyExists"));assert_eq!(fs::read(root.join("race")).unwrap(),b"b");
 let id=writers.open(root,"huge",i64::MAX).unwrap();assert!(matches!(writers.append(root,id,i64::MAX,b"x"),Err(e) if e.kind=="InvalidRange"));assert!(!root.join("huge").exists());
 fs::create_dir(root.join("old")).unwrap();fs::set_permissions(root.join("old"),fs::Permissions::from_mode(0o700)).unwrap();
 let id=writers.open(root,"old/asset",1).unwrap();writers.append(root,id,0,b"a").unwrap();fs::rename(root.join("old"),root.join("moved")).unwrap();fs::create_dir(root.join("old")).unwrap();fs::set_permissions(root.join("old"),fs::Permissions::from_mode(0o700)).unwrap();assert!(matches!(writers.commit(root,id),Err(e) if e.kind=="SandboxViolation"));assert!(!root.join("old/asset").exists()&&!root.join("moved/asset").exists());
 let id=writers.open(root,"stale",0).unwrap();writers.set_root(root);assert!(matches!(writers.abort(id),Err(e) if e.kind=="InvalidHandle"));let newer=writers.open(root,"stale",0).unwrap();assert!(newer>id);writers.abort(newer).unwrap();
 fs::set_permissions(root.join("old"),fs::Permissions::from_mode(0o755)).unwrap();assert!(matches!(writers.open(root,"old/public",0),Err(e) if e.kind=="PermissionDenied"));
 let ids:Vec<_>=(0..32).map(|_|writers.open(root,"capacity",0).unwrap()).collect();assert!(matches!(writers.open(root,"capacity",0),Err(e) if e.kind=="CapacityExceeded"));for id in ids{writers.abort(id).unwrap();}
 fs::remove_dir_all(root).unwrap();println!("exact Rust held writer module PASS; owned tmpfs removed");
}
