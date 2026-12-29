//! Actual process-isolated WBC @Test execution, not just lowered archives.
#![cfg(any(unix, all(windows, target_arch = "x86_64")))]
use serde_json::{json, Value};
use std::{fs, path::PathBuf, process::{Command, Output}, sync::atomic::{AtomicUsize, Ordering}};
struct Suite(PathBuf);
impl Suite {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("wang-wbc-runner-proof-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, text: &str) { fs::write(self.0.join(name), text).unwrap(); }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&self.0).arg("test").args(args).output().unwrap()
    }
    fn result(&self, args: &[&str], ok: bool) -> Value {
        let output = self.run(args);
        assert_eq!(output.status.success(), ok, "{args:?} {output:?}");
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
        let doc: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
        assert_eq!(doc["scope"], "executed-wbc-tests");
        assert_eq!(doc["format"], "wang-tests-result/1");
        assert_eq!(doc["ok"], ok);
        doc
    }
}
impl Drop for Suite { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn actual_wbc_identity_output_failure_skip_and_fresh_globals() {
    let suite = Suite::new();
    suite.write("Other.wang", "@Test fn Same() { Io.Println(\"imported\"); Assert(true); }\n");
    suite.write("Case.test.wang", r#"
import "Other.wang" as other;
var Count: int32 = 0;
@Test fn AFirst() { AssertEq(Count, 0); Count = 1; Io.Println("first"); }
@Test fn BFresh() { AssertEq(Count, 0); Io.Println("fresh"); }
@Test fn Same() { Io.Println("entry"); Assert(true); }
@Skip @Test fn Deferred() { Assert(false); }
@Test fn ZFail() { Assert(false); }
fn main() { Panic("main must not run"); }
"#);
    let doc = suite.result(&["Case.test.wang", "--wbc", "--strict", "--result-json", "-j", "1"], false);
    let cases = doc["files"][0]["cases"].as_array().unwrap();
    let vm = suite.run(&["Case.test.wang", "--result-json"]);
    let vm_doc: Value = serde_json::from_slice(&vm.stdout).unwrap();
    let ids = |document: &Value| document["files"][0]["cases"].as_array().unwrap().iter()
        .map(|case| (case["name"].clone(), case["module"].clone(), case["status"].clone())).collect::<Vec<_>>();
    assert_eq!(ids(&doc), ids(&vm_doc), "{doc:#}");
    assert_eq!(doc["counts"], json!({"files":1,"passed":4,"failed":1,"skipped":1,"unsupported":0,"total":6}));
    let same: Vec<_> = cases.iter().filter(|case| case["name"] == "Same").collect();
    assert_eq!(same.len(), 2);
    assert_ne!(same[0]["module"], same[1]["module"]);
    let outputs = same.iter().map(|case| case["output"].as_str().unwrap()).collect::<Vec<_>>();
    assert!(outputs.iter().any(|out| out.contains("imported")));
    assert!(outputs.iter().any(|out| out.contains("entry")));
    assert!(cases.iter().any(|case| case["output"].as_str().unwrap().contains("fresh")));
    assert!(!cases.last().unwrap()["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn unsupported_has_no_source_fallback_and_strict_fails() {
    let suite = Suite::new();
    suite.write("Ptr.test.wang", r#"
@Test fn Pointer() { const p = Ptr.Alloc(8); Ptr.StoreI32(p, 42); AssertEq(Ptr.LoadI32(p), 42); Ptr.Free(p); }
"#);
    let vm = suite.run(&["Ptr.test.wang","--result-json"]);
    assert!(vm.status.success(), "{vm:?}");
    let doc = suite.result(&["Ptr.test.wang", "--wbc", "--result-json"], true);
    assert_eq!(doc["counts"]["passed"], 0);
    assert_eq!(doc["counts"]["unsupported"], 1);
    assert_eq!(doc["files"][0]["cases"][0]["status"], "unsupported");
    assert!(doc["files"][0]["cases"][0]["diagnostics"][0]["message"].as_str().unwrap().contains("E_WBC_INCOMPLETE"));
    let strict = suite.result(&["Ptr.test.wang", "--wbc", "--strict", "--result-json"], false);
    assert_eq!(strict["counts"]["unsupported"], 1);
}

#[test]
fn timeout_is_failure_empty_strict_refuses_and_conflicts() {
    let suite = Suite::new();
    suite.write("Timeout.test.wang", "@Test fn Stalled() { while (true) {} }\n");
    let doc = suite.result(&["Timeout.test.wang", "--wbc", "--strict", "--wbc-timeout-ms", "250", "--result-json"], false);
    assert_eq!(doc["counts"]["failed"], 1, "{doc:#}");
    assert!(doc["files"][0]["cases"][0]["diagnostics"][0]["message"].as_str().unwrap().contains("timed out"), "{doc:#}");
    suite.write("Empty.test.wang", "fn Main() {}");
    let doc = suite.result(&["Empty.test.wang","--wbc","--strict","--result-json"], false);
    assert_eq!(doc["counts"]["total"], 0);
    for conflict in ["--native", "--list", "--all", "--list-groups"] {
        let out = suite.run(&["Empty.test.wang","--wbc", conflict]);
        assert!(!out.status.success(), "{conflict}");
    }
}

#[test]
fn parallel_files_remain_stably_ordered_and_filters_apply() {
    let suite = Suite::new();
    suite.write("B.test.wang", "@Test fn Selected() { Assert(true); }");
    suite.write("A.test.wang", "@Test fn Selected() { Assert(true); }\n@Test fn IgnoredByFilter() { Assert(false); }");
    let doc = suite.result(&[".","--wbc", "--strict", "--result-json", "Selected", "-j", "2"], true);
    assert_eq!(doc["counts"]["passed"], 2);
    assert_eq!(doc["files"][0]["file"], "A.test.wang");
    assert_eq!(doc["files"][1]["file"], "B.test.wang");
}
