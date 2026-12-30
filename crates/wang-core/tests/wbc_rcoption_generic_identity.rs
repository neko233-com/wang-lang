//! WBC-only identity erasure preserves concrete optional Rc ownership.
use wang_core::driver::build_sources;
use wang_core::{BufferHost, Vm, Value};
use wang_core::hybrid::{build::build_lib2_project, bytecode::Value as BcValue, vm::HybridRegistry};

#[test]
fn original_unused_generic_identity_retains_exact_counted_transfer() {
    let source = format!("{}\n{}", include_str!("../../../tests/RcOptionGenericSignature.test.wang"), r#"
fn nested(w:Weak<Node>)->int32{
    const first=w.Upgrade();
    const second=generic_id(generic_id(first));
    return match(second){Option.Some(x)=>x.Get().n,Option.None()=>-1,};
}
pub fn Focus()->int32{
    generic_and_annotated_round_trip();
    const owner=Rc.New(new Node{n:7});
    const w=owner.Downgrade();
    AssertEq(w.StrongCount(),1);
    AssertEq(nested(w),7);
    AssertEq(w.StrongCount(),1);
    return 42;
}
"#);
    let project = build_sources("Main.wang", &[("Main.wang".into(), source)]).unwrap();
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project.clone(), false).unwrap();
    assert!(matches!(vm.run_function(0, "Focus", vec![]).unwrap(), Value::Int(42)));
    let (image, bytes, report) = build_lib2_project(project, "generic-identity").unwrap();
    assert!(!image.image.methods.iter().any(|m| m.name == "generic_id"));
    assert_eq!(report.skipped_functions, 0);
    assert!(report.aot_only.iter().all(|r| r.key.ends_with("::main")), "{:?}", report.aot_only);
    let mut registry = HybridRegistry::new();
    let loaded = registry.load(&bytes).unwrap();
    let focus = registry.export_names().into_iter().find(|n| n.ends_with(".Focus")).unwrap();
    assert!(!registry.export_names().iter().any(|n| n.ends_with(".generic_id")));
    assert!(registry.call_method_handle(loaded.image_id, wang_core::hybrid::abi::MethodHandle(u32::MAX), &[BcValue::Ref(0)]).is_err());
    for _ in 0..4 {
        assert_eq!(registry.call_export(&focus, &[]).unwrap(), BcValue::I32(42));
        // Only fixed immutable dispatch names can remain. No Rc/Weak/Option
        // owner tickets from either generic or ordinary passthrough may leak.
        for handle in registry.handles().live_handles() {
            assert!(matches!(registry.resolve_handle(handle), Some(Value::Str(_))));
        }
    }
}

#[test]
fn generic_identity_does_not_admit_public_or_complex_bodies() {
    for decl in [
        "pub fn id<T>(x:Option<Rc<Node>>)->Option<Rc<Node>>{return x;}",
        "fn id<T>(x:Option<Rc<Node>>)->Option<Rc<Node>>{const copy=x;return copy;}",
    ] {
        let source = format!("class Node{{n:int32;}} {decl} pub fn Focus()->int32{{return 42;}}");
        let project = build_sources("Main.wang", &[("Main.wang".into(), source)]).unwrap();
        let (_, _, report) = build_lib2_project(project, "generic-refuse").unwrap();
        assert!(report.skipped_functions > 0 || report.aot_only.iter().any(|r| r.key.ends_with("::id")), "{decl}: {report:?}");
    }
}

#[test]
fn genuinely_generic_signature_retains_checked_specialization() {
    let source="fn id<T>(x:T)->T{return x;} pub fn Focus()->int64{return id(42);}";
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let template=project.functions.get("m0::id").unwrap();
    assert!(template.is_specialization_template());
    let instance=project.functions.values().find(|f|f.generic_instance.is_some()).unwrap();
    let (instance_key,instance_name)=(instance.key.clone(),instance.name.clone());
    let (image,bytes,report)=build_lib2_project(project,"dependent-specialization").unwrap();
    assert!(report.lowered.contains(&instance_key),"{report:?}");
    assert!(image.image.methods.iter().any(|m|m.name==instance_name));
    assert!(!image.image.methods.iter().any(|m|m.name=="id"));
    let mut registry=HybridRegistry::new();let installed=registry.load(&bytes).unwrap();
    let focus=installed.exports.iter().find(|n|n.ends_with(".Focus")).unwrap();
    assert_eq!(registry.call_export(focus,&[]).unwrap(),BcValue::I64(42));
}

#[test]
fn generic_identity_cannot_be_used_as_a_callable_value() {
    let source = r#"
class Node { n:int32; }
fn id<T>(x:Option<Rc<Node>>)->Option<Rc<Node>>{return x;}
pub fn Focus()->int32{const callback=id;const none:Option<Rc<Node>> = Option.None();const y=callback(none);return match(y){Option.Some(x)=>x.Get().n,Option.None()=>42,};}
"#;
    // Source owns a legitimate function value; this new lane must not
    // publish it as a first-class WBC callable.
    let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
    let (_, _, report) = build_lib2_project(project, "generic-escape").unwrap();
    assert!(report.skipped_functions > 0 || report.aot_only.iter().any(|r| r.key.ends_with("::Focus")));
}

#[test]
fn reflection_does_not_erase_private_function_metadata() {
    let source = r#"class Node { n:int32; }
fn id<T>(x:Option<Rc<Node>>)->Option<Rc<Node>>{return x;}
pub fn Focus()->int32{const kind=Reflect.Kind("id");return kind.Len();}"#;
    let project=build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
    let (_, _, report) = build_lib2_project(project,"generic-reflect").unwrap();
    assert!(report.skipped_functions > 0);
}
