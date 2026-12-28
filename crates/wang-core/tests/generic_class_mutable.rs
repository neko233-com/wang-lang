//! Mutable scalar fields in inferred generic class layouts.
use wang_core::{
    driver::build_sources, types::IntTy, BufferHost,
    CheckedProject, Diagnostic, Type, Vm,
};
const SOURCE: &str = include_str!("../../../tests/GenericMutableFields.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}
#[test]
fn mutable_generic_fields_layout_and_type_boundaries() {
    let project = check(SOURCE).unwrap();
    let cells = project.structs.values()
        .filter(|def| def.generic_instance.as_ref().is_some_and(|origin| origin.template == "m0::Cell"))
        .collect::<Vec<_>>();
    assert_eq!(cells.len(), 2);
    for def in &cells {
        let origin = def.generic_instance.as_ref().unwrap();
        assert_eq!(origin.concrete_types.len(), 1);
        assert_eq!(def.fields[0].1, origin.concrete_types[0]);
        assert_eq!(def.fields[1].1, Type::Int(IntTy::I32));
        assert!(def.readonly_fields.is_empty());
    }
    for (source, code) in [
        ("class Cell<T> { value:T; } fn main(){ const c = new Cell { value:1 }; c.value = \"x\"; }", None),
        ("class Fixed<T> { readonly value:T; } fn main(){ const c = new Fixed { value:1 }; c.value = 2; }", None),
        ("class Cell<T> { value:T; } fn main(){ const c = new Cell { value:1 }; c.value = [1]; }", None),
    ] {
        let errors = check(source).unwrap_err();
        assert!(!errors.is_empty(), "{source}");
        if let Some(code) = code {
            assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)), "{source}: {errors:?}");
        }
    }
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project.clone(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "generic mutable fields passed\n");
}
