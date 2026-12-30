//! Small actual Mac stock-native test runner supervision and selection checks.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::{fs, path::PathBuf, process::Command, sync::atomic::{AtomicUsize, Ordering}};

struct Suite(PathBuf);
impl Suite {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("wang-native-mac-runner-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, text: &str) { fs::write(self.0.join(name), text).unwrap(); }
    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(&self.0).env("CWANG", "0").env("TMPDIR", &self.0)
            .arg("test").args(args).output().unwrap()
    }
}
impl Drop for Suite { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn timed_out_file_does_not_hide_later_independent_native_file() {
    let suite = Suite::new();
    suite.write("A.test.wang", "@Test fn waits() { Time.SleepMs(1600); Assert(true); }");
    suite.write("B.test.wang", "@Test fn healthy() { AssertEq(1 + 1, 2); }");
    let out = suite.run(&[".", "--native", "--strict", "-v", "-j", "1", "--native-timeout-ms", "500"]);
    assert!(!out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("timed out"), "{stderr}");
    assert!(stdout.contains("test healthy ... ok"), "{stdout}");
    assert!(stdout.contains("native: 1 passed, 0 failed, 0 unsupported, 2 file(s), 1 file error(s)"), "{stdout}");
}

#[test]
fn native_exact_selection_and_strict_signature() {
    let suite = Suite::new();
    suite.write("Only.test.wang", "@Test fn WantedExtra() { Assert(true); } @Test fn Invalid(x: int32) {}");
    assert!(!suite.run(&["Only.test.wang", "Wanted", "--exact", "--native", "--strict"]).status.success());
    let selected = suite.run(&["Only.test.wang", "WantedExtra", "--exact", "--native", "--strict", "-v"]);
    assert!(selected.status.success(), "{selected:?}");
    assert!(String::from_utf8_lossy(&selected.stdout).contains("test WantedExtra ... ok"), "{selected:?}");
    let invalid = suite.run(&["Only.test.wang", "--native", "--strict"]);
    assert!(!invalid.status.success(), "{invalid:?}");
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid selected @Test signature"), "{invalid:?}");
}
