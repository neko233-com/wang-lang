//! Ordinary bool async calls return Task<bool>; await delivers TaskOutcome<bool>.
use wang_core::{
    driver::build_sources,
    types::{is_task_outcome_key, Type},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

const SOURCE: &str = include_str!("../../../tests/AsyncBoolOutcome.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn bool_async_calls_and_await_outcomes_run_on_vm() {
    let project = check(SOURCE).unwrap();
    assert!(project.functions["m0::compute"].is_async);
    assert_eq!(project.functions["m0::compute"].ret, Type::Bool);
    let task_outcome_key = format!("{}bool", wang_core::types::TASK_OUTCOME_KEY_PREFIX);
    assert!(project.types.iter().any(|ty| matches!(ty, Type::PayloadEnum(key)
        if key == &task_outcome_key && is_task_outcome_key(key))));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async bool outcomes passed\n");
}

#[test]
fn bool_task_outcome_patterns_and_boundaries_are_checked() {
    let missing = r#"
        async fn compute() -> bool { return true; }
        async fn wait() {
            const outcome = await compute();
            const code = match (outcome) {
                TaskOutcome.Ready(_) => 1,
                TaskOutcome.Cancelled() => 2,
            };
            const _ = code;
        }
        fn main() {}
    "#;
    let errors = check(missing).expect_err("non-exhaustive bool TaskOutcome match must fail");
    assert!(
        errors.iter().any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")
            && error.message.contains("TaskOutcome.Failed")),
        "{errors:?}"
    );

    for (source, code, message) in [
        (
            "async fn compute() -> bool { return true; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn compute() -> bool { return true; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(1) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "must be a binding name or _",
        ),
        (
            "async fn compute() -> bool { return true; } async fn wait(flag: bool) { const o = await compute(); const x = match (o) { TaskOutcome.Ready(flag) => flag, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "cannot shadow a visible local or parameter",
        ),
        (
            "async fn compute() -> bool { return true; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(v, w) => v, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn work() {} async fn wait() { const o = await work(); const x = match (o) { TaskOutcome.Ready(v) => v, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "unit TaskOutcome patterns take no payload argument",
        ),
        (
            "async fn compute() -> bool { return true; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Cancelled(v) => v, TaskOutcome.Ready(_) => true, TaskOutcome.Failed() => false, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "TaskOutcome.Cancelled() takes no payload argument",
        ),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(
            errors.iter().any(|error| error.code.as_deref() == code
                && error.message.contains(message)),
            "{source}: {errors:?}"
        );
    }

    // Binding lane type is bool, not int32.
    let wrong_binding_type = check(
        "async fn compute() -> bool { return true; } async fn wait() { const o = await compute(); const x: int32 = match (o) { TaskOutcome.Ready(v) => v, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0, }; } fn main() {}",
    )
    .expect_err("bool TaskOutcome payload must keep bool type");
    assert!(
        wrong_binding_type.iter().any(|error| {
            error.message.contains("expected `int32`, found `bool`")
        }),
        "{wrong_binding_type:?}"
    );

    // `Ready(_)` and a binding that does not shadow a visible local are admitted.
    check(
        r#"
        async fn compute(n: int32) -> bool { return n > 0; }
        async fn wait(n: int32) {
            const outcome = await compute(n);
            const code = match (outcome) {
                TaskOutcome.Ready(_) => 1,
                TaskOutcome.Cancelled() => 2,
                TaskOutcome.Failed() => 3,
            };
            const value: bool = match (outcome) {
                TaskOutcome.Ready(result) => result,
                TaskOutcome.Cancelled() => false,
                TaskOutcome.Failed() => false,
            };
            if (value) { }
            const _ = code;
        }
        fn main() {}
        "#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
}
