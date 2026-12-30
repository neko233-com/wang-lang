use std::{fs, path::PathBuf, process::{Command, Output}};
#[allow(dead_code)]
mod support;
struct Scratch(PathBuf);
impl Scratch { fn new() -> Self { Self(support::exclusive_temp_dir("wbc-async-bool-outcome")) } }
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
// This fixture runs Wang source or a checked WBC image. Its only workers
// are in-process tasks; it does not create external processes. Own the
// direct Child handle and its private capture files, not an arbitrary PID.
// File-backed capture prevents a pipe reader from blocking the timeout.
fn cli(dir: &PathBuf, stage: &str, args: &[&str]) -> Output {
    use std::{io::Read, process::Stdio, time::{Duration, Instant}};
    const LIMIT: u64 = 1024 * 1024;
    const BUDGET: Duration = Duration::from_secs(30);
    const CLEANUP: Duration = Duration::from_secs(1);
    let stdout_path = dir.join(format!("{stage}.stdout"));
    let stderr_path = dir.join(format!("{stage}.stderr"));
    let stdout = fs::File::create_new(&stdout_path).unwrap();
    let stderr = fs::File::create_new(&stderr_path).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home")).args(args)
        .stdin(Stdio::null()).stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr))
        .spawn().unwrap();
    let started = Instant::now();
    let read = |path: &std::path::Path| -> Vec<u8> {
        let mut bytes = Vec::new();
        fs::File::open(path).unwrap().take(LIMIT + 1).read_to_end(&mut bytes).unwrap();
        bytes
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {},
            Err(error) => panic!("E_TEST_INFRA_CHILD: {stage}: cannot observe owned child: {error}"),
        }
        let over_limit = [&stdout_path, &stderr_path].iter().any(|path|
            fs::metadata(path).is_ok_and(|meta| meta.len() > LIMIT));
        if over_limit || started.elapsed() >= BUDGET {
            let reason = if over_limit { "output limit exceeded" } else { "execution timed out" };
            let killed = child.kill(); // the exact locally created child only
            let cleanup_started = Instant::now();
            let reaped = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Some(status),
                    Ok(None) if cleanup_started.elapsed() < CLEANUP => std::thread::sleep(Duration::from_millis(5)),
                    _ => break None,
                }
            };
            panic!("E_TEST_INFRA_TIMEOUT: {stage}: {reason}; stop={killed:?}, reap={reaped:?}; stdout={:?}; stderr={:?}",
                String::from_utf8_lossy(&read(&stdout_path)), String::from_utf8_lossy(&read(&stderr_path)));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let stdout = read(&stdout_path);
    let stderr = read(&stderr_path);
    assert!(stdout.len() as u64 <= LIMIT && stderr.len() as u64 <= LIMIT,
        "E_TEST_INFRA_OUTPUT_LIMIT: {stage}: captured stream exceeded limit");
    Output { status, stdout, stderr }
}
#[test]
fn bool_async_task_outcomes_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = include_str!("../../../tests/AsyncBoolOutcome.test.wang");
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, "source-vm", &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"async bool outcomes passed\n");
    support::wbc_archive(&scratch.0, "main.wang", "async-bool.wanglib");
    let wbc = cli(&scratch.0, "checked-wbc", &["run", "async-bool.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
}
