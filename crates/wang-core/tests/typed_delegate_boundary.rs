use wang_core::{driver::build_sources,BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
fn check(text:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),text.into())])}
const SOURCE:&str=r#"
fn Inc(value:int32)->int32{return value+1;}
fn Dec(value:int32)->int32{return value-1;}
fn Wide(value:int64)->int64{return value+1;}
fn select(flag:bool)->fn(int32) -> int32 {if (flag){return Inc;}return Dec;}
fn apply(action:fn(int32) -> int32,value:int32)->int32{return action(value);}
fn ignore(action:fn(int32) -> int32)->int32{return 9;}
fn relay(action:fn(int32) -> int32)->fn(int32) -> int32{return action;}
pub fn Probe(flag:bool)->int32{var selected:fn(int32) -> int32=select(flag);const copy=relay(selected);selected=Inc;return apply(copy,7)*100+apply(selected,7);}
pub fn Ignored()->int32{return ignore(Inc);}
pub fn WideProof()->int64{var selected=Wide;return selected(2);}
fn main(){}
"#;
fn call(registry:&mut HybridRegistry,name:&str,args:&[BcValue])->BcValue{let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();registry.call_export(&key,args).unwrap()}
#[test]
fn typed_delegate_parameter_return_actual_source_and_wbc(){
    let project=check(SOURCE).unwrap();let mut source=Vm::new(BufferHost::default());source.load(project.clone(),false).unwrap();
    assert!(matches!(source.run_function(0,"Probe",vec![Value::Bool(true)]).unwrap(),Value::Int(808)));
    assert!(matches!(source.run_function(0,"Probe",vec![Value::Bool(false)]).unwrap(),Value::Int(608)));
    assert!(source.run_function(0,"apply",vec![Value::fn_ref(0,"Inc"),Value::Int(7)]).is_err(),"private delegate ABI cannot be a host direct call");
    let (_,bytes,report)=build_lib2_project(project,"typed-delegate-boundary").unwrap();assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();assert_eq!(call(&mut registry,"Probe",&[BcValue::I64(1)]),BcValue::I32(808));assert_eq!(call(&mut registry,"Probe",&[BcValue::I64(0)]),BcValue::I32(608));assert_eq!(call(&mut registry,"Ignored",&[]),BcValue::I32(9));assert_eq!(call(&mut registry,"WideProof",&[]),BcValue::I64(3));
    // The type is private compiler ABI, not a host-visible export.
    assert!(!registry.export_names().iter().any(|name|name.ends_with(".apply")||name.ends_with(".select")));
}
#[test]
fn forged_same_reference_delegate_signature_refuses_even_ignored_parameter_and_return(){
    let (_,bytes,_)=build_lib2_project(check(SOURCE).unwrap(),"typed-delegate-boundary").unwrap();let base=Lib2Image::decode(&bytes).unwrap();
    let wide=base.image.methods.iter().find(|m|m.name=="Wide").unwrap().handle;
    let ignored=base.image.methods.iter().find(|m|m.name=="Ignored").unwrap().code.unwrap().method as usize;
    let selector=base.image.methods.iter().find(|m|m.name=="select").unwrap().code.unwrap().method as usize;
    for (method,export,args) in [(ignored,"Ignored",vec![]),(selector,"Probe",vec![BcValue::I64(1)])]{
        let mut forged=base.clone();for ins in forged.code.methods[method].code.iter_mut().filter(|ins|ins.op==Op::MakeDelegate){ins.imm=wide.0;}
        let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();let name=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{export}"))).unwrap();
        let err=registry.call_export(&name,&args).unwrap_err().to_string();assert!(err.contains("DELEGATE_SIGNATURE"),"{err}");
    }
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut marker=None;
    while offset<body.len(){let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+len;if body[offset]==19{marker=Some((offset,end));}offset=end;}
    let (start,end)=marker.expect("required section19");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
#[test]
fn typed_delegate_checker_rejects_public_async_nested_escape_and_wrong_signature(){
    let prefix="fn Inc(x:int32)->int32{return x+1;} fn Wide(x:int64)->int64{return x+1;} ";
    for source in [
        "pub fn Host(action:fn(int32) -> int32)->int32{return action(1);} fn main(){}",
        "async fn Worker(action:fn(int32) -> int32){action(1);} fn main(){}",
        "extern \"example.dll\" {fn Foreign(action:fn(int32) -> int32);} fn main(){}",
        "var Global:fn(int32) -> int32=Inc; fn main(){}",
        "class Holder { action:fn(int32) -> int32; } fn main(){}",
        "fn main(){var actions:List<fn(int32) -> int32> = List.New();}",
        "fn apply(action:fn(int32) -> int32)->int32{return action(1);} fn main(){apply(Wide);}",
        "fn Bad()->fn(int32) -> int32 {return Wide;} fn main(){}",
        "fn main(){var x:fn(string) -> string=Inc;}",
        "fn main(){var x:fn(fn(int32) -> int32) -> int32=Inc;}",
    ]{let input=format!("{prefix}{source}");assert!(check(&input).is_err(),"unexpected accepted {input}");}
}
