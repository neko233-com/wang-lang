use wang_core::{driver::build_sources,BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
fn checked(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),source.into())])
}
const SOURCE:&str=r#"
struct First { head:int32; signed:int64; scalar:float32; unsigned:uint64; }
struct Second { head:int32; signed:int64; scalar:float32; unsigned:uint64; }
fn identity(value:First)->First {
    const wrong=new Second {head:9,signed:8,scalar:7.0,unsigned:6};
    return value;
}
fn ignore(value:First)->int32{return 9;}
fn other(value:Second)->int32{return value.head;}
pub fn Probe(value:int64)->int64 {
    const first=new First {head:3,signed:value,scalar:-0.0,unsigned:18446744073709551615};
    const second=new Second {head:11,signed:7,scalar:1.0,unsigned:6};
    const copied=identity(first);
    AssertEq(ignore(first),9);
    AssertEq(other(second),11);
    return copied.signed;
}
fn main(){}
"#;
#[test]
fn private_wide_record_actual_by_value_parameter_return_and_repeated_calls(){
    let project=checked(SOURCE).unwrap();let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![Value::Int(9007199254740993)]).unwrap(),Value::Int(9007199254740993)));
    let (_,bytes,report)=build_lib2_project(project,"private-wide-record").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let baseline=registry.handle_count();
    for n in 0..64{assert_eq!(registry.call_export(&name,&[BcValue::I64(n)]).unwrap(),BcValue::I64(n));assert_eq!(registry.handle_count(),baseline,"private wide creator/callee frames must reclaim copies");}
    // Private nominal carrier is not exposed as a raw host method.
    let method=image.image.methods.iter().find(|m|m.name=="identity").unwrap().handle;
    assert!(registry.call_method_handle(image.image.image_id.0,method,&[BcValue::Ref(0)]).is_err());
}
#[test]
fn private_wide_record_boundary_shields_public_async_and_nested_abi(){
    let prefix="struct First { head:int32; signed:int64; scalar:float32; unsigned:uint64; } struct Second { head:int32; signed:int64; scalar:float32; unsigned:uint64; } ";
    for fragment in [
        "pub fn Host(value:First)->First{return value;}fn main(){}",
        "async fn Worker(value:First) {Io.Println(value.head);}fn main(){}",
        "fn Bad(value:Second)->First{return value;}fn main(){}",
        "class Holder {value:First;}fn main(){}",
        "var Global:First;fn main(){}",
        "fn main(){const values:List<First> = List.New();}",
        r#"extern "example.dll" { fn Foreign(value:First)->First; }fn main(){}"#,
    ]{assert!(checked(&format!("{prefix}{fragment}")).is_err(),"{fragment}");}
}
#[test]
fn forged_private_wide_record_wrong_nominal_with_same_layout_refuses_at_return(){
    let (_,bytes,_)=build_lib2_project(checked(SOURCE).unwrap(),"private-wide-forged").unwrap();
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let target=forged.image.methods.iter().find(|m|m.name=="identity").unwrap().code.unwrap().method as usize;
    let wrong=forged.image.types.iter().find(|t|t.name=="Second").unwrap().id;
    let code=&mut forged.code.methods[target].code;
    let reg=code.iter().find(|ins|ins.op==Op::NewObj&&ins.imm==wrong.0).expect("same-layout wrong nominal fixture").a;
    code.iter_mut().find(|ins|ins.op==Op::Ret).unwrap().a=reg;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let error=registry.call_export(&name,&[BcValue::I64(7)]).unwrap_err().to_string();
    assert!(error.contains("wide record")||error.contains("WIDE_POD"),"{error}");
}

#[test]
fn forged_private_wide_record_wrong_nominal_argument_and_missing_marker(){
    let (_,bytes,_)=build_lib2_project(checked(SOURCE).unwrap(),"private-wide-arg-forged").unwrap();
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let caller=forged.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
    let callee=forged.image.methods.iter().find(|m|m.name=="ignore").unwrap().code.unwrap().method;
    let wrong=forged.image.types.iter().find(|t|t.name=="Second").unwrap().id;
    let code=&mut forged.code.methods[caller].code;
    let wrong_reg=code.iter().find(|ins|ins.op==Op::NewObj&&ins.imm==wrong.0).unwrap().a;
    let call=code.iter().position(|ins|ins.op==Op::CallLocal&&ins.imm==callee).unwrap();
    assert_eq!(code[call-1].op,Op::Mov);
    code[call-1].b=wrong_reg;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let error=registry.call_export(&name,&[BcValue::I64(7)]).unwrap_err().to_string();
    assert!(error.contains("WIDE_POD"),"{error}");
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut marker=None;
    while offset<body.len(){let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+len;if body[offset]==21{marker=Some((offset,end));}offset=end;}
    let (start,end)=marker.expect("required section21");
    let mut wrong_layout=body.to_vec();wrong_layout[end-1]^=1;
    let payload_hash=Sha256::digest(&wrong_layout[start+37..end]);wrong_layout[start+5..start+37].copy_from_slice(&payload_hash);
    let digest=Sha256::digest(&wrong_layout);wrong_layout.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&wrong_layout).is_err(),"forged side-table hash must not authenticate a nominal layout");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
