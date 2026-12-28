//! Owned List/Array/Map/Set views convert to ReadOnly* contracts without losing ownership checks.
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};
const SOURCE: &str = include_str!("../../../tests/OwnedReadOnlyViews.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn owned_readonly_views_execute_on_vm() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "owned readonly views passed\n");
}

#[test]
fn owned_readonly_views_reject_mutation_and_element_mismatch() {
    for (source, message) in [
        ("fn f(xs: ReadOnlyList<Option<string>>) { xs.Push(Option.None()); }\nfn main() {}", "mutates a `ReadOnlyList`"),
        ("fn f(m: ReadOnlyMap<string, Option<string>>) { m.Set(\"a\", Option.None()); }\nfn main() {}", "mutates a `ReadOnlyMap`"),
        ("fn f(s: ReadOnlySet<Option<string>>) { s.Add(Option.None()); }\nfn main() {}", "mutates a `ReadOnlySet`"),
        ("fn main() { const xs: Array<Option<string>> = [Option.None()]; const ys: ReadOnlyList<Option<bytes>> = xs; }", "implicit conversion"),
        ("fn main() { const xs: Array<Option<string>> = [Option.None()]; const ys: ReadOnlyList<Option<string>> = xs; ys[0] = Option.Some(\"x\"); }", "can be indexed"),
        ("fn main() { const xs: Array<Option<string>> = [Option.None()]; const ys: List<Option<string>> = xs; }", "mismatch"),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(errors.iter().any(|error| error.message.contains(message)), "{source}: {errors:?}");
    }
}
