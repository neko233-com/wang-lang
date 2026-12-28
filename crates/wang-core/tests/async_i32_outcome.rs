//! Ordinary int32 async calls return Task<int32>; await delivers TaskOutcome<int32>.
use wang_core::{
    driver::build_sources,
    types::{is_task_outcome_key, IntTy},
    BufferHost, CheckedProject, Diagnostic, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/AsyncI32Outcome.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn int32_async_calls_and_await_outcomes_run_on_vm() {
    let project = check(SOURCE).unwrap();
    assert!(project.functions["m0::compute"].is_async);
    assert_eq!(
        project.functions["m0::compute"].ret,
        Type::Int(IntTy::I32)
    );
    let task_outcome_key = format!("{}int32", wang_core::types::TASK_OUTCOME_KEY_PREFIX);
    assert!(project.types.iter().any(|ty| matches!(ty, Type::PayloadEnum(key)
        if key == &task_outcome_key && is_task_outcome_key(key))));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async int32 outcomes passed\n");
}

#[test]
fn int32_task_outcome_patterns_and_boundaries_are_checked() {
    let missing = r#"
        async fn compute() -> int32 { return 1; }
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
    let errors = check(missing).expect_err("non-exhaustive int32 TaskOutcome match must fail");
    assert!(
        errors.iter().any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")
            && error.message.contains("TaskOutcome.Failed")),
        "{errors:?}"
    );

    for (source, code, message) in [
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(1) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "must be a binding name or _",
        ),
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(o) => o, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "cannot shadow a visible local or parameter",
        ),
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(v, w) => v, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn work() {} async fn wait() { const o = await work(); const x = match (o) { TaskOutcome.Ready(v) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "unit TaskOutcome patterns take no payload argument",
        ),
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Cancelled(v) => v, TaskOutcome.Ready(_) => 1, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "TaskOutcome.Cancelled() takes no payload argument",
        ),
        (
            "async fn compute() -> int32 { return 1; } async fn wait() { const x = TaskOutcome.Ready(1); const _ = x; } fn main() {}",
            None, "unknown variable `TaskOutcome`",
        ),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(
            errors.iter().any(|error| error.code.as_deref() == code
                && error.message.contains(message)),
            "{source}: {errors:?}"
        );
    }

    // `Ready(_)` and a binding that does not shadow a visible local are admitted.
    check(
        r#"
        async fn compute(n: int32) -> int32 { return n; }
        async fn wait(n: int32) {
            const outcome = await compute(n);
            const code = match (outcome) {
                TaskOutcome.Ready(_) => 1,
                TaskOutcome.Cancelled() => 2,
                TaskOutcome.Failed() => 3,
            };
            const value = match (outcome) {
                TaskOutcome.Ready(result) => result,
                TaskOutcome.Cancelled() => -1,
                TaskOutcome.Failed() => -2,
            };
            const _ = code + value;
        }
        fn main() {}
        "#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
}
