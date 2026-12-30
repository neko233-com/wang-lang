//! WBC-only fresh scalar-class match, preserving complete constructor paths.
use wang_core::{driver::build_sources, BufferHost, Value, Vm};
use wang_core::hybrid::{build::build_lib2_project, bytecode::Value as BcValue, vm::HybridRegistry};

fn actual(source: &str) {
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Focus",vec![]).unwrap(),Value::Int(0)));
    let (_,bytes,report)=build_lib2_project(project,"exact-fresh-class-match").unwrap();
    assert!(report.aot_only.iter().all(|entry|entry.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let export=registry.export_names().into_iter().find(|name|name.ends_with(".Focus")).unwrap();
    assert_eq!(registry.call_export(&export,&[]).unwrap(),BcValue::I32(0));
}

#[test]
fn original_definite_initialization_both_exact_paths() {
    let source=include_str!("../../../tests/F2DefiniteInitialization.test.wang");
    actual(&format!("{source}\npub fn Focus()->int32{{globals_retain_valid_defaults_and_accept_explicit_views();all_complete_constructor_paths_can_be_read();return 0;}}"));
}

#[test]
fn fresh_class_match_preserves_guard_and_declaration_order() {
    actual(r#"
class Packet { first:int32; second:int32; }
var trace:int32=0;
fn mark(n:int32)->int32{trace=trace*10+n;return n;}
fn guard()->bool{mark(5);return false;}
fn pick(flag:bool)->Packet{return match(flag){true if (guard())=>new Packet{first:mark(8),second:mark(9)},true=>new Packet{second:mark(2),first:mark(1)},false=>new Packet{first:mark(3),second:mark(4)},};}
pub fn Focus()->int32{trace=0;const first=pick(true);const second=pick(false);AssertEq(first.first,1);AssertEq(first.second,2);AssertEq(second.first,3);AssertEq(second.second,4);AssertEq(trace,51234);return 0;}
fn main(){}
"#);
}

#[test]
fn arbitrary_alias_ref_field_and_incomplete_class_match_stay_refused() {
    for source in [
        "class Packet { first:int32; } fn pick(flag:bool,other:Packet)->Packet{return match(flag){true=>other,false=>new Packet{first:2},};} fn main(){}",
        "class Packet { first:string; } fn pick(flag:bool)->Packet{return match(flag){true=>new Packet{first:\"a\"},false=>new Packet{first:\"b\"},};} fn main(){}",
    ] {
        let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,_,report)=build_lib2_project(project,"unadmitted-class-match").unwrap();
        assert!(report.aot_only.iter().any(|entry|entry.key.ends_with("::pick")),"{source}: {:?}",report.aot_only);
    }
    for source in [
        "class Packet { first:int32; second:int32; } fn pick(flag:bool)->Packet{return match(flag){true=>new Packet{first:1},false=>new Packet{first:2,second:3},};} fn main(){}",
        "class Packet { first:int32; } class Other { first:int32; } fn pick(flag:bool)->Packet{return match(flag){true=>new Other{first:1},false=>new Packet{first:2},};} fn main(){}",
    ] { assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err(),"{source}"); }
}
