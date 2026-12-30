//! Stable version selection for Git dependencies via `require`.
#![cfg(unix)]

#[allow(dead_code)]
mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("git-version-select"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn wang(app: &Path, home: &Path, protocol: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(app)
        .env("WANG_HOME", home)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", protocol)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", app.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT", "0")
        .args(args)
        .output()
        .unwrap()
}

fn file_url(path: &Path) -> String {
    format!(
        "file://{}",
        path.canonicalize()
            .unwrap()
            .to_string_lossy()
            .replace('%', "%25")
            .replace(' ', "%20")
    )
}

fn init_repo(path: &Path, name: &str) -> String {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("empty.gitconfig"), "").unwrap();
    git(path, &["init", "-q", "--initial-branch=main", "--template="]);
    fs::write(
        path.join("wang.toml"),
        format!("[package]\nname='{name}'\nentry='lib.wang'\n"),
    )
    .unwrap();
    fs::write(path.join("lib.wang"), "pub fn answer() -> int32 { return 0; }\n").unwrap();
    git(path, &["add", "wang.toml", "lib.wang"]);
    git(path, &["commit", "-qm", "initial"]);
    file_url(path)
}

fn release(origin: &Path, answer: i32, tag: &str) {
    fs::write(
        origin.join("lib.wang"),
        format!("pub fn answer() -> int32 {{ return {answer}; }}\n"),
    )
    .unwrap();
    git(origin, &["add", "lib.wang"]);
    git(origin, &["commit", "-qm", &format!("release {tag}")]);
    git(origin, &["tag", tag]);
}

fn write_app(app: &Path, dependencies: &str) {
    fs::create_dir_all(app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!("[package]\nname='app'\nentry='main.wang'\n[dependencies]\n{dependencies}"),
    )
    .unwrap();
}

fn init_parent(path: &Path, name: &str, shared_url: &str, requirement: &str) -> String {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("empty.gitconfig"), "").unwrap();
    git(path, &["init", "-q", "--initial-branch=main", "--template="]);
    fs::write(
        path.join("wang.toml"),
        format!(
            "[package]\nname='{name}'\nentry='lib.wang'\n[dependencies]\nShared = {{ git = '{shared_url}', require = '{requirement}' }}\n"
        ),
    )
    .unwrap();
    fs::write(
        path.join("lib.wang"),
        "import Shared;\npub fn value() -> int32 { return Shared.answer(); }\n",
    )
    .unwrap();
    git(path, &["add", "wang.toml", "lib.wang"]);
    git(path, &["commit", "-qm", "initial"]);
    file_url(path)
}

#[test]
fn require_selects_highest_matching_tag_and_advances_only_on_update() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let origin = scratch.0.join("origin");
    let url = init_repo(&origin, "lib");
    release(&origin, 1, "v1.0.0");
    release(&origin, 2, "v1.2.0");
    release(&origin, 3, "v1.3.0");
    release(&origin, 4, "v2.0.0");
    release(&origin, 9, "nightly");

    let app = scratch.0.join("app");
    write_app(
        &app,
        &format!("FixtureLib = {{ git = '{url}', require = '^1.2.0' }}\n"),
    );
    fs::write(
        app.join("main.wang"),
        "import FixtureLib;\nfn main() { Io.Println(FixtureLib.answer()); }\n",
    )
    .unwrap();

    let first = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(first.status.success(), "{first:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(lock.contains("tag = \"v1.3.0\""), "{lock}");
    assert!(lock.contains("selector = \"tag\""), "{lock}");
    let run = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"3\n");

    // Add a newer tag inside the range. Ordinary resolution stays on the lock
    // and performs no Git transport even when network admission is disabled.
    release(&origin, 5, "v1.4.0");
    let lock_bytes = fs::read(app.join("wang.lock")).unwrap();
    let pinned = wang(&app, &home, "none", &["get", "."]);
    assert!(pinned.status.success(), "{pinned:?}");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock_bytes);
    let still = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(still.status.success(), "{still:?}");
    assert_eq!(still.stdout, b"3\n");

    // Explicit update without transport admission fails before touching lock
    // or cache state.
    let refused = wang(&app, &home, "none", &["get", ".", "--update"]);
    assert!(!refused.status.success(), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_GIT_TRANSPORT"));
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock_bytes);

    let advanced = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(advanced.status.success(), "{advanced:?}");
    let updated = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(updated.contains("tag = \"v1.4.0\""), "{updated}");
    let run = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"5\n");
}

#[test]
fn invalid_requirements_and_no_matching_tag_are_rejected_before_lock() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let origin = scratch.0.join("origin");
    let url = init_repo(&origin, "lib");
    release(&origin, 2, "v2.0.0");

    let combined = scratch.0.join("combined");
    write_app(
        &combined,
        &format!("FixtureLib = {{ git = '{url}', tag = 'v2.0.0', require = '^1.0.0' }}\n"),
    );
    fs::write(combined.join("main.wang"), "fn main() {}\n").unwrap();
    let rejected = wang(&combined, &home, "file", &["get", "."]);
    assert!(!rejected.status.success(), "{rejected:?}");
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("E_GIT_VERSION_REQUIREMENT"));
    assert!(!combined.join("wang.lock").exists());

    let malformed = scratch.0.join("malformed");
    write_app(
        &malformed,
        &format!("FixtureLib = {{ git = '{url}', require = 'not-a-range' }}\n"),
    );
    fs::write(malformed.join("main.wang"), "fn main() {}\n").unwrap();
    let rejected = wang(&malformed, &home, "file", &["get", "."]);
    assert!(!rejected.status.success(), "{rejected:?}");
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("E_GIT_VERSION_REQUIREMENT"));

    let unmatched = scratch.0.join("unmatched");
    write_app(
        &unmatched,
        &format!("FixtureLib = {{ git = '{url}', require = '^1.0.0' }}\n"),
    );
    fs::write(unmatched.join("main.wang"), "fn main() {}\n").unwrap();
    let rejected = wang(&unmatched, &home, "file", &["get", "."]);
    assert!(!rejected.status.success(), "{rejected:?}");
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("E_GIT_VERSION_NO_MATCH"));
    assert!(!unmatched.join("wang.lock").exists());

    // Once a lock exists, tightening the manifest requirement so the locked
    // tag no longer matches is rejected under disabled transport as well.
    let valid = scratch.0.join("valid");
    write_app(
        &valid,
        &format!("FixtureLib = {{ git = '{url}', require = '^2.0.0' }}\n"),
    );
    fs::write(valid.join("main.wang"), "fn main() {}\n").unwrap();
    let installed = wang(&valid, &home, "file", &["get", ".", "--update"]);
    assert!(installed.status.success(), "{installed:?}");
    fs::write(
        valid.join("wang.toml"),
        format!("[package]\nname='valid'\nentry='main.wang'\n[dependencies]\nFixtureLib = {{ git = '{url}', require = '^1.0.0' }}\n"),
    )
    .unwrap();
    let mismatch = wang(&valid, &home, "none", &["get", "."]);
    assert!(!mismatch.status.success(), "{mismatch:?}");
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("E_GIT_VERSION_REQUIREMENT"));
}

#[test]
fn transitive_requirements_converge_or_report_conflict_chain() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let shared_origin = scratch.0.join("shared_origin");
    let shared_url = init_repo(&shared_origin, "shared");
    release(&shared_origin, 10, "v1.0.0");
    release(&shared_origin, 12, "v1.2.0");
    release(&shared_origin, 20, "v2.0.0");

    let left_origin = scratch.0.join("left_origin");
    let left_url = init_parent(&left_origin, "left", &shared_url, "^1.0.0");
    let right_origin = scratch.0.join("right_origin");
    let right_url = init_parent(&right_origin, "right", &shared_url, "^1.2.0");
    let app = scratch.0.join("app");
    write_app(
        &app,
        &format!(
            "Left = {{ git = '{left_url}', branch = 'main' }}\nRight = {{ git = '{right_url}', branch = 'main' }}\n"
        ),
    );
    fs::write(
        app.join("main.wang"),
        "import Left;\nimport Right;\nfn main() { Io.Println(\"{Left.value()} {Right.value()}\"); }\n",
    )
    .unwrap();
    let converged = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(converged.status.success(), "{converged:?}");
    let lock = fs::read_to_string(app.join("wang.lock")).unwrap();
    assert!(lock.contains("name = \"Shared\""), "{lock}");
    assert!(lock.contains("tag = \"v1.2.0\""), "{lock}");
    let run = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"12 12\n");

    // A second pair of parents selects incompatible tags for the same alias
    // and origin; resolution refuses instead of silently choosing one.
    let left2_origin = scratch.0.join("left2_origin");
    let left2_url = init_parent(&left2_origin, "left2", &shared_url, "^1.0.0");
    let right2_origin = scratch.0.join("right2_origin");
    let right2_url = init_parent(&right2_origin, "right2", &shared_url, "^2.0.0");
    let conflict = scratch.0.join("conflict");
    write_app(
        &conflict,
        &format!(
            "Left2 = {{ git = '{left2_url}', branch = 'main' }}\nRight2 = {{ git = '{right2_url}', branch = 'main' }}\n"
        ),
    );
    fs::write(
        conflict.join("main.wang"),
        "import Left2;\nimport Right2;\nfn main() { Io.Println(\"{Left2.value()} {Right2.value()}\"); }\n",
    )
    .unwrap();
    let rejected = wang(&conflict, &home, "file", &["get", ".", "--update"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(stderr.contains("Shared") && stderr.contains("wang.lock"), "{stderr}");
    assert!(!conflict.join("wang.lock").exists());
}
