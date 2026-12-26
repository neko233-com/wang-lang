//! Explicit `wang get --update` failure keeps the prior lock and restores
//! every cache checkout/stamp touched earlier in the same traversal.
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
        Self(support::exclusive_temp_dir("git-update-rollback"))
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

fn init_origin(path: &Path, name: &str, answer: i32) -> String {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("empty.gitconfig"), "").unwrap();
    git(path, &["init", "-q", "--initial-branch=main", "--template="]);
    fs::write(
        path.join("wang.toml"),
        format!("[package]\nname='{name}'\nentry='lib.wang'\n"),
    )
    .unwrap();
    fs::write(
        path.join("lib.wang"),
        format!("pub fn answer() -> int32 {{ return {answer}; }}\n"),
    )
    .unwrap();
    git(path, &["add", "wang.toml", "lib.wang"]);
    git(path, &["commit", "-qm", "v1"]);
    let url = format!(
        "file://{}",
        path.canonicalize()
            .unwrap()
            .to_string_lossy()
            .replace('%', "%25")
            .replace(' ', "%20")
    );
    url
}

fn cache_for(home: &Path, url: &str) -> PathBuf {
    let pkg = home.join("pkg");
    for entry in fs::read_dir(&pkg).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() || !path.join(".git").is_dir() {
            continue;
        }
        let out = Command::new("git")
            .current_dir(&path)
            .args(["config", "--local", "--get", "remote.origin.url"])
            .output()
            .unwrap();
        if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == url {
            return path;
        }
    }
    panic!("no cache checkout for {url} under {}", pkg.display());
}

fn cache_state(repo: &Path) -> (String, String) {
    (
        git(repo, &["rev-parse", "--verify", "HEAD^{commit}"]),
        git(repo, &["config", "--local", "--get", "wang.selector-tip"]),
    )
}

#[test]
fn failed_explicit_update_restores_earlier_cache_checkouts_and_lock() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let a_origin = scratch.0.join("a_origin");
    let z_origin = scratch.0.join("z_origin");
    let a_url = init_origin(&a_origin, "a_lib", 7);
    let z_url = init_origin(&z_origin, "z_bad", 8);

    let app = scratch.0.join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!(
            "[package]\nname='app'\nentry='main.wang'\n[dependencies]\na_lib = {{ git = '{a_url}', branch = 'main' }}\nz_bad = {{ git = '{z_url}', branch = 'main' }}\n"
        ),
    )
    .unwrap();
    fs::write(
        app.join("main.wang"),
        "import a_lib;\nimport z_bad;\nfn main() { Io.Println(\"{a_lib.answer()} {z_bad.answer()}\"); }\n",
    )
    .unwrap();

    let first = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(first.status.success(), "{first:?}");
    let lock = fs::read(app.join("wang.lock")).unwrap();
    let a_cache = cache_for(&home, &a_url);
    let z_cache = cache_for(&home, &z_url);
    let a_before = cache_state(&a_cache);
    let z_before = cache_state(&z_cache);
    let initial = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(initial.status.success(), "{initial:?}");
    assert_eq!(initial.stdout, b"7 8\n");

    // Both origins advance; the valid package is visited before the package
    // whose new tip has an unreadable manifest, so a failed traversal must
    // restore both the already-advanced checkout and the failing checkout.
    fs::write(a_origin.join("lib.wang"), "pub fn answer() -> int32 { return 9; }\n").unwrap();
    git(&a_origin, &["add", "lib.wang"]);
    git(&a_origin, &["commit", "-qm", "v2"]);
    fs::write(z_origin.join("wang.toml"), "[package\nname='broken'\n").unwrap();
    git(&z_origin, &["add", "wang.toml"]);
    git(&z_origin, &["commit", "-qm", "broken-v2"]);

    let failed = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(), lock);
    assert_eq!(cache_state(&a_cache), a_before);
    assert_eq!(cache_state(&z_cache), z_before);

    let offline = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(offline.status.success(), "{offline:?}");
    assert_eq!(offline.stdout, b"7 8\n");

    // A successful retry after repairing the second origin commits normally.
    fs::write(
        z_origin.join("wang.toml"),
        "[package]\nname='z_bad'\nentry='lib.wang'\n",
    )
    .unwrap();
    git(&z_origin, &["add", "wang.toml"]);
    git(&z_origin, &["commit", "-qm", "repaired-v3"]);
    let retried = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(retried.status.success(), "{retried:?}");
    assert_ne!(fs::read(app.join("wang.lock")).unwrap(), lock);
    let advanced = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(advanced.status.success(), "{advanced:?}");
    assert_eq!(advanced.stdout, b"9 8\n");
}

#[test]
fn failed_first_update_removes_newly_cloned_cache_slots() {
    let scratch = Scratch::new();
    let home = scratch.0.join("home");
    let a_origin = scratch.0.join("a_origin");
    let z_origin = scratch.0.join("z_origin");
    let a_url = init_origin(&a_origin, "a_lib", 7);
    let z_url = init_origin(&z_origin, "z_bad", 8);
    fs::write(z_origin.join("wang.toml"), "[package\nname='broken'\n").unwrap();
    git(&z_origin, &["add", "wang.toml"]);
    git(&z_origin, &["commit", "-qm", "broken-v2"]);

    let app = scratch.0.join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("empty.gitconfig"), "").unwrap();
    fs::write(
        app.join("wang.toml"),
        format!(
            "[package]\nname='app'\nentry='main.wang'\n[dependencies]\na_lib = {{ git = '{a_url}', branch = 'main' }}\nz_bad = {{ git = '{z_url}', branch = 'main' }}\n"
        ),
    )
    .unwrap();
    fs::write(
        app.join("main.wang"),
        "import a_lib;\nimport z_bad;\nfn main() { Io.Println(\"{a_lib.answer()} {z_bad.answer()}\"); }\n",
    )
    .unwrap();

    let failed = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert!(!app.join("wang.lock").exists());
    let cached_git_dirs = fs::read_dir(home.join("pkg")).unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join(".git").is_dir())
        .count();
    assert_eq!(cached_git_dirs, 0, "new clones must be removed on failed first update");

    fs::write(
        z_origin.join("wang.toml"),
        "[package]\nname='z_bad'\nentry='lib.wang'\n",
    )
    .unwrap();
    git(&z_origin, &["add", "wang.toml"]);
    git(&z_origin, &["commit", "-qm", "repaired-v3"]);
    let retried = wang(&app, &home, "file", &["get", ".", "--update"]);
    assert!(retried.status.success(), "{retried:?}");
    let run = wang(&app, &home, "none", &["run", "main.wang"]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"7 8\n");
}
