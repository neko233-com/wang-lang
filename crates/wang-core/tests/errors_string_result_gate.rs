//! `Result<string, int32>` / `Result<byte[], int32>` owned payload gate:
//! the boxed carrier is admitted in checked local/parameter/return positions.

use wang_core::driver::build_sources;

#[test]
fn owned_payload_results_are_admitted_at_check_time() {
    let source = r#"
fn fail() -> Result<string, int32> { return Result.Error(1); }
fn main() {
    const r = fail();
    Assert(Result.IsErr(r));
    const ok: Result<string, int32> = Result.Ok("text");
    AssertEq(Result.UnwrapOr(ok, "fallback"), "text");
    const buf: Result<byte[], int32> = Result.Error(2);
    AssertEq(Result.ErrorOr(buf, -1), 2);
}
"#;
    build_sources("main.wang", &[("main.wang".into(), source.into())])
        .expect("owned string/bytes Result payloads must be admitted");
}
