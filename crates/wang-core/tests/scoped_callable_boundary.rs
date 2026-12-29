use wang_core::{driver::build_sources,BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
fn checked(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),source.into())])
}
const SOURCE:&str=r#"
fn apply(operation: closure() -> int64)->int64{return operation();}
fn relay(operation: closure() -> int64)->int64{return apply(operation)+apply(operation);}
pub fn Probe(seed:int64)->int64{
    var delta:int64=7;
    const first:closure() -> int64=()=>seed+delta;
    delta=70;
    return relay(first)+first();
}
fn Add(a:int64,b:int64)->int64{return a+b;}
fn applyBool(operation:closure() -> bool)->bool{return operation();}
pub fn BoolProbe(a:int64,b:int64)->bool{const c:closure() -> bool=()=>a==b;return applyBool(c);}
fn narrowApply(operation:closure() -> int8)->int8{return operation();}
pub fn NarrowProbe(n:int8)->int8{const c:closure() -> int8=()=>n;return narrowApply(c);}
pub fn EscapeProbe(seed:int64)->string{const c:closure() -> int64=()=>seed;return "x";}
fn main(){}
"#;
#[test]
fn scoped_callable_actual_source_archive_and_repeated_owner_frame(){
    let project=checked(SOURCE).unwrap();
    let mut source=Vm::new(BufferHost::default());source.load(project.clone(),false).unwrap();
    for n in [0,1,19,9007199254740993i64]{
        assert!(matches!(source.run_function(0,"Probe",vec![Value::Int(n)]).unwrap(),Value::Int(actual) if actual==3*(n+7)));
    }
    let (_,bytes,report)=build_lib2_project(project,"scoped-callable-boundary").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let baseline=registry.handle_count();
    for n in 0..64{
        assert_eq!(registry.call_export(&name,&[BcValue::I64(n)]).unwrap(),BcValue::I64(3*(n+7)));
        assert_eq!(registry.handle_count(),baseline,"creator frame must release each scoped callable");
    }
}
#[test]
fn scoped_callable_rejects_unproven_lifetime_and_escape(){
    for source in [
        "pub fn Host(operation:closure() -> int32)->int32{return operation();} fn main(){}",
        "fn returner()->closure() -> int32 {const x:int32=1;const c:closure() -> int32=()=>x;return c;} fn main(){}",
        "fn main(){const x:int32=1;var c:closure() -> int32=()=>x;}",
        "fn main(){const x:int32=1;const c:closure() -> int32=()=>x;const erased:any=c;}",
        "fn main(){const x:int32=1;const c:closure() -> int32=()=>x;const list:List<closure() -> int32>=[c];}",
        r#"fn main(){const x:string="text";const c:closure() -> int32=()=>x.Len();}"#,
        "async fn Worker(){const x:int32=1;const c:closure() -> int32=()=>x;} fn main(){}",
        "fn main(){const x:int32=1;const c:closure() -> int32=()=>x;const launched=Task.Launch(c);}",
        "var stored:closure() -> int32;fn main(){}",
        "fn main(){const x:int32=1;const c:closure() -> int32=()=>x;const f:fn() -> int32=c;}",
        "fn main(){const x:int32=1;const c:closure() -> int32=()=>x;const bad=c(1);}",
        "fn main(){const a:int32=1;const b:int32=2;const c:int32=3;const d:int32=4;const e:int32=5;const f:closure() -> int32=()=>a+b+c+d+e;}",
        "fn main(){const x:int32=1;const a:closure() -> int32=()=>x;const b:closure() -> int32=()=>x;const c:closure() -> int32=()=>x;const d:closure() -> int32=()=>x;const e:closure() -> int32=()=>x;}",
        "fn main(){const x:int32=1;while (false){const c:closure() -> int32=()=>x;}}",
    ] {assert!(checked(source).is_err(),"unexpected accepted: {source}");}
}

#[test]
fn forged_scoped_callable_rejects_wrong_target_signature_capture_escape_and_marker(){
    use wang_core::hybrid::bytecode::{Instruction,Op};
    let (_,bytes,_)=build_lib2_project(checked(SOURCE).unwrap(),"scoped-callable-forged").unwrap();
    let base=Lib2Image::decode(&bytes).unwrap();
    let method=|name:&str|base.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method as usize;
    let probe=method("Probe");let bool_probe=method("BoolProbe");let narrow_probe=method("NarrowProbe");let escape_probe=method("EscapeProbe");
    let creation=|index:usize|base.code.methods[index].code.iter().position(|ins|ins.op==Op::MakeScopedCallable).unwrap();
    let wrong_named=base.image.methods.iter().find(|m|m.name=="Add").unwrap().handle.0;
    let bool_thunk=base.code.methods[bool_probe].code[creation(bool_probe)].imm;
    let mut forged=base.clone();forged.code.methods[probe].code[creation(probe)].imm=wrong_named;
    let mut registry=HybridRegistry::new();assert!(registry.load(&forged.encode().unwrap()).is_err());
    let mut forged=base.clone();
    let named=forged.image.methods.iter_mut().find(|m|m.name=="Add").unwrap();
    named.name=format!("{}999",wang_core::ir::scoped_callable::THUNK_PREFIX);
    named.flags=wang_core::hybrid::image::MethodFlags(
        wang_core::hybrid::image::MethodFlags::STATIC|wang_core::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK);
    forged.image.exports.retain(|e|e.kind!=wang_core::hybrid::image::ExportKind::Method||e.handle!=wrong_named);
    forged.code.methods[probe].code[creation(probe)].imm=wrong_named;
    assert!(HybridRegistry::new().load(&forged.encode().unwrap()).is_err(),"self-asserted renamed ordinary method contradicts program mirror");
    let mut forged=base.clone();forged.code.methods[probe].code[creation(probe)].imm=bool_thunk;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let err=registry.call_export(&name,&[BcValue::I64(1)]).unwrap_err().to_string();assert!(err.contains("SCOPED_CALLABLE_SIGNATURE"),"{err}");assert_eq!(registry.handle_count(),0);
    let mut forged=base.clone();let pc=creation(narrow_probe);let reg=forged.code.methods[narrow_probe].code[pc].b;
    assert_eq!(forged.code.methods[narrow_probe].code[pc-1].op,Op::Mov);
    forged.code.methods[narrow_probe].code[pc-1]=Instruction::new(Op::Const32,reg,0,0,256);
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".NarrowProbe")).unwrap();
    let err=registry.call_export(&name,&[BcValue::I32(1)]).unwrap_err().to_string();assert!(err.contains("noncanonical captured scalar"),"{err}");
    let mut forged=base.clone();let pc=creation(escape_probe);let reg=forged.code.methods[escape_probe].code[pc].a;
    let ret=forged.code.methods[escape_probe].code.iter_mut().find(|ins|ins.op==Op::Ret).unwrap();ret.a=reg;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".EscapeProbe")).unwrap();
    let err=registry.call_export(&name,&[BcValue::I64(1)]).unwrap_err().to_string();assert!(err.contains("SCOPED_CALLABLE_ESCAPE"),"{err}");
    let after=registry.handle_count();let _=registry.call_export(&name,&[BcValue::I64(2)]).unwrap_err();assert_eq!(registry.handle_count(),after);
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut marker=None;
    while offset<body.len(){let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;let end=offset+37+len;if body[offset]==20{marker=Some((offset,end));}offset=end;}
    let (start,end)=marker.expect("required section20");let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
