//! Real CLI, tiny cache fixtures, no shared user cache access.
#[allow(dead_code)]
mod support;
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}, process::Command};

struct Owned(PathBuf);
impl Drop for Owned {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn inspect(home: &Path, extra: &[&str], status: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_wang"))
        .env("WANG_HOME", home)
        .args(["cache", "inspect", "--json"]).args(extra).output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1, "expected one JSON frame");
    serde_json::from_str(&text).unwrap()
}

#[test]
fn reports_configured_slots_and_logical_bytes_without_writes() {
    let owned = Owned(support::exclusive_temp_dir("cache-inspect"));
    let home = owned.0.join("custom-home");
    let pkg = home.join("pkg");
    let selector = format!("selector-v2-{}", "a".repeat(64));
    let generation = format!("installed-v1/{}", "b".repeat(64));
    for dir in [format!("{selector}/.git/objects"), format!("{generation}/repo"), "legacy".to_owned()] {
        fs::create_dir_all(pkg.join(dir)).unwrap();
    }
    let files = [(format!("{selector}/.git/objects/o"), b"123".as_slice()),
        (format!("{generation}/repo/file"), b"12345".as_slice()),
        ("legacy/file".to_owned(), b"1234567".as_slice())];
    for (path, bytes) in &files { fs::write(pkg.join(path), bytes).unwrap(); }
    let result = inspect(&home, &[], 0);
    assert_eq!(result["format"], "wang-cache-inspect/1");
    assert_eq!(result["ok"], true);
    assert_eq!(result["exists"], true);
    assert_eq!(result["complete"], true);
    assert_eq!(result["truncated"], false);
    assert_eq!(result["byte_measurement"], "logical_regular_file_bytes_per_directory_entry_not_allocated_disk_bytes");
    assert_eq!(result["deletion_performed"], false);
    assert!(result["safe_to_delete"].is_null());
    assert_eq!(PathBuf::from(result["cache_root"].as_str().unwrap()), pkg.canonicalize().unwrap());
    assert_eq!(result["totals"]["files_seen"], 3);
    assert_eq!(result["totals"]["logical_bytes_seen"], 15);
    let rows = result["slots"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (name, kind, bytes) in [(selector.as_str(), "named_selector", 3),
        (generation.as_str(), "installed_generation", 5), ("legacy", "legacy_or_other", 7)] {
        let row = rows.iter().find(|row| row["relative_path"] == name).unwrap();
        assert_eq!(row["kind"], kind);
        assert_eq!(row["logical_bytes_seen"], bytes);
        assert_eq!(row["complete"], true);
    }
    let bounded = inspect(&home, &["--max-nodes", "2"], 0);
    assert_eq!(bounded["nodes_examined"], 2);
    assert_eq!(bounded["truncated"], true);
    assert_eq!(bounded["complete"], false);
    assert!(bounded["totals"]["logical_bytes_seen"].as_u64().unwrap() <= 15);
    let limited = inspect(&home, &["--max-slots", "1"], 0);
    assert_eq!(limited["slots"].as_array().unwrap().len(), 1);
    assert_eq!(limited["truncated"], true);
    assert_eq!(limited["complete"], false);
    assert_eq!(inspect(&home, &[], 0), result);
    for (path, bytes) in &files { assert_eq!(fs::read(pkg.join(path)).unwrap(), *bytes); }
}

#[test]
fn absent_cache_is_empty_and_never_created() {
    let owned = Owned(support::exclusive_temp_dir("cache-inspect-empty"));
    let absent = owned.0.join("absent-home");
    let result = inspect(&absent, &[], 0);
    assert_eq!(result["exists"], false);
    assert_eq!(result["complete"], true);
    assert_eq!(result["totals"]["logical_bytes_seen"], 0);
    assert!(result["slots"].as_array().unwrap().is_empty());
    assert!(!absent.exists());
}

#[cfg(unix)]
#[test]
fn redirects_are_excluded_and_redirected_cache_root_is_refused() {
    use std::os::unix::fs::symlink;
    let owned = Owned(support::exclusive_temp_dir("cache-inspect-redirect"));
    let home = owned.0.join("home");
    let pkg = home.join("pkg");
    fs::create_dir_all(pkg.join("legacy")).unwrap();
    let outside = owned.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("private"), b"SHOULD NEVER BE COUNTED").unwrap();
    fs::write(pkg.join("legacy/local"), b"ok").unwrap();
    symlink(&outside, pkg.join("legacy/linked-directory")).unwrap();
    symlink(outside.join("private"), pkg.join("linked-file")).unwrap();
    symlink(&outside, pkg.join("installed-v1")).unwrap();
    let result = inspect(&home, &[], 0);
    assert_eq!(result["complete"], false);
    assert_eq!(result["truncated"], false);
    assert_eq!(result["totals"]["logical_bytes_seen"], 2);
    assert_eq!(result["totals"]["skipped_redirects"], 3);
    assert!(fs::symlink_metadata(pkg.join("linked-file")).unwrap().file_type().is_symlink());
    let redirected = owned.0.join("redirected");
    fs::create_dir(&redirected).unwrap();
    symlink(&outside, redirected.join("pkg")).unwrap();
    let bad = inspect(&redirected, &[], 1);
    assert_eq!(bad["ok"], false);
    assert_eq!(bad["complete"], false);
    assert_eq!(bad["diagnostic"], "E_CACHE_INSPECT_ROOT");
    assert_eq!(bad["nodes_examined"], 0);
    assert_eq!(fs::read(outside.join("private")).unwrap(), b"SHOULD NEVER BE COUNTED");
}

#[test]
fn depth_limit_is_incomplete_and_hardlinks_count_as_logical_entries() {
    let owned = Owned(support::exclusive_temp_dir("cache-inspect-depth"));
    let home = owned.0.join("home");
    let pkg = home.join("pkg");
    let slot = pkg.join("legacy");
    fs::create_dir_all(&slot).unwrap();
    fs::write(slot.join("data"), b"abc").unwrap();
    // Hardlinks deliberately count both directory entries, not allocation.
    fs::hard_link(slot.join("data"), slot.join("alias")).unwrap();
    let mut deep = slot.clone();
    for _ in 0..65 { deep.push("x"); }
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("too-deep"), b"not observed").unwrap();
    let result = inspect(&home, &[], 0);
    assert_eq!(result["complete"], false);
    assert_eq!(result["truncated"], true);
    assert_eq!(result["totals"]["skipped_depth"], 1);
    assert_eq!(result["totals"]["logical_bytes_seen"], 6);
    assert_eq!(result["totals"]["files_seen"], 2);
    assert_eq!(result["slots"][0]["complete"], false);
    assert_eq!(fs::read(deep.join("too-deep")).unwrap(), b"not observed");
}
