//! Real CLI read-only dependency explanation over a tiny owned local graph.
#[allow(dead_code)]
mod support;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, process::Command};

struct Owned(PathBuf);
impl Drop for Owned { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn package(root: &Path, folder: &str, name: &str, deps: &str, source: &str) {
    let dir = root.join(folder);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("wang.toml"), format!(
        "[package]\nname='{name}'\nversion='1.2.0'\nentry='Main.wang'\n{deps}"
    )).unwrap();
    fs::write(dir.join("Main.wang"), source).unwrap();
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, path: &Path, result: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() { walk(root, &path, result); }
            else { result.insert(path.strip_prefix(root).unwrap().to_owned(), fs::read(path).unwrap()); }
        }
    }
    let mut result = BTreeMap::new();
    walk(root, root, &mut result);
    result
}

fn query(root: &Path, package: &str, limit: &str, status: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(root)
        .env("WANG_HOME", root.join("unused-cache"))
        .env("GIT_ALLOW_PROTOCOL", "none")
        .args(["package-graph", ".", "--why-package", package, "--max-incoming", limit, "--json"])
        .output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1);
    serde_json::from_str(&text).unwrap()
}

#[test]
fn exact_root_explanation_keeps_same_names_separate_and_bounds_incoming_routes() {
    let owned = Owned(support::exclusive_temp_dir("package-graph-why"));
    let root = &owned.0;
    package(root, "", "app",
        "[dependencies]\nleft={path='vendor/left'}\nright={path='vendor/right'}\nother={path='vendor/other'}\n",
        "import left as first;\nimport right as second;\nimport other;\nfn main() { Assert(false); Io.Println(first.answer()+second.answer()+other.value()); }\n");
    package(root, "vendor/left", "left", "[dependencies]\nleaf={path='../common'}\n",
        "import leaf as Shared;\npub fn answer() -> int32 { return Shared.value(); }\n");
    package(root, "vendor/right", "right", "[dependencies]\nleaf={path='../common'}\n",
        "import leaf as Shared;\npub fn answer() -> int32 { return Shared.value(); }\n");
    package(root, "vendor/common", "same-leaf", "", "pub fn value() -> int32 { return 7; }\n");
    package(root, "vendor/other", "same-leaf", "", "pub fn value() -> int32 { return 9; }\n");
    fs::write(root.join("vendor/common/wang.lock"), "version = 1\n").unwrap();
    let before = snapshot(root);

    let explained = query(root, "vendor/common", "1", 0);
    assert_eq!(explained["format"], "wang-package-why/1");
    let report = &explained["graph"];
    assert_eq!(report["scope"], "checked-local-import-graph");
    assert_eq!(report["execution"], "none");
    assert_eq!(report["target"]["root"], "vendor/common");
    assert_eq!(report["target"]["name"], "same-leaf");
    assert_eq!(report["target"]["version"], "1.2.0");
    assert_eq!(report["target"]["lock_sha256"].as_str().unwrap().len(), 64);
    let route = report["route"].as_array().unwrap();
    assert_eq!(route.len(), 2);
    assert_eq!(route[0]["from"]["package_root"], ".");
    assert_eq!(route[0]["alias"], "first");
    assert_eq!(route[0]["to"]["package_root"], "vendor/left");
    assert_eq!(route[1]["alias"], "Shared");
    assert_eq!(route[1]["to"]["package_id"], report["target"]["id"]);
    assert_eq!(report["incoming_count"], 2);
    assert_eq!(report["omitted_incoming"], 1);
    assert_eq!(report["incoming"].as_array().unwrap().len(), 1);
    assert_eq!(query(root, "vendor/common", "1", 0), explained);
    let all = query(root, "vendor/common", "64", 0);
    let from: Vec<_> = all["graph"]["incoming"].as_array().unwrap().iter()
        .map(|edge| edge["from"]["package_root"].as_str().unwrap()).collect();
    assert_eq!(from.len(), 2);
    assert!(from.contains(&"vendor/left") && from.contains(&"vendor/right"));
    let no_incoming = query(root, "vendor/common", "0", 0);
    assert_eq!(no_incoming["graph"]["omitted_incoming"], 2);
    assert!(no_incoming["graph"]["incoming"].as_array().unwrap().is_empty());
    let other = query(root, "vendor/other", "16", 0);
    assert_eq!(other["graph"]["target"]["name"], "same-leaf");
    assert_ne!(other["graph"]["target"]["id"], report["target"]["id"]);
    assert_eq!(other["graph"]["route"].as_array().unwrap().len(), 1);
    assert_eq!(query(root, ".", "16", 0)["graph"]["route"], serde_json::json!([]));
    let absent = query(root, "same-leaf", "16", 1);
    assert!(absent["graph"].is_null());
    assert_eq!(absent["diagnostics"][0]["code"], "E_PACKAGE_GRAPH_UNKNOWN_PACKAGE");
    let invalid = query(root, "vendor/../common", "16", 1);
    assert_eq!(invalid["diagnostics"][0]["code"], "E_PACKAGE_GRAPH_TARGET");
    assert_eq!(snapshot(root), before);
    assert!(!root.join("unused-cache").exists());
}
