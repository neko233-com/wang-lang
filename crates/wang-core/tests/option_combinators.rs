//! Option 组合子检查期正反例与 VM 执行合同。
use wang_core::driver::build_sources;
use wang_core::{BufferHost, Vm};

fn check(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn option_combinators_run_on_vm() {
    let source = r#"
var calls: int32 = 0;
fn inc(value: int32) -> int32 { calls += 1; return value + 1; }
fn half(value: int32) -> Option<int32> {
    if (value % 2 == 0) { return Option.Some(value / 2); }
    return Option.None();
}
fn none_ok() -> Option<int32> { calls += 10; return Option.Some(77); }
fn is_even(value: int32) -> bool { calls += 1; return value % 2 == 0; }
fn main() {
    let a: Option<int32> = Option.Some(8);
    let b: Option<int32> = Option.None();
    Assert(Option.IsSome(a));
    Assert(!Option.IsNone(a));
    Assert(Option.IsNone(b));
    AssertEq(Option.UnwrapOr(a, 0), 8);
    AssertEq(Option.UnwrapOr(b, -1), -1);
    let mapped = Option.Map(a, inc);
    AssertEq(Option.UnwrapOr(mapped, 0), 9);
    AssertEq(calls, 1);
    let skipped = Option.Map(b, inc);
    Assert(Option.IsNone(skipped));
    AssertEq(calls, 1);
    let some_then = Option.AndThen(a, half);
    AssertEq(Option.UnwrapOr(some_then, 0), 4);
    let none_then = Option.AndThen(b, half);
    Assert(Option.IsNone(none_then));
    let keep = Option.OrElse(a, none_ok);
    AssertEq(Option.UnwrapOr(keep, 0), 8);
    AssertEq(calls, 1);
    let fill = Option.OrElse(b, none_ok);
    AssertEq(Option.UnwrapOr(fill, 0), 77);
    AssertEq(calls, 11);
    calls = 0;
    let kept = Option.Filter(a, is_even);
    AssertEq(Option.UnwrapOr(kept, 0), 8);
    AssertEq(calls, 1);
    let dropped = Option.Filter(Option.Some(7), is_even);
    Assert(Option.IsNone(dropped));
    let filtered_none: Option<int32> = Option.None();
    Assert(Option.IsNone(Option.Filter(filtered_none, is_even)));
}
"#;
    let checked = check(source).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn invalid_option_operands_and_callbacks_are_rejected_at_check_time() {
    let cases = [
        ("fn main() { let x = Option.IsSome(5); }", "Option"),
        ("fn main() { let x = Option.UnwrapOr(5, 0); }", "Option"),
        (
            "fn inc(v: int32) -> int32 { return v + 1; } fn main() { let x = Option.Map(5, inc); }",
            "Option",
        ),
        (
            "fn main() { let x = Option.Map(Option.Some(1), 2); }",
            "named function reference",
        ),
        (
            "fn inc(v: int32) -> int32 { return v + 1; } fn main() { let x = Option.OrElse(Option.Some(1), inc); }",
            "no arguments",
        ),
        (
            "fn inc(v: int32) -> int32 { return v + 1; } fn main() { let x = Option.AndThen(Option.Some(1), inc); }",
            "must return an Option",
        ),
        (
            "fn inc(v: int32) -> int32 { return v + 1; } fn main() { let x = Option.Filter(Option.Some(1), inc); }",
            "must return bool",
        ),
        (
            "fn flag() -> bool { return true; } fn main() { let x = Option.Filter(Option.Some(1), flag); }",
            "one payload value",
        ),
        (
            "fn other() -> Option<int32> { return Option.Some(1); } fn main() { let src: Option<int8> = Option.Some(1); let x = Option.OrElse(src, other); }",
            "input Option layout",
        ),
        (
            "fn f(v: string) -> int32 { return v.Len(); } fn main() { let o: Option<string> = Option.Some(\"x\"); let r = Option.AndThen(o, f); }",
            "callback must return an Option",
        ),
        (
            "fn f(v: int32) -> int32 { return v; } fn main() { let o: Option<string> = Option.Some(\"x\"); let r = Option.Map(o, f); }",
            "one payload value",
        ),
        (
            "fn f(v: string) -> Result<string, int32> { return Result.Ok(v); } fn main() { let o: Option<string> = Option.Some(\"x\"); let r = Option.Map(o, f); }",
            "callback returns unsupported Option payload",
        ),
        (
            "fn f() -> Option<int32> { return Option.Some(1); } fn main() { let o: Option<string> = Option.None(); let r = Option.OrElse(o, f); }",
            "input Option layout",
        ),
        (
            "fn f(v: string) -> bool { return v.Len() > 0; } fn main() { let o: int32 = 3; let r = Option.Filter(o, f); }",
            "expects an Option",
        ),
        (
            "fn main() { let o = Result.ToOption(5); }",
            "expects a Result operand",
        ),
        (
            "fn main() { let o: Option<string> = Option.Some(\"a\"); let r = Option.OkOr(o, \"bad\"); }",
            "at most one owned arm",
        ),
        (
            "fn main() { let o: Option<float64> = Option.Some(1.0); let r = Option.OkOr(o, 1); }",
            "requires supported scalar/string/bytes",
        ),
        (
            "fn main() { let r = Option.OkOr(5, 1); }",
            "expects an Option",
        ),
        (
            "fn main() { let x = Option.Unknown(1); }",
            "has no function",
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
