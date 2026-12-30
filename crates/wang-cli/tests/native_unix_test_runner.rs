//! Small actual Mac stock-native test runner supervision and selection checks.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::{fs, path::PathBuf, process::Command, sync::atomic::{AtomicUsize, Ordering}};

struct Suite(PathBuf);
impl Suite {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("wang-native-mac-runner-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, text: &str) { fs::write(self.0.join(name), text).unwrap(); }
    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0).env("CWANG", "0").env("TMPDIR", &self.0)
            .arg("test").args(args).output().unwrap()
    }
}
impl Drop for Suite { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn timed_out_file_does_not_hide_later_independent_native_file() {
    let suite = Suite::new();
    suite.write("A.test.wang", "@Test fn waits() { Time.SleepMs(1600); Assert(true); }");
    suite.write("B.test.wang", "@Test fn healthy() { AssertEq(1 + 1, 2); }");
    let out = suite.run(&[".", "--native", "--strict", "-v", "-j", "1", "--native-timeout-ms", "500"]);
    assert!(!out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("timed out"), "{stderr}");
    assert!(stdout.contains("test healthy ... ok"), "{stdout}");
    assert!(stdout.contains("native: 1 passed, 0 failed, 0 unsupported, 2 file(s), 1 file error(s)"), "{stdout}");
}

#[test]
fn native_exact_selection_and_strict_signature() {
    let suite = Suite::new();
    suite.write("Only.test.wang", "@Test fn WantedExtra() { Assert(true); } @Test fn Invalid(x: int32) {}");
    assert!(!suite.run(&["Only.test.wang", "Wanted", "--exact", "--native", "--strict"]).status.success());
    let selected = suite.run(&["Only.test.wang", "WantedExtra", "--exact", "--native", "--strict", "-v"]);
    assert!(selected.status.success(), "{selected:?}");
    assert!(String::from_utf8_lossy(&selected.stdout).contains("test WantedExtra ... ok"), "{selected:?}");
    let invalid = suite.run(&["Only.test.wang", "--native", "--strict"]);
    assert!(!invalid.status.success(), "{invalid:?}");
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid selected @Test signature"), "{invalid:?}");
}

#[test]
fn native_mock_registry_type_and_growth_parity() {
    let suite = Suite::new();
    let mut body = String::from(r#"
@Test fn BoolNotInteger() { Mock.Set("value", false); Mock.GetI64("value"); }
@Test fn IntegerNotBool() { Mock.Set("value", 0); Mock.GetBool("value"); }
@Test fn MissingKey() { Mock.GetI64("missing"); }
@Test fn StringNotInteger() { Mock.Set("value", "zero"); Mock.GetI64("value"); }
@Test fn ClearAndOverwrite() {
    Assert(!Mock.Has("value"));
    Mock.Set("value", 0); AssertEq(Mock.GetI64("value"), 0);
    Mock.Set("value", false); Assert(!Mock.GetBool("value"));
    Mock.Set("value", "first");
    const before = Mock.Get("value");
    Mock.Set("value", "second");
    AssertEq(Mock.Get("value"), "second");
    Mock.Clear();
    AssertEq(before, "first"); Assert(!Mock.Has("value"));
}
@Test fn Growth() {
"#);
    for i in 0..65 { body.push_str(&format!("Mock.Set(\"key{i}\", {i});\n")); }
    for i in 0..65 { body.push_str(&format!("AssertEq(Mock.GetI64(\"key{i}\"), {i});\n")); }
    body.push_str("Mock.Clear(); Assert(!Mock.Has(\"key64\")); }\n");
    suite.write("Mock.test.wang", &body);
    for mode in [vec![], vec!["--native"]] {
        let mut args = vec!["Mock.test.wang", "--strict", "-v", "-j", "1"];
        args.extend(mode);
        let out = suite.run(&args);
        assert!(!out.status.success(), "{out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        for needle in ["not an integer", "not a bool", "not registered"] {
            assert!(stdout.contains(needle) || stderr.contains(needle), "{out:?}");
        }
        assert!(stdout.contains("2 passed") && stdout.contains("4 failed"), "{out:?}");
    }
    // The public checker rejects erased and unsupported payloads on all
    // runners before they can be represented as an ambiguous native slot.
    suite.write("Unsupported.test.wang", "@Test fn Unsupported() { const value: any = 0; Mock.Set(\"value\", value); }");
    let checked = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(&suite.0).env("CWANG", "0")
        .args(["check", "Unsupported.test.wang", "--json"]).output().unwrap();
    assert!(!checked.status.success(), "{checked:?}");
    let diagnostic: serde_json::Value = serde_json::from_slice(&checked.stdout).unwrap();
    assert!(diagnostic["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "E_MOCK_VALUE_TYPE"), "{diagnostic}");
    for mode in [vec![], vec!["--native"], vec!["--wbc"]] {
        let mut args = vec!["Unsupported.test.wang", "--strict", "-j", "1"];
        args.extend(mode);
        let out = suite.run(&args);
        assert!(!out.status.success(), "{out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let reason = "Mock.Set requires a concrete bool, signed integer or string";
        assert!(stderr.contains(reason) || stdout.contains(reason), "{out:?}");
    }
}

#[test]
fn native_mock_concurrent_owned_workers() {
    let suite = Suite::new();
    let mut body = String::from("fn FirstWorker() {\n");
    for i in 0..35 { body.push_str(&format!("Mock.Set(\"first{i}\", {i});\n")); }
    body.push_str("}\nfn SecondWorker() {\n");
    for i in 0..35 { body.push_str(&format!("Mock.Set(\"second{i}\", {i});\n")); }
    body.push_str(r#"}
@Test fn JoinedWorkers() {
    const first = Task.Launch(FirstWorker);
    const second = Task.Launch(SecondWorker);
    Assert(Task.Join(first)); Assert(Task.Join(second));
"#);
    for i in 0..35 {
        body.push_str(&format!("AssertEq(Mock.GetI64(\"first{i}\"), {i});\n"));
        body.push_str(&format!("AssertEq(Mock.GetI64(\"second{i}\"), {i});\n"));
    }
    body.push_str("Mock.Clear(); Assert(!Mock.Has(\"second34\")); }\n");
    suite.write("Worker.test.wang", &body);
    let out = suite.run(&["Worker.test.wang", "--native", "--strict", "-j", "1"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed, 0 failed, 0 unsupported"), "{out:?}");
}

#[test]
fn async_test_terminal_observation_contract() {
    let suite = Suite::new();
    suite.write("Async.test.wang", r#"
fn ReadyWorker() { Time.SleepMs(5); }
fn FailingWorker() { Panic("child failure"); }
@Test async fn AwaitedPass() {
    const task = Task.Launch(ReadyWorker); const outcome = await task;
    Assert(match(outcome){TaskOutcome.Ready()=>true,TaskOutcome.Cancelled()=>false,TaskOutcome.Failed()=>false});
}
@Test async fn AwaitedFailure() {
    const task = Task.Launch(ReadyWorker); const outcome = await task;
    Assert(match(outcome){TaskOutcome.Ready()=>true,TaskOutcome.Cancelled()=>false,TaskOutcome.Failed()=>false});
    Panic("failure after await");
}
@Test fn DetachedFailure() { const task = Task.LaunchFallible(FailingWorker); }
@Test fn ObservedFailure() {
    const task = Task.LaunchFallible(FailingWorker);
    Assert(!task.Join()); Assert(task.IsFailed());
}
@Test async fn ObservedAwaitFailure() {
    const task = Task.LaunchFallible(FailingWorker); const outcome = await task;
    Assert(match(outcome){TaskOutcome.Ready()=>false,TaskOutcome.Cancelled()=>false,TaskOutcome.Failed()=>true});
}
"#);
    for mode in [vec![], vec!["--wbc"], vec!["--native"]] {
        let mut args = vec!["Async.test.wang", "--strict", "-v", "-j", "1"];
        args.extend(mode);
        let out = suite.run(&args);
        assert!(!out.status.success(), "{out:?}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stdout.contains("E_TEST_UNOBSERVED_TASK") || stderr.contains("E_TEST_UNOBSERVED_TASK"), "{out:?}");
        assert!(stdout.contains("failure after await") || stderr.contains("failure after await"), "{out:?}");
        assert!((stdout.contains("3 passed") && stdout.contains("2 failed")) ||
            (stdout.contains("\"passed\":3") && stdout.contains("\"failed\":2")), "{out:?}");
    }
}
