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
    fn archive(&self,new:bool)->Vec<u8>{for (name,text) in sources(new){fs::write(self.0.join("src").join(name),text).unwrap();}let p=Project::discover(&self.0).unwrap();let b=build_project(&p,None).unwrap();let (_,bytes,report)=build_lib2(&b,ArchiveTarget::Server).unwrap();assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);bytes}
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
