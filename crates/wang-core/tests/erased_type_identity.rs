use wang_core::driver::build_sources;

const PREFIX: &str = r#"
import "left.wang" as Left;
import "right.wang" as Right;
fn main() {}
"#;
const PACKET: &str = "pub class Packet { score: int32; }";

#[test]
fn checked_recovery_never_treats_an_outer_tag_as_contained_type_identity() {
    for source in [
        "fn restore(value: any) -> [Left.Packet] { return value as [Left.Packet]; }",
        "fn restore(value: any) -> List<Left.Packet> { return value as List<Left.Packet>; }",
        "fn restore(value: any) -> Map<string,Right.Packet> { return value as Map<string,Right.Packet>; }",
        "fn restore(value: any) -> Queue<List<Left.Packet>> { return value as Queue<List<Left.Packet>>; }",
        "fn restore(value: any) -> Arc<Left.Packet> { return value as Arc<Left.Packet>; }",
        "fn restore(value: Arc<any>) -> Arc<Right.Packet> { return value; }",
        "fn restore(value: [any]) -> ReadOnlyList<Left.Packet> { return value; }",
        "fn restore<T>(value: T) -> Right.Packet { return value; }",
    ] {
        // Admission only: no recovery attempt, callable target, or unsafe
        // dynamic value is ever constructed or run.
        let text = format!("// 中文\n{PREFIX}\n{source}");
        let errors = build_sources("main.wang", &[
            ("main.wang".into(), text.clone()), ("left.wang".into(), PACKET.into()),
            ("right.wang".into(), PACKET.into()),
        ]).unwrap_err();
        let [issue] = errors.as_slice() else { panic!("{source}: {errors:?}") };
        assert_eq!(issue.code.as_deref(), Some("E_ERASED_TYPE_IDENTITY"), "{source}: {errors:?}");
        let span = issue.span.unwrap();
        assert_eq!(&text[span.start as usize..span.end as usize], "value");
    }

    let text = format!(r#"{PREFIX}
fn nominal(value: any) -> Left.Packet {{ return value as Left.Packet; }}
fn copy(value: any) -> byte[] {{ return value as byte[]; }}
fn number(value: any) -> int32 {{ return value as int32; }}
fn scalars(value: any) -> List<int> {{ return value as List<int>; }}
fn still_typed(value: [Left.Packet]) -> ReadOnlyList<Left.Packet> {{ return value; }}
fn still_owned(value: Arc<Right.Packet>) -> Arc<Right.Packet> {{ return value; }}
"#);
    build_sources("main.wang", &[
        ("main.wang".into(), text), ("left.wang".into(), PACKET.into()),
        ("right.wang".into(), PACKET.into()),
    ]).unwrap();
}

#[test]
fn earlier_channel_and_async_view_rejections_keep_their_specific_diagnostics() {
    for (source, code) in [
        ("fn restore(value: any) -> [Channel<bool>] { return value as [Channel<bool>]; }",
         "E_CHANNEL_ERASURE"),
        ("class View { data: memview; } async fn read(input: any) { const stored = input as List<View>; }",
         "E_VIEW_ASYNC"),
    ] {
        let errors = build_sources("main.wang", &[
            ("main.wang".into(), format!("{source}\nfn main() {{}}")),
        ]).unwrap_err();
        let [issue] = errors.as_slice() else { panic!("{source}: {errors:?}") };
        assert_eq!(issue.code.as_deref(), Some(code), "{errors:?}");
    }
}
