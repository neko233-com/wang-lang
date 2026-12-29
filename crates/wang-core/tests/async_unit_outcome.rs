//! Ordinary unit async calls return Task and await delivers TaskOutcome.
use wang_core::{
    driver::build_sources, types::{is_task_outcome_key, TASK_OUTCOME_VOID_KEY},
    BufferHost, CheckedProject, Diagnostic, Type, Vm,
};
const SOURCE: &str = include_str!("../../../tests/AsyncUnitOutcome.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn unit_async_calls_and_await_outcomes_run_on_vm() {
    let project = check(SOURCE).unwrap();
    assert!(project.functions["m0::hold"].is_async);
    assert_eq!(project.functions["m0::hold"].ret, Type::Void);
    assert!(project.types.iter().any(|ty| matches!(ty, Type::PayloadEnum(key)
        if key == TASK_OUTCOME_VOID_KEY && is_task_outcome_key(key))));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async unit outcomes passed\n");
}

#[test]
fn task_outcome_patterns_and_await_scope_are_checked() {
    let missing = r#"
        async fn work() {}
        async fn wait() {
            const task = work();
            const outcome = await task;
            const code = match (outcome) {
                TaskOutcome.Ready() => 1,
                TaskOutcome.Cancelled() => 2,
            };
            const _ = code;
        }
        fn main() {}
    "#;
    let errors = check(missing).expect_err("non-exhaustive TaskOutcome match must fail");
    assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")
        && error.message.contains("TaskOutcome.Failed")), "{errors:?}");

    for (source, code, message) in [
        (
            "async fn work() {} async fn wait() { const a = await work(); const b = await work(); const equal = a == b; } fn main() {}",
            Some("E_PAYLOAD_ENUM_CONTEXT"), "instead of comparing whole outcomes",
        ),
        (
            "async fn work() {} fn main() { const t = work(); const o = await t; }",
            None, "`await` is only allowed inside an `async fn`",
        ),
        (
            "async fn work() {} async fn wait() { const o = await work(); const x = match (o) { TaskOutcome.Ready(1) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "take no payload argument",
        ),
        (
            "async fn work() {} async fn wait() { const o = await work(); const x = match (o) { TaskOutcome.Pending() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "unknown TaskOutcome variant",
        ),
        (
            "async fn work() {} fn main() { const x = TaskOutcome.Ready(); }",
            None, "unknown variable `TaskOutcome`",
        ),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(errors.iter().any(|error| error.code.as_deref() == code
            && error.message.contains(message)), "{source}: {errors:?}");
    }
}
