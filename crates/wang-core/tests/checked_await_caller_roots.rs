#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use wang_core::{driver::build_sources, BufferHost, Value, Vm};

const SOURCE: &str = r#"
class Packet { data: any; }
class Parcel { nested: any; }

fn deadline() -> Task { return Task.AfterMs(15); }
fn retire(t: Task) -> bool { return t.Join(); }
fn make_packet(bytes: byte[], raw: bool) -> Parcel {
    Io.Println("prefix");
    const packet = new Packet { data: 0 };
    const parcel = new Parcel { nested: packet };
    if (raw) {
        packet.data = bytes.View().Sub(1, 2);
    } else {
        packet.data = bytes.Slice(1, 2);
    }
    return parcel;
}
fn observed(t: Task) -> Task {
    Io.Println("operand");
    return t;
}
fn change_caller_alias(t: Task, parcel: Parcel, bytes: byte[]) -> Task {
    Io.Println("operand");
    const packet = parcel.nested as Packet;
    packet.data = bytes.View().Sub(1, 2);
    return t;
}
fn suffix() -> int32 {
    Io.Println("suffix");
    return 90;
}
fn finish(bytes: byte[], parcel: Parcel, joined: bool, replacement: int32, raw: bool) -> int32 {
    Io.Println("callee");
    Assert(joined);
    AssertEq(replacement, 90);
    bytes.Set(1, 90);
    const packet = parcel.nested as Packet;
    if (raw) {
        const window = packet.data as memview;
        return window.Get(0);
    }
    const copy = packet.data as byte[];
    return copy.Get(0);
}
fn scalar(opaque: any, joined: bool, replacement: int32) {
    Io.Println("callee");
    AssertEq(opaque, opaque);
    Assert(joined);
    AssertEq(replacement, 90);
}
async fn bridge(t: Task) -> bool {
    const done = await t.Join();
    return done;
}
async fn pure(t: Task) -> bool { return true; }

async fn transient_prefix(t: Task) -> int32 {
    const bytes = b"ABC";
    const result = finish(bytes, make_packet(bytes, true), match (await bridge(observed(t))) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    }, suffix(), true);
    return result;
}
async fn changed_lexical(t: Task) {
    const bytes = b"ABC";
    const retained = make_packet(bytes, false);
    scalar(7 as int32, match (await bridge(change_caller_alias(t, retained, bytes))) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    }, suffix());
}
async fn copied_return(t: Task) -> int32 {
    const bytes = b"ABC";
    return finish(bytes, make_packet(bytes, false), match (await bridge(observed(t))) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    }, suffix(), false);
}
fn guard_once(value: bool) -> bool {
    Io.Println("guard");
    return value;
}
fn arm_once(value: bool) -> bool {
    Io.Println("arm");
    return value;
}
async fn guarded_return(t: Task) -> int32 {
    const bytes = b"ABC";
    return finish(bytes, make_packet(bytes, false), match (await bridge(observed(t))) {
        TaskOutcome.Ready(v) if (guard_once(v)) => arm_once(v),
        TaskOutcome.Ready(_) => false,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    }, suffix(), false);
}
async fn pure_without_join(t: Task) -> int32 {
    const bytes = b"ABC";
    return finish(bytes, make_packet(bytes, true), match (await pure(observed(t))) {
        TaskOutcome.Ready(v) => v,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    }, suffix(), true);
}
fn main() {}
"#;

#[test]
fn checked_await_bridge_admits_actual_caller_roots_before_the_child_join() {
    let project = build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();

    // Both failing caller frames have a view that the child frame cannot
    // independently see: one solely in a pending argument, one in a caller
    // lexical object written by the bridge call's Task operand.
    for entry in ["transient_prefix", "changed_lexical"] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let denied = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        let diagnostics = denied.expect_err("the real child Join cannot keep a caller's raw view live");
        let [diagnostic] = diagnostics.as_slice() else { panic!("{diagnostics:?}") };
        assert_eq!(diagnostic.code.as_deref(), Some("E_VIEW_ASYNC"), "{diagnostics:?}");
        let span = diagnostic.span.unwrap();
        assert_eq!(&SOURCE[span.start as usize..span.end as usize], "await t.Join()");
        assert_eq!(vm.host().take_out(), "prefix\noperand\n");
    }

    for (entry, expected, trace) in [
        ("copied_return", 66, "prefix\noperand\nsuffix\ncallee\n"),
        ("guarded_return", 66, "prefix\noperand\nguard\narm\nsuffix\ncallee\n"),
        ("pure_without_join", 90, "prefix\noperand\nsuffix\ncallee\n"),
    ] {
        let task = vm.run_function(0, "deadline", vec![]).unwrap();
        let result = vm.run_function(0, entry, vec![task.clone()]);
        let retired = vm.run_function(0, "retire", vec![task]);
        assert!(matches!(retired, Ok(Value::Bool(true))), "{retired:?}");
        assert!(matches!(&result, Ok(Value::Int(value)) if *value == expected), "{result:?}");
        assert_eq!(vm.host().take_out(), trace);
    }
}
