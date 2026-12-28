//! Static admission only; rejected inputs never construct a runtime value.
use wang_core::driver::build_sources;

const HELPER: &str = r#"
async fn step() -> int32 { return 1; }
async fn accept(value: any) -> int32 { return match (await step()) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2,
    }; }
async fn accept_array(value: [any]) -> int32 { return match (await step()) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2,
    }; }
async fn accept_packet(value: Packet) -> int32 { return match (await step()) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2,
    }; }
async fn unit(value: any) {}
fn identity(value: any) -> any { return value; }
fn erase(bytes: byte[]) -> any { return bytes.View(); }
class Observer {
    ready: bool;
    async fn Take(value: any) -> int32 { return match (await step()) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2,
    }; }
}
class Packet {
    data: any;
    readonly stamp: int32;
    async fn Hold() -> int32 { return match (await step()) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => -1,
        TaskOutcome.Failed() => -2,
    }; }
}
"#;

fn check(body: &str, position: Option<&str>) {
    let text = format!("{HELPER}\nfn main() {{ const b = b\"x\"; {body} }}");
    let files = [("main.wang".into(), text)];
    let checked = build_sources("main.wang", &files);
    let Some(position) = position else {
        checked.unwrap();
        return;
    };
    let errors = checked.unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert_eq!(error.code.as_deref(), Some("E_VIEW_ASYNC"), "{errors:?}");
    let span = error.span.unwrap();
    let file = error.file.as_ref().unwrap();
    assert_eq!(&file.text[span.start as usize..span.end as usize], position);
}

#[test]
fn resolved_async_calls_reject_direct_and_aliased_raw_operands_before_erasure() {
    for (body, position) in [
        ("const n = accept(b.View());", "b.View()"),
        ("const n = accept_array([0, b.View()]);", "[0, b.View()]"),
        ("const raw: any = b.View(); const alias: any = raw; const n = accept(alias);", "alias"),
        ("const source: any = erase(b); const n = accept(identity(source));", "identity(source)"),
        ("const o = new Observer { ready: true }; const n = o.Take(b.View() as any);", "b.View() as any"),
        ("wang func unit(b.View());", "b.View()"),
        ("const n = accept_packet(new Packet { stamp: -7, data: b.View() });",
            "new Packet { stamp: -7, data: b.View() }"),
        ("const n = new Packet { stamp: -7, data: b.View() }.Hold();",
            "new Packet { stamp: -7, data: b.View() }"),
    ] {
        check(body, Some(position));
    }

    let source = r#"
import "other.wang" as remote;
fn main() { const b = b"x"; const n = remote.Accept(b.View()); }
"#;
    let remote = "pub async fn Accept(input: any) -> int32 { return 1; }";
    let files = [("main.wang".into(), source.into()), ("other.wang".into(), remote.into())];
    let errors = build_sources("main.wang", &files).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some("E_VIEW_ASYNC"));
}

#[test]
fn direct_async_operands_keep_copies_shadowing_and_unknown_values() {
    for body in [
        "const stored: any = b.Slice(0, 1); const n = accept(identity(stored));",
        "const n = accept_array([0, b.Slice(0, 1)]);",
        "const n = accept_packet(new Packet { stamp: -7, data: b.Slice(0, 1) });",
        "const n = new Packet { stamp: -7, data: b.Slice(0, 1) }.Hold();",
        "const input: any = 42; const n = accept(input);",
        "const raw: any = b.View(); { const raw: any = b.Slice(0, 1); const n = accept(raw); }",
        "const items: [any] = [b.View()]; items.Set(0, b.Slice(0, 1)); const n = accept_array(items);",
        "const stored: any = b.View(); const result = identity(stored);",
    ] {
        check(body, None);
    }
}
