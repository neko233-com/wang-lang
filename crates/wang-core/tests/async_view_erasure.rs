use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn output(source: &str, expected: &str) {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}")), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), expected);
}

const NEGATIVE: &str = r#"
    fn forward(value: any) -> any { return value; }
    async fn increment(value: int32) -> int32 { return value + 1; }
    async fn probe() -> int32 {
        const bytes = b"ABC";
        const held = prepare(bytes);
        const step = match (await increment(1)) {
            TaskOutcome.Ready(v) => v,
            TaskOutcome.Cancelled() => -1,
            TaskOutcome.Failed() => -2,
        };
        AssertEq(held, held);
        return step;
    }
    async fn main() {
        const outcome = await probe();
        Io.Println(match (outcome) {
            TaskOutcome.Ready(v) => v,
            TaskOutcome.Cancelled() => -1,
            TaskOutcome.Failed() => -2,
        });
    }
"#;

const SYNCHRONOUS: &str = r#"
    fn forward(value: any) -> any { return value; }
    fn increment(value: int32) -> int32 { return value + 1; }
    fn probe() -> int32 {
        const bytes = b"ABC";
        const held = prepare(bytes);
        const step = increment(1);
        AssertEq(held, held);
        return step;
    }
    fn main() { Io.Println(probe()); }
"#;

#[test]
fn synchronous_erasure_and_exact_generic_forwarding_cannot_enter_async() {
    for producer in [
        "fn prepare(b: byte[]) -> any { return b.View().Sub(1, 2); }",
        "fn raw(b: byte[]) -> any { return b.View().Sub(1, 2) as any; }
         fn prepare(b: byte[]) -> any { return forward(raw(b)); }",
    ] {
        let source = format!("{producer}\n{NEGATIVE}");
        let errors = checked(&source).expect_err("the exact erased view must not enter async code");
        assert_eq!(errors.len(), 1, "{errors:?}");
        let d = &errors[0];
        assert_eq!(d.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
        let file = d.file.as_ref().unwrap();
        let span = d.span.unwrap();
        assert_eq!(&file.text[span.start as usize..span.end as usize], "prepare(bytes)");
        // The same opaque value can be observed synchronously without any
        // unchecked cast back to the concrete raw view.
        output(&format!("{producer}\n{SYNCHRONOUS}"), "2\n");
    }
}

#[test]
fn exact_immutable_any_return_does_not_hide_raw_views_from_async() {
    for producer in [
        "fn prepare(b: byte[]) -> any {
             const opaque: any = b.View().Sub(1, 2) as any;
             return opaque;
         }",
        "fn raw(b: byte[]) -> any {
             const inner: any = b.View().Sub(1, 2) as any;
             return inner;
         }
         fn prepare(b: byte[]) -> any { return forward(raw(b)); }",
    ] {
        let source = format!("{producer}\n{NEGATIVE}");
        let errors = checked(&source).expect_err("the immutable alias cannot hide a raw view");
        assert_eq!(errors.len(), 1, "{errors:?}");
        let d = &errors[0];
        assert_eq!(d.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
        let file = d.file.as_ref().unwrap();
        let span = d.span.unwrap();
        assert_eq!(&file.text[span.start as usize..span.end as usize], "prepare(bytes)");

        output(&format!("{producer}\n{SYNCHRONOUS}"), "2\n");
    }

    for producer in [
        "fn prepare(b: byte[]) -> any {
             const copied: any = b.Slice(1, 2) as any;
             return copied;
         }",
        "fn prepare(b: byte[]) -> any {
             const scalar: any = forward(b.View().Sub(1, 2).Get(0));
             return scalar;
         }",
    ] {
        output(&format!("{producer}\n{NEGATIVE}"), "2\n");
    }
}

#[test]
fn copied_bytes_and_unrelated_erased_scalars_still_cross_an_ordinary_await() {
    output(
        r#"
        fn pick<T>(value: T) -> T { return value; }
        fn forward(value: any) -> any { return value; }
        fn copy(b: byte[]) -> byte[] { return b.Slice(1, 2); }
        fn score(b: byte[]) -> int32 { return b.View().Sub(1, 2).Get(0); }
        async fn increment(value: int32) -> int32 { return value + 1; }
        async fn probe() -> int32 {
            const bytes = b"ABC";
            const snapshot = copy(bytes);
            const opaque = forward(score(bytes));
            const expected: any = 66 as int32;
            const scalar = pick(snapshot.Get(0));
            const step = match (await increment(1)) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => -1,
                TaskOutcome.Failed() => -2,
            };
            AssertEq(opaque, expected);
            return scalar + step;
        }
        async fn main() {
            const outcome = await probe();
            Io.Println(match (outcome) {
                TaskOutcome.Ready(v) => v,
                TaskOutcome.Cancelled() => -1,
                TaskOutcome.Failed() => -2,
            });
        }
        "#,
        "68\n",
    );
}
