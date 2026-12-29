#![cfg(any(target_os="macos",all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("private-pod-tree"))}}impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli(dir:&Path,args:&[&str])->Output{Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env("CWANG","0").env("TMPDIR",dir).env("TMP",dir).env("TEMP",dir).args(args).output().unwrap()}
#[test]fn actual_private_nested_pod_three_backends_and_layout_ast(){
    let s=Scratch::new();let file="PrivatePodTree.test.wang";fs::write(s.0.join(file),include_str!("../../../tests/PrivatePodTree.test.wang")).unwrap();
    for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
        let mut args=vec!["test",file];args.extend_from_slice(flags);let out=cli(&s.0,&args);
        let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));assert!(out.status.success(),"{text}");
        if flags.contains(&"--result-json"){let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();assert_eq!(report["counts"]["passed"],1);assert_eq!(report["counts"]["unsupported"],0);assert_eq!(report["counts"]["skipped"],0);}
        else{assert!(text.contains("1 passed, 0 failed, 0 unsupported"),"{text}");}
    }
    let out=cli(&s.0,&["layout",file,"--type","Pose","--json"]);assert!(out.status.success(),"{out:?}");
    let layout:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();let pose=&layout["types"][0];assert_eq!(pose["size"],32);assert_eq!(pose["align"],8);assert_eq!(pose["fields"][1]["offset"],8);assert_eq!(pose["fields"][1]["size"],16);assert_eq!(pose["fields"][2]["offset"],24);
    let out=cli(&s.0,&["ast",file,"--json"]);assert!(out.status.success(),"{out:?}");
    let ast:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();let pose=ast["items"].as_array().unwrap().iter().find(|i|i["name"]=="Pose").unwrap();assert_eq!(pose["private"],true);assert_eq!(pose["is_pub"],false);
}
