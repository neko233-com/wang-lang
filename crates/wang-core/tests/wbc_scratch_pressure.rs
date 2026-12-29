//! Exact near-limit WBC1 typed scratch packing regression. No wire change.
use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue,BUILTIN_BYTES_NEW,BUILTIN_BYTES_GET,BUILTIN_BYTES_SET},container::Lib2Image,vm::HybridRegistry}};
fn live_source(n:usize)->String{
    let mut src="pub fn Live()->int64{const b=Bytes.New(1);b[0]=3;const seed=b[0];\n".to_owned();
    for i in 0..n{src+=&format!("var x{i}:int32=seed+{i};\n");}
    src+="var sum:int64=0;\n";
    for i in 0..n{src+=&format!("sum+=x{i} as int64;\n");}
    src+="return sum;}\n";src
}
fn build(s:&str)->(Lib2Image,Vec<u8>,wang_core::hybrid::build::BuildReport){
    let p=build_sources("Main.wang",&[("Main.wang".into(),s.into())]).unwrap();
    build_lib2_project(p,"scratch-pressure").unwrap()
}
fn call(registry:&mut HybridRegistry,name:&str,args:&[BcValue])->BcValue{
    let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();registry.call_export(&key,args).unwrap()
}
#[test]
fn exact_wbc_near_register_limit_packed_scratch_reduces_frame_and_executes(){
    // Old exact7611688e:242 locals consumes all256 regs,243 fails257.
    // Input is runtime-derived through real Bytes operations, not folded constants.
    for (n,expected_regs) in [(242usize,254u16),(243,255),(244,256)]{
        let (image,bytes,report)=build(&live_source(n));assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
        let decoded=Lib2Image::decode(&bytes).unwrap();assert_eq!(decoded.encode().unwrap(),bytes);
        let method=image.image.methods.iter().find(|m|m.name=="Live").unwrap().code.unwrap().method as usize;
        let code=&image.code.methods[method];assert_eq!(code.num_regs,expected_regs);
        let call_base=|id|code.code.iter().find(|i|i.op==Op::CallBuiltin&&i.imm==id).unwrap().b;
        // [Ref,I32] read is exactly a prefix of [Ref,I32,I32] write;
        // [I64] allocation must not alias either conflicting slot.
        let write=call_base(BUILTIN_BYTES_SET);let read=call_base(BUILTIN_BYTES_GET);let alloc=call_base(BUILTIN_BYTES_NEW);
        assert_eq!(read,write);assert!(!(write as usize..write as usize+3).contains(&(alloc as usize)));
        let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();assert_eq!(call(&mut registry,"Live",&[]),BcValue::I64((3*n+n*(n-1)/2)as i64));
    }
    // No wrap or silent fallback on genuinely insufficient physical slots.
    let p=build_sources("Main.wang",&[("Main.wang".into(),live_source(245))]).unwrap();
    match build_lib2_project(p,"scratch-pressure-overflow"){
        Ok((image,_,report))=>{assert!(report.aot_only.iter().any(|e|e.key.ends_with("::Live")&&e.reason.contains("TooManyRegisters(257)")),"{:?}",report.aot_only);assert!(image.image.methods.iter().find(|m|m.name=="Live").unwrap().code.is_none());},
        Err(e)=>assert!(e.contains("TooManyRegisters(257)"),"{e}"),
    }
}
#[test]
fn exact_compatible_scratch_survives_branch_merge_and_runtime_values(){
    let source=r#"pub fn Branch(flag:bool)->int64{const b=Bytes.New(2);b[0]=3;if(flag){b[0]=7;}else{const x=b[0];b[1]=x+2;}return (b[0] as int64)+(b[1] as int64);}"#;
    let (_,bytes,report)=build(source);assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();assert_eq!(call(&mut registry,"Branch",&[BcValue::I64(1)]),BcValue::I64(7));assert_eq!(call(&mut registry,"Branch",&[BcValue::I64(0)]),BcValue::I64(8));
}
