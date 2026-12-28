use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-dynamic-channel"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home"))
        .args(args)
        .output()
        .unwrap()
}

const EXAMPLE: &str = include_str!("../../../examples/Channels.wang");

fn assert_totals(source: &str) {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let expected = b"total=10 completed=true\n";
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, expected);

    support::wbc_archive(&scratch.0, "main.wang", "channels.wanglib");
    let wbc = cli(&scratch.0, &["run", "channels.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, expected);
}

#[test]
fn typed_channel_matches_vm_and_wbc() {
    assert_totals(EXAMPLE);
}

#[test]
fn dynamic_channel_try_receive_and_any_cast_match_vm_and_wbc() {
    let source = EXAMPLE
        .replace("ch.ReceiveOr(-1)", "ch.TryReceive()")
        .replace("value == -1", r#"Reflect.IsType(value, "void")"#);
    assert!(source.contains("ch.TryReceive()") && source.contains("Reflect.IsType"));
    assert_totals(&source);
}

#[test]
fn close_after_empty_poll_preserves_final_batch() {
    // Force the only racy interleaving without a scheduling delay. Flush a
    // full batch after the consumer observed an empty queue, before its
    // first close check. Keep exercising the real example's drain loop.
    let source = EXAMPLE
        .replace("Channel.Create(2)", "Channel.Create(5)")
        .replace("Task.Launch(producer, ch)", "Task.Launch(idle, ch)")
        .replace(
            "if (value == -1) {",
            "if (value == -1) { if (!ch.IsClosed()) { producer(ch); }",
        );
    assert!(source.contains("producer(ch);"));
    let source = format!("fn idle(ch: Channel<int>) {{}}\n{source}");
    assert_totals(&source);
}

#[test]
fn dynamic_try_receive_scalar_casts_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = r#"
fn main() {
    const ci: Channel<int> = Channel.Create(2);
    ci.Send(42);
    const v = ci.TryReceive();
    AssertEq(v as int, 42);
    AssertEq((v as int8) as int64, 42);
    AssertEq((v as int16) as int64, 42);
    AssertEq((v as uint8) as int64, 42);
    AssertEq((v as uint16) as int64, 42);
    AssertEq((v as uint32) as int64, 42);
    AssertEq((v as int64) as int64, 42);
    AssertEq((v as uint64) as int64, 42);

    const cf: Channel<float64> = Channel.Create(1);
    cf.Send(1.5);
    const fv = cf.TryReceive();
    AssertEq((fv as float32) as float64, 1.5);
    AssertEq(fv as float64, 1.5);

    const cb: Channel<bool> = Channel.Create(1);
    cb.Send(true);
    Assert(cb.TryReceive() as bool);

    const cs: Channel<string> = Channel.Create(1);
    cs.Send("ok");
    AssertEq(cs.TryReceive() as string, "ok");

    const cn: Channel<int64> = Channel.Create(1);
    cn.Send(-7);
    const nv = cn.TryReceive();
    AssertEq(nv as int64, -7);

    cn.Send(9);
    const uv = cn.TryReceive();
    AssertEq((uv as uint64) as int64, 9);

    const cu8: Channel<uint8> = Channel.Create(1);
    cu8.Send(200);
    const vu8 = cu8.TryReceive();
    AssertEq((vu8 as uint8) as int64, 200);
    AssertEq((vu8 as int16) as int64, 200);

    const cu32: Channel<uint32> = Channel.Create(1);
    cu32.Send(4000000000);
    const vu32 = cu32.TryReceive();
    Assert((vu32 as uint32) == 4000000000);

    const cu64: Channel<uint64> = Channel.Create(1);
    cu64.Send(18446744073709551615);
    const vu64 = cu64.TryReceive();
    Assert((vu64 as uint64) == 18446744073709551615);

    const ci8: Channel<int8> = Channel.Create(1);
    ci8.Send(-5);
    const vi8 = ci8.TryReceive();
    AssertEq((vi8 as int8) as int64, -5);

    const sent_u64: uint64 = 99;
    cu64.Send(sent_u64);
    const got_u64: uint64 = cu64.Receive();
    AssertEq(got_u64 as int64, 99);
    Io.Println("dynamic-casts-ok");
}
"#;
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"dynamic-casts-ok\n");
    support::wbc_archive(&scratch.0, "main.wang", "casts.wanglib");
    let wbc = cli(&scratch.0, &["run", "casts.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
    assert!(wbc.stderr.is_empty(), "{wbc:?}");
}

#[test]
fn dynamic_try_receive_cast_rejections_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let cases = [
        (
            "bool_to_int",
            "const ch: Channel<bool> = Channel.Create(1); ch.Send(true); const v = ch.TryReceive(); const x = v as int; Io.Println(ToString(x));",
            "cannot cast `any` holding `bool` to",
        ),
        (
            "overflow_int8",
            "const ch: Channel<int> = Channel.Create(1); ch.Send(300); const v = ch.TryReceive(); const x = v as int8; Io.Println(ToString(x as int64));",
            "cannot cast `any` holding `int` to `int8`",
        ),
        (
            "overflow_uint8",
            "const ch: Channel<int> = Channel.Create(1); ch.Send(300); const v = ch.TryReceive(); const x = v as uint8; Io.Println(ToString(x as int64));",
            "cannot cast `any` holding `int` to `uint8`",
        ),
        (
            "negative_to_uint64",
            "const ch: Channel<int64> = Channel.Create(1); ch.Send(-1); const v = ch.TryReceive(); const x = v as uint64; Io.Println(ToString(x));",
            "cannot cast `any` holding `int` to `uint64`",
        ),
        (
            "string_to_int",
            "const ch: Channel<string> = Channel.Create(1); ch.Send(\"hi\"); const v = ch.TryReceive(); const x = v as int; Io.Println(ToString(x));",
            "cannot cast `any` holding `string` to",
        ),
        (
            "int_to_bool",
            "const ch: Channel<int> = Channel.Create(1); ch.Send(1); const v = ch.TryReceive(); const x = v as bool; Io.Println(ToString(x));",
            "cannot cast `any` holding `int` to `bool`",
        ),
        (
            "float_to_int",
            "const ch: Channel<float64> = Channel.Create(1); ch.Send(1.5); const v = ch.TryReceive(); const x = v as int; Io.Println(ToString(x));",
            "cannot cast `any` holding `float64` to",
        ),
        (
            "uint8_high_to_int8",
            "const ch: Channel<uint8> = Channel.Create(1); ch.Send(200); const v = ch.TryReceive(); const x = v as int8; Io.Println(ToString(x as int64));",
            "cannot cast `any` holding `uint` to `int8`",
        ),
        (
            "uint64_max_to_int64",
            "const ch: Channel<uint64> = Channel.Create(1); ch.Send(18446744073709551615); const v = ch.TryReceive(); const x = v as int64; Io.Println(ToString(x));",
            "cannot cast `any` holding `uint` to `int64`",
        ),
        (
            "inexact_float32",
            "const ch: Channel<float64> = Channel.Create(1); ch.Send(16777217.0); const v = ch.TryReceive(); const x = v as float32; Io.Println(ToString(x as float64));",
            "cannot cast `any` holding `float64` to `float32`",
        ),
    ];
    for (name, body, expected) in cases {
        fs::write(
            scratch.0.join("main.wang"),
            format!("fn main() {{ {body} }}\n"),
        )
        .unwrap();
        let vm = cli(&scratch.0, &["run", "main.wang"]);
        assert!(!vm.status.success(), "{name} VM: {vm:?}");
        let vm_stderr = String::from_utf8_lossy(&vm.stderr);
        assert!(vm_stderr.contains(expected), "{name} VM: {vm_stderr}");
        let archive = format!("{name}.wanglib");
        support::wbc_archive(&scratch.0, "main.wang", &archive);
        let wbc = cli(&scratch.0, &["run", &archive]);
        assert!(!wbc.status.success(), "{name} WBC: {wbc:?}");
        let wbc_stderr = String::from_utf8_lossy(&wbc.stderr);
        assert!(wbc_stderr.contains(expected), "{name} WBC: {wbc_stderr}");
    }
}
