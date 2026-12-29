use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("wang-cli-{name}-{}-{nanos}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clean scratch dir");
    }
    dir
}

fn wang() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wang"))
}

#[test]
fn new_package_scaffold_runs() {
    let dir = scratch("new-package");
    let created = wang()
        .arg("new")
        .arg(&dir)
        .output()
        .expect("run wang new");
    assert!(created.status.success(), "wang new failed: {:?}", created);

    let run = wang()
        .arg("run")
        .arg(dir.join("src").join("Main.wang"))
        .output()
        .expect("run scaffold");
    assert!(
        run.status.success(),
        "scaffold does not run: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        String::from_utf8_lossy(&run.stdout).contains("hello from"),
        "unexpected scaffold output: {:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let ignore = std::fs::read_to_string(dir.join(".gitignore")).expect("read .gitignore");
    assert!(
        !ignore.contains("wang.lock"),
        "scaffold must not ignore the lock file: {ignore}"
    );
    let manifest = std::fs::read_to_string(dir.join("wang.toml")).expect("read wang.toml");
    let parsed: toml::Value = toml::from_str(&manifest).unwrap();
    let name = parsed["package"]["name"].as_str().unwrap();
    assert!(name.len() <= 64 && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
        "package.name must remain a portable signed distribution coordinate: {name}");
    assert_eq!(parsed["package"]["entry"].as_str(), Some("src/Main.wang"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_library_scaffold_checks() {
    let dir = scratch("new-library");
    let created = wang()
        .arg("new")
        .arg(&dir)
        .arg("--lib")
        .output()
        .expect("run wang new --lib");
    assert!(
        created.status.success(),
        "wang new --lib failed: {:?}",
        created
    );

    let check = wang()
        .arg("check")
        .arg(dir.join("src").join("Lib.wang"))
        .output()
        .expect("check library scaffold");
    assert!(
        check.status.success(),
        "library scaffold does not check: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn init_preflights_every_template_slot_and_never_overwrites() {
    use std::fs;
    let dir = scratch("init-conflict");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/main.wang"), b"KEEP-SOURCE").unwrap();
    fs::write(dir.join(".gitignore"), b"KEEP-IGNORE").unwrap();
    assert!(!wang().arg("init").arg(&dir).output().unwrap().status.success());
    assert_eq!(fs::read(dir.join("src/main.wang")).unwrap(), b"KEEP-SOURCE");
    assert_eq!(fs::read(dir.join(".gitignore")).unwrap(), b"KEEP-IGNORE");
    assert!(!dir.join("wang.toml").exists());
    fs::remove_file(dir.join("src/main.wang")).unwrap();
    assert!(!wang().arg("init").arg(&dir).output().unwrap().status.success());
    assert!(!dir.join("src/Main.wang").exists() && !dir.join("wang.toml").exists());
    fs::remove_file(dir.join(".gitignore")).unwrap();
    fs::write(dir.join("Keep.txt"), b"unrelated").unwrap();
    assert!(wang().arg("init").arg(&dir).output().unwrap().status.success());
    assert_eq!(fs::read(dir.join("Keep.txt")).unwrap(), b"unrelated");
    assert!(dir.join("src/Main.wang").is_file());
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn init_refuses_redirected_directory_and_dangling_leaf() {
    use std::{fs, os::unix::fs::symlink};
    let dir = scratch("init-redirect");
    let target = dir.join("Target");
    let root = dir.join("Project");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir(&root).unwrap();
    symlink(&target, root.join("src")).unwrap();
    assert!(!wang().arg("init").arg(&root).output().unwrap().status.success());
    assert!(fs::read_dir(&target).unwrap().next().is_none());
    assert!(!root.join("wang.toml").exists());
    fs::remove_file(root.join("src")).unwrap();
    symlink(target.join("missing"), root.join(".gitignore")).unwrap();
    assert!(!wang().arg("init").arg(&root).output().unwrap().status.success());
    assert!(!root.join("src").exists() && !root.join("wang.toml").exists());
    assert!(!target.join("missing").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn add_structured_edit_preserves_comments_lock_and_refuses_invalid_input() {
    use std::fs;
    let dir = scratch("add-edit");
    fs::create_dir(&dir).unwrap();
    let initial = b"[package]\nname = \"Project\"\nentry = \"Main.wang\"\n# [dependencies] decoy\nversion = \"0.1.0\"\n\n[dependencies]\nExisting = { path = \"Dep\" } # keep\n";
    let lock = b"exact untouched lock";
    fs::write(dir.join("wang.toml"), initial).unwrap();
    fs::write(dir.join("wang.lock"), lock).unwrap();
    let add = |args: &[&str]| wang().arg("add").args(args).arg("--project").arg(&dir).output().unwrap();
    let out = add(&["NewModule", "--path", "a path with \"quote\""]);
    assert!(out.status.success(), "{out:?}");
    let bytes = fs::read(dir.join("wang.toml")).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.contains("# [dependencies] decoy") && text.contains("# keep"));
    let parsed: toml::Value = toml::from_str(text).unwrap();
    assert!(parsed["package"].get("NewModule").is_none());
    assert_eq!(parsed["dependencies"]["Existing"]["path"].as_str(), Some("Dep"));
    assert_eq!(parsed["dependencies"]["NewModule"]["path"].as_str(), Some("a path with \"quote\""));
    assert!(add(&["NewModule", "--path", "a path with \"quote\""]).status.success());
    for args in [
        &["NewModule", "--path", "different"][..],
        &["Newmodule", "--path", "alias clash"],
        &["Io", "--path", "reserved"],
        &["TimerWheel", "--path", "reserved"],
        &["lowercase", "--path", "not PascalCase"],
        &["Bad\nName", "--path", "injection"],
        &["Other", "--path", "a\nb"],
        &["Other", "--path", "x", "--git", "y"],
        &["Other", "--path", "x", "--tag", "v1"],
        &["Other", "--git", "https://user:secret@example.invalid/r"],
        &["Other", "--git", "https://example.invalid/r", "--tag", "../bad"],
    ] {
        assert!(!add(args).status.success(), "{args:?}");
        assert_eq!(fs::read(dir.join("wang.toml")).unwrap(), bytes);
        assert_eq!(fs::read(dir.join("wang.lock")).unwrap(), lock);
        assert!(!dir.join(".wang-add.lock").exists() && !dir.join(".wang-add.stage").exists());
    }
    // Inline table representation, no fetching or lock writes.
    fs::write(dir.join("wang.toml"), b"dependencies = { Existing = { path = 'Dep' } } # inline\n[package]\nname = 'Project'\nentry = 'Main.wang'\n").unwrap();
    let out = add(&["NewModule", "--path", "Local"]);
    assert!(out.status.success(), "{out:?}");
    let parsed: toml::Value = toml::from_str(&fs::read_to_string(dir.join("wang.toml")).unwrap()).unwrap();
    assert_eq!(parsed["dependencies"]["NewModule"]["path"].as_str(), Some("Local"));
    assert_eq!(fs::read(dir.join("wang.lock")).unwrap(), lock);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_plugin_scaffold_checks_tests_and_runs() {
    let dir = scratch("new-plugin");
    let created = wang().arg("new").arg(&dir).args(["--template", "plugin"]).output().unwrap();
    assert!(created.status.success(), "{created:?}");
    for path in ["src/Main.wang", "src/Plugin.wang", "tests/Main.test.wang", "scripts/Before.wang", "scripts/After.wang", "wang.project.toml"] {
        assert!(dir.join(path).is_file(), "missing {path}");
    }
    for cmd in ["check", "test", "run"] {
        let out = wang().arg(cmd).arg(&dir).output().unwrap();
        assert!(out.status.success(), "{cmd}: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        if cmd == "test" {
            assert!(text.contains("GreetingIsNonEmpty") && text.contains("1 passed") &&
                text.contains("[hook] before build") && text.contains("[hook] after build"), "{text}");
        }
        if cmd == "run" { assert!(text.contains("hot-reloadable plugin (revision=1)"), "{text}"); }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
