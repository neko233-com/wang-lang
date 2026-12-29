//! Real source/WBC/native bounds refusal without reaching following code.
#[allow(dead_code)]
mod support;
use std::{fs, path::PathBuf, process::{Command,Output}};
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
}
fn cli(s:&Scratch,args:&[&str])->Output {
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(&s.0)
        .env("WANG_HOME",s.0.join("wang-home")).args(args).output().unwrap()
}
#[test]
fn concrete_list_range_bounds_traps_in_three_lanes() {
    let s=Scratch(support::exclusive_temp_dir("list-range-bounds"));
    fs::write(s.0.join("Main.wang"),"fn main() { const values:List<int32> = List.New(); values.Add(7); values.RemoveRange(0,2); Io.Println(\"unreachable\"); }").unwrap();
    let vm=cli(&s,&["run","Main.wang"]);
    support::wbc_archive(&s.0,"Main.wang","list.wanglib");
    let wbc=cli(&s,&["run","list.wanglib"]);
    let built=cli(&s,&["build","Main.wang","--no-plugins","-o","native"]);
    assert!(built.status.success(),"{built:?}");
    let pack:serde_json::Value=serde_json::from_slice(&fs::read(s.0.join("native/wang.pack.json")).unwrap()).unwrap();
    let path=pack["retention"]["image"]["file"].as_str().unwrap();
    let native=Command::new(s.0.join("native").join(path)).current_dir(&s.0).output().unwrap();
    for (name,output) in [("source",vm),("wbc",wbc),("native",native)] {
        assert_eq!(output.status.code(),Some(1),"{name}: {output:?}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("unreachable"),"{name}: {output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("E_TRAP_BOUNDS"),"{name}: {output:?}");
    }
}
