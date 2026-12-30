//! WBC lexical pair owner lanes: no record object or raw POD/ref carrier.
use wang_core::driver::build_sources;
use wang_core::{BufferHost,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project, bytecode::Value as BcValue, vm::HybridRegistry};

// The ordinary WBC registry interns fixed immutable dispatch names on
// first execution. Prove every live handle is an exact expected string,
// not an Arc, Weak, Option, prefix claim, duplicate, or stale process root.
fn exact_interned(registry:&mut HybridRegistry, expected:&[&str])->Vec<u64>{
    let mut handles=registry.handles().live_handles(); handles.sort_unstable();
    assert_eq!(registry.handle_count(),handles.len());
    let mut values=std::collections::BTreeMap::new();
    for &handle in &handles{
        let Value::Str(value)=registry.resolve_handle(handle).expect("live handle must resolve") else {panic!("non-string owner or resource still live: {handle}")};
        assert!(values.insert(value.to_string(),handle).is_none(),"duplicate immutable string handle");
    }
    assert_eq!(values.keys().map(String::as_str).collect::<std::collections::BTreeSet<_>>(),expected.iter().copied().collect());
    for &name in expected {assert_eq!(registry.handles_mut().intern_string(name),values[name],"must be exact intern cache handle");}
    handles
}

#[test]
fn original_pair_strong_counts_and_loop_return_cleanup() {
    let source=format!("{}\npub fn Focus()->int32{{exercise();return 0;}}",include_str!("../../../tests/OwnedArcPair.test.wang"));
    let p=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(p.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Focus",vec![]).unwrap(),Value::Int(0)));
    let (_,bytes,report)=build_lib2_project(p,"owned-pair-lexical").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let focus=registry.export_names().into_iter().find(|n|n.ends_with(".Focus")).unwrap();
    assert_eq!(registry.handle_count(),0);
    let names=["Arc.New","Downgrade","StrongCount","Get","Upgrade"];
    let mut cache=None;
    for _ in 0..16 {
        assert_eq!(registry.call_export(&focus,&[]).unwrap(),BcValue::I32(0));
        let live=exact_interned(&mut registry,&names);
        if let Some(previous)=&cache{assert_eq!(&live,previous,"cache must remain bounded and identical");}else{cache=Some(live);}
    }
    // Only after proving no owner/resource remains, retire the five known
    // immutable strings explicitly as the host. No generic sweep or leak mask.
    for handle in cache.unwrap(){assert!(registry.release_handle(handle));}
    assert_eq!(registry.handle_count(),0);
    assert_eq!(registry.call_export(&focus,&[]).unwrap(),BcValue::I32(0));
    for handle in exact_interned(&mut registry,&names){assert!(registry.release_handle(handle));}
    assert_eq!(registry.handle_count(),0);
}

#[test]
fn pair_second_operand_failure_unwinds_prefix_and_prior_destination() {
    let source=r#"
struct pair {left:Arc<int64>;right:Arc<int64>;}
fn fail_second(w:Weak<int64>)->int64{AssertEq(w.StrongCount(),4);Panic("pair-prefix");return 0;}
pub fn Fail()->int32{
    const seed: Arc<int64> = Arc.New(4000000000);
    var live=new pair{left:seed,right:seed};
    const w=seed.Downgrade();AssertEq(w.StrongCount(),3);
    live=new pair{left:seed,right:Arc.New(fail_second(w))};
    return 7;
}
pub fn Good()->int32{const a: Arc<int64> = Arc.New(4000000000);const w=a.Downgrade();{const pair=new pair{left:a,right:a};AssertEq(w.StrongCount(),3);AssertEq(pair.left.Get(),4000000000);}AssertEq(w.StrongCount(),1);return 0;}
fn main(){}
"#;
    let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(p,"owned-pair-failure").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let fail=registry.export_names().into_iter().find(|n|n.ends_with(".Fail")).unwrap();
    let good=registry.export_names().into_iter().find(|n|n.ends_with(".Good")).unwrap();
    assert_eq!(registry.handle_count(),0);
    let before_good=["Arc.New","Downgrade","StrongCount","pair-prefix"];
    let after_good=["Arc.New","Downgrade","StrongCount","Get","pair-prefix"];
    let mut cache=None;
    for i in 0..8 {
        let err=registry.call_export(&fail,&[]).unwrap_err().to_string();assert!(err.contains("pair-prefix"),"{err}");
        exact_interned(&mut registry,if i==0 {&before_good[..]}else{&after_good[..]});
        assert_eq!(registry.call_export(&good,&[]).unwrap(),BcValue::I32(0));
        let live=exact_interned(&mut registry,&after_good);
        if let Some(previous)=&cache{assert_eq!(&live,previous);}else{cache=Some(live);}
    }
    for handle in cache.unwrap(){assert!(registry.release_handle(handle));}
    assert_eq!(registry.handle_count(),0);
}

#[test]
fn pair_escape_and_cancellation_task_remain_source_refused() {
    let source=r#"
struct pair {left:Arc<int64>;right:Arc<int64>;}
fn work(){const x=new pair{left:Arc.New(4000000000),right:Arc.New(5000000000)};AssertEq(x.left.Get(),4000000000);}
fn main(){const task=Task.Launch(work); task.Cancel();}
"#;
    let errors=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap_err();
    assert!(errors.iter().any(|d|d.code.as_deref()==Some("E_OWNED_RECORD")),"{errors:?}");
}
