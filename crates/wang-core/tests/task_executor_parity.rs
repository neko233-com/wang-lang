//! Tasks contract: the same nested/cancel/cleanup task graph must reach the
//! same Completed / Cancelled / Failed terminal on two distinct executors
//! (serial single worker and pooled multi-worker), and the executor itself
//! must be observable.

#![cfg(not(target_arch = "wasm32"))]

use wang_core::driver::build_sources;
use wang_core::host::BufferHost;
use wang_core::{Value, Vm};

const SOURCE: &str = r#"
fn leaf_work(prefix: int, release: Channel<int>, results: Channel<int>) {
    const value = release.Receive();
    results.Send(prefix + value);
}

fn middle_work(release: Channel<int>, results: Channel<int>) {
    Task.LaunchScoped(leaf_work, 10, release, results);
}

// Case 0: a nested scoped tree completes; leaf publishes prefix(10) + 1 = 11.
fn case_nested() -> int {
    const release: Channel<int> = Channel.Create(1);
    const results: Channel<int> = Channel.Create(1);
    const root = Task.LaunchScoped(middle_work, release, results);
    release.Send(1);
    const ok = root.Join();
    const seen = results.Receive();
    if (ok && seen == 11) { return 0; }
    return 3;
}

fn ready_leaf(ready: Channel<int>, release: Channel<int>, results: Channel<int>) {
    ready.Send(1);
    const value = release.Receive();
    results.Send(value);
}

// Case 1: a cancelled scoped child reaches Cancelled and publishes nothing.
fn case_cancel() -> int {
    const ready: Channel<int> = Channel.Create(1);
    const release: Channel<int> = Channel.Create(1);
    const results: Channel<int> = Channel.Create(1);
    const parent = Task.LaunchScoped(ready_leaf, ready, release, results);
    ready.Receive();
    parent.Cancel();
    const ok = parent.Join();
    const cancelled = parent.IsCancelled();
    const published = results.Len();
    if (!ok && cancelled && published == 0) { return 1; }
    return 3;
}

fn panic_child() {
    Panic("executor-parity-failure");
}

fn sibling_work(release: Channel<int>, results: Channel<int>) {
    const value = release.Receive();
    results.Send(value);
}

fn failure_tree(release: Channel<int>, results: Channel<int>, handles: Channel<Task>) {
    handles.Send(Task.LaunchFallible(panic_child));
    handles.Send(Task.LaunchScoped(sibling_work, release, results));
}

// Case 2: a failed child rolls up but the sibling still completes and publishes.
fn case_failure() -> int {
    const release: Channel<int> = Channel.Create(1);
    const results: Channel<int> = Channel.Create(1);
    const handles: Channel<Task> = Channel.Create(2);
    const root = Task.LaunchScoped(failure_tree, release, results, handles);
    const failure = handles.Receive();
    const sibling = handles.Receive();
    const f_ok = failure.Join();
    const f_failed = failure.IsFailed();
    release.Send(99);
    const s_ok = sibling.Join();
    const seen = results.Receive();
    if (!f_ok && f_failed && s_ok && seen == 99) { return 2; }
    return 3;
}

fn main() {}
"#;

fn run(executor: usize, entry: &str) -> (Option<(u64, usize, usize, usize)>, i64) {
    let project =
        build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).expect("checked source");
    let mut vm = Vm::with_executor(BufferHost::new(), executor);
    vm.load(project, false).expect("load project");
    let value = vm
        .run_function(0, entry, Vec::<Value>::new())
        .expect("entry runs");
    let code = match value {
        Value::Int(n) => n,
        other => panic!("expected int outcome, got {other:?}"),
    };
    let descriptor = vm.executor_descriptor();
    // Consume the owned executor so its workers are joined before returning.
    let shutdown = vm.finish_owned_workers();
    assert!(shutdown.is_some(), "owned executor should be finished");
    (descriptor, code)
}

#[test]
fn same_graph_matches_across_serial_and_pooled_executors() {
    let pooled = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .max(2);
    for entry in ["case_nested", "case_cancel", "case_failure"] {
        let (serial, serial_code) = run(1, entry);
        let (pooled_desc, pooled_code) = run(pooled, entry);

        assert_eq!(
            serial_code, pooled_code,
            "{entry}: terminal outcome diverged between executors"
        );
        assert_ne!(
            serial.unwrap().0,
            pooled_desc.unwrap().0,
            "the two executors must be distinct instances"
        );
        assert_eq!(serial.unwrap().1, 1, "serial executor keeps one worker");
        assert!(pooled_desc.unwrap().1 >= 2, "pooled executor keeps multiple workers");
        // The drained graph leaves no admitted-but-unfinished work on either side.
        assert_eq!(serial.unwrap().3, 0, "serial pending leaked");
        assert_eq!(pooled_desc.unwrap().3, 0, "pooled pending leaked");
    }
}
