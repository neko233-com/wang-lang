//! Integration tests for `wang test --result-json` (`wang-tests-result/1`).
//!
//! The flag really executes the selected `@Test` functions on the reference VM;
//! the single result document goes to stdout and runner progress never leaks
//! there. These cases cover passing, failing, skipped and empty files, stable
//! ordering, a missing path, and the boundary that the program `main` entry
//! (and hooks) is not run.

use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Suite(PathBuf);

impl Suite {
    fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "wang-result-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0)
            .arg("test")
            .args(args)
            .output()
            .unwrap()
    }

    fn result(&self, args: &[&str], ok: bool) -> Value {
        let out = self.run(args);
        assert_eq!(out.status.success(), ok, "{args:?} {out:?}");
        assert!(out.stderr.is_empty(), "{args:?} stderr: {:?}", out.stderr);
        let doc: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!("stdout is not one JSON document: {e}\n{}", String::from_utf8_lossy(&out.stdout))
        });
        assert_eq!(doc["format"], "wang-tests-result/1");
        assert_eq!(doc["ok"], ok);
        assert_eq!(doc["host"], std::env::consts::OS);
        assert_eq!(doc["scope"], "executed-vm-tests");
        doc
    }
}

impl Drop for Suite {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn passing_file_counts_and_sorts_cases() {
    let suite = Suite::new("pass");
    suite.write(
        "success.test.wang",
        "@Test fn beta() { AssertEq(1 + 1, 2); }\n@Test fn alpha() { Assert(true); }\n",
    );
    let doc = suite.result(&["success.test.wang", "--result-json"], true);
    assert_eq!(doc["counts"], json!({"files": 1, "passed": 2, "failed": 0, "skipped": 0, "unsupported": 0, "total": 2}));
    let files = doc["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["file"], "success.test.wang");
    assert_eq!(files[0]["status"], "pass");
    assert_eq!(files[0]["counts"], json!({"passed": 2, "failed": 0, "skipped": 0, "unsupported": 0, "total": 2}));
    let cases = files[0]["cases"].as_array().unwrap();
    // Stable ordering: name, then module as tie-break.
    let names: Vec<&str> = cases.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["alpha", "beta"]);
    assert!(cases.iter().all(|c| c["status"] == "pass" && c["diagnostics"] == json!([])));
    assert_eq!(files[0]["excluded"], json!([]));
    assert_eq!(files[0]["diagnostics"], json!([]));
}

#[test]
fn failing_file_reports_per_case_status_and_nonzero_exit() {
    let suite = Suite::new("fail");
    suite.write(
        "mixed.test.wang",
        "@Test fn zeta() { Assert(false); }\n@Test fn alpha() { Assert(true); }\n",
    );
    let doc = suite.result(&["mixed.test.wang", "--result-json"], false);
    assert_eq!(doc["counts"]["passed"], json!(1));
    assert_eq!(doc["counts"]["failed"], json!(1));
    assert_eq!(doc["counts"]["total"], json!(2));
    let file = &doc["files"][0];
    assert_eq!(file["status"], "fail");
    let cases = file["cases"].as_array().unwrap();
    let by_name: Vec<(&str, &Value)> = cases.iter().map(|c| (c["name"].as_str().unwrap(), c)).collect();
    assert_eq!(by_name[0].0, "alpha");
    assert_eq!(by_name[0].1["status"], "pass");
    assert_eq!(by_name[1].0, "zeta");
    assert_eq!(by_name[1].1["status"], "fail");
    assert!(!by_name[1].1["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn skipped_case_is_counted_separately_and_not_failed() {
    let suite = Suite::new("skip");
    suite.write(
        "skipped.test.wang",
        "@Skip @Test fn deferred() { Assert(false); }\n@Test fn active() { Assert(true); }\n",
    );
    let doc = suite.result(&["skipped.test.wang", "--result-json"], true);
    assert_eq!(doc["counts"]["skipped"], json!(1));
    assert_eq!(doc["counts"]["passed"], json!(1));
    assert_eq!(doc["counts"]["failed"], json!(0));
    let cases = doc["files"][0]["cases"].as_array().unwrap();
    let skipped = cases.iter().find(|c| c["name"] == "deferred").unwrap();
    assert_eq!(skipped["status"], "skip");
    assert_eq!(skipped["skip_reason"], "skip");
}

#[test]
fn empty_test_file_is_an_ok_zero_total() {
    let suite = Suite::new("empty");
    suite.write("empty.test.wang", "fn helper() { Assert(true); }\n");
    let doc = suite.result(&["empty.test.wang", "--result-json"], true);
    assert_eq!(doc["counts"]["total"], json!(0));
    assert_eq!(doc["files"][0]["cases"], json!([]));
    assert_eq!(doc["files"][0]["status"], "pass");
}

#[test]
fn main_entry_is_not_executed_for_the_result_query() {
    let suite = Suite::new("no-main-run");
    // If the runner executed `main`, the Panic would fail the command.
    suite.write("entry.test.wang", "fn main() { Panic(\"main must not run\"); }\n");
    let doc = suite.result(&["entry.test.wang", "--result-json"], true);
    assert_eq!(doc["counts"]["total"], json!(0));
}

#[test]
fn missing_path_emits_one_failure_document() {
    let suite = Suite::new("missing");
    let out = suite.run(&["does-not-exist.test.wang", "--result-json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stderr.is_empty(), "{:?}", out.stderr);
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["format"], "wang-tests-result/1");
    assert_eq!(doc["ok"], false);
    assert_eq!(doc["files"], json!([]));
    let diagnostics = doc["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0]["message"].as_str().unwrap().contains("path not found"));
}

#[test]
fn directory_mix_keeps_file_and_case_order_stable() {
    let suite = Suite::new("dir");
    suite.write("b.test.wang", "@Test fn zeta() { Assert(true); }\n");
    suite.write("a.test.wang", "@Test fn alpha() { Assert(true); }\n@Test fn middle() { Assert(true); }\n");
    let doc = suite.result(&[".", "--result-json"], true);
    let files = doc["files"].as_array().unwrap();
    let file_names: Vec<&str> = files.iter().map(|f| (*f)["file"].as_str().unwrap()).collect();
    assert_eq!(file_names, ["a.test.wang", "b.test.wang"]);
    let a_cases: Vec<&str> = files[0]["cases"].as_array().unwrap().iter()
        .map(|c| (*c)["name"].as_str().unwrap()).collect();
    assert_eq!(a_cases, ["alpha", "middle"]);
}

#[test]
fn result_json_conflicts_with_declaration_listing() {
    let suite = Suite::new("conflict");
    suite.write("a.test.wang", "@Test fn run() { Assert(true); }\n");
    let out = suite.run(&["a.test.wang", "--result-json", "--list"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty(), "{:?}", out.stdout);
}

#[test]
fn positional_filter_selects_cases_only() {
    let suite = Suite::new("filter");
    suite.write("a.test.wang", "@Test fn keep_me() { Assert(true); }\n@Test fn skip_me() { Assert(false); }\n");
    let doc = suite.result(&["a.test.wang", "keep", "--result-json"], true);
    let cases = doc["files"][0]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["name"], "keep_me");
}

#[test]
fn strict_rejects_zero_executed_cases_without_losing_report() {
    let suite = Suite::new("strict-empty");
    suite.write("Empty.test.wang", "fn helper() {}\n");
    suite.write("Skip.test.wang", "@Skip @Test fn deferred() { Assert(false); }\n");
    suite.write("Pass.test.wang", "@Test fn active() { Assert(true); }\n");
    for (file, filter, skipped) in [
        ("Empty.test.wang", None, 0),
        ("Skip.test.wang", None, 1),
        ("Pass.test.wang", Some("not_a_test"), 0),
    ] {
        let mut args = vec![file, "--strict", "--result-json", "-j", "2"];
        if let Some(filter) = filter { args.push(filter); }
        let doc = suite.result(&args, false);
        assert_eq!(doc["counts"]["passed"], 0);
        assert_eq!(doc["counts"]["failed"], 0);
        assert_eq!(doc["counts"]["skipped"], skipped);
        assert_eq!(doc["diagnostics"][0]["message"], "strict VM test run has no executed cases");
    }
    let doc = suite.result(&[".", "--strict", "--result-json", "-j", "2"], true);
    assert_eq!(doc["counts"]["passed"], 1);
    assert_eq!(doc["counts"]["skipped"], 1);
}

#[test]
fn structured_vm_honors_native_sleep_policy() {
    let suite = Suite::new("sleep");
    suite.write("Sleep.test.wang", "@Test fn wait() { const start = Time.NowUs(); Time.SleepMs(30); Assert(Time.NowUs() - start >= 15000); }\n");
    let doc = suite.result(&["Sleep.test.wang", "--strict", "--result-json"], true);
    assert_eq!(doc["counts"]["passed"], 1);
}

#[test]
fn structured_parallel_files_restore_cwd_and_preserve_order() {
    let suite = Suite::new("cwd");
    fs::create_dir(suite.0.join("child")).unwrap();
    suite.write("A.test.wang", r#"
@Test fn alpha_change() {
    const result = Sys.OsSetCwd("child");
    Assert(Json.AsBool(Json.Get(result, "ok")));
    Assert(Json.AsString(Json.Get(Sys.OsCwd(), "value")).EndsWith("child"));
}
@Test fn beta_restored() {
    Assert(!Json.AsString(Json.Get(Sys.OsCwd(), "value")).EndsWith("child"));
}
"#);
    suite.write("B.test.wang", r#"
@Test fn check_root() {
    Assert(!Json.AsString(Json.Get(Sys.OsCwd(), "value")).EndsWith("child"));
}
"#);
    for jobs in ["0", "1", "2", "999"] {
        let doc = suite.result(&[".", "--strict", "--result-json", "-j", jobs], true);
        assert_eq!(doc["counts"]["passed"], 3);
        assert_eq!(doc["files"][0]["file"], "A.test.wang");
        assert_eq!(doc["files"][1]["file"], "B.test.wang");
        assert_eq!(doc["files"][0]["cases"][0]["name"], "alpha_change");
        assert_eq!(doc["files"][0]["cases"][1]["name"], "beta_restored");
    }
}

#[test]
fn exact_selection_and_strict_signature_fail_closed() {
    let suite = Suite::new("exact");
    suite.write("Selection.test.wang", "@Test fn WantedExtra() { Assert(true); }\n@Test fn InvalidArgument(value: int32) { Assert(value == 1); }\n");
    let fuzzy = suite.result(&["Selection.test.wang", "Wanted", "--strict", "--result-json"], true);
    assert_eq!(fuzzy["exact"], false);
    assert_eq!(fuzzy["counts"]["passed"], 1);
    let missing = suite.result(&["Selection.test.wang", "Wanted", "--exact", "--strict", "--result-json"], false);
    assert_eq!(missing["exact"], true);
    assert_eq!(missing["counts"]["total"], 0);
    let exact = suite.result(&["Selection.test.wang", "WantedExtra", "--exact", "--strict", "--result-json"], true);
    assert_eq!(exact["counts"]["passed"], 1);
    assert_eq!(exact["files"][0]["cases"][0]["name"], "WantedExtra");
    let strict = suite.result(&["Selection.test.wang", "--strict", "--result-json"], false);
    assert_eq!(strict["files"][0]["status"], "build-error");
    assert_eq!(strict["files"][0]["excluded"][0]["function"], "InvalidArgument");
    assert_eq!(strict["counts"]["total"], 0);
    assert!(!suite.run(&["Selection.test.wang", "--strict"]).status.success());
    assert!(!suite.run(&["Selection.test.wang", "Wanted", "--exact", "--strict"]).status.success());
    let list = suite.run(&["Selection.test.wang", "Wanted", "--exact", "--list", "--json"]);
    assert!(list.status.success());
    let list: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(list["total"], 0);
    let absent = suite.run(&["Selection.test.wang", "--exact"]);
    assert_eq!(absent.status.code(), Some(2));
}

#[test]
fn exact_ambiguous_imported_name_refuses_not_first() {
    let suite = Suite::new("exact-ambiguous");
    suite.write("Other.wang", "@Test fn Same() { Assert(true); }\n");
    suite.write("Case.test.wang", "import \"Other.wang\" as Other;\n@Test fn Same() { Assert(true); }\n");
    let all = suite.result(&["Case.test.wang", "Same", "--strict", "--result-json"], true);
    assert_eq!(all["counts"]["passed"], 2);
    assert_ne!(all["files"][0]["cases"][0]["module"], all["files"][0]["cases"][1]["module"]);
    let exact = suite.result(&["Case.test.wang", "Same", "--exact", "--strict", "--result-json"], false);
    assert!(exact["files"][0]["diagnostics"][0]["message"].as_str().unwrap().contains("ambiguous exact test name"));
    assert_eq!(exact["counts"]["total"], 0);
    assert!(!suite.run(&["Case.test.wang", "Same", "--exact", "--list", "--json"]).status.success());
}

#[test]
fn structured_worker_output_is_owned_bounded_and_does_not_block_jsonl() {
    use std::{io::Read, process::Stdio, time::{Duration, Instant}};
    let suite = Suite::new("worker-output");
    for (file, marker) in [("Alpha.test.wang", "alpha-only"), ("Beta.test.wang", "beta-only")] {
        suite.write(file, &format!(r#"
fn Child() {{ Io.Println("{marker}-child"); }}
fn Parent() {{
    Io.Println("{marker}-parent");
    const child = Task.Launch(Child);
    Assert(child.Join());
}}
@Test fn Owned() {{
    const task = Task.Launch(Parent);
    Assert(task.Join());
    Io.Println("{marker}-root");
}}
"#));
    }
    for mode in ["--result-jsonl", "--result-json"] {
        let stdout_path = suite.0.join(format!("{mode}.stdout"));
        let stderr_path = suite.0.join(format!("{mode}.stderr"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&suite.0).args(["test", ".", mode, "--strict", "-j", "2"])
            .stdin(Stdio::null())
            .stdout(Stdio::from(fs::File::create_new(&stdout_path).unwrap()))
            .stderr(Stdio::from(fs::File::create_new(&stderr_path).unwrap()))
            .spawn().unwrap();
        let begin = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() { break status; }
            if begin.elapsed() >= Duration::from_secs(30)
                || [&stdout_path, &stderr_path].iter().any(|p| fs::metadata(p).unwrap().len() > 2 * 1024 * 1024) {
                let _ = child.kill(); // only this locally spawned in-process fixture
                let reap = Instant::now();
                while child.try_wait().unwrap().is_none() && reap.elapsed() < Duration::from_secs(1) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                panic!("structured worker output stalled or exceeded the bounded fixture budget");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(status.success());
        let mut stdout = String::new();
        fs::File::open(stdout_path).unwrap().take(2 * 1024 * 1024 + 1).read_to_string(&mut stdout).unwrap();
        let mut reports = Vec::new();
        if mode == "--result-jsonl" {
            let rows: Vec<Value> = stdout.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
            assert_eq!(rows.len(), 4);
            assert_eq!(rows.last().unwrap()["complete"], true);
            assert_eq!(rows.last().unwrap()["ok"], true);
            reports.extend(rows[1..3].iter().map(|row| row["report"].clone()));
        } else {
            let document: Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(document["ok"], true);
            reports.extend(document["files"].as_array().unwrap().iter().cloned());
        }
        assert_eq!(reports.len(), 2);
        for report in reports {
            let (marker, other) = if report["file"] == "Alpha.test.wang" { ("alpha-only", "beta-only") }
                else { assert_eq!(report["file"], "Beta.test.wang"); ("beta-only", "alpha-only") };
            let output = report["cases"][0]["output"].as_str().unwrap();
            for suffix in ["parent", "child", "root"] { assert_eq!(output.matches(&format!("{marker}-{suffix}")).count(), 1); }
            assert!(!output.contains(other), "foreign test output: {output}");
        }
    }
}

#[test]
fn jsonl_stream_file_identity_and_final_failure() {
    let suite = Suite::new("jsonl");
    for i in 0..12 { suite.write(&format!("Case{i}.test.wang"), "@Test fn Passing() { Assert(true); }"); }
    suite.write("Bad.test.wang", "@Test fn Failing() { Panic(\"expected failure\"); }");
    let out = suite.run(&[".", "--result-jsonl", "--strict", "-j", "3"]);
    assert!(!out.status.success(), "{out:?}");
    let rows: Vec<Value> = String::from_utf8_lossy(&out.stdout).lines()
        .map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(rows[0]["format"], "wang-tests-jsonl/1");
    assert_eq!(rows[0]["selected_files"], 13);
    let ids: std::collections::BTreeSet<_> = rows[1..rows.len()-1].iter()
        .map(|row| row["file_id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 13);
    assert!(ids.contains("Bad.test.wang"));
    let summary = rows.last().unwrap();
    assert_eq!(summary["kind"], "summary");
    assert_eq!(summary["complete"], true);
    assert_eq!(summary["ok"], false);
    assert_eq!(summary["counts"]["passed"], 12);
    assert_eq!(summary["counts"]["failed"], 1);
    let empty = suite.run(&[".", "MissingExact", "--exact", "--result-jsonl", "--strict", "-j", "1"]);
    assert!(!empty.status.success());
    let last: Value = serde_json::from_str(String::from_utf8_lossy(&empty.stdout).lines().last().unwrap()).unwrap();
    assert_eq!(last["complete"], true);
    assert_eq!(last["ok"], false);
    assert_eq!(last["counts"]["total"], 0);
}
