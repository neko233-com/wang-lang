//! Root-local optional Rc global storage, not a raw shared reference slot.
use wang_core::driver::build_sources;
use wang_core::{BufferHost, Value, Vm};
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use sha2::{Digest,Sha256};

#[test]
fn original_global_optional_owner_and_exact_wire_marker() {
    let source=format!("{}\npub fn Focus()->int32{{probe_global();return 42;}}",include_str!("../../../tests/RcOptionGlobalStorage.test.wang"));
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Focus",vec![]).unwrap(),Value::Int(42)));
    let (_,bytes,report)=build_lib2_project(project,"rc-option-global-original").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let slot=image.program.as_ref().unwrap().globals.iter().find(|g|g.name=="g").unwrap();
    assert_eq!(slot.reg_type,9);assert!(slot.rc_option_nominal.is_some());
    let init=image.image.method_by_handle(wang_core::hybrid::abi::MethodHandle(image.program.as_ref().unwrap().global_init)).unwrap().code.unwrap().method as usize;
    let site=image.code.methods[init].code.iter().position(|i|i.op==wang_core::hybrid::bytecode::Op::SetGlobalRef&&i.imm==slot.slot).unwrap();
    assert!(site>0);
    for op in [wang_core::hybrid::bytecode::Op::Jmp,wang_core::hybrid::bytecode::Op::SumMake]{
        let mut bad=image.clone();
        let prior=&mut bad.code.methods[init].code[site-1];
        if op==wang_core::hybrid::bytecode::Op::SumMake {prior.c=1;}else{
            *prior=wang_core::hybrid::bytecode::Instruction::new(op,0,0,0,(site+1) as u32);
        }
        assert!(bad.encode().is_err(),"forged mandatory init opcode");
    }
    let mut registry=HybridRegistry::new();let summary=registry.load(&bytes).unwrap();
    let focus=summary.exports.iter().find(|n|n.ends_with(".Focus")).unwrap();
    for _ in 0..8 {assert_eq!(registry.call_export(focus,&[]).unwrap(),BcValue::I32(42));}
    let body=&bytes[..bytes.len()-32];let target=u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;
    let mut at=16+target;let mut marker=None;
    while at<body.len(){let size=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;let end=at+37+size;if body[at]==42{marker=Some((at,end));}at=end;}
    let (start,end)=marker.expect("section42");
    let payload=&body[start+37..end];let label=b"wang.rc-option-global/1";
    assert_eq!(u32::from_le_bytes(payload[..4].try_into().unwrap()) as usize,label.len());
    assert_eq!(&payload[4..4+label.len()],label);
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
    let mut forged=body.to_vec();forged[end-1]^=1;let digest=Sha256::digest(&forged[start+37..end]);forged[start+5..start+37].copy_from_slice(&digest);let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);assert!(Lib2Image::decode(&forged).is_err());
}
#[test]
fn generic_public_host_cannot_enter_typed_global_archive() {
    use wang_core::hybrid::{abi::{FieldHandle,MethodHandle,TypeHandle},bytecode::{VmHost,VmError},vm::LoadedLib};
    #[derive(Default)]struct Custom{entered:usize}
    impl VmHost for Custom {
        fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
        fn call_native(&mut self,_:MethodHandle,_:&[BcValue])->Result<BcValue,VmError>{panic!("unexpected native")}
        fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected alloc")}
        fn get_field(&mut self,_:u64,_:FieldHandle)->Result<BcValue,VmError>{panic!("unexpected get")}
        fn set_field(&mut self,_:u64,_:FieldHandle,_:BcValue)->Result<(),VmError>{panic!("unexpected set")}
    }
    let source="class Node{n:int32;} var g:Option<Rc<Node>> = Option.None(); pub fn Probe()->int32{return 42;}fn main(){}";
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(checked,"typed-global-custom").unwrap();
    let lib=LoadedLib::decode(&bytes).unwrap();let export=lib.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let mut host=Custom::default();assert!(format!("{:?}",lib.call_export(&export,&[],&mut host).unwrap_err()).contains("E_RC_OPTION_GLOBAL"));
    assert_eq!(host.entered,0);
}
#[test]
fn failed_initializer_does_not_replace_prior_generation() {
    let good=r#"class Node{n:int32;}var g:Option<Rc<Node>> = Option.None();
pub fn Fill()->int32{const a=Rc.New(new Node{n:7});g=a.Downgrade().Upgrade();return 7;}
pub fn Probe()->int32{return match(g){Option.Some(a)=>a.Get().n,Option.None()=>-1,};}fn main(){}"#;
    let bad=format!("{good}\nvar trigger:int32=fail_init();fn fail_init()->int32{{Fill();Panic(\"candidate-failure\");return 0;}}");
    let make=|source:&str|{let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,b,r)=build_lib2_project(p,"root-global-failure").unwrap();
        assert!(r.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",r.aot_only);b};
    let old=make(good);let candidate=make(&bad);
    let mut registry=HybridRegistry::new();let installed=registry.load(&old).unwrap();
    let fill=installed.exports.iter().find(|n|n.ends_with(".Fill")).unwrap();
    let probe=installed.exports.iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(fill,&[]).unwrap(),BcValue::I32(7));
    assert!(registry.load_cold(&candidate).is_err());
    assert_eq!(registry.archived_count(),0);
    assert_eq!(registry.call_export(probe,&[]).unwrap(),BcValue::I32(7));
}
