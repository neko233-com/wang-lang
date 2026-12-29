//! Conditional ordinary Map contract: checked types and safe failure before mutation.
use wang_core::driver::build_sources;
#[test]
fn conditional_map_rejects_readonly_and_unsupported_elements() {
    let cases = [
        "fn f(m: ReadOnlyMap<string,int32>) { m.AddIfAbsent(\"a\", 1); } fn main() {}",
        "fn f(m: ReadOnlyMap<string,int32>) { m.ReplaceIfPresent(\"a\", 1); } fn main() {}",
        "fn f(m: ReadOnlyMap<string,int32>) { m.RemoveIfPresent(\"a\"); } fn main() {}",
        "fn f(m: ReadOnlyMap<string,int32>) { m.GetOrInsert(\"a\", 1); } fn main() {}",
        "fn main() { const m: Map<string, Option<string>> = Map.New(); m.AddIfAbsent(\"a\",Option.Some(\"v\")); }",
        "fn main() { const m: Map<float64,int32> = Map.New(); m.GetOrInsert(1.5, 1); }",
        "fn main() { const m: Map<string,int32> = Map.New(); m.GetOrInsert(\"a\", \"bad\"); }",
    ];
    for source in cases {
        let errors = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).expect_err(source);
        assert!(!errors.is_empty(), "{source}");
    }
}
