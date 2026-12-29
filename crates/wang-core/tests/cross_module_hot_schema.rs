//! Actual same-package cross-module schema migration, including equal-layout
//! same-display-name classes, reordered image ids and forged section17.
use std::{fs,path::PathBuf,sync::{Arc,atomic::{AtomicUsize,Ordering}}};
use wang_core::{driver::{build_sources,build_project},manifest::Project,BufferHost,Value,Vm,CheckedProject};
use wang_core::hybrid::{build::build_lib2,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use wang_core::wanglib::ArchiveTarget;
const OLD:&str=r#"
import "Alpha.wang" as alpha;
import "Beta.wang" as beta;
@WangSchema(id="game.root",version=1)
class Root { @WangField(id=1) first:alpha.Actor; @WangField(id=2) second:beta.Actor; @WangField(id=3) actors:List<alpha.Actor>; }
hot var left:alpha.Actor=new alpha.Actor{hp:11};
hot var right:beta.Actor=new beta.Actor{hp:23};
hot var actors:List<alpha.Actor> = List.New();
hot var root:Root=new Root{first:left,second:right,actors:actors};
pub fn Seed()->int { actors.Push(left); return 1; }
pub fn GetLeft()->alpha.Actor{return left;}
pub fn GetRight()->beta.Actor{return right;}
pub fn Actors()->List<alpha.Actor>{return actors;}
pub fn Read()->int{return root.first.hp*100+root.second.hp;}
fn main(){}
"#;
const NEW:&str=r#"
import "Beta.wang" as beta;
import "Alpha.wang" as alpha;
@WangSchema(id="game.root",version=2)
class Root { @WangField(id=2) rightSide:beta.Actor; @WangField(id=3) players:List<alpha.Actor>; @WangField(id=1) leftSide:alpha.Actor; }
hot var left:alpha.Actor=new alpha.Actor{health:-1,level:99};
hot var right:beta.Actor=new beta.Actor{health:-2,level:99};
hot var actors:List<alpha.Actor> = List.New();
hot var root:Root=new Root{rightSide:right,players:actors,leftSide:left};
pub fn GetLeft()->alpha.Actor{return left;}
pub fn GetRight()->beta.Actor{return right;}
pub fn Actors()->List<alpha.Actor>{return actors;}
pub fn Read()->int{return root.leftSide.health*100+root.rightSide.health;}
pub fn Verify()->int{
    AssertEq(root.leftSide.health,11); AssertEq(root.rightSide.health,23);
    AssertEq(root.leftSide.level,7); AssertEq(root.rightSide.level,8);
    AssertEq(root.players.Len(),1);
    const player=root.players.Get(0);player.health=37;
    AssertEq(left.health,37);AssertEq(right.health,23);AssertEq(root.leftSide.health,37);
    return 1;
}
fn main(){}
"#;
fn module(id:&str,new:bool,default:i32)->String{
    if new{format!("@WangSchema(id=\"{id}\",version=2) pub class Actor {{ @WangField(id=1) health:int; @WangField(id=2) @Default({default}) level:int; }}")}
    else{format!("@WangSchema(id=\"{id}\",version=1) pub class Actor {{ @WangField(id=1) hp:int; }}")}
}
fn sources(new:bool)->[(String,String);3]{[
    ("Main.wang".into(),if new{NEW}else{OLD}.into()),
    ("Alpha.wang".into(),module("game.alpha",new,7)),
    ("Beta.wang".into(),module("game.beta",new,8)),
]}
fn source(new:bool)->Arc<CheckedProject>{build_sources("Main.wang",&sources(new)).unwrap()}
struct Scratch(PathBuf);
impl Scratch{
    fn new()->Self{static NEXT:AtomicUsize=AtomicUsize::new(0);
        loop{let root=std::env::temp_dir().join(format!("wang-cross-hot-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&root){Ok(())=>{let scratch=Self(root);fs::create_dir(scratch.0.join("src")).unwrap();fs::write(scratch.0.join("wang.toml"),"[package]\nname='app'\nstable_id='test.crosshot'\nversion='1.0.0'\nentry='src/Main.wang'\n").unwrap();return scratch;},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}}
    }
    fn archive(&self,new:bool)->Vec<u8>{self.archive_sources(sources(new))}
    fn archive_sources(&self,inputs:[(String,String);3])->Vec<u8>{for (name,text) in inputs{fs::write(self.0.join("src").join(name),text).unwrap();}let p=Project::discover(&self.0).unwrap();let b=build_project(&p,None).unwrap();let (_,bytes,report)=build_lib2(&b,ArchiveTarget::Server).unwrap();assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);bytes}
}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn export(r:&mut HybridRegistry,name:&str)->BcValue{let target=r.export_names().into_iter().find(|n|n==name||n.ends_with(&format!(".{name}"))).unwrap();r.call_export(&target,&[]).unwrap()}
fn int(v:BcValue)->i64{match v{BcValue::I64(n)=>n,BcValue::I32(n)=>i64::from(n),other=>panic!("{other:?}")}}
fn handle(v:BcValue)->u64{match v{BcValue::Ref(n)=>n,other=>panic!("{other:?}")}}
#[test]
fn actual_source_vm_same_display_cross_module_graph_and_reordered_imports(){
    let old=source(false);let new=source(true);
    assert_ne!(old.modules[old.entry].aliases["alpha"],new.modules[new.entry].aliases["alpha"]);
    let mut vm=Vm::new(BufferHost::default());vm.load(old,false).unwrap();
    assert!(matches!(vm.run_function(0,"Seed",vec![]).unwrap(),Value::Int(1)));
    let Value::Obj(left)=vm.globals()["m0::left"].clone()else{panic!("left")};
    let Value::Obj(right)=vm.globals()["m0::right"].clone()else{panic!("right")};
    let Value::List(list)=vm.globals()["m0::actors"].clone()else{panic!("list")};
    list.borrow_mut().push(Value::Obj(right.clone()));assert!(vm.load(new.clone(),true).is_err());list.borrow_mut().pop();
    vm.load(new,true).unwrap();assert!(matches!(vm.run_function(0,"Verify",vec![]).unwrap(),Value::Int(1)));
    assert!(matches!(left.borrow().get("hp"),Some(Value::Int(11))));assert!(matches!(right.borrow().get("hp"),Some(Value::Int(23))));
}
#[test]
fn actual_wbc_same_display_cross_module_graph_nominal_tags_and_rollback(){
    let scratch=Scratch::new();let old=scratch.archive(false);let new=scratch.archive(true);
    let a=Lib2Image::decode(&old).unwrap();let b=Lib2Image::decode(&new).unwrap();
    let old_map=a.schema_type_map.as_ref().unwrap();let new_map=b.schema_type_map.as_ref().unwrap();
    let old_alpha=a.schema_identities.iter().find(|s|s.declared_id=="game.alpha").unwrap();
    assert_ne!(old_map.types.iter().find(|s|s.schema_id==old_alpha.schema_id).unwrap().module,new_map.types.iter().find(|s|s.schema_id==old_alpha.schema_id).unwrap().module);
    assert_eq!(a.encode().unwrap(),old);
    let mut r=HybridRegistry::new();r.load(&old).unwrap();assert_eq!(int(export(&mut r,"Seed")),1);let left_handle=handle(export(&mut r,"GetLeft"));let right_handle=handle(export(&mut r,"GetRight"));let list_handle=handle(export(&mut r,"Actors"));
    let Some(Value::Obj(left))=r.resolve_handle(left_handle)else{panic!("left")};let Some(Value::Obj(right))=r.resolve_handle(right_handle)else{panic!("right")};let Some(Value::List(list))=r.resolve_handle(list_handle)else{panic!("list")};
    assert_eq!(left.borrow().name,"Actor");assert_eq!(right.borrow().name,"Actor");
    list.borrow_mut().push(Value::Obj(right.clone()));let before=r.handle_count();assert!(r.load(&new).is_err());assert_eq!(r.handle_count(),before);list.borrow_mut().pop();assert_eq!(int(export(&mut r,"Read")),1123);
    r.load(&new).unwrap();assert_eq!(int(export(&mut r,"Verify")),1);assert_eq!(int(export(&mut r,"Read")),3723);
    assert!(matches!(left.borrow().get("hp"),Some(Value::Int(11))));assert!(matches!(right.borrow().get("hp"),Some(Value::Int(23))));assert!(r.resolve_handle(left_handle).is_some());
}
#[test]
fn section17_forgery_rejects_even_same_display_and_same_layout(){
    let scratch=Scratch::new();let bytes=scratch.archive(false);let base=Lib2Image::decode(&bytes).unwrap();
    let mut forged=base.clone();let map=forged.schema_type_map.as_mut().unwrap();let a=base.schema_identities.iter().find(|s|s.declared_id=="game.alpha").unwrap();let b=base.schema_identities.iter().find(|s|s.declared_id=="game.beta").unwrap();
    let ia=map.types.iter().position(|s|s.schema_id==a.schema_id).unwrap();let ib=map.types.iter().position(|s|s.schema_id==b.schema_id).unwrap();
    let left=map.types[ia].clone();let right=map.types[ib].clone();
    assert_eq!(base.image.type_by_handle(left.handle).unwrap().fields,base.image.type_by_handle(right.handle).unwrap().fields);
    map.types[ia].handle=right.handle;map.types[ia].layout_hash=right.layout_hash;map.types[ib].handle=left.handle;map.types[ib].layout_hash=left.layout_hash;
    assert!(forged.encode().is_err());
    let mut wrong=base.clone();wrong.schema_type_map.as_mut().unwrap().types[ia].module=right.module;assert!(wrong.encode().is_err());
    let mut wrong=base.clone();wrong.schema_type_map.as_mut().unwrap().types[ia].layout_hash=[0;32];assert!(wrong.encode().is_err());
    let mut missing=base.clone();missing.schema_type_map=None;assert!(missing.encode().is_err());
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut removed=false;let mut bad=Vec::new();
    while offset<body.len(){let size=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+size;if body[offset]==17{bad.extend_from_slice(&body[..offset]);bad.extend_from_slice(&body[end..]);removed=true;break;}offset=end;}
    assert!(removed);let digest=Sha256::digest(&bad);bad.extend_from_slice(&digest);assert!(Lib2Image::decode(&bad).is_err());
    // Forge the on-wire map itself (not just the encoder). Preserve both
    // section and container digests; the independent image provenance wins.
    let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
    let payload_start=offset+37;let end=payload_start+len;
    let mut raw=body.to_vec();
    fn read_u32(bytes:&[u8],at:&mut usize)->u32{let n=u32::from_le_bytes(bytes[*at..*at+4].try_into().unwrap());*at+=4;n}
    fn skip_text(bytes:&[u8],at:&mut usize){let n=read_u32(bytes,at) as usize;*at+=n;}
    let mut at=payload_start;skip_text(&raw,&mut at);skip_text(&raw,&mut at);
    let modules=read_u32(&raw,&mut at);for _ in 0..modules{at+=4;skip_text(&raw,&mut at);}
    let types=read_u32(&raw,&mut at);let mut offsets=Vec::new();for _ in 0..types{skip_text(&raw,&mut at);at+=4;let from=at;at+=4;let hash=read_u32(&raw,&mut at);assert_eq!(hash,32);at+=hash as usize;offsets.push((from,at));}assert_eq!(at,end);
    let (a0,a1)=offsets[ia];let (b0,b1)=offsets[ib];let left=raw[a0..a1].to_vec();let right=raw[b0..b1].to_vec();raw[a0..a1].copy_from_slice(&right);raw[b0..b1].copy_from_slice(&left);
    let digest=Sha256::digest(&raw[payload_start..end]);raw[offset+5..offset+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&raw);raw.extend_from_slice(&digest);
    let error=format!("{:?}",Lib2Image::decode(&raw).unwrap_err());assert!(error.contains("image type/key/layout/program mirror mismatch"),"{error}");
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();assert_eq!(int(export(&mut registry,"Seed")),1);let count=registry.handle_count();assert!(registry.load(&raw).is_err());assert_eq!(registry.handle_count(),count);assert_eq!(int(export(&mut registry,"Read")),1123);

}

#[cfg(all(feature="publisher-archives",not(target_arch="wasm32")))]
#[test]
fn protected_signed_cross_module_graph_and_durable_epoch_transaction(){
    use ring::{rand::SystemRandom,signature::{Ed25519KeyPair,KeyPair}};
    use wang_core::hybrid::update::{FileRollbackStore,HotUpdateHost,ProtectedUpdateSession,RollbackStore,VerifiedProtectedArchive,signed::{TrustProvider,TrustedKey,UpdateSigningPolicy}};
    let scratch=Scratch::new();let old=scratch.archive(false);let new=scratch.archive(true);
    // Independently generated ephemeral test key; no production or checked-in
    // private seed. All transcripts are produced over exactly the tested bytes.
    let keydoc=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();let key=Ed25519KeyPair::from_pkcs8(keydoc.as_ref()).unwrap();
    let public:[u8;32]=key.public_key().as_ref().try_into().unwrap();
    let policy=UpdateSigningPolicy::new(public,"hot-cross-fixture","stable",ArchiveTarget::Server).unwrap();
    let mut trust=TrustProvider::new();trust.add_key(TrustedKey::new(public,"hot-cross-fixture","stable",ArchiveTarget::Server).unwrap()).unwrap();
    let sign=|bytes:&[u8],epoch:u64|{let mut transcript=policy.transcript(epoch,1,bytes).unwrap();let signature=key.sign(&transcript);transcript.extend_from_slice(signature.as_ref());transcript};
    let host=HotUpdateHost{target:ArchiveTarget::Server,wbc_abi:1,pure_interpreter_only:false};
    let old_envelope=sign(&old,5);assert_eq!(VerifiedProtectedArchive::verify(&trust,&old_envelope,ArchiveTarget::Server).unwrap().epoch(),5);
    // The second entry point uses exactly the same strict payload policy.
    let mut target_mismatch=Lib2Image::decode(&new).unwrap();target_mismatch.target=ArchiveTarget::Android;
    assert!(VerifiedProtectedArchive::verify(&trust,&sign(&target_mismatch.encode().unwrap(),6),ArchiveTarget::Server).is_err());
    let mut no_program=Lib2Image::decode(&new).unwrap();no_program.program=None;
    // A graph image itself cannot be encoded without its required program map.
    assert!(no_program.encode().is_err());
    assert_eq!(Lib2Image::decode(&old).unwrap().image.generation,1);assert_eq!(Lib2Image::decode(&new).unwrap().image.generation,1);
    let store=FileRollbackStore::new(scratch.0.join("epoch"));let mut session=ProtectedUpdateSession::new(trust,host,Box::new(store.clone())).unwrap();
    let summary=session.apply(&sign(&old,5)).unwrap();assert_eq!(session.installed_epoch().unwrap(),5);assert_eq!(store.load().unwrap(),5);
    assert_eq!(int(export(session.registry_mut(),"Seed")),1);let old_handle=handle(export(session.registry_mut(),"GetLeft"));let Some(Value::Obj(old_object))=session.registry().resolve_handle(old_handle)else{panic!("old object")};
    let count=session.registry().handle_count();
    assert!(session.apply(&sign(&new,4)).unwrap_err().to_string().contains("ROLLBACK"));
    let mut tampered=sign(&new,6);*tampered.last_mut().unwrap()^=1;assert!(session.apply(&tampered).unwrap_err().to_string().contains("TRUST"));
    let mut changed=sources(true);changed[1].1=changed[1].1.replace("game.alpha","game.altered");let wrong_schema=scratch.archive_sources(changed);
    assert!(session.apply(&sign(&wrong_schema,6)).is_err());
    let mut wrong_target=Lib2Image::decode(&new).unwrap();wrong_target.target=ArchiveTarget::Android;let wrong_target=wrong_target.encode().unwrap();
    let error=session.apply(&sign(&wrong_target,6)).expect_err("signed embedded target must match authenticated target");assert!(error.to_string().contains("TARGET"),"{error}");
    let mut incomplete=Lib2Image::decode(&new).unwrap();incomplete.source=Some("diagnostic source is not strict executable WBC".into());let incomplete=incomplete.encode().unwrap();
    assert!(session.apply(&sign(&incomplete,6)).is_err());
    let mut incomplete=Lib2Image::decode(&new).unwrap();
    let method=incomplete.image.methods.iter_mut().find(|method|method.code.is_some()&&!method.flags.contains(wang_core::hybrid::image::MethodFlags::EXPORTED)).unwrap();method.code=None;
    let incomplete=incomplete.encode().unwrap();assert!(session.apply(&sign(&incomplete,6)).is_err());
    let wrapped=Lib2Image::decode(&new).unwrap();let old_image=Lib2Image::decode(&old).unwrap();
    let existing=wrapped.image.methods.iter().filter(|method|method.code.is_some()).find_map(|method|{let key=method.key(old_image.image.image_id);session.registry().table().handle_of(&key)}).expect("shared method slot");
    let entry=session.registry().table().get(existing).unwrap();session.registry().table().rebind(existing,u32::MAX,entry.imp).unwrap();
    let error=session.apply(&sign(&new,6)).unwrap_err();assert!(error.to_string().contains("method generation exhausted"),"{error}");
    session.registry().table().restore(existing,entry);
    assert_eq!(session.installed_epoch().unwrap(),5);assert_eq!(session.registry().handle_count(),count);assert_eq!(int(export(session.registry_mut(),"Read")),1123);
    // Force a real FileRollbackStore write refusal after candidate preflight.
    let before_commit=session.registry().handle_count();
    let blocked=scratch.0.join("epoch.tmp");fs::create_dir(&blocked).unwrap();
    let result=session.apply(&sign(&new,6));fs::remove_dir(&blocked).unwrap();assert!(result.unwrap_err().to_string().contains("ROLLBACK"));
    assert_eq!(store.load().unwrap(),5);assert_eq!(session.registry().handle_count(),before_commit);assert_eq!(int(export(session.registry_mut(),"Read")),1123);
    // Actual registry in-flight guard pins the old image/globals while the
    // authenticated new generation is published. This isn't a claim of a
    // concurrently executing old bytecode instruction.
    session.registry_mut().enter_frame();let installed=session.apply(&sign(&new,6)).unwrap();assert!(installed.generation>summary.generation);
    assert_eq!(store.load().unwrap(),6);assert_eq!(session.installed_epoch().unwrap(),6);
    assert_eq!(int(export(session.registry_mut(),"Verify")),1);assert_eq!(int(export(session.registry_mut(),"Read")),3723);
    assert!(matches!(old_object.borrow().get("hp"),Some(Value::Int(11))));assert!(session.registry().resolve_handle(old_handle).is_some());
    assert!(session.registry().archived_count()>0);assert!(session.registry().handle_referenced_by_globals(old_handle));session.registry_mut().drain_archived();assert!(session.registry().archived_count()>0);assert!(session.registry().handle_referenced_by_globals(old_handle));
    session.registry_mut().exit_frame();session.registry_mut().drain_archived();assert_eq!(session.registry().archived_count(),0);assert!(!session.registry().handle_referenced_by_globals(old_handle));
    assert_eq!(std::fs::read_to_string(store.path()).unwrap(),"6\n");
    assert!(session.apply(&sign(&old,5)).is_err());assert_eq!(store.load().unwrap(),6);assert_eq!(int(export(session.registry_mut(),"Read")),3723);
    let mut trust=TrustProvider::new();trust.add_key(TrustedKey::new(public,"hot-cross-fixture","stable",ArchiveTarget::Server).unwrap()).unwrap();
    let cap_store=FileRollbackStore::new(scratch.0.join("cap-epoch"));let mut capped=ProtectedUpdateSession::new(trust,host,Box::new(cap_store.clone())).unwrap();
    let mut max_wire=Lib2Image::decode(&old).unwrap();max_wire.image.generation=u32::MAX;let max_wire=max_wire.encode().unwrap();
    let cap=capped.apply(&sign(&max_wire,9)).unwrap();assert_eq!(cap.generation,u32::MAX);
    assert_eq!(int(export(capped.registry_mut(),"Seed")),1);let cap_handles=capped.registry().handle_count();
    let overflow=capped.apply(&sign(&new,10)).unwrap_err();assert!(overflow.to_string().contains("installation generation exhausted"),"{overflow}");
    assert_eq!(cap_store.load().unwrap(),9);assert_eq!(cap_handles,capped.registry().handle_count());assert_eq!(int(export(capped.registry_mut(),"Read")),1123);
}
