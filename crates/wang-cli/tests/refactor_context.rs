//! Bounded, read-only source context for an exactly selected checked symbol.
#[allow(dead_code)]
mod support;

use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let fixture = Self(support::exclusive_temp_dir("agent-context"));
        for (path, text) in FILES { fs::write(fixture.0.join(path), text).unwrap(); }
        fixture
    }
    fn query(&self, extra: &[&str], expected_status: i32) -> Value {
        let at = (MAIN.find("logic.Score").unwrap() + "logic.".len()).to_string();
        let output = Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&self.0)
            .args(["refactor", "context", ".", "--file", "Main.wang", "--at-byte", &at])
            .args(extra).output().unwrap();
        assert_eq!(output.status.code(), Some(expected_status), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert_eq!(text.lines().count(), 1, "one JSON frame expected");
        serde_json::from_str(&text).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for (path, _) in FILES { let _ = fs::remove_file(self.0.join(path)); }
        let _ = fs::remove_dir(&self.0);
    }
}
const MANIFEST: &str = "[package]\nname = \"context-probe\"\nentry = \"Main.wang\"\n";
const MAIN: &str = concat!(
    "import \"Logic.wang\" as logic;\r\n",
    "import \"Other.wang\" as other;\r\n",
    "fn main() { const label = \"é🌱漢字\"; Io.Println(logic.Score() + other.Score()); Assert(false); }\r\n",
);
const LOGIC: &str = concat!(
    "fn Score() -> int32 {\r\n",
    "    // 中文🌱文字 repeated 中文🌱文字 repeated 中文🌱文字 repeated 中文🌱文字 repeated\r\n",
    "    return 7;\r\n}\r\n",
    "fn Again() -> int32 { return Score(); }\r\n",
);
const OTHER: &str = "fn Score() -> int32 { return 8; }\r\n";
const FILES: [(&str, &str); 4] = [("wang.toml", MANIFEST), ("Main.wang", MAIN), ("Logic.wang", LOGIC), ("Other.wang", OTHER)];

fn check_excerpt(fixture: &Fixture, row: &Value) -> usize {
    let site = &row["site"];
    let excerpt = &row["excerpt"];
    let path = site["path"].as_str().unwrap();
    let source = fs::read_to_string(fixture.0.join(path)).unwrap();
    let start = excerpt["start"].as_u64().unwrap() as usize;
    let end = excerpt["end"].as_u64().unwrap() as usize;
    let selected_start = site["start"].as_u64().unwrap() as usize;
    let selected_end = site["end"].as_u64().unwrap() as usize;
    assert!(start <= selected_start && selected_end <= end);
    assert_eq!(&source[selected_start..selected_end], "Score");
    assert_eq!(excerpt["text"].as_str().unwrap(), &source[start..end]);
    end - start
}

#[test]
fn context_is_exact_bounded_repeatable_and_never_executes_or_writes() {
    let fixture = Fixture::new();
    let doc = fixture.query(&["--max-usages", "1", "--max-source-bytes", "128"], 0);
    assert_eq!(doc["format"], "wang-refactor-context/1");
    assert_eq!(doc["ok"], true);
    let report = &doc["report"];
    assert_eq!(report["scope"], "checked-local-file-import-graph");
    assert_eq!(report["name"], "Score");
    assert_eq!(report["declaration"]["site"]["path"], "Logic.wang");
    assert_eq!(report["usage_count"], 2);
    assert_eq!(report["omitted_usage_count"], 1);
    assert_eq!(report["usages"].as_array().unwrap().len(), 1);
    assert_eq!(report["declaration"]["excerpt"]["truncated_after"], true);
    let count = check_excerpt(&fixture, &report["declaration"])
        + check_excerpt(&fixture, &report["usages"][0]);
    assert!(count <= 128);
    assert_eq!(report["source_bytes"], count);
    let pin = report["snapshot_sha256"].as_str().unwrap();
    assert_eq!(pin.len(), 64);
    assert!(report["snapshot_symbol_id"].as_str().unwrap().len() >= 64);
let selected_id = report["snapshot_symbol_id"].as_str().unwrap();
    let rename = Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&fixture.0)
        .args(["refactor", "rename", ".", "--file", "Logic.wang", "--at-byte", "3", "--to", "NewScore", "--expect-snapshot", pin, "--expect-symbol", selected_id])
        .output().unwrap();
    assert!(rename.status.success(), "{rename:?}");
    let rename_doc: Value = serde_json::from_slice(&rename.stdout).unwrap();
    assert_eq!(rename_doc["plan"]["snapshot_symbol_id"], selected_id);
    let repeat = fixture.query(&["--max-usages", "1", "--max-source-bytes", "128", "--expect-snapshot", pin], 0);
    assert_eq!(repeat, doc);
    for (path, text) in FILES { assert_eq!(fs::read(fixture.0.join(path)).unwrap(), text.as_bytes()); }
    fs::write(fixture.0.join("Other.wang"), format!("{OTHER}// changed\n")).unwrap();
    let stale = fixture.query(&["--expect-snapshot", pin], 1);
    assert!(stale["report"].is_null());
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
}

#[test]
fn zero_usages_and_invalid_budget_are_explicit() {
    let fixture = Fixture::new();
    let head = fixture.query(&["--max-usages", "0", "--max-source-bytes", "128"], 0);
    assert_eq!(head["report"]["omitted_usage_count"], 2);
    assert_eq!(head["report"]["usages"].as_array().unwrap().len(), 0);
for args in [["--max-source-bytes", "1"], ["--max-source-bytes", "32769"], ["--max-usages", "65"]] {
        let bad = fixture.query(&args, 1);
        assert!(bad["report"].is_null());
        assert_eq!(bad["diagnostics"][0]["code"], "E_REFACTOR_LIMIT");
    }
}

fn batch(fixture: &Fixture, sites: &[&str], extra: &[&str], status: i32) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wang"));
    command.current_dir(&fixture.0).args(["refactor", "context-batch", "."]);
    for site in sites { command.args(["--site", site]); }
    let output = command.args(extra).output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn batch_shares_snapshot_and_budget_in_input_order_without_writes() {
    let fixture = Fixture::new();
    let doc = batch(&fixture, &["Other.wang:3", "Logic.wang:3"],
        &["--max-source-bytes", "256", "--max-usages", "0"], 0);
    assert_eq!(doc["format"], "wang-refactor-context-batch/1");
    assert_eq!(doc["ok"], true);
    let report = &doc["report"];
    let symbols = report["symbols"].as_array().unwrap();
    assert_eq!(symbols.len(), 2);
    assert_eq!(symbols[0]["declaration"]["site"]["path"], "Other.wang");
    assert_eq!(symbols[1]["declaration"]["site"]["path"], "Logic.wang");
    assert_ne!(symbols[0]["snapshot_symbol_id"], symbols[1]["snapshot_symbol_id"]);
    let mut count = 0;
    for symbol in symbols {
        assert_eq!(symbol["snapshot_sha256"], report["snapshot_sha256"]);
        assert_eq!(symbol["max_source_bytes"], 128);
        assert!(symbol["usages"].as_array().unwrap().is_empty());
        count += check_excerpt(&fixture, &symbol["declaration"]);
    }
    assert_eq!(report["source_bytes"], count);
    assert!(count <= 256);
    let snapshot = report["snapshot_sha256"].as_str().unwrap();
    assert_eq!(batch(&fixture, &["Other.wang:3", "Logic.wang:3"],
        &["--max-source-bytes", "256", "--max-usages", "0", "--expect-snapshot", snapshot], 0), doc);
    for (path, text) in FILES { assert_eq!(fs::read(fixture.0.join(path)).unwrap(), text.as_bytes()); }
}

#[test]
fn batch_refuses_all_on_duplicates_invalid_late_selection_stale_or_budget() {
    let fixture = Fixture::new();
    let initial = batch(&fixture, &["Logic.wang:3"], &[], 0);
    let snapshot = initial["report"]["snapshot_sha256"].as_str().unwrap();
    let call = format!("Main.wang:{}", MAIN.find("logic.Score").unwrap() + "logic.".len());
    let cases: [(&[&str], &[&str], &str, Value); 5] = [
        (&["Logic.wang:3", "Logic.wang:03"], &[], "E_REFACTOR_INPUT", 1.into()),
        (&["Logic.wang:3", &call], &[], "E_REFACTOR_DUPLICATE_SYMBOL", 1.into()),
        (&["Logic.wang:3", "Other.wang:1000000"], &[], "E_REFACTOR_SITE", 1.into()),
        (&["Other.wang:3", "Logic.wang:3"], &["--max-source-bytes", "255"], "E_REFACTOR_LIMIT", Value::Null),
        (&["Logic.wang:3", "bad"], &[], "E_REFACTOR_INPUT", 1.into()),
    ];
    for (sites, extra, code, index) in cases {
        let doc = batch(&fixture, sites, extra, 1);
        assert_eq!(doc["ok"], false);
        assert!(doc["report"].is_null());
        assert_eq!(doc["failure_index"], index);
        assert_eq!(doc["diagnostics"][0]["code"], code);
    }
    fs::write(fixture.0.join("Other.wang"), format!("{OTHER}// changed\n")).unwrap();
    let stale = batch(&fixture, &["Logic.wang:3"], &["--expect-snapshot", snapshot], 1);
    assert!(stale["report"].is_null());
    assert_eq!(stale["failure_index"], 0);
    assert_eq!(stale["diagnostics"][0]["code"], "E_REFACTOR_STALE");
}

#[test]
fn batch_sixteen_exact_selectors_have_single_context_parity_and_bound() {
    let f = Fixture::new();
    let mut source = String::new();
    let mut names = Vec::new();
    let mut sites = Vec::new();
    for i in 0..16 {
        let name = format!("Function{i}");
        sites.push(format!("Logic.wang:{}", source.len() + 3));
        source.push_str(&format!("fn {name}() -> int32 {{ return {i}; }}\n"));
        names.push(name);
    }
    fs::write(f.0.join("Main.wang"), "import \"Logic.wang\" as logic;\nfn main() { Assert(false); }\n").unwrap();
    fs::write(f.0.join("Logic.wang"), &source).unwrap();
    let args: Vec<&str> = sites.iter().map(String::as_str).collect();
    let output = batch(&f, &args, &["--max-source-bytes", "2048", "--max-usages", "0"], 0);
    let report = &output["report"];
    let symbols = report["symbols"].as_array().unwrap();
    assert_eq!(symbols.len(), 16);
    let pin = report["snapshot_sha256"].as_str().unwrap();
    let mut bytes = 0u64;
    for (i, row) in symbols.iter().enumerate() {
        assert_eq!(row["name"], names[i]);
        assert_eq!(row["max_source_bytes"], 128);
        assert_eq!(row["snapshot_sha256"], pin);
        bytes += row["source_bytes"].as_u64().unwrap();
        let offset = sites[i].split_once(':').unwrap().1;
        let single = Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&f.0)
            .args(["refactor", "context", ".", "--file", "Logic.wang", "--at-byte", offset,
                "--expect-snapshot", pin, "--max-source-bytes", "128", "--max-usages", "0"])
            .output().unwrap();
        assert!(single.status.success(), "{single:?}");
        let single: Value = serde_json::from_slice(&single.stdout).unwrap();
        assert_eq!(single["report"], *row);
    }
    assert!(bytes <= 2048);
    assert_eq!(report["source_bytes"], bytes);
    let mut excessive = args;
    excessive.push("Main.wang:0");
    let bad = batch(&f, &excessive, &["--max-source-bytes", "32768"], 1);
    assert!(bad["report"].is_null());
    assert_eq!(bad["diagnostics"][0]["code"], "E_REFACTOR_LIMIT");
    assert_eq!(fs::read_to_string(f.0.join("Logic.wang")).unwrap(), source);
}
