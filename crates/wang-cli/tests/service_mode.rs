use std::{path::PathBuf, process::Command};
fn run(service: bool) -> std::process::Output {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/ServiceRuntime.wang");
    let mut c = Command::new(env!("CARGO_BIN_EXE_wang"));
    c.arg("run");
    if service {
        c.arg("--service");
    }
    c.arg(path).output().expect("run service fixture")
}
#[test]
fn service_is_opt_in_for_trusted_source() {
    let denied = run(false);
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("requires wang run --service"));
    let enabled = run(true);
    assert!(
        enabled.status.success(),
        "{}",
        String::from_utf8_lossy(&enabled.stderr)
    );
    assert!(String::from_utf8_lossy(&enabled.stdout).contains("service primitives ok"));
}
