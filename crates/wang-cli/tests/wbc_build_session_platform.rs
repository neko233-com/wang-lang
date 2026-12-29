#![cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
#[test]
fn unqualified_host_refuses_before_opening_output_or_source() {
    // The input deliberately does not exist: platform admission precedes
    // source admission. A future actual host qualification changes this gate.
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_wang"))
        .args([
            "build-lib",
            "missing-wbc-session-input",
            "--session",
            "--out",
            "candidate",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("E_WBC_BUILD_SESSION_PLATFORM"));
    assert!(result.stdout.is_empty());
}
