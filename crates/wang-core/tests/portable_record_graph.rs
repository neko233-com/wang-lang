//! WNGR2 actual source/strict WBC snapshots and portable adjacent migration.
use std::{fs,path::PathBuf,rc::Rc,sync::{Arc,atomic::{AtomicUsize,Ordering}}};
use wang_core::{driver::{build_sources,build_project},manifest::Project,record,BufferHost,CheckedProject,Value,Vm};
use wang_core::hybrid::{build::build_lib2,container::Lib2Image};
use wang_core::wanglib::ArchiveTarget;
const OLD:&str=r#"
@WangRecord(id="game.actor",version=1)
class Actor { @WangField(id=1) hp:int32; @WangField(id=2) name:string; }
@WangRecord(id="game.save",version=1)
class Save { @WangField(id=1) actor:Actor; @WangField(id=2) items:List<Actor>; @WangField(id=3) index:Map<string,Actor>; @WangField(id=4) matrix:List<Map<string,Actor>>; @WangField(id=5) score:uint64; }
var actor:Actor=new Actor{hp:17,name:"雪"};
var items:List<Actor> = List.New();var index:Map<string,Actor> = Map.New();var matrix:List<Map<string,Actor>> = List.New();
var saved:Save=new Save{actor:actor,items:items,index:index,matrix:matrix,score:18446744073709551615};
pub fn Seed()->int{items.Push(actor);items.Push(actor);index.Set("z",actor);index.Set("a",actor);matrix.Push(index);return 1;}
pub fn Items()->List<Actor>{return items;}
fn main(){}
"#;
const NEW:&str=r#"
@WangRecord(id="game.actor",version=2)
class Actor { @WangField(id=2) label:string; @WangField(id=1) health:int32; }
@WangRecord(id="game.save",version=2)
class Save { @WangField(id=3) byName:Map<string,Actor>; @WangField(id=1) player:Actor; @WangField(id=4) groups:List<Map<string,Actor>>; @WangField(id=2) members:List<Actor>; @WangField(id=5) points:uint64; @WangField(id=6) bonus:int32; }
var actor:Actor=new Actor{health:-9,label:"seed"};
var items:List<Actor> = List.New();var index:Map<string,Actor> = Map.New();var matrix:List<Map<string,Actor>> = List.New();
var saved:Save=new Save{player:actor,members:items,byName:index,groups:matrix,points:0,bonus:99};
pub fn Seed()->int{return 1;}
fn main(){}
"#;
const CYCLE:&str=r#"
@WangRecord(id="game.node",version=1)
class Node { @WangField(id=1) children:List<Node>; }
var children:List<Node> = List.New();var saved:Node = new Node{children:children};
pub fn Seed()->int{children.Push(saved);return 1;}
pub fn Clear()->int{children.Clear();return 1;}
pub fn Deep()->int{
    var tail:Node = new Node{children:List.New()};
    var i:int=0;
    while (i<10) { const parent:Node=new Node{children:List.New()}; parent.children.Push(tail);tail=parent;i=i+1; }
    children.Push(tail);return 1;
}
fn main(){}
"#;
fn source(s:&str)->Arc<CheckedProject>{build_sources("Main.wang",&[("Main.wang".into(),s.into())]).unwrap()}
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{static NEXT:AtomicUsize=AtomicUsize::new(0);loop{let root=std::env::temp_dir().join(format!("wang-record-graph-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));match fs::create_dir(&root){Ok(())=>{let scratch=Self(root);fs::create_dir(scratch.0.join("src")).unwrap();fs::write(scratch.0.join("wang.toml"),"[package]\nname='app'\nstable_id='test.recordgraph'\nversion='1.0.0'\nentry='src/Main.wang'\n").unwrap();return scratch;},Err(e)if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}}}
fn archive(&self,text:&str)->Vec<u8>{fs::write(self.0.join("src/Main.wang"),text).unwrap();let b=build_project(&Project::discover(&self.0).unwrap(),None).unwrap();let (_,bytes,report)=build_lib2(&b,ArchiveTarget::Server).unwrap();assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);bytes}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn call(vm:&mut Vm<BufferHost>,name:&str)->Value{let target=vm.hybrid_exports().into_iter().find(|n|n==name||n.ends_with(&format!(".{name}"))).unwrap();vm.call_hybrid_export(&target,&[]).unwrap()}
fn export_source(project:&Arc<CheckedProject>,vm:&Vm<BufferHost>)->Vec<u8>{record::export_global(project,vm.globals(),"","saved").unwrap()}
fn verify(value:Value,new:bool){
    let Value::Obj(obj)=value else{panic!("root")};let obj=obj.borrow();let Value::Obj(actor)=obj.get(if new{"player"}else{"actor"}).unwrap()else{panic!("actor")};
    assert!(matches!(actor.borrow().get(if new{"health"}else{"hp"}),Some(Value::Int(17))));assert!(matches!(actor.borrow().get(if new{"label"}else{"name"}),Some(Value::Str(s)) if s.as_ref()=="雪"));
    let Value::List(items)=obj.get(if new{"members"}else{"items"}).unwrap()else{panic!("items")};let items=items.borrow();assert_eq!(items.len(),2);let Value::Obj(a)=&items[0]else{panic!("item")};let Value::Obj(b)=&items[1]else{panic!("item")};assert!(!Rc::ptr_eq(a,b));assert!(!Rc::ptr_eq(a,actor));
    let Value::Map(index)=obj.get(if new{"byName"}else{"index"}).unwrap()else{panic!("map")};let index=index.borrow();assert!(matches!(&index[0].0,Value::Str(s) if s.as_ref()=="a"));assert!(matches!(&index[1].0,Value::Str(s) if s.as_ref()=="z"));
    let Value::List(matrix)=obj.get(if new{"groups"}else{"matrix"}).unwrap()else{panic!("matrix")};let matrix=matrix.borrow();assert_eq!(matrix.len(),1);assert!(matches!(&matrix[0],Value::Map(m) if m.borrow().len()==2));
    assert!(matches!(obj.get(if new{"points"}else{"score"}),Some(Value::UInt(u64::MAX))));if new{assert!(matches!(obj.get("bonus"),Some(Value::Int(99))));}
}
#[test]
fn source_wbc_exact_portable_bytes_and_explicit_adjacent_migration(){
    let old=source(OLD);let new=source(NEW);let mut src=Vm::new(BufferHost::default());src.load(old.clone(),false).unwrap();src.run_function(0,"Seed",vec![]).unwrap();let persisted=export_source(&old,&src);assert!(persisted.starts_with(b"WNGR\x02"));assert_eq!(persisted,export_source(&old,&src));verify(record::import(&old,"game.save",&persisted).unwrap(),false);
    assert!(record::import(&new,"game.save",&persisted).is_err());assert!(record::verify_read_compatibility(&old,&new,"game.save").is_err());record::verify_evolution(&old,&new,"game.save").unwrap();
    let scratch=Scratch::new();let old_archive=scratch.archive(OLD);let new_archive=scratch.archive(NEW);let image=Lib2Image::decode(&old_archive).unwrap();assert_eq!(image.encode().unwrap(),old_archive);
    let mut wbc=Vm::new(BufferHost::default());wbc.load_hybrid_module(&old_archive).unwrap();assert!(matches!(call(&mut wbc,"Seed"),Value::Int(1)));let bytes=wbc.export_hybrid_record("","saved").unwrap();assert_eq!(persisted,bytes);verify(wbc.import_hybrid_record("game.save",&bytes).unwrap(),false);
    // The same child declared with scalar fields remains WNGR1 standalone.
    assert_eq!(&record::export_global(&old,src.globals(),"","actor").unwrap()[..5],b"WNGR\x01");assert_eq!(&wbc.export_hybrid_record("","actor").unwrap()[..5],b"WNGR\x01");
    let mut seed_src=Vm::new(BufferHost::default());seed_src.load(new.clone(),false).unwrap();let seed=export_source(&new,&seed_src);let migrated=record::migrate_adjacent(&old,&new,"game.save",&persisted,&seed).unwrap();
    verify(record::import(&new,"game.save",&migrated).unwrap(),true);let mut next=Vm::new(BufferHost::default());next.load_hybrid_module(&new_archive).unwrap();assert_eq!(next.export_hybrid_record("","saved").unwrap(),seed);verify(next.import_hybrid_record("game.save",&migrated).unwrap(),true);
    assert_eq!(record::migrate_chain(&old,"game.save",&persisted,&[record::MigrationStep::Fill{reader:&new,seed:&seed}]).unwrap(),migrated);
}
#[test]
fn malformed_portable_graph_nominal_duplicates_cycles_and_size_refuse(){
    let project=source(OLD);let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();vm.run_function(0,"Seed",vec![]).unwrap();let bytes=export_source(&project,&vm);
    let Value::List(list)=vm.globals()["m0::items"].clone()else{panic!("list")};list.borrow_mut().push(Value::Int(7));assert!(record::export_global(&project,vm.globals(),"","saved").is_err());list.borrow_mut().pop();
    let item=list.borrow()[0].clone();list.borrow_mut().resize(4097,item);assert!(record::export_global(&project,vm.globals(),"","saved").unwrap_err().contains("limit"));list.borrow_mut().truncate(2);
    let Value::Map(map)=vm.globals()["m0::index"].clone()else{panic!("map")};let duplicate=map.borrow()[0].clone();map.borrow_mut().push(duplicate);assert!(record::export_global(&project,vm.globals(),"","saved").is_err());map.borrow_mut().pop();assert_eq!(bytes,export_source(&project,&vm));
    let scratch=Scratch::new();let archive=scratch.archive(OLD);let mut wbc=Vm::new(BufferHost::default());wbc.load_hybrid_module(&archive).unwrap();call(&mut wbc,"Seed");let Value::List(wlist)=call(&mut wbc,"Items")else{panic!("WBC list")};
    let fake=Value::obj(wang_core::value::Obj{key:"Actor".into(),name:"Actor".into(),fields:vec![("hp".into(),Value::Int(17)),("name".into(),Value::str("snow"))]});wlist.borrow_mut().push(fake);assert!(wbc.export_hybrid_record("","saved").is_err());wlist.borrow_mut().pop();assert_eq!(wbc.export_hybrid_record("","saved").unwrap(),bytes);
    let mut trailing=bytes.clone();trailing.push(0);let mut wrong=bytes.clone();let offset=5+1+"game.save".len()+4+2;wrong[offset..offset+4].copy_from_slice(&0u32.to_le_bytes());
    let mut wrong_desc=bytes.clone();let at=offset+4+2;wrong_desc[at]=b'X';
    // Forge duplicate UTF8 map keys in a well-framed persisted value.
    fn read_u32(bytes:&[u8],at:&mut usize)->u32{let n=u32::from_le_bytes(bytes[*at..*at+4].try_into().unwrap());*at+=4;n}
    let mut duplicate_key=bytes.clone();let mut at=offset;
    loop{let id=read_u32(&bytes,&mut at);let desc=u16::from_le_bytes(bytes[at..at+2].try_into().unwrap()) as usize;at+=2+desc;let len=read_u32(&bytes,&mut at) as usize;if id==3{break;}at+=len;}
    assert_eq!(read_u32(&bytes,&mut at),2);let len=read_u32(&bytes,&mut at) as usize;assert_eq!(len,1);assert_eq!(bytes[at],b'a');at+=len;let value=read_u32(&bytes,&mut at) as usize;at+=value;assert_eq!(read_u32(&bytes,&mut at),1);assert_eq!(bytes[at],b'z');duplicate_key[at]=b'a';
    for bad in [trailing,wrong,wrong_desc,duplicate_key,bytes[..bytes.len()-1].to_vec(),vec![0;record::MAX_RECORD_BYTES+1]]{assert!(record::import(&project,"game.save",&bad).is_err());assert!(wbc.import_hybrid_record("game.save",&bad).is_err());}
    let cyclic=source(CYCLE);let mut src=Vm::new(BufferHost::default());src.load(cyclic.clone(),false).unwrap();src.run_function(0,"Seed",vec![]).unwrap();let err=record::export_global(&cyclic,src.globals(),"","saved").unwrap_err();assert!(err.contains("cyclic"),"{err}");src.run_function(0,"Clear",vec![]).unwrap();src.run_function(0,"Deep",vec![]).unwrap();let err=record::export_global(&cyclic,src.globals(),"","saved").unwrap_err();assert!(err.contains("depth"),"{err}");src.run_function(0,"Clear",vec![]).unwrap();
    let mut wbc=Vm::new(BufferHost::default());wbc.load_hybrid_module(&scratch.archive(CYCLE)).unwrap();call(&mut wbc,"Seed");let error=wbc.export_hybrid_record("","saved").unwrap_err();assert!(error.contains("cyclic"),"{error}");call(&mut wbc,"Clear");call(&mut wbc,"Deep");let err=wbc.export_hybrid_record("","saved").unwrap_err();assert!(err.contains("depth"),"{err}");call(&mut wbc,"Clear");
}
#[test]
fn section18_required_and_legacy_v1_unchanged(){
    use sha2::{Digest,Sha256};
    let scratch=Scratch::new();let bytes=scratch.archive(OLD);let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut marker=None;
    while offset<body.len(){let id=body[offset];let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+len;if id==18{marker=Some((offset,end));}offset=end;}
    let (start,end)=marker.expect("required section18");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut wrong=body.to_vec();wrong[start+37]^=1;let hash=Sha256::digest(&wrong[start+37..end]);wrong[start+5..start+37].copy_from_slice(&hash);let hash=Sha256::digest(&wrong);wrong.extend_from_slice(&hash);assert!(Lib2Image::decode(&wrong).is_err());
    let plain=scratch.archive("@WangRecord(id=\"plain\",version=1) class Save {@WangField(id=1) count:int32;} var saved:Save=new Save{count:7}; pub fn Count()->int32{return saved.count;}");let decoded=Lib2Image::decode(&plain).unwrap();assert_eq!(decoded.encode().unwrap(),plain);let mut root=Vm::new(BufferHost::default());root.load_hybrid_module(&plain).unwrap();assert_eq!(&root.export_hybrid_record("","saved").unwrap()[..5],b"WNGR\x01");
    let mut extra=plain[..plain.len()-32].to_vec();extra.extend_from_slice(&body[start..end]);let digest=Sha256::digest(&extra);extra.extend_from_slice(&digest);assert!(Lib2Image::decode(&extra).is_err());
}

#[test]
fn recursive_evolution_requires_exact_descriptors_and_explicit_required_data(){
    let old=source(OLD);let mut vm=Vm::new(BufferHost::default());vm.load(old.clone(),false).unwrap();vm.run_function(0,"Seed",vec![]).unwrap();let bytes=export_source(&old,&vm);
    let renamed=NEW.replace(" @WangField(id=6) bonus:int32;","").replace(",bonus:99","");let renamed=source(&renamed);
    record::verify_read_compatibility(&old,&renamed,"game.save").unwrap();let imported=record::import(&renamed,"game.save",&bytes).unwrap();let Value::Obj(root)=imported else{panic!("root")};let root=root.borrow();let Value::Obj(actor)=root.get("player").unwrap()else{panic!("actor")};assert!(matches!(actor.borrow().get("health"),Some(Value::Int(17))));
    let reencoded=record::migrate_chain(&old,"game.save",&bytes,&[record::MigrationStep::Reencode(&renamed)]).unwrap();assert!(record::import(&renamed,"game.save",&reencoded).is_ok());assert!(record::import(&old,"game.save",&reencoded).is_err());
    let nested_add=NEW.replace("@WangField(id=1) health:int32;","@WangField(id=1) health:int32; @WangField(id=3) armor:int32;").replace("health:-9,label:\"seed\"","health:-9,label:\"seed\",armor:0");let nested_add=source(&nested_add);assert!(record::verify_evolution(&old,&nested_add,"game.save").unwrap_err().contains("nested required"));
    let retire=NEW.replace("@WangRecord(id=\"game.save\",version=2)","@WangRecord(id=\"game.save\",version=2) @WangReservedField(id=4)").replace(" @WangField(id=4) groups:List<Map<string,Actor>>;","").replace(",groups:matrix","");let retire=source(&retire);assert!(record::verify_evolution(&old,&retire,"game.save").unwrap_err().contains("complex retired"));
    let changed=source(&NEW.replace("game.actor","game.other"));assert!(record::verify_evolution(&old,&changed,"game.save").unwrap_err().contains("descriptor"));
    let scalar=source("@WangRecord(id=\"game.save\",version=1) class Save {@WangField(id=1) count:int32;} fn main(){}");assert!(record::verify_evolution(&scalar,&renamed,"game.save").unwrap_err().contains("format transition"));
    let scratch=Scratch::new();let mut image=Lib2Image::decode(&scratch.archive(OLD)).unwrap();let root=image.schema_identities.iter_mut().find(|e|e.declared_id=="game.save").unwrap();root.fields[0].ty=Some("record2:record:missing".into());assert!(image.encode().is_err());
}
