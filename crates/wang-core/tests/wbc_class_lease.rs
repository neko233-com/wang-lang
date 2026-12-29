use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value,Instruction},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
class Child { value:int32; }
class Holder { child:Option<Rc<Child>>; }
class PairHolder { left:Option<Rc<Child>>; right:Option<Rc<Child>>; }
fn ReadChild(h:Holder)->int32{return match(h.child){Option.Some(x)=>7,Option.None()=>-1};}
fn FailOptional()->Option<Rc<Child>>{Assert(false);return Option.None();}
pub fn MakeRoot()->Rc<Child>{return Rc.New(new Child{value:7});}
pub fn MakeWeak(root:Rc<Child>)->Weak<Child>{return root.Downgrade();}
pub fn Count(w:Weak<Child>)->int64{return w.StrongCount();}
pub fn Scope(w:Weak<Child>)->int32{{const h=new Holder{child:w.Upgrade()};AssertEq(w.StrongCount(),2);AssertEq(ReadChild(h),7);}return w.StrongCount() as int32;}
pub fn Partial(w:Weak<Child>)->int32{const h=new PairHolder{left:w.Upgrade(),right:FailOptional()};return 0;}
"#;
fn invoke(r:&mut HybridRegistry,name:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{let name=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{name}"))).unwrap();r.call_export(&name,args)}
fn archive()->(Lib2Image,Vec<u8>){let p=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();let(_,bytes,report)=build_lib2_project(p,"lexical-class-owner").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");(Lib2Image::decode(&bytes).unwrap(),bytes)}
#[test]
fn exact_class_lease_frame_retirement_and_partial_initialization(){
 let(base,bytes)=archive();assert_eq!(base.encode().unwrap(),bytes);
 assert!(base.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::NewOwnedObj));assert!(base.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::ReleaseOwnedObj));
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let root=invoke(&mut r,"MakeRoot",&[]).unwrap();let weak=invoke(&mut r,"MakeWeak",&[root]).unwrap();assert_eq!(invoke(&mut r,"Count",&[weak]).unwrap(),Value::I64(1));
 assert_eq!(invoke(&mut r,"Scope",&[weak]).unwrap(),Value::I32(1));
 assert!(invoke(&mut r,"Partial",&[weak]).is_err());assert_eq!(invoke(&mut r,"Count",&[weak]).unwrap(),Value::I64(1));let live=r.handle_count();
 for _ in 0..8{assert_eq!(invoke(&mut r,"Scope",&[weak]).unwrap(),Value::I32(1));assert!(invoke(&mut r,"Partial",&[weak]).is_err());assert_eq!(invoke(&mut r,"Count",&[weak]).unwrap(),Value::I64(1));assert_eq!(r.handle_count(),live);}
 let Value::Ref(root)=root else{panic!("root")};let Value::Ref(weak)=weak else{panic!("weak")};assert!(r.release_handle(root));assert!(r.release_handle(weak));
}
#[test]
fn exact_class_marker_and_malformed_owner_provenance(){
 let(base,bytes)=archive();let mut bad=base.clone();bad.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::NewOwnedObj).unwrap().imm=0;assert!(bad.encode().is_err());
 let mut bad=base.clone();let callee=bad.image.methods.iter().find(|m|m.name=="ReadChild").unwrap().code.unwrap().method as usize;bad.code.methods[callee].code[0]=Instruction::new(Op::ReleaseOwnedObj,0,0,0,0);assert!(bad.encode().is_err(),"borrower may not retire caller owner");
 let mut early=base.clone();let scope=early.image.methods.iter().find(|m|m.name=="Scope").unwrap().code.unwrap().method as usize;let init=early.code.methods[scope].code.iter_mut().find(|i|i.op==Op::SetField).unwrap();*init=Instruction::new(Op::Nop,0,0,0,0);let error=early.encode().unwrap_err().to_string();assert!(error.contains("class borrow before full initialization"),"{error}");
 let mut bad=base.clone();let scope=bad.image.methods.iter().find(|m|m.name=="Scope").unwrap().code.unwrap().method as usize;let body=&mut bad.code.methods[scope].code;let owned=body.iter().find(|i|i.op==Op::NewOwnedObj).unwrap().a;let release=body.iter_mut().find(|i|i.op==Op::ReleaseOwnedObj).unwrap();release.a=owned;let last=body.last_mut().unwrap();*last=Instruction::new(Op::Ret,owned,1,0,0);assert!(bad.encode().is_err(),"stale or escaped class owner return");
 use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
 while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==37{marker=Some((off,end));}off=end;}
 let(start,end)=marker.expect("exact required class owner marker");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
