//! Public sidecars must be opt-in, deterministic and never overwrite operator policy.
#[allow(dead_code)]
mod support;
use std::process::{Command, Output};
use std::{fs, path::Path};
fn build(dir: &Path, kind: &str, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .args([kind, "Hello.wang", "-o", "out"])
        .args(flags)
        .output()
        .unwrap()
}
#[test]
fn policy_follows_successful_native_build_only() {
    let dir = support::exclusive_temp_dir("robots");
    let out = dir.join("out");
    let robots = out.join("robots.txt");
    fs::write(dir.join("Hello.wang"), "fn main(){Io.Println(7);}").unwrap();
    fs::write(dir.join("terms.txt"), "内部使用\n").unwrap();
    for args in [
        &["--robots-txt", "Hello.wang"][..],
        &["--no-ai", "--vm"],
        &["--no-ai", "--robots-txt", "terms.txt"],
    ] {
        assert!(!build(&dir, "build-bin", args).status.success());
        assert!(!robots.exists());
    }
    let result = build(
        &dir,
        "build-bin",
        &["--no-ai", "--agent-policy", "terms.txt"],
    );
    assert!(result.status.success(), "{result:?}");
    let text = fs::read_to_string(&robots).unwrap();
    assert!(text.contains("User-agent: GPTBot") && text.contains("Disallow: /"));
    assert_eq!(
        fs::read_to_string(out.join("AI-USE.txt")).unwrap(),
        "内部使用\n"
    );
    assert!(!build(&dir, "build", &["--robots-txt", "terms.txt"])
        .status
        .success());
    assert_eq!(fs::read_to_string(&robots).unwrap(), text);
    fs::remove_file(&robots).unwrap();
    let result = build(&dir, "build", &["--robots-txt", "terms.txt"]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(robots).unwrap(), "内部使用\n");
    fs::remove_dir_all(dir).unwrap();
}
