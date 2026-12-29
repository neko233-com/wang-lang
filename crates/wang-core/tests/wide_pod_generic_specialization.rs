use std::sync::Arc;
use wang_core::{driver::build_sources,BufferHost,CheckedProject,Diagnostic,Type,Value,Vm};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,image::TypeRef,vm::HybridRegistry};
const MAIN:&str=include_str!("../../../tests/fixtures/WidePodGeneric/Main.wang");
const WEST:&str=include_str!("../../../tests/fixtures/WidePodGeneric/West.wang");
const EAST:&str=include_str!("../../../tests/fixtures/WidePodGeneric/East.wang");
const GENERIC:&str=include_str!("../../../tests/fixtures/WidePodGeneric/Generic.wang");
fn checked(main:&str)->Result<Arc<CheckedProject>,Vec<Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),main.into()),("West.wang".into(),WEST.into()),("East.wang".into(),EAST.into()),("Generic.wang".into(),GENERIC.into())])
}
#[test]
fn exact_wide_copy_generic_value_identity_and_ordered_slots(){
    let project=checked(MAIN).unwrap();
    let instances=project.functions.values().filter(|f|f.generic_instance.is_some()).collect::<Vec<_>>();
    assert_eq!(instances.len(),5,"west/east Identity, Select, two ordered Keep instances");
    assert!(instances.iter().all(|f|!f.is_pub&&f.type_params.is_empty()));
    let identity=instances.iter().filter(|f|f.generic_instance.as_ref().unwrap().template.ends_with("::Identity")).collect::<Vec<_>>();
    assert_eq!(identity.len(),2);
    let keys=identity.iter().map(|f|match &f.generic_instance.as_ref().unwrap().concrete_types[0]{Type::Struct(key)=>key.clone(),_=>panic!("exact nominal")}).collect::<Vec<_>>();
    assert_ne!(keys[0],keys[1]);
    assert_eq!(project.value_layout(&keys[0]).unwrap().size,32);
    assert_eq!(project.value_layout(&keys[1]).unwrap().size,32);
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(9007199254740993)));
    let (_,bytes,report)=build_lib2_project(project,"wide-pod-generic").unwrap();
    assert_eq!(report.skipped_functions,0);
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let private=image.image.methods.iter().find(|m|m.name.contains("Identity")&&m.has_private_wide_pod_abi()).unwrap();
    assert!(registry.call_method_handle(image.image.image_id.0,private.handle,&[BcValue::Ref(0)]).is_err(),"generic wide body is not a host-callable opaque handle ABI");
    let entry=image.image.methods.iter().find(|m|m.owner.0==0&&m.name=="Probe").unwrap().handle.0;
    let name=image.image.exports.iter().find(|e|e.kind==wang_core::hybrid::image::ExportKind::Method&&e.handle==entry).unwrap().name.clone();
    let before=registry.handle_count();
    for _ in 0..32{assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I64(9007199254740993));assert_eq!(registry.handle_count(),before);}
}
#[test]
fn exact_wide_copy_generic_rejects_unsupported_values_and_escaping_domains(){
    let prefix="struct Wide {a:int32;b:int32;c:int32;d:int32;e:int32;} struct Other {a:int32;b:int32;c:int32;d:int32;e:int32;} struct Small {a:int32;} fn id<T>(v:T)->T{return v;} fn keep<T,U>(v:T,other:U)->T{return v;}";
    for body in [
        "fn main(){const a=new Wide {a:1,b:2,c:3,d:4,e:5};const b=id<Other>(a);}",
        "fn main(){const a=new Small {a:1};const b=id(a);}",
        r#"fn main(){const a=new Wide {a:1,b:2,c:3,d:4,e:5};const b=keep(a,"text");}"#,
        "fn forward<T>(v:T)->T{return id(v);}fn main(){const a=new Wide {a:1,b:2,c:3,d:4,e:5};const b=forward(a);}",
        "fn main(){const a=new Wide {a:1,b:2,c:3,d:4,e:5};const b:List<Wide> = List.New();}",
    ]{
        let errors=checked(&format!("{prefix}{body}")).unwrap_err();
        assert!(!errors.is_empty(),"{body}");
    }
}
#[test]
fn forged_same_layout_other_module_specialization_target_rejected(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN).unwrap(),"wide-pod-generic-forged").unwrap();
    let mut image=Lib2Image::decode(&bytes).unwrap();
    let identities=image.image.methods.iter().filter(|m|m.name.contains("Identity")&&m.has_private_wide_pod_abi()).map(|m|(m.code.unwrap().method,m.params[0].clone())).collect::<Vec<_>>();
    assert_eq!(identities.len(),2);
    let TypeRef::Ref(first)=identities[0].1 else{panic!("first nominal")};
    let TypeRef::Ref(second)=identities[1].1 else{panic!("second nominal")};
    assert_ne!(first,second);
    let a=image.image.types.iter().find(|t|t.id==first).unwrap();
    let b=image.image.types.iter().find(|t|t.id==second).unwrap();
    assert_eq!(a.layout,b.layout);assert_eq!(a.layout_hash,b.layout_hash,"same display class and physical layout still not same nominal handle");
    let west=image.image.methods.iter().find(|m|m.name=="Probe"&&m.code.is_some_and(|c|image.code.methods[c.method as usize].code.iter().any(|i|i.op==Op::CallLocal&&(i.imm==identities[0].0||i.imm==identities[1].0)))).unwrap().code.unwrap().method as usize;
    let call=image.code.methods[west].code.iter_mut().find(|i|i.op==Op::CallLocal&&(i.imm==identities[0].0||i.imm==identities[1].0)).unwrap();
    call.imm=if call.imm==identities[0].0{identities[1].0}else{identities[0].0};
    let forged=image.encode().unwrap();
    let mut registry=HybridRegistry::new();registry.load(&forged).unwrap();
    let entry=image.image.methods.iter().find(|m|m.owner.0==0&&m.name=="Probe").unwrap().handle.0;
    let name=image.image.exports.iter().find(|e|e.kind==wang_core::hybrid::image::ExportKind::Method&&e.handle==entry).unwrap().name.clone();
    let error=registry.call_export(&name,&[]).unwrap_err().to_string();
    assert!(error.contains("E_WIDE_POD_SIGNATURE"),"{error}");
}

#[test]
fn complete_wbc_wide_generic_executable_has_no_template_skips(){
    use wang_core::{Build,hybrid::{build::build_wbc_executable,execution::ExecutionContract},wanglib::ArchiveTarget};
    let build=Build::from_checked(checked(MAIN).unwrap(),".".into(),"wide-copy-complete","0.0.0");
    let (_,bytes,report)=build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
    ExecutionContract::for_wbc_build(&report,ArchiveTarget::Server).require_strict_wbc().unwrap();
    assert_eq!(report.skipped_functions,0);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".main")).unwrap();
    registry.call_export(&name,&[]).unwrap();
}
