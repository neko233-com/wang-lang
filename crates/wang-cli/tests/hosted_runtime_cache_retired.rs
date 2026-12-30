#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
mod support;
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(root: &Path, out: &str, cc: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(root)
        .env("WANG_HOME", root.join("home"))
        .env("GIT_ALLOW_PROTOCOL", "none")
        .env("WANG_AOT_TIMING", "1")
        .env("CWANG", "1")
        .env("CC", cc)
        .env_remove("WANG_AOT_CC")
        .args(["build-bin", ".", "--out", out, "--no-plugins"])
        .output()
        .unwrap()
}
#[test]
fn hosted_runtime_old_project_cache_never_read_or_written() {
    let scratch = Scratch(support::exclusive_temp_dir("wang-hosted-cache-retired"));
    let root = &scratch.0;
    fs::write(
        root.join("wang.toml"),
        "[package]\nname='cacheprobe'\nentry='Main.wang'\n",
    )
    .unwrap();
    fs::write(
        root.join("Main.wang"),
        "fn main(){ Io.Println(\"fresh benign marker 1\"); }",
    )
    .unwrap();
    // No shell interpretation of project data. This owned synthetic wrapper
    // delegates to the exact system C tool and records only fixture arguments.
    let wrapper = root.join("cc-wrapper");
    fs::write(
        &wrapper,
        r#"#!/bin/sh
case " $* " in
  *" -c "*) printf 'compile\n' >> "$0.log" ;;
  *) printf 'link\n' >> "$0.log" ;;
esac
printf '%s\n' "$@" >> "$0.log"
exec /usr/bin/cc "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
    let log = wrapper.with_extension("log");
    // Shell uses "$0.log", exactly this extension with no dot in basename.
    assert_eq!(log, root.join("cc-wrapper.log"));
    let out = root.join("out");
    let legacy = out.join(".wang-aot");
    fs::create_dir_all(&legacy).unwrap();
    let fake = legacy.join("runtime_aarch64_apple_darwin_noplugins_c8077f7a8eb8a65e.o");
    let receipt = legacy.join("runtime_aarch64_apple_darwin_noplugins_c8077f7a8eb8a65e.o.sha256");
    let inert = b"inert non-object audit";
    fs::write(&fake, inert).unwrap();
    let checksum = format!("{:x}", Sha256::digest(inert));
    fs::write(&receipt, &checksum).unwrap();
    for marker in [1, 2] {
        fs::write(
            root.join("Main.wang"),
            format!("fn main(){{ Io.Println(\"fresh benign marker {marker}\"); }}"),
        )
        .unwrap();
        fs::write(&log, b"").unwrap();
        let result = run(root, "out", &wrapper);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let trace = String::from_utf8_lossy(&result.stderr);
        assert!(trace.contains("hosted-runtime-c=compiled base"), "{trace}");
        assert!(trace.contains("hosted-runtime-c=compiled types"), "{trace}");
        let calls = fs::read_to_string(&log).unwrap();
        assert_eq!(
            calls.lines().filter(|s| *s == "compile").count(),
            2,
            "{calls}"
        );
        assert_eq!(calls.lines().filter(|s| *s == "link").count(), 1, "{calls}");
        assert!(!calls.contains(".wang-aot"), "{calls}");
        let product = Command::new(out.join("cacheprobe")).output().unwrap();
        assert!(product.status.success());
        assert_eq!(
            String::from_utf8_lossy(&product.stdout).trim(),
            format!("fresh benign marker {marker}")
        );
        assert_eq!(fs::read(&fake).unwrap(), inert);
        assert_eq!(fs::read_to_string(&receipt).unwrap(), checksum);
        assert_eq!(fs::read_dir(&legacy).unwrap().count(), 2);
    }
    let occupied = root.join("occupied");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join(".wang-aot"), b"unrelated prior bytes").unwrap();
    let result = run(root, "occupied", &wrapper);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read(occupied.join(".wang-aot")).unwrap(),
        b"unrelated prior bytes"
    );
}
