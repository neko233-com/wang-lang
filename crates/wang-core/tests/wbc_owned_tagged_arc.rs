//! WBC lexical tagged owner lane: no record object or raw POD/ref carrier.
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
fn original_tagged_high_unsigned_tag_and_lexical_exits(){
    let source=format!("{}\npub fn Focus()->int32{{exercise();return 0;}}",include_str!("../../../tests/OwnedLocalArcRecords.test.wang"));
    let p=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(p.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Focus",vec![]).unwrap(),Value::Int(0)));
    let (_,bytes,report)=build_lib2_project(p,"owned-tagged-lexical").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let focus=registry.export_names().into_iter().find(|n|n.ends_with(".Focus")).unwrap();
    assert_eq!(registry.handle_count(),0);
    let names=["Arc.New","Downgrade","StrongCount","Get","Upgrade"];
    let mut cache=None;
    for _ in 0..16{
        assert_eq!(registry.call_export(&focus,&[]).unwrap(),BcValue::I32(0));
        let live=exact_interned(&mut registry,&names);
        if let Some(old)=&cache{assert_eq!(&live,old);}else{cache=Some(live);}
    }
    for handle in cache.unwrap(){assert!(registry.release_handle(handle));}
    assert_eq!(registry.handle_count(),0);
}

#[test]
fn tagged_decl_order_and_failed_owner_keep_previous_claim_until_unwind(){
    let source=r#"
struct ticket{serial:uint32;payload:Arc<int64>;}
var order:int64=0;
fn mark_tag(value:uint32)->uint32{order=order*10+1;return value;}
fn mark_owner(w:Weak<int64>,fail:bool)->int64{
    order=order*10+2;
    AssertEq(order,12);AssertEq(w.StrongCount(),2);
    if(fail){Panic("tagged-owner");}
    return -4000000000;
}
pub fn Fail()->int32{
    order=0;
    const seed=Arc.New(4000000000);
    var record=new ticket{serial:2147483648,payload:seed};
    const weak=seed.Downgrade();AssertEq(weak.StrongCount(),2);
    record=new ticket{payload:Arc.New(mark_owner(weak,true)),serial:mark_tag(4294967295)};
    return 7;
}
pub fn Good()->int32{
    order=0;
    const seed=Arc.New(4000000000);
    var record=new ticket{serial:2147483648,payload:seed};
    const weak=seed.Downgrade();AssertEq(weak.StrongCount(),2);
    record=new ticket{payload:Arc.New(mark_owner(weak,false)),serial:mark_tag(4294967295)};
    AssertEq(order,12);AssertEq(weak.StrongCount(),1);
    AssertEq(record.serial,4294967295 as uint32);AssertEq(record.payload.Get(),-4000000000);
    record=record;AssertEq(record.serial,4294967295 as uint32);
    return 0;
}
fn main(){}
"#;
    let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(p,"owned-tagged-failure").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let fail=registry.export_names().into_iter().find(|n|n.ends_with(".Fail")).unwrap();
    let good=registry.export_names().into_iter().find(|n|n.ends_with(".Good")).unwrap();
    assert_eq!(registry.handle_count(),0);
    let before_good=["Arc.New","Downgrade","StrongCount","tagged-owner"];
    let after_good=["Arc.New","Downgrade","StrongCount","tagged-owner","Get"];
    let mut cache=None;
    for i in 0..8{
        let err=registry.call_export(&fail,&[]).unwrap_err().to_string();assert!(err.contains("tagged-owner"),"{err}");
        exact_interned(&mut registry,if i==0{&before_good[..]}else{&after_good[..]});
        assert_eq!(registry.call_export(&good,&[]).unwrap(),BcValue::I32(0));
        let live=exact_interned(&mut registry,&after_good);
        if let Some(old)=&cache{assert_eq!(&live,old);}else{cache=Some(live);}
    }
    for handle in cache.unwrap(){assert!(registry.release_handle(handle));}
    assert_eq!(registry.handle_count(),0);
}

#[test]
fn tagged_layout_and_owned_escape_remain_refused(){
    for source in [
        "struct ticket{payload:Arc<int64>;serial:uint32;} fn main(){}",
        "struct ticket{serial:uint64;payload:Arc<int64>;} fn main(){}",
    ]{
        let errors=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap_err();
        assert!(errors.iter().any(|d|d.code.as_deref()==Some("E_VALUE_LAYOUT")),"{errors:?}");
    }
    for source in [
        "struct ticket{serial:uint32;payload:Arc<int64>;} fn main(){const t=new ticket{serial:1,payload:Arc.New(4000000000)};const escaped=t.payload;}",
        "struct ticket{serial:uint32;payload:Arc<int64>;} fn work(){const t=new ticket{serial:1,payload:Arc.New(4000000000)};AssertEq(t.payload.Get(),4000000000);} fn main(){const task=Task.Launch(work);task.Cancel();}",
    ]{
        let errors=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap_err();
        assert!(errors.iter().any(|d|d.code.as_deref()==Some("E_OWNED_RECORD")),"{errors:?}");
    }
}
