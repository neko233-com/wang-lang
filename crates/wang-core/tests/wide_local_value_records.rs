//! Logical wide local layout, independent from the small fixed call carrier.
use wang_core::{driver::build_sources, BufferHost, Vm};
const SOURCE: &str = include_str!("../../../tests/WideLocalValueRecords.test.wang");
#[test]
fn wide_local_layout_and_value_copy_execute() {
    let project = build_sources("Main.wang", &[("Main.wang".into(), SOURCE.into())]).unwrap();
    for (name, count) in [("FiveFields", 5), ("SixFields", 6), ("SevenFields", 7), ("EightFields", 8)] {
        let layout = project.value_layout(&format!("m0::{name}")).unwrap();
        assert!(layout.is_local_wide());
        assert!(!layout.is_pod()); // never the existing small register/ABI authority
        assert_eq!(layout.size, count * 4);
        assert_eq!(layout.align, 4);
        for (i, field) in layout.fields.iter().enumerate() {
            assert_eq!(field.offset, i as u32 * 4);
            assert_eq!((field.size, field.align), (4, 4));
        }
    }
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "wide local value records passed\n");
}
#[test]
fn wide_local_rejects_exports_calls_storage_async_and_nested_carriers() {
    let declaration = "struct Wide { a:int32; b:int32; c:int32; d:int32; e:int32; }";
    let make = "new Wide {a:1,b:2,c:3,d:4,e:5}";
    for case in [
        format!("pub {declaration} fn main() {{}}"),
        format!("{declaration} fn ConsumeWide(x:Wide) {{}} fn main() {{}}"),
        format!("{declaration} fn ret()->Wide {{ return {make}; }} fn main() {{}}"),
        format!("{declaration} var globalSlot:Wide = {make}; fn main() {{}}"),
        format!("{declaration} class Box {{ item:Wide; }} fn main() {{}}"),
        format!("{declaration} struct Nested {{ item:Wide; }} fn main() {{}}"),
        format!("{declaration} struct ArrayHolder {{ item:[Wide;1]; }} fn main() {{}}"),
        format!("{declaration} async fn hold() {{ const local = {make}; }} fn main() {{}}"),
        format!("{declaration} fn main() {{ const local = [{make}]; }}"),
        "struct Bad { a:int32; b:int32; c:int32; d:int32; e:int64; } fn main() {}".to_owned(),
        "struct Bad<T> { a:T; b:T; c:T; d:T; e:T; } fn main() {}".to_owned(),
    ] {
        assert!(build_sources("Main.wang", &[("Main.wang".into(), case.clone())]).is_err(), "{case}");
    }
    let imported = format!("import \"Lib.wang\" as lib; fn main() {{ const local = new lib.Wide {{a:1,b:2,c:3,d:4,e:5}}; }}");
    assert!(build_sources("Main.wang", &[("Main.wang".into(), imported), ("Lib.wang".into(), declaration.into())]).is_err());
}
