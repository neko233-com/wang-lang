use std::{collections::BTreeSet,sync::Arc};
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Type, Value, Vm};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};

const MAIN:&str=include_str!("../../../tests/fixtures/DualBoundGenerics/Main.wang");
const RULES:&str=include_str!("../../../tests/fixtures/DualBoundGenerics/Rules.wang");
const WEST:&str=include_str!("../../../tests/fixtures/DualBoundGenerics/West.wang");
const EAST:&str=include_str!("../../../tests/fixtures/DualBoundGenerics/East.wang");
fn checked(main:&str)->Result<Arc<CheckedProject>,Vec<Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),main.into()),("Rules.wang".into(),RULES.into()),("West.wang".into(),WEST.into()),("East.wang".into(),EAST.into())])
}
#[test]
fn explicit_and_inferred_dual_bounds_share_ordered_private_instances(){
    let project=checked(MAIN).unwrap();
    let west=project.modules[project.entry].aliases["west"];
    let east=project.modules[project.entry].aliases["east"];
    let actor=|m|Type::Struct(format!("m{m}::Actor"));
    let instances=project.functions.values().filter_map(|f|f.generic_instance.as_ref().filter(|g|g.template.ends_with("::combine")).map(|g|(f,g))).collect::<Vec<_>>();
    assert_eq!(instances.len(),3);
    assert!(instances.iter().all(|(f,_)|!f.is_pub&&f.type_params.is_empty()));
    let actual=instances.iter().map(|(_,g)|g.concrete_types.iter().map(Type::key).collect::<Vec<_>>()).collect::<BTreeSet<_>>();
    let expected=[[actor(west),actor(east)],[actor(east),actor(west)],[actor(west),actor(west)]].into_iter().map(|pair|pair.iter().map(Type::key).collect::<Vec<_>>()).collect();
    assert_eq!(actual,expected);
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(5)));
    let (_,bytes,report)=build_lib2_project(project,"dual-bound-generic").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    assert_eq!(report.skipped_functions,0,"certified compile-time-only templates are not unresolved executable functions");
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I32(5));
}
#[test]
fn independent_bound_slot_misuse_and_explicit_nominal_mismatch_reject(){
    let prefix=r#"import "Rules.wang" as rules; import "West.wang" as west; import "East.wang" as east;
fn pair<T:rules.IAdd,U:rules.IMul>(a:T,b:U,n:int32)->int32{return a.Add(n)+b.Mul(n);}
"#;
    for fragment in [
        "fn bad<T:rules.IAdd,U:rules.IMul>(a:T,b:U,n:int32)->int32{return b.Add(n);}fn main(){}",
        "fn main(){const a=new west.Actor {bias:3};const b=new east.Actor {bias:5};pair<east.Actor,west.Actor>(a,b,2);}",
        "fn main(){const a=new west.Actor {bias:3};const b=new east.Actor {bias:5};pair<west.Actor>(a,b,2);}",
        "fn main(){const a=new west.Actor {bias:3};const b=new east.Actor {bias:5};pair<rules.IAdd,east.Actor>(a,b,2);}",
        "fn main(){const a=new west.Actor {bias:3};const b=new east.Actor {bias:5};pair<east.Actor,int32>(b,1,2);}",
    ]{
        let errors=checked(&format!("{prefix}{fragment}")).unwrap_err();
        assert!(errors.iter().any(|d|d.code.as_deref().is_some_and(|s|s.starts_with("E_GENERIC_BOUND")||s=="E_GENERIC_INFERENCE")),"{fragment}: {errors:?}");
    }
}
#[test]
fn forged_private_generic_call_wrong_other_module_class_even_ignored(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN).unwrap(),"dual-bound-generic-forged").unwrap();
    let mut image=Lib2Image::decode(&bytes).unwrap();
    let caller=image.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
    let target=image.image.methods.iter().find(|m|m.name.contains("ignoreSecond")&&m.code.is_some()).unwrap().code.unwrap().method;
    let code=&mut image.code.methods[caller].code;
    let call=code.iter().position(|ins|ins.op==Op::CallLocal&&ins.imm==target).unwrap();
    // CallLocal's consecutive argument registers are staged by ordinary Mov.
    // Use the proven first argument's live source (west.Actor), not an old
    // temporary register that could have been overwritten before this call.
    let start=code[call].b;
    let first=code[..call].iter().rev().find(|ins|ins.op==Op::Mov&&ins.a==start).unwrap().b;
    let second=usize::from(start)+1;
    let staged=code[..call].iter_mut().rev().find(|ins|ins.op==Op::Mov&&usize::from(ins.a)==second).unwrap();
    staged.b=first;
    let mut registry=HybridRegistry::new();
    let bytes=image.encode().unwrap();
    registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    let error=registry.call_export(&name,&[]).unwrap_err().to_string();
    assert!(error.contains("E_GENERIC_BOUND_ARGUMENT"),"direct typed generic ABI must validate ignored slot: {error}");
}

#[test]
fn private_nominal_marker_and_host_raw_invocation_are_not_optional(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN).unwrap(),"dual-bound-marker").unwrap();
    let image=Lib2Image::decode(&bytes).unwrap();
    let m=image.image.methods.iter().find(|m|m.name.contains("ignoreSecond")&&m.has_private_nominal_bound()).unwrap();
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    assert!(registry.call_method_handle(image.image.image_id.0,m.handle,&[BcValue::Ref(0),BcValue::Ref(0),BcValue::I32(1)]).is_err());
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut marker=None;
    while offset<body.len(){
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
        let end=offset+37+len;
        if body[offset]==23{marker=Some((offset,end));}
        offset=end;
    }
    let (start,end)=marker.expect("required private nominal-bound section23");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut changed=body.to_vec();changed[end-1]^=1;
    let digest=Sha256::digest(&changed[start+37..end]);changed[start+5..start+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&changed);changed.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&changed).is_err());
}


#[test]
fn complete_wbc_executable_does_not_count_certified_templates_as_skipped(){
    use wang_core::{Build,hybrid::{build::build_wbc_executable,execution::ExecutionContract},wanglib::ArchiveTarget};
    let build=Build::from_checked(checked(MAIN).unwrap(),".".into(),"dual-bound-executable","0.0.0");
    let (_,bytes,report)=build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
    assert_eq!(report.skipped_functions,0);
    assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
    ExecutionContract::for_wbc_build(&report,ArchiveTarget::Server).require_strict_wbc().unwrap();
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let export=registry.export_names().into_iter().find(|name|name.ends_with(".main")).unwrap();
    registry.call_export(&export,&[]).unwrap();
}
