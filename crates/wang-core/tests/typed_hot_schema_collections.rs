//! Real source VM/WBC typed collection graph, shared roots, rollback and wire.
use std::{fs,path::PathBuf,rc::Rc,sync::atomic::{AtomicUsize,Ordering}};
use wang_core::{driver::{build_sources,build_project},manifest::Project,BufferHost,Value,Vm};
use wang_core::hybrid::{build::build_lib2,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use wang_core::wanglib::ArchiveTarget;
const V1:&str=r#"
@WangSchema(id="game.leaf",version=1)
class Leaf { @WangField(id=1) hp:int; }
@WangSchema(id="game.room",version=1)
class Room {
    @WangField(id=1) actors:List<Leaf>;
    @WangField(id=2) byName:Map<string,Leaf>;
    @WangField(id=3) nested:List<Map<string,Leaf>>;
}
hot var leaf:Leaf=new Leaf{hp:41};
hot var actors:List<Leaf> = List.New();
hot var byName:Map<string,Leaf> = Map.New();
hot var nested:List<Map<string,Leaf>> = List.New();
hot var room:Room=new Room{actors:actors,byName:byName,nested:nested};
pub fn Seed()->int { actors.Push(leaf); byName.Set("b",leaf);byName.Set("a",leaf);nested.Push(byName);return 1; }
pub fn Read()->int { return room.actors.Get(0).hp; }
pub fn Actors()->List<Leaf>{return actors;}
pub fn ByName()->Map<string,Leaf>{return byName;}
pub fn GetRoom()->Room{return room;}
fn main(){}
"#;
const V2:&str=r#"
@WangSchema(id="game.leaf",version=2)
class Leaf { @WangField(id=1) health:int; @WangField(id=2) @Default(7) level:int; }
@WangSchema(id="game.room",version=2)
class Room {
    @WangField(id=3) matrix:List<Map<string,Leaf>>;
    @WangField(id=1) players:List<Leaf>;
    @WangField(id=2) index:Map<string,Leaf>;
    @WangField(id=4) extra:List<Leaf>;
}
hot var leaf:Leaf=new Leaf{health:-1,level:99};
hot var actors:List<Leaf> = List.New();
hot var byName:Map<string,Leaf> = Map.New();
hot var nested:List<Map<string,Leaf>> = List.New();
hot var room:Room=new Room{matrix:nested,players:actors,index:byName,extra:actors};
pub fn Read()->int{return room.players.Get(0).health;}
pub fn Actors()->List<Leaf>{return actors;}
pub fn ByName()->Map<string,Leaf>{return byName;}
pub fn GetRoom()->Room{return room;}
pub fn Verify()->int{
    AssertEq(room.players.Len(),1);
    AssertEq(room.players.Get(0).health,41);
    AssertEq(room.players.Get(0).level,7);
    AssertEq(room.index.Len(),2);
    AssertEq(room.index.Keys().Get(0),"b");
    AssertEq(room.index.Keys().Get(1),"a");
    const item=room.players.Get(0);
    item.health=53;
    AssertEq(leaf.health,53);
    AssertEq(room.index.Get("a").health,53);
    room.matrix.Get(0).Set("c",leaf);
    AssertEq(byName.Len(),3);
    AssertEq(byName.Keys().Get(2),"c");
    room.players.Push(leaf);
    AssertEq(actors.Len(),2);
    AssertEq(room.extra.Len(),0);
    room.extra.Push(leaf);
    AssertEq(actors.Len(),2);
    return 1;
}
fn main(){}
"#;
struct Scratch(PathBuf);
impl Scratch{
    fn new()->Self{
        static NEXT:AtomicUsize=AtomicUsize::new(0);
        for _ in 0..32{
            let p=std::env::temp_dir().join(format!("wang-typed-hot-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>{
                let root=Self(p);fs::create_dir(root.0.join("src")).unwrap();
                fs::write(root.0.join("wang.toml"),"[package]\nname='app'\nstable_id='test.collections'\nversion='1.0.0'\nentry='src/Main.wang'\n").unwrap();return root;
            },Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }panic!("no scratch")
    }
    fn archive(&self,s:&str)->Vec<u8>{
        fs::write(self.0.join("src/Main.wang"),s).unwrap();
        let p=Project::discover(&self.0).unwrap();let b=build_project(&p,None).unwrap();
        let (_,bytes,report)=build_lib2(&b,ArchiveTarget::Server).unwrap();
        assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);
        bytes
    }
}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn source(s:&str)->std::sync::Arc<wang_core::CheckedProject>{build_sources("Main.wang",&[("Main.wang".into(),s.into())]).unwrap()}
fn export(r:&mut HybridRegistry,name:&str)->BcValue{let target=r.export_names().into_iter().find(|n|n==name||n.ends_with(&format!(".{name}"))).unwrap();r.call_export(&target,&[]).unwrap()}
fn int(v:BcValue)->i64{match v{BcValue::I64(n)=>n,BcValue::I32(n)=>i64::from(n),other=>panic!("{other:?}")}}
fn handle(v:BcValue)->u64{match v{BcValue::Ref(n)=>n,other=>panic!("{other:?}")}}

#[test]
fn source_list_map_graph_aliases_and_forged_child_rollback(){
    let mut vm=Vm::new(BufferHost::default());vm.load(source(V1),false).unwrap();
    assert!(matches!(vm.run_function(0,"Seed",vec![]).unwrap(),Value::Int(1)));
    let Value::List(old_list)=vm.globals()["m0::actors"].clone()else{panic!("list")};
    let Value::Map(old_map)=vm.globals()["m0::byName"].clone()else{panic!("map")};
    old_list.borrow_mut().push(Value::Int(7));
    assert!(vm.load(source(V2),true).is_err());
    old_list.borrow_mut().pop();
    let duplicate=old_map.borrow()[0].clone();old_map.borrow_mut().push(duplicate);
    let errors=vm.load(source(V2),true).unwrap_err();
    assert!(errors.iter().any(|error|error.message.contains("duplicate string key")),"{errors:?}");
    old_map.borrow_mut().pop();
    vm.load(source(V2),true).unwrap();
    assert!(matches!(vm.run_function(0,"Verify",vec![]).unwrap(),Value::Int(1)));
    assert_eq!(old_list.borrow().len(),1);assert_eq!(old_map.borrow().len(),2);
    let Value::Obj(old_leaf)=old_list.borrow()[0].clone()else{panic!("old leaf")};
    assert!(matches!(old_leaf.borrow().get("hp"),Some(Value::Int(41))));
    let Value::Obj(new_room)=vm.globals()["m0::room"].clone()else{panic!("room")};
    let Value::List(new_list)=vm.globals()["m0::actors"].clone()else{panic!("new list")};
    let Value::List(field_list)=new_room.borrow().get("players").unwrap().clone()else{panic!("field list")};
    assert!(Rc::ptr_eq(&new_list,&field_list));assert!(!Rc::ptr_eq(&old_list,&new_list));
}
#[test]
fn wbc_list_map_graph_aliases_order_and_transactional_rollback(){
    let scratch=Scratch::new();let old=scratch.archive(V1);let new=scratch.archive(V2);
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();assert_eq!(int(export(&mut registry,"Seed")),1);
    let list_handle=handle(export(&mut registry,"Actors"));
    let map_handle=handle(export(&mut registry,"ByName"));
    let Some(Value::List(old_list))=registry.resolve_handle(list_handle)else{panic!("old list")};
    let Some(Value::Map(old_map))=registry.resolve_handle(map_handle)else{panic!("old map")};
    old_list.borrow_mut().push(Value::Int(7));let before=registry.handle_count();
    let err=format!("{:?}",registry.load(&new).unwrap_err());assert!(err.contains("schema object"),"{err}");
    assert_eq!(registry.handle_count(),before);old_list.borrow_mut().pop();
    let duplicate=old_map.borrow()[0].clone();old_map.borrow_mut().push(duplicate);
    let err=format!("{:?}",registry.load(&new).unwrap_err());assert!(err.contains("duplicate string key"),"{err}");
    assert_eq!(registry.handle_count(),before);old_map.borrow_mut().pop();
    assert_eq!(int(export(&mut registry,"Read")),41);
    registry.load(&new).unwrap();assert_eq!(int(export(&mut registry,"Verify")),1);
    assert_eq!(int(export(&mut registry,"Read")),53);
    assert_eq!(old_list.borrow().len(),1);assert_eq!(old_map.borrow().len(),2);
    let Value::Obj(old_leaf)=old_list.borrow()[0].clone()else{panic!("old leaf")};
    assert!(matches!(old_leaf.borrow().get("hp"),Some(Value::Int(41))));
    let list=handle(export(&mut registry,"Actors"));let map=handle(export(&mut registry,"ByName"));let room=handle(export(&mut registry,"GetRoom"));
    let Some(Value::List(new_list))=registry.resolve_handle(list)else{panic!("new list")};
    let Some(Value::Map(new_map))=registry.resolve_handle(map)else{panic!("new map")};
    let Some(Value::Obj(new_room))=registry.resolve_handle(room)else{panic!("new room")};
    let Value::List(field_list)=new_room.borrow().get("players").unwrap().clone()else{panic!("field list")};
    let Value::Map(field_map)=new_room.borrow().get("index").unwrap().clone()else{panic!("field map")};
    assert!(Rc::ptr_eq(&new_list,&field_list));assert!(Rc::ptr_eq(&new_map,&field_map));
    assert!(!Rc::ptr_eq(&old_list,&new_list));assert!(!Rc::ptr_eq(&old_map,&new_map));
}
#[test]
fn typed_collection_metadata_and_missing_descriptor_fail_closed(){
    let scratch=Scratch::new();let bytes=scratch.archive(V1);
    let image=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(image.hot_graph_globals.len(),3);
    assert!(image.hot_graph_globals.iter().any(|root|root.ty.starts_with("list<map<string,schema:wsch1:")));
    let mut duplicate=image.clone();duplicate.hot_graph_globals.push(duplicate.hot_graph_globals[0].clone());
    assert!(duplicate.encode().is_err());
    let mut wrong=image.clone();wrong.hot_graph_globals[0].slot=u32::MAX;assert!(wrong.encode().is_err());
    let mut wrong=image.clone();wrong.hot_graph_globals[0].ty="list<schema:wsch1:missing>".into();assert!(wrong.encode().is_err());
    let mut missing=image.clone();missing.hot_graph_globals.clear();
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();assert_eq!(int(export(&mut registry,"Seed")),1);
    let mut forged=image.clone();forged.hot_graph_globals[0].ty="list<int64>".into();
    let err=format!("{:?}",registry.load(&forged.encode().unwrap()).unwrap_err());
    assert!(err.contains("descriptor changed or missing"),"{err}");
    let err=format!("{:?}",registry.load(&missing.encode().unwrap()).unwrap_err());
    assert!(err.contains("descriptor changed or missing"),"{err}");
    assert_eq!(int(export(&mut registry,"Read")),41);
}

#[test]
fn mixed_object_collection_cycles_refuse_both_actual_backends(){
    const OLD:&str=r#"
@WangSchema(id="cycle.node",version=1)
class Node { @WangField(id=1) children:List<Node>; }
hot var children:List<Node> = List.New();
hot var node:Node=new Node{children:children};
pub fn Seed()->int{children.Push(node);return 1;}
pub fn Children()->List<Node>{return children;}
fn main(){}
"#;
    const NEW:&str=r#"
@WangSchema(id="cycle.node",version=2)
class Node { @WangField(id=1) children:List<Node>; @WangField(id=2) level:int; }
hot var children:List<Node> = List.New();
hot var node:Node=new Node{children:children,level:7};
pub fn Children()->List<Node>{return children;}
fn main(){}
"#;
    let mut vm=Vm::new(BufferHost::default());vm.load(source(OLD),false).unwrap();
    vm.run_function(0,"Seed",vec![]).unwrap();
    let Value::List(list)=vm.globals()["m0::children"].clone()else{panic!("list")};
    let result=vm.load(source(NEW),true);
    list.borrow_mut().clear(); // break deliberate cyclic old test data before assertions
    assert!(result.unwrap_err().iter().any(|e|e.message.contains("cyclic")||e.message.contains("depth")));
    let scratch=Scratch::new();let old=scratch.archive(OLD);let new=scratch.archive(NEW);
    let mut registry=HybridRegistry::new();registry.load(&old).unwrap();assert_eq!(int(export(&mut registry,"Seed")),1);
    let handle=handle(export(&mut registry,"Children"));
    let Some(Value::List(list))=registry.resolve_handle(handle)else{panic!("wbc cyclic list")};
    let before=registry.handle_count();let result=registry.load(&new);
    list.borrow_mut().clear();
    let error=format!("{:?}",result.unwrap_err());assert!(error.contains("cyclic"),"{error}");
    assert_eq!(registry.handle_count(),before);assert!(registry.resolve_handle(handle).is_some());
}

#[test]
fn collection_section16_required_and_direct_dag_wire_unchanged(){
    use sha2::{Digest,Sha256};
    fn section(body:&[u8],wanted:u8)->Option<(usize,usize)>{
        let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
        while offset<body.len(){
            let id=body[offset];let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
            let end=offset+37+len;if id==wanted{return Some((offset,end));}offset=end;
        }
        None
    }
    fn digest(mut body:Vec<u8>)->Vec<u8>{
        let hash=Sha256::digest(&body);body.extend_from_slice(&hash);body
    }
    let scratch=Scratch::new();let bytes=scratch.archive(V1);let body=&bytes[..bytes.len()-32];
    assert!(section(body,15).is_some());
    let (start,end)=section(body,16).expect("collection graph requires exact section16");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let error=format!("{:?}",Lib2Image::decode(&digest(missing)).unwrap_err());
    assert!(error.contains("required typed hot collection feature"),"{error}");
    let mut broken=body.to_vec();broken[start+41]^=1; // marker contents after string length
    let hash=Sha256::digest(&broken[start+37..end]);broken[start+5..start+37].copy_from_slice(&hash);
    let error=format!("{:?}",Lib2Image::decode(&digest(broken)).unwrap_err());
    assert!(error.contains("invalid typed hot collection feature marker"),"{error}");

    let direct=scratch.archive(r#"
@WangSchema(id="direct.leaf",version=1) class Leaf {@WangField(id=1) hp:int;}
@WangSchema(id="direct.room",version=1) class Room {@WangField(id=1) child:Leaf;}
hot var leaf:Leaf=new Leaf{hp:13};hot var room:Room=new Room{child:leaf};
pub fn Read()->int{return room.child.hp;}fn main(){}
"#);
    let body=&direct[..direct.len()-32];
    assert!(section(body,15).is_some());assert!(section(body,16).is_none());
    assert_eq!(Lib2Image::decode(&direct).unwrap().encode().unwrap(),direct);
    let marker=b"wang.hot-graph.collections/1";
    let mut payload=Vec::new();payload.extend_from_slice(&(marker.len() as u32).to_le_bytes());payload.extend_from_slice(marker);
    payload.extend_from_slice(&0u32.to_le_bytes()); // no typed globals
    let mut extra=body.to_vec();extra.push(16);extra.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    extra.extend_from_slice(&Sha256::digest(&payload));extra.extend_from_slice(&payload);
    let error=format!("{:?}",Lib2Image::decode(&digest(extra)).unwrap_err());
    assert!(error.contains("required typed hot collection feature"),"{error}");
    let mut registry=HybridRegistry::new();registry.load(&direct).unwrap();
    assert_eq!(int(export(&mut registry,"Read")),13);
}
