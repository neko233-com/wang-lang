//! Scalar list mutation and float32 compound assignment VM contract.
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

const SOURCE: &str = include_str!("../../../tests/ListMutations.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn list_mutation_fixture_runs_on_vm() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "list mutations passed\n");
}

#[test]
fn list_mutation_arguments_are_checked() {
    for source in [
        "fn main() { const xs: List<int32> = [1]; xs.Swap(0); }",
        "fn main() { const xs: List<float32> = [1.0]; xs.Fill(\"bad\"); }",
        "fn main() { const xs: List<bool> = [true]; const n = xs.RemoveValue(1); }",
    ] {
        let errors = check(source).expect_err("invalid list mutation argument must be rejected");
        assert!(!errors.is_empty(), "{source}: {errors:?}");
    }
}
