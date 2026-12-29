//! Same existing packed source fixtures, strict real three-lane executions.
#![cfg(any(target_os="macos",all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("packed-wbc-corpus"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli(dir:&Path,args:&[&str])->Output{
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env("CWANG","0").env("TMPDIR",dir).env("TEMP",dir).env("TMP",dir).args(args).output().unwrap()
}
#[test]
fn actual_packed_owner_window_and_packet_corpus(){
    let s=Scratch::new();
    let fixtures=[
        ("PackedList",include_str!("../../../tests/ContainersPackedList.test.wang"),false),
        ("ReadSpan",include_str!("../../../tests/fixtures/PackedFloat32ReadSpan.wang"),true),
        ("WriteSpan",include_str!("../../../tests/fixtures/PackedFloat32WriteSpan.wang"),true),
        ("Reborrow",include_str!("../../../tests/fixtures/PackedFloat32WriteReborrow.wang"),true),
        ("CopyFrom",include_str!("../../../tests/fixtures/PackedFloat32CrossWindowCopy.wang"),true),
        ("CopyWithin",include_str!("../../../tests/fixtures/PackedFloat32CopyWithin.wang"),true),
        ("Packets",include_str!("../../../tests/fixtures/CheckedPackedFloat32Packets.wang"),true),
        ("IntOwnerViews",include_str!("../../../tests/fixtures/PackedInt32Uint32OwnerViews.wang"),true),
    ];
    for (name,source,wrap) in fixtures{
        let path=format!("{name}.test.wang");
        let source=if wrap{assert_eq!(source.matches("fn main()").count(),1);format!("{}\n@Test fn Probe(){{packedProbe();}}\n",source.replace("fn main()","fn packedProbe()"))}else{source.to_owned()};
        fs::write(s.0.join(&path),source).unwrap();
        let mut expected=None;
        for flags in [&["--strict","--result-json","-j1"][..],&["--strict","--wbc","--result-json","-j1"][..],&["--strict","--native","-j1"][..]]{
            let mut args=vec!["test",path.as_str()];args.extend_from_slice(flags);
            let out=cli(&s.0,&args);let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success(),"{name} {flags:?}: {text}");
            if flags.contains(&"--result-json"){
                let report:serde_json::Value=serde_json::from_slice(&out.stdout).unwrap();assert_eq!(report["counts"]["passed"],1,"{text}");assert_eq!(report["counts"]["unsupported"],0);assert_eq!(report["counts"]["skipped"],0);
                let output=report["files"][0]["cases"][0]["output"].as_str().unwrap().to_owned();
                if let Some(vm)=&expected{assert_eq!(&output,vm,"{name} VM/WBC output mismatch");}else{expected=Some(output);}
            }else{assert!(text.contains("1 passed, 0 failed, 0 unsupported"),"{name}: {text}");}
        }
    }
}
