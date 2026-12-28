//! Ordinary narrow integer async calls return Task<T>; await delivers TaskOutcome<T>.
use wang_core::{
    driver::build_sources,
    types::{is_task_outcome_key, Type},
    BufferHost, CheckedProject, Diagnostic, Vm,
};

const SOURCE: &str = include_str!("../../../tests/AsyncNarrowIntOutcome.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn narrow_int_async_calls_and_await_outcomes_run_on_vm() {
    let project = check(SOURCE).unwrap();
    let payloads = [
        ("min_i8", Type::Int(wang_core::types::IntTy::I8), "int8"),
        ("neg_i16", Type::Int(wang_core::types::IntTy::I16), "int16"),
        ("max_u8", Type::UInt(wang_core::types::UIntTy::U8), "uint8"),
        ("max_u16", Type::UInt(wang_core::types::UIntTy::U16), "uint16"),
        ("max_u32", Type::UInt(wang_core::types::UIntTy::U32), "uint32"),
    ];
    for (name, ret, key_suffix) in payloads {
        let f = &project.functions[&format!("m0::{name}")];
        assert!(f.is_async);
        assert_eq!(f.ret, ret);
        let outcome_key = format!("{}{key_suffix}", wang_core::types::TASK_OUTCOME_KEY_PREFIX);
        assert!(project.types.iter().any(|ty| matches!(ty, Type::PayloadEnum(key)
            if key == &outcome_key && is_task_outcome_key(key))));
    }
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "async narrow int outcomes passed\n");
}

#[test]
fn narrow_int_task_outcome_patterns_and_boundaries_are_checked() {
    let missing = r#"
        async fn compute() -> uint16 { return 7; }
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
    let errors = check(missing).expect_err("non-exhaustive narrow TaskOutcome match must fail");
    assert!(
        errors.iter().any(|error| error.code.as_deref() == Some("E_MATCH_MISSING")
            && error.message.contains("TaskOutcome.Failed")),
        "{errors:?}"
    );

    for (source, code, message) in [
        (
            "async fn compute() -> int8 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready() => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
        (
            "async fn compute() -> uint8 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(1) => 1, TaskOutcome.Cancelled() => 2, TaskOutcome.Failed() => 3, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "must be a binding name or _",
        ),
        (
            "async fn compute() -> uint16 { return 1; } async fn wait(n: uint16) { const o = await compute(); const x = match (o) { TaskOutcome.Ready(n) => n, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "cannot shadow a visible local or parameter",
        ),
        (
            "async fn compute() -> int8 { return 1; } async fn wait() { const o = await compute(); const x = match (o) { TaskOutcome.Ready(v, w) => v, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0, }; } fn main() {}",
            Some("E_TASK_OUTCOME_PATTERN"), "requires one payload binding or _",
        ),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(
            errors.iter().any(|error| error.code.as_deref() == code
                && error.message.contains(message)),
            "{source}: {errors:?}"
        );
    }

    // Binding lane types stay exact for each width/signedness.
    for (ret, wrong) in [
        ("int8", "bool"),
        ("int16", "bool"),
        ("uint8", "bool"),
        ("uint16", "bool"),
        ("uint32", "bool"),
    ] {
        let source = format!(
            "async fn compute() -> {ret} {{ return 0 as {ret}; }} async fn wait() {{ const o = await compute(); const x: {wrong} = match (o) {{ TaskOutcome.Ready(v) => v, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0, }}; }} fn main() {{}}"
        );
        let errors = check(&source).expect_err("wrong binding lane type must fail");
        assert!(
            errors.iter().any(|error| {
                error.message.contains(&format!("expected `{wrong}`, found `{ret}`"))
            }),
            "{ret}: {errors:?}"
        );
    }

    check(
        r#"
        async fn i8() -> int8 { return -1; }
        async fn i16() -> int16 { return -2; }
        async fn u8() -> uint8 { return 255; }
        async fn u16() -> uint16 { return 65535; }
        async fn u32() -> uint32 { return 4294967295; }
        async fn wait() {
            const a: int8 = match (await i8()) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => 0,
                TaskOutcome.Failed() => 0,
            };
            const b: int16 = match (await i16()) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => 0,
                TaskOutcome.Failed() => 0,
            };
            const c: uint8 = match (await u8()) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => 0,
                TaskOutcome.Failed() => 0,
            };
            const d: uint16 = match (await u16()) {
                TaskOutcome.Ready(_) => 1,
                TaskOutcome.Cancelled() => 0,
                TaskOutcome.Failed() => 0,
            };
            const e: uint32 = match (await u32()) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => 0,
                TaskOutcome.Failed() => 0,
            };
            const _ = a as int + b as int + c as int + d as int + e as int;
        }
        fn main() {}
        "#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
}
