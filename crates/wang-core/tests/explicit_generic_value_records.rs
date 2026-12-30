//! Exact qualified POD arguments select existing inferred generic layouts.
use std::{collections::HashSet, sync::Arc};
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Type, Vm};

const MAIN: &str = include_str!("../../../tests/fixtures/explicit-generic-value-record/Main.wang");
const WEST: &str = include_str!("../../../tests/fixtures/explicit-generic-value-record/West.wang");
const EAST: &str = include_str!("../../../tests/fixtures/explicit-generic-value-record/East.wang");
fn check(main: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("Main.wang", &[("Main.wang".into(), main.into()), ("West.wang".into(), WEST.into()), ("East.wang".into(), EAST.into())])
}

#[test]
fn explicit_and_inferred_pod_arguments_share_exact_qualified_layouts() {
    let project = check(MAIN).unwrap();
    let west = project.modules[project.entry].aliases["West"];
    let east = project.modules[project.entry].aliases["East"];
    assert_ne!(west, east);
    let instances: Vec<_> = project.structs.values().filter(|d| d.is_value && d.generic_instance.is_some()).collect();
    assert_eq!(instances.len(), 3, "explicit/inferred annotations must reuse one instance per qualified type");
    let mut keys = HashSet::new();
    for (child, expected_size) in [(format!("m{west}::Leaf"), 12), (format!("m{east}::Leaf"), 12), (format!("m{}::LocalLeaf", project.entry), 8)] {
        let def = instances.iter().find(|d| d.generic_instance.as_ref().unwrap().concrete_types == [Type::Struct(child.clone())]).unwrap();
        assert!(keys.insert(def.key.clone()));
        assert!(!def.is_pub && def.type_params.is_empty());
        assert_eq!(def.fields[0].1, Type::Struct(child.clone()));
        let layout = project.value_layout(&def.key).unwrap();
        assert_eq!((layout.size, layout.align), (expected_size, 4));
        assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, expected_size - 4), (expected_size - 4, 4)]);
        assert_eq!(layout.fields[0].nested_layout_hash.as_deref(), Some(project.value_layout(&child).unwrap().fingerprint().as_str()));
    }
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "explicit qualified generic value records passed\n");
}

#[test]
fn rejects_same_name_other_module_private_class_general_and_oversized_arguments() {
    let shadow = "struct int32 { code:int32; } struct Envelope<T> { item:T; tag:int32; } fn main(){ const child = new int32 {code:1}; const v: Envelope<int32> = new Envelope {item:child,tag:1}; }";
    let errors = check(shadow).expect_err("primitive name must not assert a same-spelled nominal record");
    assert!(errors.iter().any(|e| e.code.as_deref() == Some("E_GENERIC_CLASS_ANNOTATION")), "{errors:?}");
    let prefix = "import \"West.wang\" as West; import \"East.wang\" as East; struct Envelope<T> { item:T; tag:int32; } ";
    for (body, code) in [
        ("const x = new East.Leaf { code:1, weight:1.0 }; const v = new Envelope<West.Leaf> { item:x, tag:1 };", "E_GENERIC_CLASS_ARGS"),
        ("const x = new East.Leaf { code:1, weight:1.0 }; const v: Envelope<West.Leaf> = new Envelope { item:x, tag:1 };", "E_GENERIC_CLASS_ANNOTATION"),
        ("const x = new West.Leaf { code:1, weight:1.0 }; const v = new Envelope<West.HiddenLeaf> { item:x, tag:1 };", "HiddenLeaf"),
        ("const x = new West.NotValue {code:1}; const v = new Envelope<West.NotValue> { item:x, tag:1 };", "E_GENERIC_CLASS_ARGS"),
        ("const x = new West.Leaf { code:1, weight:1.0 }; const v = new Envelope<List<int32>> { item:x, tag:1 };", "E_GENERIC_CLASS_ARGS"),
        ("const x = new West.WideLeaf { first:1, second:2 }; const v = new Envelope<West.WideLeaf> { item:x, tag:1 };", "E_VALUE_LAYOUT"),
    ] {
        let source = format!("{prefix} fn main() {{ {body} }}");
        let errors = check(&source).expect_err("expected rejection");
        assert!(errors.iter().any(|e| e.code.as_deref() == Some(code) || e.message.contains(code)), "{source}: {errors:?}");
    }
}
