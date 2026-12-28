//! Float32 list/read-only query lowering parity on VM.
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};
const SOURCE: &str = include_str!("../../../tests/Float32ListContainers.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}
#[test]
fn float32_list_containers_run_on_vm() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "float32 list containers passed\n");
}
#[test]
fn float32_list_queries_keep_exact_element_type() {
    let source = "fn main() { const xs: List<float32> = [1.5]; const v: float32 = xs.Last(); Assert(v == 1.5); }";
    let project = check(source).unwrap();
    assert_eq!(project.types.iter().filter(|ty| **ty == wang_core::Type::Float(wang_core::types::FloatTy::F32)).count() > 0, true);
}
