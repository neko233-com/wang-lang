use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
class Child { value:int32; }
class Holder { child:Option<Rc<Child>>; }
fn ReadChild(h:Holder)->int32{return match(h.child){Option.Some(x)=>x.Get().value,Option.None()=>-1};}
pub fn MakeRoot()->Rc<Child>{return Rc.New(new Child{value:7});}
pub fn MakeWeak(root:Rc<Child>)->Weak<Child>{return root.Downgrade();}
pub fn Count(w:Weak<Child>)->int64{return w.StrongCount();}
pub fn MoveConst(w:Weak<Child>)->int64{
 const a=new Holder{child:w.Upgrade()};AssertEq(w.StrongCount(),2);
 {const b=a;AssertEq(ReadChild(b),7);}
 return w.StrongCount();
}
pub fn MoveVar(w:Weak<Child>)->int64{
 var a=new Holder{child:w.Upgrade()};AssertEq(w.StrongCount(),2);
 {var b=a;AssertEq(ReadChild(b),7);}
 return w.StrongCount();
}
pub fn MoveBranch(w:Weak<Child>,takeBranch:bool)->int64{
 const a=new Holder{child:w.Upgrade()};
 if(takeBranch){const b=a;AssertEq(ReadChild(b),7);}
 if(takeBranch){AssertEq(w.StrongCount(),1);}else{AssertEq(w.StrongCount(),2);}
 return w.StrongCount();
}
pub fn MoveBranchScoped(w:Weak<Child>,takeBranch:bool)->int64{
 var result:int64=0;
 {const a=new Holder{child:w.Upgrade()};
  if(takeBranch){const b=a;AssertEq(ReadChild(b),7);}
  if(takeBranch){AssertEq(w.StrongCount(),1);}else{AssertEq(w.StrongCount(),2);}
  result=w.StrongCount();}
 AssertEq(w.StrongCount(),1);return result;
}
fn BorrowedAlias(h:Holder)->int32{const b=h;return ReadChild(b);}
pub fn Borrowed(w:Weak<Child>)->int64{
 {const a=new Holder{child:w.Upgrade()};AssertEq(BorrowedAlias(a),7);AssertEq(ReadChild(a),7);AssertEq(w.StrongCount(),2);}
 return w.StrongCount();
}
"#;
fn call(r:&mut HybridRegistry,name:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{let key=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{name}"))).unwrap();r.call_export(&key,args)}
fn archive()->(Lib2Image,Vec<u8>){let p=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();let(_,bytes,report)=build_lib2_project(p,"shared-class-move").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");(Lib2Image::decode(&bytes).unwrap(),bytes)}
#[test]
fn branch_sensitive_move_retires_only_the_actual_owner(){
 let(lib,bytes)=archive();assert!(lib.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::MoveSharedClass));assert!(lib.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::ReleaseMaybeMovedClass));assert_eq!(lib.encode().unwrap(),bytes);
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let root=call(&mut r,"MakeRoot",&[]).unwrap();let w=call(&mut r,"MakeWeak",&[root]).unwrap();
 for name in ["MoveConst","MoveVar","Borrowed"]{assert_eq!(call(&mut r,name,&[w]).unwrap(),Value::I64(1),"{name}");}
 assert_eq!(call(&mut r,"MoveBranch",&[w,Value::I64(1)]).unwrap(),Value::I64(1));assert_eq!(call(&mut r,"MoveBranch",&[w,Value::I64(0)]).unwrap(),Value::I64(2));assert_eq!(call(&mut r,"Count",&[w]).unwrap(),Value::I64(1));let live=r.handle_count();
 for _ in 0..8{for name in ["MoveBranch","MoveBranchScoped"]{assert_eq!(call(&mut r,name,&[w,Value::I64(1)]).unwrap(),Value::I64(1));assert_eq!(call(&mut r,name,&[w,Value::I64(0)]).unwrap(),Value::I64(2));assert_eq!(call(&mut r,"Count",&[w]).unwrap(),Value::I64(1));assert_eq!(r.handle_count(),live);}}
 let Value::Ref(root)=root else{panic!()};let Value::Ref(w)=w else{panic!()};assert!(r.release_handle(root));assert!(r.release_handle(w));
}
#[test]
fn moved_source_cannot_be_released_as_live_or_rebound_from_stale_slot(){
 let(lib,_)=archive();
 let mut bad=lib.clone();let op=bad.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::MoveSharedClass).unwrap();op.a=op.b;assert!(bad.encode().is_err(),"source register cannot be destination");
 let mut bad=lib.clone();let method=bad.image.methods.iter().find(|m|m.name=="MoveBranchScoped").unwrap().code.unwrap().method as usize;let release=bad.code.methods[method].code.iter_mut().find(|i|i.op==Op::ReleaseMaybeMovedClass).unwrap();release.op=Op::ReleaseSharedClass;let error=bad.encode().unwrap_err().to_string();assert!(error.contains("moved")||error.contains("exact local binding"),"{error}");
 let mut bad=lib.clone();let body=&mut bad.code.methods[method].code;let move_at=body.iter().position(|i|i.op==Op::MoveSharedClass).unwrap();let old=body[move_at].b;let ty=body[move_at].imm;
 let bind=body.iter_mut().skip(move_at+1).find(|i|i.op==Op::ReleaseSharedClass).unwrap();bind.op=Op::BindSharedClass;bind.b=old;bind.imm=ty;assert!(bad.encode().is_err(),"moved source aliases cannot be rebound");
}

#[test]
fn independent_and_overlapping_typed_collection_cohorts_are_proved(){
 let source=r#"
 class GoodLeaf { value:int32; }
 class GoodHolder { item:Option<Rc<GoodLeaf>>; }
 class GoodNested { item:GoodHolder; }
 class LegacyLeaf { value:int32; }
 class LegacyHolder { item:Option<Rc<LegacyLeaf>>; }
 class LegacyNested { item:LegacyHolder; }
 pub fn Independent()->int64{
  const r=Rc.New(new GoodLeaf{value:7});const w=r.Downgrade();
  {const wrapper=Rc.New(new GoodNested{item:new GoodHolder{item:w.Upgrade()}});
   AssertEq(match(wrapper.Get().item.item){Option.Some(x)=>x.Get().value,Option.None()=>-1},7);}
  return w.StrongCount();
 }
 pub fn OwnedList()->int32{
  const r=Rc.New(new LegacyLeaf{value:7});const w=r.Downgrade();
  const wrapper=Rc.New(new LegacyHolder{item:w.Upgrade()});
  const values:List<LegacyHolder> = List.New();values.Push(wrapper.Get());
  return match(values.Get(0).item){Option.Some(x)=>x.Get().value,Option.None()=>-1};
 }
 pub fn OverlappingNested()->int32{
  const r=Rc.New(new LegacyLeaf{value:7});const w=r.Downgrade();
  const wrapper=Rc.New(new LegacyNested{item:new LegacyHolder{item:w.Upgrade()}});
  return match(wrapper.Get().item.item){Option.Some(x)=>x.Get().value,Option.None()=>-1};
 }
 "#;
 let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();let(_,bytes,report)=build_lib2_project(project,"independent-cohorts").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");
 let lib=Lib2Image::decode(&bytes).unwrap();
 let marked=|name:&str|{let method=lib.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method as usize;lib.code.methods[method].code.iter().any(|i|matches!(i.op,Op::NewSharedClass|Op::BindSharedClass|Op::ReleaseSharedClass|Op::GetSharedClassField|Op::GetSharedClassRc|Op::MoveSharedClass|Op::ReleaseMaybeMovedClass))};
 assert!(marked("Independent"));assert!(marked("OwnedList"));assert!(marked("OverlappingNested"));
 let method=lib.image.methods.iter().find(|m|m.name=="OwnedList").unwrap().code.unwrap().method as usize;
 assert!(lib.code.methods[method].code.iter().any(|i|i.op==Op::NewSharedCollection));
 assert!(lib.code.methods[method].code.iter().any(|i|i.op==Op::CallSharedCollection));
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();assert_eq!(call(&mut r,"Independent",&[]).unwrap(),Value::I64(1));assert_eq!(call(&mut r,"OwnedList",&[]).unwrap(),Value::I32(7));assert_eq!(call(&mut r,"OverlappingNested",&[]).unwrap(),Value::I32(7));
 // An actually unproved collection method must never silently fall back
 // to ordinary host slots while carrying the same owning nominal graph.
 let opaque=source.replace("values.Push(wrapper.Get());","values.Push(wrapper.Get());if(values.Contains(wrapper.Get())){return 7;}");
 let project=build_sources("Main.wang",&[("Main.wang".into(),opaque)]).unwrap();
 let error=build_lib2_project(project,"overlapping-opaque-cohort").unwrap_err();
 assert!(error.contains("E_WBC_CLASS_COLLECTION_OWNER"),"{error}");
}
