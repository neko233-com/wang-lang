//! Explicit `Array<T>` and `[T]` spellings share dynamic array semantics.
use wang_core::{
    driver::build_sources, BufferHost, CheckedProject, Diagnostic, Type, Vm,
};
const SOURCE: &str = include_str!("../../../tests/ExplicitArrayTypes.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn explicit_and_bracket_arrays_check_and_run() {
    let project = check(SOURCE).unwrap();
    let main = &project.functions["m0::main"];
    assert_eq!(main.ret, Type::Void);
    let append = &project.functions["m0::append"];
    let owned = Type::Array(Box::new(Type::InlineSum(
        wang_core::types::InlineSum::Option(wang_core::types::SumPayload::OwnedStr),
    )));
    assert_eq!(append.params[0].1, owned);
    assert_eq!(append.ret, owned);
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "explicit arrays passed\n");
}

#[test]
fn explicit_array_rejects_unsupported_element_shapes() {
    for (source, code, message) in [
        ("fn main(){ const xs: Array<Option<int32>> = [Option.None()]; }", "E_OPTION_CONTEXT", "not supported"),
        ("fn main(){ const xs: [Option<int32>] = [Option.None()]; }", "E_OPTION_CONTEXT", "not supported"),
        ("class A{n:int32;} fn main(){ const xs: Array<Option<Rc<A>>> = []; }", "E_OPTION_CONTEXT", "strong reference"),
        ("struct V{v:int32;} fn main(){ const xs: Array<V> = []; }", "E_GENERIC_TYPE", "value struct"),
        ("fn main(){ const xs: Array<int32,int32> = []; }", "E_GENERIC_TYPE", "takes exactly one"),
        ("fn main(){ const xs: Array<void> = []; }", "E_VOID_VALUE", "void"),
        ("fn main(){ const xs: Array<int32x4> = []; }", "E_GENERIC_TYPE", "SIMD"),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(errors.iter().any(|error| error.message.contains(message)),
            "{source}: expected {message}, got {errors:?}");
        if code == "E_OPTION_CONTEXT" {
            assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)), "{source}: {errors:?}");
        }
    }
}
