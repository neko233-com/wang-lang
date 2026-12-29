use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-resumable-frames"))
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

fn run_vm_and_wbc(name: &str, source: &str, expected: &[u8]) {
    run_vm_wbc_and_optional_native(name, source, expected, true);
}

fn run_vm_and_wbc_without_native(name: &str, source: &str, expected: &[u8]) {
    run_vm_wbc_and_optional_native(name, source, expected, false);
}

fn run_vm_wbc_and_optional_native(
    name: &str,
    source: &str,
    expected: &[u8],
    build_native: bool,
) {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "VM {name}: {vm:?}");
    assert_eq!(vm.stdout, expected, "VM {name}");
    support::wbc_archive(&scratch.0, "main.wang", "frames.wanglib");
    let wbc = cli(&scratch.0, &["run", "frames.wanglib"]);
    assert!(wbc.status.success(), "WBC {name}: {wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout, "WBC {name}");
    if build_native && cfg!(not(target_arch = "wasm32")) {
        let build = cli(
            &scratch.0,
            &["build-bin", "main.wang", "--backend", "native", "--no-plugins", "-o", "native"],
        );
        assert!(build.status.success(), "native build {name}: {build:?}");
        let exe = scratch
            .0
            .join("native")
            .join(format!("main{}", std::env::consts::EXE_SUFFIX));
        let native = Command::new(exe)
            .current_dir(&scratch.0)
            .env("WANG_HOME", scratch.0.join("wang-home"))
            .output()
            .unwrap();
        assert!(native.status.success(), "native {name}: {native:?}");
        assert_eq!(native.stdout, vm.stdout, "native {name}");
    }
}

#[test]
fn multi_await_frames_match_vm_and_wbc() {
    let source = r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(first: Task, second: Task, started: Channel<int>, out: Channel<int>) {
    started.TrySend(1);
    const a = await first;
    const ok1 = match (a) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    const b = await second;
    const ok2 = match (b) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (ok1 && ok2) { out.TrySend(9); }
}
fn main() {
    const r1: Channel<int> = Channel.Create(1);
    const g1: Channel<int> = Channel.Create(1);
    const t1 = Task.Launch(gated, r1, g1);
    AssertEq(r1.Receive(), 1);
    const r2: Channel<int> = Channel.Create(1);
    const g2: Channel<int> = Channel.Create(1);
    const t2 = Task.Launch(gated, r2, g2);
    AssertEq(r2.Receive(), 1);
    const started: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const w = waiter(t1, t2, started, out);
    AssertEq(started.Receive(), 1);
    Assert(!w.IsDone());
    g1.Send(1);
    Assert(t1.Join());
    Assert(!w.IsDone());
    g2.Send(1);
    Assert(t2.Join());
    Assert(w.Join());
    AssertEq(out.Receive(), 9);
    Io.Println("multi-await-ok");
}
"#;
    run_vm_and_wbc("multi", source, b"multi-await-ok\n");
}

#[test]
fn concurrent_suspended_frames_and_resume_match_vm_and_wbc() {
    let mut source = String::from(r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(target: Task, started: Channel<int>, out: Channel<int>) {
    started.TrySend(1);
    const outcome = await target;
    const ok = match (outcome) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (ok) { out.TrySend(1); }
}
fn main() {
    const ready: Channel<int> = Channel.Create(1);
    const gate: Channel<int> = Channel.Create(1);
    const target = Task.Launch(gated, ready, gate);
    AssertEq(ready.Receive(), 1);
    const started: Channel<int> = Channel.Create(16);
    const out: Channel<int> = Channel.Create(16);
"#);
    for i in 0..16 {
        source.push_str(&format!("    const w{i} = waiter(target, started, out);\n"));
    }
    source.push_str("    var i: int32 = 0;\n    while (i < 16) { AssertEq(started.Receive(), 1); i += 1; }\n");
    for i in 0..16 {
        source.push_str(&format!("    Assert(!w{i}.IsDone());\n"));
    }
    source.push_str("    gate.Send(1);\n    Assert(target.Join());\n");
    for i in 0..16 {
        source.push_str(&format!("    Assert(w{i}.Join());\n"));
    }
    source.push_str(
        "    var total: int32 = 0;\n    i = 0;\n    while (i < 16) { total += out.Receive(); i += 1; }\n    AssertEq(total, 16);\n    Io.Println(\"concurrent-frames-ok\");\n}\n",
    );
    run_vm_and_wbc("concurrent", &source, b"concurrent-frames-ok\n");
}

#[test]
fn cancelled_and_failed_resumed_frames_match_vm_and_wbc() {
    let source = r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(target: Task, started: Channel<int>, out: Channel<int>) {
    started.TrySend(1);
    const outcome = await target;
    const code = match (outcome) {
        TaskOutcome.Ready() => 1,
        TaskOutcome.Cancelled() => 2,
        TaskOutcome.Failed() => 3,
    };
    out.TrySend(code);
}
async fn quiet(target: Task, started: Channel<int>) {
    started.TrySend(1);
    const _ = await target;
}
fn boom() {
    Panic("frame-fail");
}
fn main() {
    const ready: Channel<int> = Channel.Create(1);
    const gate: Channel<int> = Channel.Create(1);
    const target = Task.Launch(gated, ready, gate);
    AssertEq(ready.Receive(), 1);
    const started: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const failed = waiter(target, started, out);
    AssertEq(started.Receive(), 1);
    Assert(!failed.IsDone());
    gate.Send(1);
    Assert(target.Join());
    Assert(failed.Join());
    AssertEq(out.Receive(), 1);
    Assert(!failed.IsCancelled() && !failed.IsFailed());

    const r2: Channel<int> = Channel.Create(1);
    const g2: Channel<int> = Channel.Create(1);
    const wake = Task.Launch(gated, r2, g2);
    AssertEq(r2.Receive(), 1);
    const s2: Channel<int> = Channel.Create(1);
    const cancelled = quiet(wake, s2);
    AssertEq(s2.Receive(), 1);
    Assert(!cancelled.IsDone());
    Assert(cancelled.Cancel());
    Assert(cancelled.IsCancelled());
    Assert(!cancelled.Join());
    Assert(cancelled.IsCancelled() && !cancelled.IsFailed());
    g2.Send(1);
    Assert(wake.Join());

    const failing = Task.LaunchFallible(boom);
    const s3: Channel<int> = Channel.Create(1);
    const o3: Channel<int> = Channel.Create(1);
    const observed = waiter(failing, s3, o3);
    AssertEq(s3.Receive(), 1);
    Assert(!failing.Join());
    Assert(failing.IsFailed());
    Assert(observed.Join());
    AssertEq(o3.Receive(), 3);
    Assert(!observed.IsCancelled() && !observed.IsFailed());
    Io.Println("cancel-fail-ok");
}
"#;
    run_vm_and_wbc("cancel-fail", source, b"cancel-fail-ok\n");
}

#[test]
fn frame_values_aliases_and_timers_match_vm_and_wbc() {
    let source = r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(
    first: Task,
    second: Task,
    started: Channel<int>,
    middle: Channel<int>,
    out: Channel<int>,
    label: string,
    enabled: bool,
    owner: Arc<int>
) {
    started.TrySend(1);
    const a = await first;
    const aok = match (a) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    const alias = owner.Clone();
    const same_label = label == "frame-label";
    const midpoint = enabled && same_label && aok;
    if (midpoint) { middle.TrySend(1); }
    const b = await second;
    const bok = match (b) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (midpoint && bok) {
        out.TrySend(alias.Get());
    }
}
fn main() {
    const r1: Channel<int> = Channel.Create(1);
    const g1: Channel<int> = Channel.Create(1);
    const first = Task.Launch(gated, r1, g1);
    AssertEq(r1.Receive(), 1);
    const r2: Channel<int> = Channel.Create(1);
    const g2: Channel<int> = Channel.Create(1);
    const second = Task.Launch(gated, r2, g2);
    AssertEq(r2.Receive(), 1);
    const started: Channel<int> = Channel.Create(1);
    const middle: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const owner = Arc.New(77);
    const base = owner.StrongCount();
    const pending = waiter(
        first, second, started, middle, out, "frame-label", true, owner
    );
    AssertEq(started.Receive(), 1);
    g1.Send(1);
    Assert(first.Join());
    AssertEq(middle.Receive(), 1);
    Time.SleepMs(20);
    Assert(!pending.IsDone());
    g2.Send(1);
    Assert(second.Join());
    Assert(pending.Join());
    AssertEq(out.Receive(), 77);
    AssertEq(owner.StrongCount(), base);
    Io.Println("frame-values-ok");
}
"#;
    run_vm_and_wbc_without_native("frame-values", source, b"frame-values-ok\n");
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn timer_await_frame_matches_vm_and_wbc() {
    let source = r#"
async fn wait_deadline(deadline: Task, started: Channel<int>, out: Channel<int>) {
    started.TrySend(1);
    const outcome = await deadline;
    const ready = match (outcome) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (ready) { out.TrySend(5); }
}
fn main() {
    const deadline = Task.AfterMs(30);
    const started: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const pending = wait_deadline(deadline, started, out);
    AssertEq(started.Receive(), 1);
    Assert(!pending.IsDone());
    Assert(pending.Join());
    AssertEq(out.Receive(), 5);
    Io.Println("timer-frame-ok");
}
"#;
    run_vm_and_wbc_without_native("timer-frame", source, b"timer-frame-ok\n");
}
