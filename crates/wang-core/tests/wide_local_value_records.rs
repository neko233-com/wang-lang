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
fn wide_local_rejects_public_calls_storage_async_and_nested_carriers() {
    let declaration = "struct Wide { a:int32; b:int32; c:int32; d:int32; e:int32; }";
    let make = "new Wide {a:1,b:2,c:3,d:4,e:5}";
    for case in [
        format!("pub {declaration} fn main() {{}}"),
        format!("{declaration} fn ConsumeWide(x:Wide) {{}} fn main() {{}}"),
        format!("{declaration} pub fn ret()->Wide {{ return {make}; }} fn main() {{}}"),
        format!("{declaration} var globalSlot:Wide = {make}; fn main() {{}}"),
        format!("{declaration} class Box {{ item:Wide; }} fn main() {{}}"),
        format!("{declaration} struct Nested {{ item:Wide; }} fn main() {{}}"),
        format!("{declaration} struct ArrayHolder {{ item:[Wide;1]; }} fn main() {{}}"),
        format!("{declaration} async fn hold() {{ const local = {make}; }} fn main() {{}}"),
        format!("{declaration} fn main() {{ const local = [{make}]; }}"),
        "struct Bad { a:int64; b:int64; c:int64; d:int64; e:int64; } fn main() {}".to_owned(),
        "struct Bad<T> { a:T; b:T; c:T; d:T; e:T; } fn main() {}".to_owned(),
    ] {
        assert!(build_sources("Main.wang", &[("Main.wang".into(), case.clone())]).is_err(), "{case}");
    }
    let imported = format!("import \"Lib.wang\" as FixtureLib; fn main() {{ const local = new FixtureLib.Wide {{a:1,b:2,c:3,d:4,e:5}}; }}");
    assert!(build_sources("Main.wang", &[("Main.wang".into(), imported), ("Lib.wang".into(), declaration.into())]).is_err());
}

#[test]
fn aligned_wide_natural_layout_and_copy_execute() {
    let source = include_str!("../../../tests/WideAlignedValueRecords.test.wang");
    let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
    for (name,size,offsets) in [
        ("ThreeLong",24,vec![0,8,16]),
        ("AlignedHoles",32,vec![0,8,16,24]),
        ("AlignedTail",24,vec![0,8,12,16]),
    ] {
        let layout = project.value_layout(&format!("m0::{name}")).unwrap();
        assert!(layout.is_local_wide());
        assert!(!layout.is_pod());
        assert_eq!((layout.size,layout.align),(size,8));
        assert_eq!(layout.fields.iter().map(|f|f.offset).collect::<Vec<_>>(),offsets);
    }
    let mut vm=Vm::new(BufferHost::default());
    vm.load(project,false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"aligned wide local value records passed\n");
}

#[test]
fn aligned_wide_does_not_enter_small_abi_or_escape() {
    let decl="struct Aligned { head:int32; wide:int64; tail:int32; }";
    let make="new Aligned {head:1,wide:2,tail:3}";
    for case in [
        format!("pub {decl} fn main() {{}}"),
        format!("{decl} fn Consume(x:Aligned) {{}} fn main() {{}}"),
        format!("{decl} fn Return()->Aligned {{ return {make}; }} fn main() {{}}"),
        format!("{decl} var globalSlot:Aligned={make}; fn main() {{}}"),
        format!("{decl} class Box {{ item:Aligned; }} fn main() {{}}"),
        format!("{decl} struct Nested {{ item:Aligned; }} fn main() {{}}"),
        format!("{decl} struct ArrayHolder {{ item:[Aligned;1]; }} fn main() {{}}"),
        format!("{decl} async fn Hold() {{ const local={make}; }} fn main() {{}}"),
        format!("{decl} fn main() {{ const items=[{make}]; }}"),
        "struct TooLarge { a:int64; b:int64; c:int64; d:int64; e:int32; } fn main() {}".to_owned(),
        "struct MixedOwner { a:int64; b:int64; c:Arc<int64>; } fn main() {}".to_owned(),
    ] {
        assert!(build_sources("Main.wang",&[("Main.wang".into(),case.clone())]).is_err(),"{case}");
    }
}
