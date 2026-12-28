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
            const outcome = await target;
            const ok = match (outcome) {
                TaskOutcome.Ready() => true,
                TaskOutcome.Cancelled() => false,
                TaskOutcome.Failed() => false,
            };
            Assert(ok);
        }
        fn main() {
            const task = Task.Launch(empty);
            const pending = waiter(pass(task));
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

#[test]
fn resumed_await_refuses_an_ancestor_cycle_without_fabricating_outcome() {
    let source = r#"
        fn empty() {}
        async fn child(own: Task, out: Channel<int>) {
            const outcome = await own;
            const ok = match (outcome) {
                TaskOutcome.Ready() => true,
                TaskOutcome.Cancelled() => false,
                TaskOutcome.Failed() => false,
            };
            if (ok) { out.TrySend(1); }
        }
        fn parent(ready: Task, selves: Channel<Task>, out: Channel<int>) {
            const own = selves.Receive();
            child(own, out);
        }
        fn main() {
            const stable = Task.Launch(empty);
            Assert(stable.Join());
            const selves: Channel<Task> = Channel.Create(1);
            const out: Channel<int> = Channel.Create(1);
            const scope = Task.LaunchScoped(parent, stable, selves, out);
            selves.Send(scope);
            Assert(!scope.Join());
            Assert(scope.IsFailed());
            AssertEq(out.Len(), 0);
            Io.Println("ancestor refused");
        }
    "#;
    let project = build_sources(
        "main.wang",
        &[("main.wang".into(), source.into())],
    )
    .unwrap();
    assert!(project.continuation("m0::child").is_some());
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "ancestor refused\n");
}
