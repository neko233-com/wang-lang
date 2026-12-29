//! Actual bounded wide typed continuation branch and loop, not a general async frame ABI.
use wang_core::{driver::build_sources, ir::{ResumeEdge, ResumeSlot}, BufferHost, Vm};
const SOURCE: &str = include_str!("../../../tests/fixtures/wide-task-resume/BranchAndCountedLoop.wang");
#[test]
fn wide_branch_and_counted_loop_exact_plan_and_vm() {
    let project=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let branch=project.continuation("m0::ObserveBranch").unwrap();
    assert_eq!(branch.slots,vec![ResumeSlot::Task,ResumeSlot::Task,ResumeSlot::Task,ResumeSlot::Channel]);
    assert_eq!(branch.sites.len(),4);
    assert!(matches!(branch.sites[0].edge,ResumeEdge::Select{..}));
    assert_eq!(branch.sites.iter().map(|s|s.task_slot).collect::<Vec<_>>(),vec![0,1,2,0]);
    let loop_=project.continuation("m0::ObserveLoop").unwrap();
    assert_eq!(loop_.sites.len(),3);
    assert_eq!(loop_.counted_loop.as_ref().unwrap().trips,4);
    let repeat=&loop_.sites[1];
    assert!(matches!(repeat.edge,ResumeEdge::Repeat{..}));
    assert_eq!(repeat.task_slot,1);
    let alternate=repeat.alternate_task.unwrap();
    assert_eq!((alternate.slot,alternate.iterations),(2,0b1010));
    let mut vm=Vm::new(BufferHost::default());
    vm.load(project,false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"wide branch and loop passed\n");
}
#[test]
fn rejects_escaped_or_incompatible_wide_control_flow() {
    let prefix="async fn Signed()->int64 { return 7; } async fn Unsigned()->uint64 {return 8;}";
    let cases=[
        ("t:Task<int64>","const a=await t; if(true) {const b=await t; const stale=match(a) {TaskOutcome.Ready(v)=>v,_=>0 as int64};} else {const c=await t;} const d=await t;","p"),
        ("t:Task<int64>","const a=await t; for i in 0..4 {const b=await t; const stale=match(a) {TaskOutcome.Ready(v)=>v,_=>0 as int64};} const c=await t;","p"),
        ("t:Task<int64>,u:Task<uint64>","const a=await t; for i in 0..4 {const b=await match(i%2==0){true=>t,false=>u};} const c=await u;","p,q"),
        ("t:Task<int64>","const a=await t; for i in 0..9 {const b=await t;} const c=await t;","p"),
        ("t:Task<int64>","const a=await t; if(true) {const b=await t;} const c=await t;","p"),
    ];
    for (params,body,args) in cases {
        let source=format!("{prefix} async fn Observe({params}){{{body}}} fn main(){{const p=Signed(); const q=Unsigned(); Observe({args});}}");
        assert!(build_sources("Main.wang",&[("Main.wang".into(),source)]).is_err(),"{body}");
    }
}
