//! Actual stock0 source, WBC and native confined fresh-class lexical moves.
#![cfg(all(target_os="macos",target_arch="aarch64"))]
use std::{fs,path::PathBuf,process::Command};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn checked_class_move_branch_and_nested_cleanup_three_lanes(){
 let s=Scratch(support::exclusive_temp_dir("native-shared-class-move"));
 fs::write(s.0.join("SharedClassMove.test.wang"),include_str!("../../../tests/fixtures/SharedClassMove.test.wang.txt")).unwrap();
 for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
  let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0).env("CWANG","0").env("WANG_SANDBOX",&s.0).env("TMPDIR",&s.0).env("TEMP",&s.0).env("TMP",&s.0).args(["test","SharedClassMove.test.wang"]).args(flags).output().unwrap();
  let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));assert!(out.status.success(),"{text}");
  if flags.contains(&"--result-json"){let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();assert_eq!(report["counts"]["passed"],5,"{text}");assert_eq!(report["counts"]["unsupported"],0,"{text}");assert_eq!(report["counts"]["skipped"],0,"{text}");}
  else{assert!(text.contains("5 passed, 0 failed, 0 unsupported"),"{text}");}
 }
 fs::write(s.0.join("SourceClassMovedNegative.wang"),include_str!("../../../tests/fixtures/SourceClassMovedNegative.wang.txt")).unwrap();
 let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0).env("CWANG","0").args(["check","SourceClassMovedNegative.wang"]).output().unwrap();
 let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));assert!(!out.status.success()&&text.contains("E_MOVE_USE"),"{text}");
}
