//! Empty queries across Map/Set/Queue and read-only views.
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};
const SOURCE: &str = include_str!("../../../tests/CollectionIsEmpty.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}
#[test]
fn collection_empty_checks_execute_on_vm() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "collection empty checks passed\n");
}
#[test]
fn empty_checks_reject_wrong_arguments() {
    for source in [
        "fn main() { const m: Map<string,int> = Map.New(); m.IsEmpty(1); }",
        "fn main() { const s: Set<int> = Set.New(); s.IsEmpty(1); }",
        "fn main() { const q: Queue<int> = Queue.New(); q.IsEmpty(1); }",
    ] {
        let errors = check(source).expect_err("unknown/extra argument must be rejected");
        assert!(errors.iter().any(|e| e.message.contains("expects 0 argument")), "{source}: {errors:?}");
    }
}
