//! Ordinary float32 async calls return Task<float32>; await delivers TaskOutcome<float32>.
use wang_core::{
    driver::build_sources,
    types::{is_task_outcome_key, FloatTy},
    BufferHost, CheckedProject, Diagnostic, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/AsyncFloat32Outcome.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn float32_async_calls_and_await_outcomes_run_on_vm() {
    let project = check(SOURCE).unwrap();
    assert!(project.functions["m0::bits_value"].is_async);
    assert_eq!(
        project.functions["m0::bits_value"].ret,
        Type::Float(FloatTy::F32)
    );
    let key = format!("{}float32", wang_core::types::TASK_OUTCOME_KEY_PREFIX);
    assert!(project.types.iter().any(|ty| matches!(ty, Type::PayloadEnum(found)
        if found == &key && is_task_outcome_key(found))));
    assert!(project.types.iter().any(|ty| matches!(ty, Type::AsyncTask(payload)
        if payload.as_ref() == &Type::Float(FloatTy::F32))));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async float32 outcomes passed\n");
}

#[test]
fn float32_task_outcome_patterns_and_boundaries_are_checked() {
    let missing = r#"
        async fn compute() -> float32 { return 1.0; }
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
    let errors = check(missing).expect_err("non-exhaustive float32 TaskOutcome match must fail");
    assert!(
        errors.iter().any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")
            && error.message.contains("TaskOutcome.Failed")),
        "{errors:?}"
    );
    for (source, code, message) in [
        (
            "async fn compute() -> float32 { return 1.0; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn compute() -> float32 { return 1.0; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(1.0) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "must be a binding name or _",
        ),
        (
            "async fn compute() -> float32 { return 1.0; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(o) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "cannot shadow a visible local or parameter",
        ),
        (
            "async fn compute() -> float32 { return 1.0; } async fn wait() { const o = await compute(); const x: int32 = match (o) { TaskOutcome.Ready(v) => v, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0, }; } fn main() {}",
            None, "type mismatch",
        ),
        (
            "async fn compute() -> float32 { return 1.0; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(v) => v, TaskOutcome.Cancelled() => 0.0, TaskOutcome.Failed() => 0.0, }; const y: float32 = x; } fn main() {}",
            None, "unexpected",
        ),
    ] {
        let result = check(source);
        if message == "unexpected" {
            assert!(result.is_ok(), "float32 payload result must type as float32: {result:?}");
            continue;
        }
        let errors = result.expect_err("invalid TaskOutcome<float32> must be rejected");
        assert!(
            errors.iter().any(|error| {
                code.is_none_or(|expected| error.code.as_deref() == Some(expected))
                    && error.message.contains(message)
            }),
            "{source}: {errors:?}"
        );
    }
}
