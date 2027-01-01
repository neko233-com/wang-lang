use super::*;
use wang_core::driver::build_sources;

const HISTORICAL:&str=include_str!("../../../../tests/FallibleCheckedStatements.test.wang");
fn checked(source:&str)->(std::sync::Arc<CheckedProject>,Vec<FnDef>){
    let p=build_sources("main.wang",&[("main.wang".into(),source.into())]).expect("real source checker");
    let mut functions:Vec<_>=p.functions.values().cloned().collect();
    functions.sort_by(|a,b|a.key.cmp(&b.key));
    (p,functions)
}
fn proof(source:&str)->Proof {
    let (p,functions)=checked(source);
    Proof::checked(&p,&functions,&[]).expect("checked proof inventory")
}
fn count(p:&Proof)->(usize,usize,usize) {
    (p.constructors.len(),p.launches.len(),p.parameters.len())
}
#[test]
fn historical_named_channels_exact_sites_and_compound_send_bound(){
    let (p,functions)=checked(HISTORICAL);
    let q=Proof::checked(&p,&functions,&[]).unwrap();
    assert_eq!(count(&q),(2,2,5));
    assert_eq!(q.receivers.len(),14);
    for (root,local_name) in [
        ("fallible_closure_ignores_only_the_guaranteed_dead_suffix","values"),
        ("fallible_store_operands_follow_set_and_compound_order","trace"),
    ] {
        let f=&p.functions[&format!("m0::{root}")];let body=executable_body(&p,f).unwrap().unwrap();
        let constructor=body.executable_prefix().iter().find_map(|i|match &i.op{
            Statement::Bind{name,init} if name==local_name=>Some(init),_=>None
        }).unwrap();
        let launch=body.executable_prefix().iter().find_map(|i|match &i.op{
            Statement::Bind{name,init} if name=="worker"=>Some(init),_=>None
        }).unwrap();
        let ExprKind::Call{args,..}=&launch.kind else{panic!("checked launch")};
        let arg=args.iter().find(|a|name_is(a,local_name)).unwrap();
        assert!(q.domain_constructor(&f.key,constructor.id));
        assert_eq!(q.launch(&f.key,launch.id),Some(arg.id));
        assert!(!q.domain_constructor("m0::assignment_worker",constructor.id));
        assert_eq!(q.launch("m0::assignment_worker",launch.id),None);
    }
    for name in ["assignment_worker","locate","index","rhs"] {
        assert!(q.borrowed_parameter(&format!("m0::{name}"),"trace"));
    }
    assert!(q.borrowed_parameter("m0::legacy_worker","values"));
    // Exact stock Store::operands includes compound read then RHS then place.
    assert_eq!(count(&proof(&HISTORICAL.replace("Channel.Create(9)","Channel.Create(8)"))),(2,2,5));
    assert_eq!(count(&proof(&HISTORICAL.replace("Channel.Create(9)","Channel.Create(7)"))),(1,1,1));
}
#[test]
fn checked_straight_line_owner_and_closed_borrow_rejections(){
    let twice=HISTORICAL.replace("    fallible_store_operands_follow_set_and_compound_order();",
        "    fallible_store_operands_follow_set_and_compound_order();\n    fallible_store_operands_follow_set_and_compound_order();");
    assert_eq!(count(&proof(&twice)),(1,1,1),"reusable owner is not domain root");
    let mutable=HISTORICAL.replace("const trace: Channel<int>","var trace: Channel<int>");
    assert_eq!(count(&proof(&mutable)),(1,1,1),"mutation-capable local is not a fresh immutable root");
    let direct=HISTORICAL.replace("    AssertEq(trace.Len(), 8);","    assignment_worker(trace);\n    AssertEq(trace.Len(), 8);");
    assert_eq!(count(&proof(&direct)),(1,1,1),"unproven direct worker caller refused");
    // The source checker admits this ordinary Close, but the ARM64 domain
    // proof must not admit a borrowed channel that can close before Join.
    let close=HISTORICAL.replace("    Assert(worker.Join());\n    AssertEq(trace.Len(), 8);",
        "    trace.Close();\n    Assert(worker.Join());\n    AssertEq(trace.Len(), 8);");
    assert_ne!(close,HISTORICAL,"exact fixture transformation");
    assert_eq!(count(&proof(&close)),(1,1,1),"domain Close before Join refused");
    let loop_send=HISTORICAL.replace("    trace.Send(3);","    for i in 0..2 { trace.Send(3); }");
    assert_eq!(count(&proof(&loop_send)),(1,1,1),"channel send inside iteration refused, even tiny loop");
    let alias=HISTORICAL.replace("    trace.Send(3);","    const local: Channel<int> = trace;\n    local.Send(3);");
    assert_eq!(count(&proof(&alias)),(1,1,1),"borrowed channel aliases refused");
    let arc=HISTORICAL.replace("fn legacy_worker(","fn inspect_arc_alias(value: Arc<int>) -> int { return value.Get(); }\nfn legacy_worker(")
        .replace("    const local = owner.Clone();","    const local = owner.Clone();\n    inspect_arc_alias(owner);");
    // The source checker already refuses this owned helper edge before AOT proof.
    let diagnostics=match build_sources("main.wang",&[("main.wang".into(),arc)]) {
        Ok(_)=>panic!("retained Arc formal must not be passed to even a direct helper"),
        Err(diagnostics)=>diagnostics,
    };
    assert!(diagnostics.iter().any(|d| d.severity==wang_core::source::Severity::Error
        && d.code.as_deref()==Some("E_TASK_FAILURE_UNPROVEN")
        && d.message.contains("owned helper arguments or result lack a checked temporary cleanup edge")),
        "expected checked owned helper cleanup refusal: {diagnostics:?}");
}
#[test]
fn exact_selected_test_entry_without_main_reference(){
    let (p,functions)=checked(HISTORICAL);
    let entry="m0::fallible_store_operands_follow_set_and_compound_order";
    let kept:Vec<_>=functions.into_iter().filter(|f|
        f.key==entry || ["m0::assignment_worker","m0::locate","m0::index","m0::rhs"].contains(&f.key.as_str())).collect();
    let q=Proof::checked(&p,&kept,&[(entry.into(),"selected".into())]).unwrap();
    assert_eq!(count(&q),(1,1,4));
    assert_eq!(q.receivers.len(),12);
}
