//! WBC-only closed scalar Option match and inert one-visit control proof.
use wang_core::{driver::build_sources, BufferHost, Value, Vm};
use wang_core::hybrid::{build::build_lib2_project, bytecode::Value as BcValue, vm::HybridRegistry};

fn actual(source: &str, expected: i32) {
    let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project.clone(), false).unwrap();
    assert!(matches!(vm.run_function(0,"Focus",vec![]).unwrap(), Value::Int(n) if n == i64::from(expected)));
    let (_, bytes, report) = build_lib2_project(project,"wbc-flat-option-flow").unwrap();
    assert!(report.aot_only.iter().all(|entry| entry.key.ends_with("::main")), "{:?}", report.aot_only);
    let mut registry = HybridRegistry::new(); registry.load(&bytes).unwrap();
    let export = registry.export_names().into_iter().find(|name| name.ends_with(".Focus")).unwrap();
    let baseline = registry.handle_count();
    for _ in 0..16 {
        assert_eq!(registry.call_export(&export,&[]).unwrap(), BcValue::I32(expected));
        assert_eq!(registry.handle_count(), baseline, "chosen scalar option and rejected arm temporaries must retire");
    }
}

#[test]
fn original_contextual_option_match_has_exact_guard_order_and_wide_payloads() {
    let text = include_str!("../../../tests/L02OptionMatchInference.test.wang");
    actual(&format!("{text}\npub fn Focus()->int32{{return check_options();}}"),0);
}

#[test]
fn one_visit_return_and_nested_break_preserve_short_circuit_and_dynamic_loops() {
    actual(r#"
var probes:int32=0;
fn probe()->bool { probes+=1;return false; }
fn maybe(present:bool)->Option<int32>{ if(true||probe()){if(present){return Option.Some(0);}return Option.None();} }
fn observed(value:Option<int32>)->int32{return match(value){Option.Some(n)=>n,Option.None()=>-1,};}
fn nested(leave_inner:bool)->int32{while(!false){while(true){if(leave_inner){break;}return 3;}return 4;}}
fn retained_loop()->int32{var n:int32=0;while(true){n+=1;if(n<3){continue;}break;}return n;}
fn dynamic_guard()->int32{if(probe()||true){return 1;}return 0;}
pub fn Focus()->int32{probes=0;AssertEq(observed(maybe(true)),0);AssertEq(observed(maybe(false)),-1);AssertEq(nested(true),4);AssertEq(nested(false),3);AssertEq(probes,0);AssertEq(retained_loop(),3);AssertEq(dynamic_guard(),1);AssertEq(probes,1);return 0;}
fn main(){}
"#,0);
}

#[test]
fn owned_and_nested_option_joint_matches_stay_unadmitted() {
    let owned = "fn pick(flag:bool)->Option<string>{return match(flag){true=>Option.None(),false=>Option.Some(\"x\"),};} fn main(){}";
    let project=build_sources("Main.wang",&[("Main.wang".into(),owned.into())]).unwrap();
    let (_,_,report)=build_lib2_project(project,"unadmitted-owned-joint-option").unwrap();
    assert!(report.aot_only.iter().any(|entry|entry.key.ends_with("::pick")), "{owned}: {:?}",report.aot_only);
    let nested = "fn pick(flag:bool)->Option<Option<int32>>{return match(flag){true=>Option.None(),false=>Option.Some(Option.Some(7)),};} fn main(){}";
    let project=build_sources("Main.wang",&[("Main.wang".into(),nested.into())]).unwrap();
    // The private producer's unsupported nested result has no executable
    // boundary authority. The current image validation must reject it, not
    // emit a truncated callable archive or claim a successful lowering.
    let error=build_lib2_project(project,"unadmitted-nested-joint-option").err().expect("nested boundary must refuse");
    assert_eq!(error,"E_HYBRID_IMAGE: Image(NestedSumBoundary(1))");
}
