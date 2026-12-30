//! Exact nominal equality and all-payload enum exhaustiveness boundaries.
use wang_core::{driver::build_sources, BufferHost, Vm};
const MAIN: &str = include_str!("../../../tests/NamedPayloadEquality.test.wang");

#[test]
fn nominal_payload_equality_and_all_payload_matches_execute() {
    let project = build_sources("Main.wang", &[("Main.wang".into(), MAIN.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "named payload equality passed\n");
}

#[test]
fn exact_nominal_identity_and_all_payload_exhaustiveness_are_checked() {
    let declaration = "pub enum Shape { Circle(float32), Rectangle(int32) }";
    let check = |main: &str| build_sources("Main.wang", &[("Main.wang".into(), main.into()), ("West.wang".into(), declaration.into()), ("East.wang".into(), declaration.into())]);
    let aliases = "import \"West.wang\" as West; import \"West.wang\" as Same; fn main() { Assert(West.Shape.Rectangle(7)==Same.Shape.Rectangle(7)); }";
    let mut vm = Vm::new(BufferHost::new()); vm.load(check(aliases).unwrap(), false).unwrap(); assert_eq!(vm.run().unwrap(), 0);
    for text in [
        "import \"West.wang\" as West; import \"East.wang\" as East; fn main() { const different = West.Shape.Rectangle(7)==East.Shape.Rectangle(7); }",
        "import \"West.wang\" as West; fn main() { const invalid = West.Shape.Rectangle(7)==7; }",
        "import \"West.wang\" as West; fn main() { const invalid = West.Shape.Rectangle(7)<West.Shape.Rectangle(8); }",
    ] {
        assert!(check(text).is_err(), "{text}");
    }
    for text in [
        "enum Shape { Circle(float32), Rectangle(int32) } fn score(s:Shape)->int32 { return match(s) { Shape.Circle(_) => 1 }; }",
        "enum Shape { Circle(float32), Rectangle(int32) } fn score(s:Shape)->int32 { return match(s) { Shape.Circle(r) if(r>0.0) => 1, Shape.Rectangle(n) => n }; }",
    ] {
        let errors = build_sources("Main.wang", &[("Main.wang".into(),text.into())]).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("Shape.")), "{errors:?}");
    }
}
