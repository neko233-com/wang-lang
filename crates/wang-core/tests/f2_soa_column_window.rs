use std::{rc::Rc, sync::Arc};
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

#[test]
fn window_is_an_eight_byte_value_and_existing_view_shares_the_same_payload() {
    let source = r#"
import Soa;
import Binary;
const raw = Bytes.New(60);
fn make() -> memview {
    const layout = Soa.int32_layout(5, 3);
    const window = Soa.int32_column_window(layout, raw.Len(), 1, 2, 3);
    return raw.View().Sub(window.start_byte, window.end_byte);
}
const view: memview = make();
fn main() {
    view.Set(0, 41);
    AssertEq(Binary.read_signed_le(raw, 28, 4), 41);
    AssertEq(Binary.read_signed_le(raw, 24, 4), 0);
    AssertEq(Binary.read_signed_le(raw, 40, 4), 0);
}
"#;
    let program = checked(source);
    let shape_key = &program
        .structs
        .values()
        .find(|def| def.name == "Int32ColumnWindow")
        .unwrap()
        .key;
    let shape = program.value_layout(shape_key).unwrap();
    assert_eq!((shape.size, shape.align), (8, 4));
    let fields: Vec<_> = shape
        .fields
        .iter()
        .map(|f| (&*f.name, f.offset, f.size))
        .collect();
    assert_eq!(fields, [("start_byte", 0, 4), ("end_byte", 4, 4)]);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    let (Value::Bytes(raw), Value::MemView(view)) =
        (&vm.globals()["m0::raw"], &vm.globals()["m0::view"])
    else {
        panic!("expected a backing buffer and its view");
    };
    assert!(Rc::ptr_eq(raw, &view.data));
    assert_eq!(raw.borrow().len(), 60);
    assert_eq!((view.offset, view.len), (28, 12));
    assert_eq!(vm.run().unwrap(), 0);
}

#[test]
fn invalid_shapes_or_ranges_fail_instead_of_returning_empty_offsets() {
    let good = "Soa.int32_table(5, 2)";
    for (table, range) in [
        (good, "0, 4, 2"),
        (good, "2, 0, 0"),
        (good, "0, -1, 0"),
        (good, "0, 0, -1"),
        (good, "0, 0, 2147483647"),
        (
            "new Soa.Int32Table { rows: 5, columns: 2, data: Bytes.New(39) }",
            "0, 0, 0",
        ),
        (
            "new Soa.Int32Table { rows: 536870911, columns: 2, data: Bytes.New(0) }",
            "0, 0, 0",
        ),
    ] {
        let source = format!(
            "import Soa; fn main() {{              const table = {table};              const window = table.column_window({range});              Io.Println(window.end_byte);              }}"
        );
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked(&source), false).unwrap();
        let errors = vm.run().expect_err(&source);
        assert!(
            errors[0].message.contains("soa: invalid column window"),
            "{errors:?}"
        );
        assert!(vm.host().take_out().is_empty(), "{source}");
    }
}
