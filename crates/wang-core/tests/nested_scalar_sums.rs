use wang_core::{driver::build_sources,BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
fn check(text:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),text.into())])}
const SOURCE:&str=r#"
var trace:int32=0;
fn signed()->Option<Option<int32>>{return Option.Some(Option.Some(0));}
fn unsigned()->Option<Option<uint32>>{return Option.Some(Option.Some(0));}
fn ignore_signed(v:Option<Option<int32>>)->int32{trace=1;return 7;}
fn ignore_unsigned(v:Option<Option<uint32>>)->int32{trace=2;return 8;}
fn relay_signed()->Option<Option<int32>>{return signed();}
fn extract(v:Option<Option<int32>>)->Option<int32>{return match(v){Option.Some(inner)=>inner,Option.None()=>Option.None(),};}
pub fn Probe()->int32{const x=signed();return ignore_signed(x);}
pub fn Ret()->int32{const x=relay_signed();return ignore_signed(x);}
pub fn FlatPeer()->int32{return Option.UnwrapOr(extract(signed()),-1);}
pub fn Trace()->int32{return trace;}
fn main(){}
"#;
fn call(registry:&mut HybridRegistry,name:&str,args:&[BcValue])->Result<BcValue,wang_core::hybrid::vm::VmModuleError>{
    let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();
    registry.call_export(&key,args)
}
fn artifact()->(Lib2Image,Vec<u8>){
    let (_,bytes,report)=build_lib2_project(check(SOURCE).unwrap(),"nested-scalar-boundary").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);(image,bytes)
}
#[test]
fn exact_nested_arguments_results_and_flat_peer(){
    let p=check(SOURCE).unwrap();let mut vm=Vm::new(BufferHost::default());vm.load(p,false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(7)));
    assert!(matches!(vm.run_function(0,"FlatPeer",vec![]).unwrap(),Value::Int(0)));
    assert!(vm.run_function(0,"signed",vec![]).is_err(),"private nested signature cannot be host direct call");
    let (_,bytes)=artifact();let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    assert_eq!(call(&mut registry,"Probe",&[]).unwrap(),BcValue::I32(7));
    assert_eq!(call(&mut registry,"Ret",&[]).unwrap(),BcValue::I32(7));
    assert_eq!(call(&mut registry,"FlatPeer",&[]).unwrap(),BcValue::I32(0));
    assert!(!registry.export_names().iter().any(|n|n.ends_with(".signed")||n.ends_with(".extract")));
}
#[test]
fn forged_same_register_nested_argument_and_return_fail_before_effect(){
    let (base,_)=artifact();
    let code=|name:&str|base.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method;
    for (caller,old,new,export) in [("Probe","ignore_signed","ignore_unsigned","Probe"),("relay_signed","signed","unsigned","Ret")]{
        let mut forged=base.clone();let callee=code(old);let replacement=code(new);
        let mut changed=0;
        for ins in &mut forged.code.methods[code(caller)as usize].code{
            if ins.op==Op::CallLocal&&ins.imm==callee{ins.imm=replacement;changed+=1;}
        }
        assert_eq!(changed,1);
        let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
        let error=call(&mut registry,export,&[]).unwrap_err().to_string();
        assert!(error.contains("E_NESTED_SUM_SIGNATURE"),"{error}");
        assert_eq!(call(&mut registry,"Trace",&[]).unwrap(),BcValue::I32(0));
    }
}
#[test]
fn required_section30_and_legacy_flat_wire(){
    use sha2::{Digest,Sha256};
    let (base,bytes)=artifact();
    let mut forged=base.clone();
    let signed=base.image.methods.iter().find(|m|m.name=="signed").unwrap().code.unwrap().method as usize;
    let unsigned=base.image.methods.iter().find(|m|m.name=="unsigned").unwrap().code.unwrap().method as usize;
    let outer_code=base.code.methods[unsigned].code.iter().find(|ins|ins.op==Op::SumMake&&wang_core::types::InlineSum::from_code(ins.imm).is_some_and(wang_core::types::InlineSum::has_nested)).unwrap().imm;
    let old=forged.code.methods[signed].code.iter_mut().find(|ins|ins.op==Op::SumMake&&wang_core::types::InlineSum::from_code(ins.imm).is_some_and(wang_core::types::InlineSum::has_nested)).unwrap();old.imm=outer_code;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    assert!(call(&mut registry,"Probe",&[]).unwrap_err().to_string().contains("E_NESTED_SUM_SIGNATURE"));
    assert_eq!(call(&mut registry,"Trace",&[]).unwrap(),BcValue::I32(0));
    let mut forged=base.clone();
    forged.program.as_mut().unwrap().functions.iter_mut().find(|f|f.name=="signed").unwrap().name="forged".into();
    assert!(forged.encode().is_err());
let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut marker=None;
    while offset<body.len(){let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+len;if body[offset]==30{marker=Some((offset,end));}offset=end;}
    let (start,end)=marker.expect("mandatory section30");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut altered=body.to_vec();altered[end-1]^=1;let digest=Sha256::digest(&altered[start+37..end]);altered[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&altered);altered.extend_from_slice(&digest);assert!(Lib2Image::decode(&altered).is_err());
    use wang_core::types::InlineSum;
    for code in 1..=183{assert_eq!(InlineSum::from_code(code).unwrap().code(),code);}
    let flat=check("pub fn Flat()->int32{const x:Option<int32> = Option.Some(5);return Option.UnwrapOr(x,0);} fn main(){}").unwrap();
    let (_,flat_bytes,_)=build_lib2_project(flat,"legacy-flat-sum").unwrap();let decoded=Lib2Image::decode(&flat_bytes).unwrap();assert_eq!(decoded.encode().unwrap(),flat_bytes);assert!(decoded.image.methods.iter().all(|m|!m.has_nested_sum_abi()));
}
#[test]
fn checker_rejects_unsupported_nested_boundaries(){
    for source in [
      "fn bad()->Option<Option<string>>{return Option.None();}",
      "fn bad()->Result<Option<int32>,int64>{return Result.Error(0);}",
      "fn bad()->Option<Option<Option<int32>>>{return Option.None();}",
      "pub fn Bad(v:Option<Option<int32>>)->int32{return 0;}",
      "var stored:Option<Option<int32>> = Option.None();",
      "class Holder{v:Option<Option<int32>>;}",
      "fn bad(v:List<Option<Option<int32>>>)->int32{return 0;}",
      "fn bad(v:Option<Option<int32>>)->any{return v;}",
      "async fn bad(v:Option<Option<int32>>){ }",
      "fn bad(v:Result<int32,Option<int32>>)->Result<int32,Option<uint32>>{const x=Result.Try(v);return Result.Ok(x);}",
      "fn observe(v:Option<int32>)->int32{return 0;} fn bad(v:Option<Option<int32>>)->Option<int32>{return Option.Map(v,observe);}",
      "fn bad(v:Option<Option<int32>>)->int32{const other:Option<Option<uint32>> = v;return 0;}",
    ]{
        let source=format!("{source} fn main(){{}}");let diagnostics=check(&source).expect_err("nested unsupported boundary unexpectedly accepted");assert!(diagnostics.iter().any(|d|d.code.is_some()),"must reach semantic checker, not syntax only: {source} {diagnostics:?}");
    }
}
