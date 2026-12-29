use wang_core::{driver::build_sources,BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Value as BcValue,Op},container::Lib2Image,vm::HybridRegistry};
const SOURCE:&str=include_str!("../../../tests/fixtures/OwnedScalarClosure/Main.wang");
fn checked(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),source.into())])
}
#[test]
fn owned_callable_escapes_factory_and_independent_value_copies() {
    let project=checked(SOURCE).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(vm.run_function(0,"make",vec![Value::Int(10),Value::Int(7)]).is_err(),"raw host must not return private owned carrier");
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"owned scalar closure passed\n");
    let (_,bytes,report)=build_lib2_project(project,"owned-callable").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let baseline=registry.handle_count();
    for _ in 0..32{
        assert_eq!(registry.call_export(&export,&[]).unwrap(),BcValue::I64(17));
        assert_eq!(registry.handle_count(),baseline,"all owned and borrowed copies drain");
    }
}
#[test]
fn owned_callable_rejects_unsupported_escape_and_context() {
    for source in [
        "pub fn Host()->owned closure()->int32 {const x:int32=1;const c:owned closure()->int32=()=>x;return c;} fn main(){}",
        "fn main(){const x:int32=1;const c:owned closure()->int32=()=>x;const erased:any=c;}",
        "fn main(){const x:int32=1;const c:owned closure()->int32=()=>x;const list:List<owned closure()->int32>=[c];}",
        "class Holder{c:owned closure()->int32;} fn main(){}",
        "var global:owned closure()->int32;fn main(){}",
        "async fn Worker(){const x:int32=1;const c:owned closure()->int32=()=>x;} fn main(){}",
        "fn main(){const x:int32=1;const c:owned closure()->int32=()=>x;Task.Launch(c);}",
        "fn maker()->owned closure()->int32{const x:int32=1;const c:owned closure()->int32=()=>x;return c;} fn main(){const erased:any=maker();}",
        "fn main(){const x:int32=1;const c:owned closure()->int32=()=>x;const f:closure()->int32=c;}",
        "fn main(){const x:int32=1;const c:owned closure()->int32=()=>x;const bad=c(1);}",
        "fn main(){const x:int32=1;for i in 0..2 {const c:owned closure()->int32=()=>x;}}",
        "fn main(){const x:bytes=Bytes.New(1);const c:owned closure()->int32=()=>x.Len();}",
        "fn main(){const a:int32=1;const b:int32=2;const c:int32=3;const d:int32=4;const e:int32=5;const f:owned closure()->int32=()=>a+b+c+d+e;}",
    ] {assert!(checked(source).is_err(),"{source}");}
}
#[test]
fn owned_callable_requires_marker_and_exact_lifetime_descriptor(){
    let (_,bytes,_)=build_lib2_project(checked(SOURCE).unwrap(),"owned-callable-malformed").unwrap();
    let base=Lib2Image::decode(&bytes).unwrap();
    let code_for=|name:&str|base.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method as usize;
    let probe=code_for("Probe");
    let pc=base.code.methods[probe].code.iter().position(|i|i.op==Op::CallScopedCallable).unwrap();
    let mut bad=base.clone();bad.code.methods[probe].code[pc].imm^=wang_core::ir::scoped_callable::OWNED_SIGNATURE_BIT;
    let mut reg=HybridRegistry::new();reg.load(&bad.encode().unwrap()).unwrap();
    let export=reg.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let err=reg.call_export(&export,&[]).unwrap_err().to_string();
    assert!(err.contains("SCOPED_CALLABLE_SIGNATURE"),"{err}");
    assert_eq!(reg.handle_count(),0);
    let mut bad=base.clone();
    let make=code_for("make");
    let borrowed=base.image.methods.iter().find(|m|m.name.starts_with(wang_core::ir::scoped_callable::THUNK_PREFIX)).unwrap().handle.0;
    let create=bad.code.methods[make].code.iter_mut().find(|i|i.op==Op::MakeScopedCallable).unwrap();
    // BorrowedProbe's thunk has a one-lane capture; raw arity mismatch or ownership mismatch must reject.
    create.imm=borrowed;
    let encoded=bad.encode().unwrap();
    let mut reg=HybridRegistry::new();
    if reg.load(&encoded).is_ok(){
        let export=reg.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
        assert!(reg.call_export(&export,&[]).is_err());
        assert_eq!(reg.handle_count(),0);
    }
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];
    let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut marker=None;
    while offset<body.len(){
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap())as usize;
        let end=offset+37+len;
        if body[offset]==25{marker=Some((offset,end));}
        offset=end;
    }
    let (start,end)=marker.expect("mandatory owned callable marker");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut changed=body.to_vec();changed[start+37]^=1;
    let section=Sha256::digest(&changed[start+37..end]);changed[start+5..start+37].copy_from_slice(&section);
    let digest=Sha256::digest(&changed);changed.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&changed).is_err(),"rehashed but incorrect owned descriptor");
}
