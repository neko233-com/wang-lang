use wang_core::driver::build_sources;

fn errors(source: &str) -> Vec<wang_core::Diagnostic> {
    let files = vec![("main.wang".to_string(), format!("{source}\nfn main() {{}}"))];
    build_sources("main.wang", &files).expect_err("invalid @WangSymbol must fail check")
}

#[test]
fn ordinary_check_enforces_wang_symbol_shape() {
    for (source, expected) in [
        ("@WangSymbol(id = \"private\") fn hidden() {}", "public top-level"),
        ("@WangSymbol(2) pub fn bad() {}", "single named ASCII"),
        ("@WangSymbol(id = \"a\") @WangSymbol(id = \"b\") pub fn dup() {}", "duplicate @WangSymbol"),
        (
            "pub class Room { @WangSymbol(id = \"field\") value: int; }",
            "requires its class owner to also declare @WangSymbol",
        ),
        (
            "class hidden { @WangSymbol(id = \"field\") value: int; }",
            "requires a public top-level owner",
        ),
        (
            "@WangSymbol(id = \"same\") enum hidden { @WangSymbol(id = \"field\") A = 1 }",
            "requires a public top-level owner",
        ),
        (
            "@WangSymbol(id = \"e\") pub enum E { @WangSymbol(2) A = 1 }",
            "single named ASCII",
        ),
        (
            "@WangSymbol(id = \"e\") pub enum E { @WangSymbol(id = \"a\") @WangSymbol(id = \"b\") A = 1 }",
            "duplicate @WangSymbol",
        ),
        (
            "@WangSymbol(id = \"room\") pub class Room { @WangSymbol(id = \"hidden\") fn touch() {} }",
            "requires a public member",
        ),
        (
            "@WangSymbol(id = \"api\") interface api { @WangSymbol(id = \"read\") fn Read() -> int; }",
            "requires a public top-level owner",
        ),
    ] {
        let diagnostics = errors(source);
        assert!(
            diagnostics.iter().any(|d| d.code.as_deref() == Some("E_STABLE_SYMBOL")
                && d.message.contains(expected)),
            "{source}: {diagnostics:?}"
        );
    }
    let valid = vec![(
        "main.wang".to_string(),
        r#"@WangSymbol(id = "entrypoint") pub fn run() {}
@WangSymbol(id = "room") pub class Room {
    @WangSymbol(id = "field") value: int;
    @WangSymbol(id = "method") pub fn touch() {}
    fn helper() {}
    @Unrelated pub fn unaffected() {}
}
@WangSymbol(id = "record") pub struct Pair {
    @WangSymbol(id = "left") left: int;
}
@WangSymbol(id = "api") pub interface Api {
    @WangSymbol(id = "read") fn Read() -> int;
}
@WangSymbol(id = "state") pub enum State {
    @WangSymbol(id = "ready") Ready = 1,
    @WangSymbol(id = "done") Done = 2,
    Idle = 0,
}
fn main() {}"#
            .to_string(),
    )];
    build_sources("main.wang", &valid).expect("valid @WangSymbol shape passes check");
}
