//! Checked scalar local pressure independent of physical compact registers.
use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value,Instruction},container::Lib2Image,vm::HybridRegistry}};
fn source(n:usize)->String{
 let mut s="fn Seed(x:int64)->int64{return x*17+3;} pub fn Accumulate(base:int64,flag:bool)->int64{\n".to_owned();
 for i in 0..n{s+=&format!("var v{i}:int64=Seed(base+{i});\n");}
 s+="var total:int64=0; if(flag){const branch:int64=Seed(base); v0+=branch;}else{const branch:int64=Seed(base+1);v0-=branch;}\n";
 for i in 0..n{s+=&format!("total+=v{i};\n");}
 s+="return total;}";s
}
fn oracle(n:usize,base:i64,flag:bool)->i64{let seed=|x:i64|x.wrapping_mul(17).wrapping_add(3);let mut total=0i64;for i in 0..n{total=total.wrapping_add(seed(base.wrapping_add(i as i64)));}if flag{total.wrapping_add(seed(base))}else{total.wrapping_sub(seed(base.wrapping_add(1)))}}
fn build(n:usize)->(Lib2Image,Vec<u8>){
 let text=source(n);let p=build_sources("Main.wang",&[("Main.wang".into(),text)]).unwrap();
 let(_,bytes,report)=build_lib2_project(p,"scalar-spill").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");(Lib2Image::decode(&bytes).unwrap(),bytes)
}
fn method(lib:&Lib2Image)->usize{lib.image.methods.iter().find(|m|m.name=="Accumulate").unwrap().code.unwrap().method as usize}
fn invalid(lib:&Lib2Image)->bool{match lib.encode(){Err(_)=>true,Ok(bytes)=>HybridRegistry::new().load(&bytes).is_err()}}
#[test]
fn actual_scalar_spill_257_and_512_live_runtime_values(){
 for n in [257,512]{
  let(lib,bytes)=build(n);let body=&lib.code.methods[method(&lib)];assert!(body.num_regs<64,"{}",body.num_regs);
  let slots=body.code.iter().filter(|i|i.op==Op::SpillStore).map(|i|i.imm).max().unwrap()+1;
  println!("live scalar locals {n}: physical registers {}, exact typed frame slots {slots}",body.num_regs);
  assert!(body.code.iter().any(|i|i.op==Op::SpillLoad));assert!(body.code.iter().any(|i|i.op==Op::SpillClear));
  assert!(body.code.iter().filter(|i|i.op==Op::SpillStore).map(|i|i.imm).max().unwrap() as usize>=n);
  assert_eq!(lib.encode().unwrap(),bytes);
  let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let name=r.export_names().into_iter().find(|s|s.ends_with(".Accumulate")).unwrap();let live=r.handle_count();
  for base in [0,-91,i64::MAX-3]{for flag in [false,true]{assert_eq!(r.call_export(&name,&[Value::I64(base),Value::I64(flag as i64)]).unwrap(),Value::I64(oracle(n,base,flag)));assert_eq!(r.handle_count(),live);}}
 }
}
#[test]
fn exact_spill_layout_rejects_uninitialized_wrong_kind_missing_marker(){
 let(lib,bytes)=build(257);let m=method(&lib);
 let mut bad=lib.clone();let store=bad.code.methods[m].code.iter_mut().find(|i|i.op==Op::SpillStore&&i.imm==0).unwrap();*store=Instruction::new(Op::Nop,0,0,0,0);assert!(invalid(&bad),"uninitialized lexical slot");
 let mut bad=lib.clone();bad.code.methods[m].code.iter_mut().find(|i|i.op==Op::SpillLoad).unwrap().b=3;assert!(invalid(&bad),"wrong slot type");
 let mut bad=lib.clone();bad.code.methods[m].code.iter_mut().find(|i|i.op==Op::SpillLoad).unwrap().imm=u32::MAX;assert!(invalid(&bad),"sparse hostile slot");
 use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
 while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==39{marker=Some((off,end));}off=end;}
 let(start,end)=marker.expect("exact scalar spill marker");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}

#[test]
fn raw_host_claim_cannot_mint_spill_authority_before_effects(){
 use std::sync::Arc;
 use wang_core::hybrid::{bytecode::{CodeUnit,MethodCode,MethodSig,RegType,VmHost,VmError,VerifyContext,run},abi::{MethodHandle,TypeHandle,FieldHandle}};
 struct Host{polls:usize}
 impl VmHost for Host{
  fn scalar_spill_layout(&self,_:usize)->Option<Arc<[u8]>>{Some(Arc::from([2u8]))}
  fn poll_reload(&mut self)->Result<(),VmError>{self.polls+=1;Ok(())}
  fn call_native(&mut self,_:MethodHandle,_:&[Value])->Result<Value,VmError>{panic!("unexpected native effect")}
  fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected heap effect")}
  fn get_field(&mut self,_:u64,_:FieldHandle)->Result<Value,VmError>{panic!("unexpected heap effect")}
  fn set_field(&mut self,_:u64,_:FieldHandle,_:Value)->Result<(),VmError>{panic!("unexpected heap effect")}
 }
 let unit=CodeUnit{methods:vec![MethodCode{sig:MethodSig::new(vec![RegType::I64],RegType::I64),num_regs:2,pool:vec![],handlers:vec![],code:vec![
  Instruction::new(Op::Nop,0,0,0,0),Instruction::new(Op::SpillStore,0,2,0,0),
  Instruction::new(Op::SpillLoad,1,2,0,0),Instruction::new(Op::Ret,1,1,0,0)
 ]}]};
 let natives=Default::default();let fields=Default::default();let ctx=VerifyContext{natives:&natives,fields:&fields};
 let mut host=Host{polls:0};let err=run(&unit,0,&[Value::I64(7)],&mut host,&ctx).unwrap_err();
 assert!(matches!(err,VmError::Native(ref message) if message.contains("missing pinned layout")),"{err:?}");
 assert_eq!(host.polls,0);
}

#[test]
fn mixed_scalar_spill_keeps_i32_bool_and_binary64_carriers(){
 let n=230usize;
 let mut text="pub fn Mixed(seed:int32,value:float64,flag:bool)->float64{\n".to_owned();
 for i in 0..n{text+=&format!("const x{i}:int32=seed+{i};\n");}
 text+="const f:float64=value; const yes:bool=flag; var total:int32=0;\n";
 for i in 0..n{text+=&format!("total+=x{i};\n");}
 text+="if(total==seed){return f+2.0;} if(yes){return f;} return f+1.0;}";
 let p=build_sources("Main.wang",&[("Main.wang".into(),text)]).unwrap();
 let(lib,bytes,report)=build_lib2_project(p,"mixed-scalar-spills").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");
 let body=&lib.code.methods[lib.image.methods.iter().find(|m|m.name=="Mixed").unwrap().code.unwrap().method as usize];
 let tags:std::collections::BTreeSet<_>=body.code.iter().filter(|i|i.op==Op::SpillStore).map(|i|i.b).collect();
 assert_eq!(tags,std::collections::BTreeSet::from([1u8,2,3]));assert!(body.num_regs<64);
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();let name=r.export_names().into_iter().find(|s|s.ends_with(".Mixed")).unwrap();
 let Value::F64(v)=r.call_export(&name,&[Value::I32(1),Value::F64(-0.0),Value::I64(1)]).unwrap() else{panic!("mixed result type")};
 assert_eq!(v.to_bits(),(-0.0f64).to_bits());
 assert_eq!(r.call_export(&name,&[Value::I32(1),Value::F64(-0.0),Value::I64(0)]).unwrap(),Value::F64(1.0));
}


#[test]
fn one_scalar_while_loop_with_257_live_values_and_slot_retirement(){
 let n=257usize;
 let mut text="fn Seed(x:int64)->int64{return x*17+3;} pub fn Accumulate(base:int64,repeat:int64)->int64{\n".to_owned();
 for i in 0..n{text+=&format!("var v{i}:int64=Seed(base+{i});\n");}
 text+="var remaining:int64=repeat; while(remaining>0){const delta:int64=Seed(remaining); v0+=delta; remaining-=1; }\nvar total:int64=0;\n";
 for i in 0..n{text+=&format!("total+=v{i};\n");}
 text+="return total;}";
 let p=build_sources("Main.wang",&[("Main.wang".into(),text)]).unwrap();
 let(lib,bytes,report)=build_lib2_project(p,"scalar-spill-while").unwrap();
 assert!(report.aot_only.is_empty(),"{report:?}");
 let m=method(&lib);let body=&lib.code.methods[m];
 assert!(body.num_regs<64);
 assert!(body.code.iter().any(|i|i.op==Op::SpillLoad));
 assert!(body.code.iter().any(|i|i.op==Op::SpillStore));
 assert!(body.code.iter().any(|i|i.op==Op::SpillClear));
 let backwards:Vec<_>=body.code.iter().enumerate().filter(|(pc,i)|i.op==Op::Jmp&&(i.imm as usize)<*pc).collect();
 assert_eq!(backwards.len(),1);
 assert_eq!(lib.encode().unwrap(),bytes);
 let mut r=HybridRegistry::new();r.load(&bytes).unwrap();
 let name=r.export_names().into_iter().find(|s|s.ends_with(".Accumulate")).unwrap();let live=r.handle_count();
 let seed=|x:i64|x.wrapping_mul(17).wrapping_add(3);
 for base in [0,-91,i64::MAX-3]{for repeat in [0i64,1,3]{
  let mut want=0i64;for i in 0..n{want=want.wrapping_add(seed(base.wrapping_add(i as i64)));}
  for remaining in 1..=repeat{want=want.wrapping_add(seed(remaining));}
  assert_eq!(r.call_export(&name,&[Value::I64(base),Value::I64(repeat)]).unwrap(),Value::I64(want));
  assert_eq!(r.handle_count(),live);
 }}
 // A hostile image attempts to clear an outer live slot at the loop latch
 // instead of retiring that iteration's local delta. Both the wire type
 // and slot range are legitimate; only the backward must-init proof catches it.
 let latch=backwards[0].0;let header=backwards[0].1.imm as usize;
 let mut bad=lib.clone();
 let clear=bad.code.methods[m].code[header..latch].iter_mut().rfind(|i|i.op==Op::SpillClear).expect("loop local clear");
 assert_eq!(clear.b,2);assert_ne!(clear.imm,0);clear.imm=0;
 assert!(invalid(&bad),"backedge clearing a still-live scalar");
}
