//! Read-only sequence queries and scalar WBC query coverage.
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};
const SOURCE: &str = include_str!("../../../tests/ReadOnlyListQueries.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn readonly_list_queries_execute_on_vm() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "readonly list queries passed\n");
}

#[test]
fn readonly_list_mutations_remain_rejected() {
    for method in ["Push", "Add", "Pop", "Set", "Insert", "Remove", "RemoveAt", "Clear", "AddRange", "Fill", "Truncate", "Swap", "Reverse", "RemoveValue"] {
        let args = match method {
            "Push" | "Add" | "RemoveValue" => "1",
            "Set" | "Insert" | "Swap" => "0, 1",
            "AddRange" => "xs",
            "Fill" => "1",
            "Truncate" => "0",
            _ => "",
        };
        let source = format!(
            "fn f(xs: ReadOnlyList<int>) {{ xs.{method}({args}); }}\nfn main() {{}}"
        );
        let errors = check(&source).expect_err("mutation must be rejected");
        assert!(errors.iter().any(|error| error.message.contains("mutates a `ReadOnlyList`")
            || error.message.contains("has no method")), "{method}: {errors:?}");
    }
}
