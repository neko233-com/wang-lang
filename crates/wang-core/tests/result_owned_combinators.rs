//! Owned Result combinator checker rejections and VM execution contract.
use wang_core::driver::build_sources;
use wang_core::{BufferHost, Vm};

fn check(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn owned_result_combinators_run_on_vm() {
    let source = r#"
fn len(text: string) -> int32 { return text.Len(); }
fn shout(e: string) -> string { return e + "!"; }
fn half(n: int32) -> Result<int32, string> {
    if (n < 0) { return Result.Error("negative"); }
    return Result.Ok(n / 2);
}
fn recover(e: string) -> Result<int32, int32> { return Result.Ok(e.Len() + 10); }
fn main() {
    const ok: Result<string, int32> = Result.Ok("hello");
    const bad: Result<string, int32> = Result.Error(4);
    AssertEq(Result.UnwrapOr(Result.Map(ok, len), -1), 5);
    AssertEq(Result.ErrorOr(Result.Map(bad, len), -1), 4);
    const text_err_input: Result<int32, string> = Result.Error("x");
    const mapped = Result.MapErr(text_err_input, shout);
    AssertEq(Result.ErrorOr(mapped, "none"), "x!");

    const text_ok: Result<int32, string> = Result.Ok(8);
    const text_bad: Result<int32, string> = Result.Error("oops");
    AssertEq(Result.UnwrapOr(Result.AndThen(text_ok, half), 0), 4);
    const failed = Result.AndThen(text_bad, half);
    Assert(Result.IsErr(failed));
    AssertEq(Result.ErrorOr(failed, "none"), "oops");
    AssertEq(Result.UnwrapOr(Result.OrElse(text_ok, recover), 0), 8);
    const recovered = Result.OrElse(text_bad, recover);
    AssertEq(Result.UnwrapOr(recovered, 0), 14);
}
"#;
    let checked = check(source).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn invalid_owned_result_combinators_are_rejected_at_check_time() {
    let cases = [
        (
            "fn f(v: int32) -> int32 { return v; } fn main() { const r: Result<string, int32> = Result.Ok(\"x\"); const x = Result.Map(r, f); }",
            "callback must take one `string` value",
        ),
        (
            "fn f(v: string) -> int32 { return v.Len(); } fn main() { const r: Result<string, int32> = Result.Ok(\"x\"); const x = Result.AndThen(r, f); }",
            "callback must return a Result",
        ),
        (
            "fn f(v: string) -> List<int32> { return List.New(); } fn main() { const r: Result<string, int32> = Result.Ok(\"x\"); const x = Result.Map(r, f); }",
            "callback returns unsupported Result payload",
        ),
        (
            "fn f(v: int32) -> string { return \"x\"; } fn main() { const r: Result<int32, string> = Result.Ok(1); const x = Result.Map(r, f); }",
            "callback returns unsupported Result payload",
        ),
        (
            "fn f(v: int32) -> string { return \"x\"; } fn main() { const r: Result<string, int32> = Result.Error(1); const x = Result.MapErr(r, f); }",
            "callback returns unsupported Result payload",
        ),
        (
            "fn f(v: int32) -> Result<int32, int32> { return Result.Ok(v); } fn main() { const r: Result<int32, string> = Result.Ok(1); const x = Result.AndThen(r, f); }",
            "must preserve the input Error payload type",
        ),
        (
            "fn f(v: string) -> Result<int64, string> { return Result.Ok(1); } fn main() { const r: Result<int32, string> = Result.Error(\"e\"); const x = Result.OrElse(r, f); }",
            "must preserve the input Ok payload type",
        ),
        (
            "fn f() -> Result<int32, int32> { return Result.Ok(1); } fn main() { const r: Result<int32, string> = Result.Error(\"e\"); const x = Result.OrElse(r, f); }",
            "callback must take one `string` value",
        ),
        (
            "fn main() { const r: Result<int32, int32> = Result.Ok(1); const x = Result.Map(r, 1); }",
            "named function reference",
        ),
        (
            "fn main() { const x = Result.IsOk(5); }",
            "Result",
        ),
    ];
    for (source, expected) in cases {
        let Err(errors) = check(source) else {
            panic!("expected rejection: {source}");
        };
        assert!(
            errors.iter().any(|error| error.message.contains(expected)),
            "{source}: {errors:?}"
        );
    }
}
