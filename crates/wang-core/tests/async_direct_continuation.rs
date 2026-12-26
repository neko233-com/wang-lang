use wang_core::{driver::build_sources, BufferHost, Vm};

const SOURCE: &str = include_str!("../../../tests/DirectAsyncContinuation.test.wang");

#[test]
fn direct_async_continuation_is_proved_and_runs_on_vm() {
    let project = build_sources(
        "main.wang",
        &[("main.wang".into(), SOURCE.into())],
    )
    .unwrap();
    assert!(project.continuation("m0::waiter").is_some());
    assert!(project.uses_resumable_tasks());
    assert!(!SOURCE.contains("Task.LaunchResumable"));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "direct async continuation passed\n");
}

#[test]
fn impure_direct_capture_falls_back_to_ordinary_async_without_plan() {
    let source = r#"
        fn empty() {}
        fn pass(task: Task) -> Task { return task; }
        async fn waiter(target: Task) {
            let ok = await target.Join();
            Assert(ok);
        }
        fn main() {
            let task = Task.Launch(empty);
            let pending = waiter(pass(task));
            Assert(pending.Join());
        }
    "#;
    let project = build_sources(
        "main.wang",
        &[("main.wang".into(), source.into())],
    )
    .unwrap();
    assert!(project.continuation("m0::waiter").is_none());
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "");
}
