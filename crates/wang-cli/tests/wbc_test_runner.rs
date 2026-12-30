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
import "Other.wang" as Other;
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

#[test]
fn exact_and_strict_excluded_signature_match_source_contract() {
    let suite = Suite::new();
    suite.write("Case.test.wang", "@Test fn WantedExtra() { Assert(true); }\n@Test fn Invalid(x: int32) {}\n");
    let absent = suite.result(&["Case.test.wang", "Wanted", "--exact", "--wbc", "--strict", "--result-json"], false);
    assert_eq!(absent["exact"], true);
    assert_eq!(absent["counts"]["total"], 0);
    let selected = suite.result(&["Case.test.wang", "WantedExtra", "--exact", "--wbc", "--strict", "--result-json"], true);
    assert_eq!(selected["counts"]["passed"], 1);
    let all = suite.result(&["Case.test.wang", "--wbc", "--strict", "--result-json"], false);
    assert_eq!(all["files"][0]["excluded"][0]["function"], "Invalid");
    assert_eq!(all["counts"]["total"], 0);
}

#[test]
fn mock_bool_and_integer_are_not_interchangeable() {
    let suite = Suite::new();
    suite.write("Types.test.wang", r#"
@Test fn BoolNotInteger() { Mock.Set("value", false); Mock.GetI64("value"); }
@Test fn IntegerNotBool() { Mock.Set("value", 0); Mock.GetBool("value"); }
@Test fn ClearAndOverwrite() {
    Assert(!Mock.Has("value"));
    Mock.Set("value", 0); AssertEq(Mock.GetI64("value"), 0);
    const value = false; Mock.Set("value", value); Assert(!Mock.GetBool("value"));
    Mock.Clear(); Assert(!Mock.Has("value"));
}
"#);
    let doc = suite.result(&["Types.test.wang", "--wbc", "--strict", "--result-json", "-j", "1"], false);
    assert_eq!(doc["counts"]["unsupported"], 0);
    assert_eq!(doc["counts"]["passed"], 1);
    assert_eq!(doc["counts"]["failed"], 2);
    let cases = doc["files"][0]["cases"].as_array().unwrap();
    assert_eq!(cases[0]["diagnostics"][0]["message"], "WBC test child failed");
    assert_eq!(cases[0]["diagnostics"][0]["code"], "E_WBC_TEST_CHILD");
    assert!(cases[0]["diagnostics"][0]["notes"][0].as_str().unwrap().contains("not an integer"));
    assert!(cases[0]["output"].as_str().unwrap().contains("not an integer"));
    assert_eq!(cases[2]["diagnostics"][0]["message"], "WBC test child failed");
    assert_eq!(cases[2]["diagnostics"][0]["code"], "E_WBC_TEST_CHILD");
    assert!(cases[2]["diagnostics"][0]["notes"][0].as_str().unwrap().contains("not a bool"));
    assert!(cases[2]["output"].as_str().unwrap().contains("not a bool"));
}

#[test]
fn pure_batch_matches_individual_and_effect_case_keeps_isolation() {
    let suite=Suite::new();
    let mut source=String::new();
    for i in 0..12 {
        source.push_str(&format!("@Test fn Vector{i:02}() {{ AssertEq(Math.Iabs(-{i}), {i}); }}\n"));
    }
    source.push_str(r#"
@Test fn LocalFresh() { const a: List<int64> = List.New(); AssertEq(a.Len(), 0); a.Push(42); AssertEq(a.Get(0), 42); }
fn PureHelper(x:int64)->int64 { return x+1; }
fn ImpureHelper() { Io.Println("separate-process-marker"); }
@Test fn PureDirect() { AssertEq(PureHelper(41),42); }
@Test fn LocalView() { const z:bytes=b"ABC"; const w=z.View().Sub(0,2); w.Set(1,88); AssertEq(z[1],88); AssertEq(w.Len(),2); }
@Test fn Negative() { Assert(false); }
@Test fn Effect() { ImpureHelper(); Assert(true); }
"#);
    suite.write("Mixed.test.wang",&source);
    let run=|limit:&str|{
        Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&suite.0)
            .env("WANG_TEST_BATCH_TRACE","1")
            .args(["test","Mixed.test.wang","--wbc","--strict","--result-json","--wbc-timeout-ms",limit])
            .output().unwrap()
    };
    // Under one second explicitly uses the prior per-case supervised lane.
    let old=run("999"); let batch=run("1000");
    for output in [&old,&batch]{assert_eq!(output.status.code(),Some(1),"{output:?}");}
    let trace=String::from_utf8_lossy(&batch.stderr);
    assert!(trace.contains("pure-batch executing=16"),"{trace}");
    assert!(!String::from_utf8_lossy(&old.stderr).contains("pure-batch executing="));
    let old:Value=serde_json::from_slice(&old.stdout).unwrap();
    let batch:Value=serde_json::from_slice(&batch.stdout).unwrap();
    assert_eq!(batch["counts"],old["counts"]);
    assert_eq!(batch["counts"],json!({"files":1,"passed":16,"failed":1,"skipped":0,"unsupported":0,"total":17}));
    let identities=|v:&Value|v["files"][0]["cases"].as_array().unwrap().iter()
        .map(|c|(c["name"].as_str().unwrap().to_owned(),c["module"].as_u64().unwrap(),c["status"].as_str().unwrap().to_owned())).collect::<Vec<_>>();
    assert_eq!(identities(&batch),identities(&old));
    assert!(batch["files"][0]["cases"].as_array().unwrap().iter().any(|c|c["name"]=="Effect" && c["output"].as_str().unwrap().contains("separate-process-marker")));
}


#[test]
fn concrete_scalar_batch_uses_fresh_instances_and_rejects_reference_field_cohort() {
    let suite=Suite::new();
    suite.write("Dates.test.wang",r#"
import DateTime;
@Test fn A() { const d=DateTime.from_epoch_ms(0); AssertEq(d.format("yyyy-MM-dd HH:mm:ss"),"1970-01-01 00:00:00"); }
@Test fn B() { const d=DateTime.from_epoch_ms(-1000); AssertEq(d.format("yyyy-MM-dd HH:mm:ss"),"1969-12-31 23:59:59"); }
"#);
    suite.write("Ref.test.wang",r#"
class RefBox { Text:string; }
@Test fn A() { const box=new RefBox{Text:"one"}; AssertEq(box.Text,"one"); }
@Test fn B() { const box=new RefBox{Text:"two"}; AssertEq(box.Text,"two"); }
"#);
    let run=|file:&str,limit:&str|{
        Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&suite.0)
            .env("WANG_TEST_BATCH_TRACE","1")
            .args(["test",file,"--wbc","--strict","--result-json","--wbc-timeout-ms",limit])
            .output().unwrap()
    };
    let solo=run("Dates.test.wang","999");let batch=run("Dates.test.wang","1000");
    assert!(solo.status.success(),"{solo:?}");assert!(batch.status.success(),"{batch:?}");
    assert!(String::from_utf8_lossy(&batch.stderr).contains("pure-batch executing=2"),"{batch:?}");
    let a:Value=serde_json::from_slice(&solo.stdout).unwrap();let b:Value=serde_json::from_slice(&batch.stdout).unwrap();
    assert_eq!(a["counts"],b["counts"]);assert_eq!(b["counts"]["passed"],2);
    let refs=run("Ref.test.wang","1000");
    assert!(refs.status.success(),"{refs:?}");
    assert!(!String::from_utf8_lossy(&refs.stderr).contains("pure-batch executing="),"{refs:?}");
    let doc:Value=serde_json::from_slice(&refs.stdout).unwrap();assert_eq!(doc["counts"]["passed"],2);
}

#[test]
fn direct_selected_archive_keeps_unread_imported_initializers_and_reachable_refusals() {
    let suite=Suite::new();
    suite.write("Shared.wang",r#"
fn Init()->int64 { Io.Println("IMPORTED"); return Recur(2); }
const Unread:int64=Init();
pub fn Recur(n:int64)->int64 { if(n<1){return 0;}return Recur(n-1)+1; }
"#);
    suite.write("Selected.test.wang",r#"
import "Shared.wang" as Shared;
fn Init()->int64 { Io.Println("ENTRY"); return Shared.Recur(1); }
const Unread:int64=Init();
fn Unsupported(){const p=Ptr.Alloc(8);Ptr.Free(p);}
@Test fn ChosenA(){AssertEq(Shared.Recur(3),3);Io.Println("CASE-A");}
@Test fn ChosenB(){AssertEq(Shared.Recur(4),4);Io.Println("CASE-B");}
@Test fn Rejected(){Unsupported();}
fn main(){Unsupported();}
"#);
    let doc=suite.result(&["Selected.test.wang","Chosen","--wbc","--strict","--result-json","-j","1"],true);
    assert_eq!(doc["counts"],json!({"files":1,"passed":2,"failed":0,"skipped":0,"unsupported":0,"total":2}));
    for row in doc["files"][0]["cases"].as_array().unwrap(){
        let out=row["output"].as_str().unwrap();
        let expected=if row["name"]=="ChosenA"{"CASE-A"}else{"CASE-B"};
        assert_eq!(out.lines().collect::<Vec<_>>(),vec!["IMPORTED","ENTRY",expected],"{row:#}");
    }
    let rejected=suite.result(&["Selected.test.wang","Rejected","--exact","--wbc","--strict","--result-json","-j","1"],false);
    assert_eq!(rejected["counts"]["passed"],0);
    assert_eq!(rejected["counts"]["unsupported"],1);
    suite.write("InvalidInit.test.wang",r#"
const Unread:ptr=Ptr.Null();
@Test fn Chosen(){Assert(true);}
fn main(){const p=Ptr.Alloc(8);Ptr.Free(p);}
"#);
    let invalid=suite.result(&["InvalidInit.test.wang","Chosen","--exact","--wbc","--strict","--result-json","-j","1"],false);
    assert_eq!(invalid["counts"]["passed"],0);
    assert!(invalid.to_string().contains("mandatory module global"),"{invalid:#}");
}
