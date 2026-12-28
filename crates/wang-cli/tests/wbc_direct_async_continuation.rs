use std::{fs, path::PathBuf, process::{Command, Output}};
#[allow(dead_code)]
mod support;
struct Scratch(PathBuf);
impl Scratch { fn new() -> Self { Self(support::exclusive_temp_dir("wbc-direct-async-continuation")) } }
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home")).args(args).output().unwrap()
}
#[test]
fn direct_async_continuation_ready_matches_vm_and_wbc() {
    let source = r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(target: Task, out: Channel<int>) {
    const outcome = await target;
    const ok = match (outcome) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (ok) { out.TrySend(7); }
}
fn main() {
    const ready: Channel<int> = Channel.Create(1);
    const gate: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const target = Task.Launch(gated, ready, gate);
    AssertEq(ready.Receive(), 1);
    const pending = waiter(target, out);
    Assert(!pending.IsDone());
    gate.Send(1);
    Assert(target.Join());
    Assert(pending.Join());
    AssertEq(out.Receive(), 7);
    Io.Println("wbc direct async continuation passed");
}
"#;
    let scratch = Scratch::new();
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"wbc direct async continuation passed\n");
    support::wbc_archive(&scratch.0, "main.wang", "direct-async-cont.wanglib");
    let wbc = cli(&scratch.0, &["run", "direct-async-cont.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
}
