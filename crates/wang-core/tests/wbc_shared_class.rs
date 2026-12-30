use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value,Instruction},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
class Child { value:int32; }
class Holder { child:Option<Rc<Child>>; }
class PairHolder { left:Holder; right:Option<Rc<Child>>; }
class Node { back:Option<Rc<Node>>; }
fn AliasOutlivesWrapper(w:Weak<Child>)->Holder {
 const wrapper=Rc.New(new Holder{child:w.Upgrade()});
 return wrapper.Get();
}
fn Read(h:Holder)->int32{return match(h.child){Option.Some(x)=>x.Get().value,Option.None()=>-1};}
fn FailOptional()->Option<Rc<Child>>{Assert(false);return Option.None();}
pub fn MakeRoot()->Rc<Child>{return Rc.New(new Child{value:7});}
pub fn MakeWeak(root:Rc<Child>)->Weak<Child>{return root.Downgrade();}
pub fn Count(w:Weak<Child>)->int64{return w.StrongCount();}
pub fn MakeHolder(w:Weak<Child>)->Holder{return AliasOutlivesWrapper(w);}
pub fn MakeBareChild()->Child{return new Child{value:33};}
pub fn BorrowHolder(h:Holder)->int32{return Read(h);}
pub fn MakeNode()->Rc<Node>{return Rc.New(new Node{back:Option.None()});}
pub fn MakeNodeWeak(root:Rc<Node>)->Weak<Node>{return root.Downgrade();}
pub fn NodeCount(w:Weak<Node>)->int64{return w.StrongCount();}
pub fn MakeCycle(root:Rc<Node>)->int32{const alias=root.Get();const w=root.Downgrade();alias.back=w.Upgrade();return 1;}
pub fn ClearCycle(root:Rc<Node>)->int32{const alias=root.Get();alias.back=Option.None();return 1;}

pub fn LastWrapper(w:Weak<Child>)->int64{
 {const h=Rc.New(new Holder{child:w.Upgrade()});AssertEq(w.StrongCount(),2);AssertEq(Read(h.Get()),7);}
 return w.StrongCount();
}
pub fn Alias(w:Weak<Child>)->int64{
 {const a=AliasOutlivesWrapper(w);AssertEq(w.StrongCount(),2);AssertEq(Read(a),7);}
 AssertEq(w.StrongCount(),1);
 {const wrapper=Rc.New(new Holder{child:w.Upgrade()});const a=wrapper.Get();
  {var b=wrapper.Get();b=b;AssertEq(Read(b),7);AssertEq(w.StrongCount(),2);}
  AssertEq(Read(a),7);AssertEq(w.StrongCount(),2);}
 return w.StrongCount();
}
pub fn Field(w:Weak<Child>)->int64{
 {const outer=Rc.New(new PairHolder{left:new Holder{child:w.Upgrade()},right:Option.None()});
  const a=outer.Get().left;AssertEq(Read(a),7);AssertEq(w.StrongCount(),2);}
 return w.StrongCount();
}
pub fn Partial(w:Weak<Child>)->int64{
 const outer=Rc.New(new PairHolder{left:new Holder{child:w.Upgrade()},right:FailOptional()});
 return w.StrongCount();
}
"#;
fn invoke(r:&mut HybridRegistry,name:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{let name=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{name}"))).unwrap();r.call_export(&name,args)}
fn archive()->(Lib2Image,Vec<u8>){let p=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();let(_,bytes,report)=build_lib2_project(p,"shared-class-owner").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");(Lib2Image::decode(&bytes).unwrap(),bytes)}
#[test]
fn rc_payload_last_owner_and_independent_aliases(){
 let(base,bytes)=archive();assert_eq!(base.encode().unwrap(),bytes);
 for op in [Op::NewSharedClass,Op::BindSharedClass,Op::ReleaseSharedClass,Op::GetSharedClassField,Op::GetSharedClassRc]{assert!(base.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==op),"{op:?}");}
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let root=invoke(&mut r,"MakeRoot",&[]).unwrap();let w=invoke(&mut r,"MakeWeak",&[root]).unwrap();let args=&[w];
 for name in ["LastWrapper","Alias","Field"]{assert_eq!(invoke(&mut r,name,args).unwrap(),Value::I64(1),"{name}");}
 assert!(invoke(&mut r,"Partial",args).is_err());assert_eq!(invoke(&mut r,"Count",args).unwrap(),Value::I64(1));let live=r.handle_count();
 for _ in 0..8{for name in ["LastWrapper","Alias","Field"]{assert_eq!(invoke(&mut r,name,args).unwrap(),Value::I64(1),"{name}");}assert!(invoke(&mut r,"Partial",args).is_err());assert_eq!(invoke(&mut r,"Count",args).unwrap(),Value::I64(1));assert_eq!(r.handle_count(),live);}
 let holder=invoke(&mut r,"MakeHolder",args).unwrap();assert_eq!(invoke(&mut r,"Count",args).unwrap(),Value::I64(2));assert_eq!(invoke(&mut r,"BorrowHolder",&[holder]).unwrap(),Value::I32(7));
 let foreign=invoke(&mut r,"MakeBareChild",&[]).unwrap();assert!(invoke(&mut r,"BorrowHolder",&[foreign]).is_err());
 let Value::Ref(h)=holder else{panic!()};assert!(r.release_handle(h));assert_eq!(invoke(&mut r,"Count",args).unwrap(),Value::I64(1));
 let new_holder=invoke(&mut r,"MakeHolder",args).unwrap();assert!(invoke(&mut r,"BorrowHolder",&[holder]).is_err());let Value::Ref(h)=new_holder else{panic!()};assert!(r.release_handle(h));let Value::Ref(h)=foreign else{panic!()};assert!(r.release_handle(h));
 let node=invoke(&mut r,"MakeNode",&[]).unwrap();let node_weak=invoke(&mut r,"MakeNodeWeak",&[node]).unwrap();assert_eq!(invoke(&mut r,"MakeCycle",&[node]).unwrap(),Value::I32(1));assert_eq!(invoke(&mut r,"NodeCount",&[node_weak]).unwrap(),Value::I64(2));assert_eq!(invoke(&mut r,"ClearCycle",&[node]).unwrap(),Value::I32(1));assert_eq!(invoke(&mut r,"NodeCount",&[node_weak]).unwrap(),Value::I64(1));
 let Value::Ref(h)=node else{panic!()};assert!(r.release_handle(h));assert_eq!(invoke(&mut r,"NodeCount",&[node_weak]).unwrap(),Value::I64(0));let Value::Ref(h)=node_weak else{panic!()};assert!(r.release_handle(h));
 let Value::Ref(root)=root else{panic!()};let Value::Ref(w)=w else{panic!()};assert!(r.release_handle(root));assert!(r.release_handle(w));
}
#[test]
fn shared_marker_required_and_unknown_nominal_rejected(){
 let(base,bytes)=archive();let mut bad=base.clone();bad.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::NewSharedClass).unwrap().imm=0;assert!(bad.encode().is_err());
 let mut bad=base.clone();let method=bad.image.methods.iter().find(|m|m.name=="Read").unwrap();let target=method.code.unwrap().method as usize;let wang_core::hybrid::image::TypeRef::Ref(holder)=method.params[0]else{panic!()};let op=bad.code.methods[target].code.iter_mut().find(|i|i.op==Op::GetSharedClassRc).unwrap();*op=Instruction::new(Op::ReleaseSharedClass,0,0,0,holder.0);let error=bad.encode().unwrap_err().to_string();assert!(error.contains("shared release requires exact local binding"),"{error}");
 use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
 while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==38{marker=Some((off,end));}off=end;}
 let(start,end)=marker.unwrap();let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}

#[test]
fn typed_class_collection_cohort_retires_actual_children(){
 let source=r#"
 class Child { value:int32; }
 class Holder { child:Option<Rc<Child>>; }
 pub fn Legacy()->int32{
  const root=Rc.New(new Child{value:7});const w=root.Downgrade();
  {const values:List<Holder> = List.New();{const h=Rc.New(new Holder{child:w.Upgrade()});values.Push(h.Get());}
   AssertEq(match(values.Get(0).child){Option.Some(x)=>x.Get().value,Option.None()=>-1},7);AssertEq(w.StrongCount(),2);values.Clear();}
  AssertEq(w.StrongCount(),1);return 7;
 }
 "#;
 let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();let(_,bytes,report)=build_lib2_project(p,"ordinary-collection").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");
 let lib=Lib2Image::decode(&bytes).unwrap();assert!(lib.code.methods.iter().flat_map(|m|&m.code).any(|i|matches!(i.op,Op::NewSharedCollection)));assert!(lib.code.methods.iter().flat_map(|m|&m.code).any(|i|matches!(i.op,Op::CallSharedCollection)));
 // A different nominal/action or a truncated call must never be accepted
 // as an ordinary host operation: the typed site is independently proved.
 let mut wrong=lib.clone();
 let site=wrong.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallSharedCollection).unwrap();
 site.imm&=!((1<<20)-1);
 assert!(wrong.encode().is_err());
 let mut wrong=lib.clone();
 let site=wrong.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallSharedCollection).unwrap();
 site.c=0;
 assert!(wrong.encode().is_err());
 use sha2::{Digest,Sha256};
 let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
 while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==40{marker=Some((off,end));}off=end;}
 let(start,end)=marker.expect("mandatory typed collection section");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();assert_eq!(invoke(&mut r,"Legacy",&[]).unwrap(),Value::I32(7));
}
