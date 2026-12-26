//! Owned Option/Result class fields and module globals: VM execution and boundaries.
use wang_core::driver::build_sources;
use wang_core::{BufferHost, Diagnostic, Vm};

fn check(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn owned_fields_and_globals_run_on_vm() {
    let source = include_str!("../../../tests/OwnedStorageFieldsGlobals.test.wang");
    let checked = check(source).unwrap();
    let mut vm = Vm::new(BufferHost::default());
    vm.load(checked, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "owned fields and globals passed\n");
}

#[test]
fn owned_storage_closes_reflection_hot_and_container_boundaries() {
    let cases = [
        ("var g: Option<string>;\nfn main() {}", "E_GLOBAL_INIT_REQUIRED"),
        ("var g: Result<string, int32>;\nfn main() {}", "E_GLOBAL_INIT_REQUIRED"),
        ("hot var g: Option<string> = Option.Some(\"g\");\nfn main() {}", "E_OPTION_CONTEXT"),
        ("hot var g: Result<string, int32> = Result.Ok(\"g\");\nfn main() {}", "E_RESULT_CONTEXT"),
        (
            "class Box { item: Option<string>; }\nfn main() { let x = Reflect.New(\"Box\"); }",
            "E_REFLECT_INIT_REQUIRED",
        ),
        (
            "class Box { item: Option<string>; }\nfn main() { let x = new Box { item: Option.Some(\"a\") }; Reflect.FieldSet(x, \"item\", Option.Some(\"b\")); }",
            "E_REFLECT_FIELD_WRITE",
        ),
        (
            "struct Box { item: Option<string>; }\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: List<Option<int32>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Array<Option<string>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Set<Option<int32>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Set<List<Option<string>>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Set<Option<string>>) { xs.Values(); }\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Queue<Option<int32>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Map<Result<string, int32>, int32>) {}\nfn main() {}",
            "E_RESULT_CONTEXT",
        ),
        (
            "fn f(xs: Map<string, Option<int32>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Map<string, List<Option<string>>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: Map<string, Option<string>>) { xs.Values(); }\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: List<List<Option<string>>>) {}\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: List<Option<string>>, x: Option<string>) { xs.Contains(x); }\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: List<Option<string>>) { xs.Where(xs); }\nfn main() {}",
            "E_OPTION_CONTEXT",
        ),
        (
            "fn f(xs: List<Result<string, int32>>) { xs.IndexOf(Result.Ok(\"a\")); }\nfn main() {}",
            "E_RESULT_CONTEXT",
        ),
    ];
    for (source, expected) in cases {
        let Err(errors) = check(source) else {
            panic!("expected rejection: {source}");
        };
        assert!(
            errors.iter().any(|error| error.code.as_deref() == Some(expected)),
            "{source}: {errors:?}"
        );
    }
    check("fn seed() -> Option<string> { return Option.Some(\"g\"); }\nvar g: Option<string> = seed();\nfn main() {}").unwrap();
    check("fn f(xs: List<Option<string>>, ys: List<Result<string, int32>>, q: Queue<Result<string, int32>>, m: Map<string, Option<bytes>>, s: Set<Option<string>>) {}\nfn main() {}").unwrap();
}
