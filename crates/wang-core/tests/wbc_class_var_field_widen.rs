//! WBC lexical class-var field reads keep exact nominal proof through signed
//! contextual widening, without admitting reference/class/erased reads or writes.
use wang_core::{driver::build_sources,ir::ScopedClassPlan};
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,vm::HybridRegistry};

#[test]
fn original_fallible_worker_var_field_contextual_widen_preserves_cleanup(){
    let original=include_str!("../../../tests/F2ExplicitVar.test.wang");
    // Isolate the exact independent worker path, not the separate take ABI
    // cohort. No source token in its original body is changed.
    let prefix=original.split_once("fn add_and_read").unwrap().0;
    let suffix=&original[original.find("fn set_then_fail").unwrap()..];
    let source=format!("{prefix}{suffix}\npub fn Focus()->int32{{failing_var_callee_releases_caller_owned_cleanup_without_continuing();return 42;}}");
    let p=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let worker=&p.functions["m0::worker"];
    let plan=ScopedClassPlan::checked(&p,worker);assert_eq!(plan.roots.len(),1);
    assert_eq!(plan.borrow_params.get(&("m0::set_then_fail".into(),0)).map(String::as_str),Some("m0::Cell"));
    let (_,bytes,report)=build_lib2_project(p,"var-field-widen").unwrap();
    assert_eq!(report.skipped_functions,0,"{report:?}");
    assert!(report.aot_only.is_empty(),"{report:?}");
    let mut registry=HybridRegistry::new();let installed=registry.load(&bytes).unwrap();
    let focus=installed.exports.iter().find(|n|n.ends_with(".Focus")).unwrap();
    assert_eq!(registry.call_export(focus,&[]).unwrap(),BcValue::I32(42));
}

#[test]
fn erased_or_unsigned_context_does_not_mint_a_class_field_read_proof(){
    // Source-valid erased scalar use is not a new WBC lease authority.
    let source=r#"class Cell{value:int32;} fn read(var a:Cell){const erased:any=a.value;} pub fn Focus(){const a=new Cell{value:1};read(a);}"#;
    let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    assert!(ScopedClassPlan::checked(&p,&p.functions["m0::Focus"]).roots.is_empty());
    // The source checker itself rejects an implicit signed -> unsigned
    // conversion. It is not made legal by the field proof.
    let bad="class Cell{value:int32;}fn read(var a:Cell){const x:uint64=a.value;}pub fn Focus(){const a=new Cell{value:1};read(a);}";
    assert!(build_sources("Main.wang",&[("Main.wang".into(),bad.into())]).is_err());
}

#[test]
fn signed_negative_widen_and_readonly_write_boundary(){
    let source="class Cell{value:int32;}fn read(var a:Cell)->int64{return a.value;}pub fn Probe()->int64{const a=new Cell{value:-2147483648};return read(a);}";
    let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(p,"var-field-signed-boundary").unwrap();
    assert_eq!(report.skipped_functions,0,"{report:?}");
    assert!(report.aot_only.is_empty(),"{report:?}");
    let mut registry=HybridRegistry::new();let installed=registry.load(&bytes).unwrap();
    let probe=installed.exports.iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(probe,&[]).unwrap(),BcValue::I64(-2147483648));
    let readonly="class Cell{readonly value:int32;}fn write(var a:Cell){a.value=7;}pub fn Probe(){const a=new Cell{value:1};write(a);}";
    assert!(build_sources("Main.wang",&[("Main.wang".into(),readonly.into())]).is_err());
}
