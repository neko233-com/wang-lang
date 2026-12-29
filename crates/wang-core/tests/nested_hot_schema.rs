//! Actual source VM and WBC marked-class DAG migration and rollback.
use std::{fs,path::PathBuf,rc::Rc,sync::atomic::{AtomicUsize,Ordering}};
use wang_core::{driver::{build_sources,build_project},manifest::Project,BufferHost,Value,Vm};
use wang_core::hybrid::{build::build_lib2,bytecode::Value as BcValue,vm::HybridRegistry};
use wang_core::wanglib::ArchiveTarget;
const V1:&str=r#"
@WangSchema(id="game.leaf",version=1)
class Leaf {
    @WangField(id=1) hp:int;
    @WangField(id=2) retired:int;
    @WangField(id=3) data:bytes;
}
@WangSchema(id="game.room",version=1)
class Room {
    @WangField(id=1) left:Leaf;
    @WangField(id=2) right:Leaf;
    @WangField(id=3) label:string;
}
hot var raw:bytes=b"a";
hot var shared:Leaf=new Leaf{hp:41,retired:9,data:raw};
hot var room:Room=new Room{left:shared,right:shared,label:"old"};
pub fn GetRoom()->Room{return room;}
pub fn GetShared()->Leaf{return shared;}
pub fn Read()->int{return room.left.hp;}
pub fn Raw()->int{return raw.Get(0);}
fn main(){}
"#;
const V2:&str=r#"
@WangSchema(id="game.leaf",version=2)
@WangReservedField(id=2)
class Leaf {
    @WangField(id=4) @Default(7) level:int;
    @WangField(id=3) buffer:bytes;
    @WangField(id=1) health:int;
}
@WangSchema(id="game.room",version=2)
class Room {
    @WangField(id=2) secondary:Leaf;
    @WangField(id=3) label:string;
    @WangField(id=1) primary:Leaf;
}
hot var raw:bytes=b"z";
hot var shared:Leaf=new Leaf{level:99,buffer:raw,health:-1};
hot var room:Room=new Room{secondary:new Leaf{level:99,buffer:raw,health:-2},label:"new",primary:shared};
pub fn GetRoom()->Room{return room;}
pub fn GetShared()->Leaf{return shared;}
pub fn Read()->int{return room.primary.health;}
pub fn Raw()->int{return raw.Get(0);}
pub fn Verify()->int{
    AssertEq(room.primary.health,41);
    AssertEq(room.secondary.health,41);
    AssertEq(room.primary.level,7);
    AssertEq(room.label,"old");
    room.primary.health=53;
    room.secondary.buffer.Set(0,120);
    AssertEq(shared.health,53);
    AssertEq(room.secondary.health,53);
    AssertEq(raw.Get(0),120);
    return 1;
}
fn main(){}
"#;
fn source(s:&str)->std::sync::Arc<wang_core::CheckedProject>{
    build_sources("Main.wang",&[("Main.wang".into(),s.into())]).unwrap()
}
struct Scratch(PathBuf);
impl Scratch{
    fn new()->Self{
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        for _ in 0..32{
            let p=std::env::temp_dir().join(format!("wang-nested-schema-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>{
                let root=Self(p);
                fs::create_dir(root.0.join("src")).unwrap();
                fs::write(root.0.join("wang.toml"),"[package]\nname='app'\nstable_id='test.nested'\nversion='1.0.0'\nentry='src/Main.wang'\n").unwrap();
                return root;
            },Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }
        panic!("no owned scratch");
    }
    fn archive(&self,s:&str)->Vec<u8>{
        fs::write(self.0.join("src/Main.wang"),s).unwrap();
        let project=Project::discover(&self.0).unwrap();
        let build=build_project(&project,None).unwrap();
        let (lib,bytes,report)=build_lib2(&build,ArchiveTarget::Server).unwrap();
        // build-lib intentionally omits ordinary main; all hot exported methods must lower.
        assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);
        let parent=lib.schema_identities.iter().find(|s|s.declared_id=="game.room").unwrap();
        let child=lib.schema_identities.iter().find(|s|s.declared_id=="game.leaf").unwrap();
        let expected=format!("schema:{}",child.schema_id);
        assert_eq!(parent.fields[0].ty.as_deref(),Some(expected.as_str()));
        let query=wang_core::stable_symbols::query_identities(&project,None).unwrap();
        let parent_query=query.schemas.iter().find(|identity|identity.schema_id==parent.schema_id).unwrap();
        assert_eq!(parent_query.fields[0].ty.as_deref(),Some(expected.as_str()));
        bytes
    }
}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn export(registry:&mut HybridRegistry,name:&str)->BcValue{
    let target=registry.export_names().into_iter().find(|n|n==name||n.ends_with(&format!(".{name}"))).unwrap();
    registry.call_export(&target,&[]).unwrap()
}
fn int(v:BcValue)->i64{match v{BcValue::I64(n)=>n,BcValue::I32(n)=>i64::from(n),other=>panic!("{other:?}")}}
fn handle(v:BcValue)->u64{match v{BcValue::Ref(n)=>n,other=>panic!("{other:?}")}}

#[test]
fn source_nested_schema_aliases_detach_and_rollback(){
    let mut vm=Vm::new(BufferHost::default());
    vm.load(source(V1),false).unwrap();
    let Value::Obj(old_room)=vm.globals()["m0::room"].clone() else{panic!("room")};
    let Value::Obj(old_shared)=vm.globals()["m0::shared"].clone() else{panic!("leaf")};
    let Value::Bytes(old_raw)=vm.globals()["m0::raw"].clone() else{panic!("bytes")};
    let original=old_room.borrow().get("left").unwrap().clone();
    *old_room.borrow_mut().get_mut("left").unwrap()=Value::Int(99);
    assert!(vm.load(source(V2),true).is_err());
    let Value::Obj(retained)=vm.globals()["m0::room"].clone() else{panic!("retained room")};
    assert!(Rc::ptr_eq(&retained,&old_room));
    *old_room.borrow_mut().get_mut("left").unwrap()=original;
    vm.load(source(V2),true).unwrap();
    assert!(matches!(vm.run_function(0,"Verify",vec![]).unwrap(),Value::Int(1)));
    assert!(matches!(old_shared.borrow().get("hp"),Some(Value::Int(41))));
    assert_eq!(&*old_raw.borrow(),b"a");
    let Value::Obj(new_shared)=vm.globals()["m0::shared"].clone() else{panic!("new leaf")};
    let Value::Obj(new_room)=vm.globals()["m0::room"].clone() else{panic!("new room")};
    assert!(!Rc::ptr_eq(&old_shared,&new_shared));
    for name in ["primary","secondary"]{
        let Value::Obj(child)=new_room.borrow().get(name).unwrap().clone() else{panic!("child")};
        assert!(Rc::ptr_eq(&child,&new_shared));
    }
}

#[test]
fn wbc_nested_schema_aliases_detach_and_transactionally_rollback(){
    let scratch=Scratch::new();
    let old=scratch.archive(V1);let new=scratch.archive(V2);
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();
    let old_room_handle=handle(export(&mut registry,"GetRoom"));
    let old_shared_handle=handle(export(&mut registry,"GetShared"));
    let Some(Value::Obj(old_room))=registry.resolve_handle(old_room_handle) else{panic!("old room")};
    let Some(Value::Obj(old_shared))=registry.resolve_handle(old_shared_handle) else{panic!("old leaf")};
    let original=old_room.borrow().get("left").unwrap().clone();
    *old_room.borrow_mut().get_mut("left").unwrap()=Value::Int(99);
    let before=registry.handle_count();
    let err=format!("{:?}",registry.load(&new).unwrap_err());
    assert!(err.contains("nested field is not a schema object"),"{err}");
    assert_eq!(registry.handle_count(),before);
    assert!(registry.resolve_handle(old_room_handle).is_some());
    *old_room.borrow_mut().get_mut("left").unwrap()=original;
    assert_eq!(int(export(&mut registry,"Read")),41);
    registry.load(&new).unwrap();
    assert_eq!(int(export(&mut registry,"Verify")),1);
    assert_eq!(int(export(&mut registry,"Read")),53);
    assert_eq!(int(export(&mut registry,"Raw")),120);
    assert!(matches!(old_shared.borrow().get("hp"),Some(Value::Int(41))));
    let Value::Bytes(old_raw)=old_shared.borrow().get("data").unwrap().clone() else{panic!("old buffer")};
    assert_eq!(&*old_raw.borrow(),b"a");
    let new_room_handle=handle(export(&mut registry,"GetRoom"));
    let new_shared_handle=handle(export(&mut registry,"GetShared"));
    let Some(Value::Obj(new_room))=registry.resolve_handle(new_room_handle) else{panic!("new room")};
    let Some(Value::Obj(new_shared))=registry.resolve_handle(new_shared_handle) else{panic!("new child")};
    assert!(!Rc::ptr_eq(&old_shared,&new_shared));
    for name in ["primary","secondary"]{
        let Value::Obj(child)=new_room.borrow().get(name).unwrap().clone() else{panic!("child")};
        assert!(Rc::ptr_eq(&child,&new_shared));
    }
}

#[test]
fn nested_schema_admission_and_added_reference_fail_closed(){
    let invalid="@WangSchema(id=\"outer\",version=1) class Outer { @WangField(id=1) child: Plain; } class Plain { n:int; } fn main(){}";
    let errors=build_sources("Main.wang",&[("Main.wang".into(),invalid.into())]).unwrap_err();
    assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_HOT_SCHEMA_INVALID")));
    let added=V2.replace("@WangField(id=1) primary:Leaf;","@WangField(id=1) primary:Leaf; @WangField(id=5) extra:Leaf;")
        .replace("label:\"new\",primary:shared","label:\"new\",primary:shared,extra:shared");
    let mut vm=Vm::new(BufferHost::default());vm.load(source(V1),false).unwrap();
    let error=vm.load(source(&added),true).unwrap_err();
    assert!(error.iter().any(|e|e.message.contains("added nested schema field")),"{error:?}");
    let scratch=Scratch::new();
    let old=scratch.archive(V1);let candidate=scratch.archive(&added);
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();
    let error=format!("{:?}",registry.load(&candidate).unwrap_err());
    assert!(error.contains("added nested field"),"{error}");
    assert_eq!(int(export(&mut registry,"Read")),41);
}

#[test]
fn nested_schema_metadata_requires_existing_target_identity(){
    let scratch=Scratch::new();
    let bytes=scratch.archive(V1);
    let mut forged=wang_core::hybrid::container::Lib2Image::decode(&bytes).unwrap();
    let parent=forged.schema_identities.iter_mut().find(|s|s.declared_id=="game.room").unwrap();
    parent.fields[0].ty=Some(format!("schema:wsch1:{}","0".repeat(64)));
    let error=format!("{:?}",forged.encode().unwrap_err());
    assert!(error.contains("nested hot field has no exact same-package target schema"),"{error}");
    let mut forged=wang_core::hybrid::container::Lib2Image::decode(&bytes).unwrap();
    let parent=forged.schema_identities.iter_mut().find(|s|s.declared_id=="game.room").unwrap();
    parent.fields[0].field_id=format!("wfld1:{}","0".repeat(64));
    let error=format!("{:?}",forged.encode().unwrap_err());
    assert!(error.contains("noncanonical persistent schema or field identity"),"{error}");
}

#[test]
fn nested_schema_graph_feature_marker_is_required_and_hashed(){
    use sha2::{Digest,Sha256};
    let scratch=Scratch::new();
    let bytes=scratch.archive(V1);
    let body=&bytes[..bytes.len()-32];
    let target_len=u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut offset=16+target_len;
    let mut section=None;
    while offset<body.len(){
        let id=body[offset];
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
        let end=offset+37+len;
        if id==15{section=Some((offset,end));break;}
        offset=end;
    }
    let (start,end)=section.expect("nested graph requires explicit feature section");
    assert_eq!(&body[start+37..end],b"wang.hot-graph.dag/1");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    let err=format!("{:?}",wang_core::hybrid::container::Lib2Image::decode(&missing).unwrap_err());
    assert!(err.contains("required nested hot graph feature marker"),"{err}");
    let mut malformed=body.to_vec();malformed[start+37]^=1;
    let section_hash=Sha256::digest(&malformed[start+37..end]);
    malformed[start+5..start+37].copy_from_slice(&section_hash);
    let digest=Sha256::digest(&malformed);malformed.extend_from_slice(&digest);
    let err=format!("{:?}",wang_core::hybrid::container::Lib2Image::decode(&malformed).unwrap_err());
    assert!(err.contains("required nested hot graph feature marker"),"{err}");
}

#[test]
fn legacy_scalar_schema_keeps_wire_shape_and_rejects_unexpected_graph_marker(){
    use sha2::{Digest,Sha256};
    let scratch=Scratch::new();
    let compile=|source:&str|{
        fs::write(scratch.0.join("src/Main.wang"),source).unwrap();
        let project=Project::discover(&scratch.0).unwrap();
        let build=build_project(&project,None).unwrap();
        let (_,bytes,_)=build_lib2(&build,ArchiveTarget::Server).unwrap();
        bytes
    };
    let old=compile(r#"@WangSchema(id="legacy",version=1) class Legacy { @WangField(id=1) hp:int; }
        hot var room:Legacy=new Legacy{hp:19}; pub fn Read()->int{return room.hp;} fn main(){}"#);
    let new=compile(r#"@WangSchema(id="legacy",version=2) class Legacy { @WangField(id=1) health:int; @WangField(id=2) @Default(7) level:int; }
        hot var room:Legacy=new Legacy{health:-1,level:99}; pub fn Read()->int{return room.health+room.level;} fn main(){}"#);
    let decoded=wang_core::hybrid::container::Lib2Image::decode(&old).unwrap();
    assert_eq!(decoded.schema_identities[0].fields[0].ty.as_deref(),Some("int64"));
    assert_eq!(decoded.encode().unwrap(),old);
    let body=&old[..old.len()-32];
    let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    while offset<body.len(){
        assert_ne!(body[offset],15,"plain scalar schema must not need new feature section");
        offset+=37+u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
    }
    assert_eq!(offset,body.len());
    let payload=b"wang.hot-graph.dag/1";
    let mut forged=body.to_vec();forged.push(15);forged.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    forged.extend_from_slice(&Sha256::digest(payload));forged.extend_from_slice(payload);
    let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);
    let err=format!("{:?}",wang_core::hybrid::container::Lib2Image::decode(&forged).unwrap_err());
    assert!(err.contains("required nested hot graph feature marker"),"{err}");
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();
    assert_eq!(int(export(&mut registry,"Read")),19);
    registry.load(&new).unwrap();assert_eq!(int(export(&mut registry,"Read")),26);
}
