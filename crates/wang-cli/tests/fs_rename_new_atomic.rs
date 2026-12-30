//! Adversarial held-source identity is not implemented by source VM/WBC or
//! hosted POSIX native: all must refuse before changing either path.
#![cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64"), all(windows, target_arch = "x86_64")))]
use std::{fs, path::{Path, PathBuf}, process::{Command, Output}};
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn invoke(exe: &Path, root: &Path, args: &[&str]) -> Output {
    let out = Command::new(exe).current_dir(root).env("WANG_SANDBOX", root).args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}"); out
}
#[test]
fn held_rename_unsupported_lanes_do_not_touch_paths() {
    let root = std::env::temp_dir().join(format!("wang-held-rename-refusal-{}", std::process::id()));
    fs::create_dir(&root).unwrap(); let scratch = Scratch(root.canonicalize().unwrap()); let root=&scratch.0;
    let probe = include_str!("../../../tests/FsRenameNewAtomicProbe.wang");
    fs::write(root.join("Probe.wang"),probe).unwrap(); fs::write(root.join("source"),[0,255,7]).unwrap();
    fs::write(root.join("occupied"),b"old").unwrap();
    let wang=Path::new(env!("CARGO_BIN_EXE_wang"));
    invoke(wang,root,&["check","Probe.wang","--ownership"]);
    for target in ["absent", "occupied"] {
        let out=invoke(wang,root,&["run","Probe.wang","--","source",target,"grant"]);
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(),"Unsupported");
    }
    fs::write(root.join("Refusal.test.wang"),r#"import FileSystem; @Test fn HeldRenameRefused() {
        FileSystem.grant("delete");
        const a=FileSystem.rename_new_atomic_result("source","absent");
        const b=FileSystem.rename_new_atomic_result("source","occupied");
        Assert(!Json.AsBool(Json.Get(a,"ok"))); AssertEq(Json.AsString(Json.Get(a,"kind")),"Unsupported");
        Assert(!Json.AsBool(Json.Get(b,"ok"))); AssertEq(Json.AsString(Json.Get(b,"kind")),"Unsupported");
    }"#).unwrap();
    let out=invoke(wang,root,&["test","Refusal.test.wang","--wbc","--strict","--result-json","-j","1"]);
    let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["scope"],"executed-wbc-tests"); assert_eq!(report["counts"]["passed"],1,"{report}");
    assert_eq!(report["counts"]["unsupported"],0,"{report}");
    #[cfg(unix)] {
        invoke(wang,root,&["build-bin","Probe.wang","--backend=native","--no-plugins","-o","native"]);
        for target in ["absent","occupied"] {
            let out=invoke(&root.join("native/Probe"),root,&["source",target,"grant"]);
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(),"Unsupported");
        }
    }
    assert_eq!(fs::read(root.join("source")).unwrap(),[0,255,7]);
    assert_eq!(fs::read(root.join("occupied")).unwrap(),b"old"); assert!(!root.join("absent").exists());
}
