#[allow(dead_code)]
mod support;

use std::{fs, path::{Path,PathBuf}, process::{Command,Output}};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
}

fn run(root:&Path, native:bool, cache:Option<&Path>) -> Output {
    let mut cmd=Command::new(env!("CARGO_BIN_EXE_wang"));
    cmd.current_dir(root)
        .env("WANG_HOME",root.join("home"))
        .env("TMPDIR",root)
        .env("TEMP",root)
        .env_remove("WANG_AOT_CC")
        .args(["test","Probe.test.wang","--strict","--verbose","-j","1"]);
    if native { cmd.arg("--native"); }
    if let Some(cache)=cache { cmd.arg("--native-cache-dir").arg(cache); }
    cmd.output().unwrap()
}

fn assert_marker(out:&Output, marker:&str, native:bool) {
    assert!(out.status.success(),"{out:?}");
    let stdout=String::from_utf8_lossy(&out.stdout);
    assert!(stdout.lines().any(|line|line==marker),"{stdout}");
    assert!(stdout.lines().any(|line| {
        if native { line=="test Probe ... ok" }
        else { line.strip_prefix("test Probe ... ok (").and_then(|tail|tail.strip_suffix(" ms)")).is_some_and(|time|time.parse::<u64>().is_ok()) }
    }),"{stdout}");
    if native {
        assert!(String::from_utf8_lossy(&out.stderr).contains("persistent native-test executable cache bypassed"),"{out:?}");
    }
}

#[test]
fn legacy_opaque_cache_is_neither_opened_nor_modified_and_current_source_executes() {
    let scratch=Scratch(support::exclusive_temp_dir("native-legacy-cache"));
    let root=&scratch.0;
    let source=root.join("Probe.test.wang");
    let initial="@Test fn Probe() { Io.Println(\"fresh marker 1\"); }\n";
    fs::write(&source,initial).unwrap();
    let legacy=root.join("legacy");
    fs::create_dir(&legacy).unwrap();
    let artifact=legacy.join(format!("{}{}", "a".repeat(64), if cfg!(windows) {".exe"} else {".bin"}));
    let inert=b"not an executable";
    fs::write(&artifact,inert).unwrap();

    assert_marker(&run(root,false,None),"fresh marker 1",false);
    assert_marker(&run(root,true,Some(&legacy)),"fresh marker 1",true);
    assert_eq!(fs::read(&artifact).unwrap(),inert);
    assert_eq!(fs::read_dir(&legacy).unwrap().count(),1);

    // The previous cache key re-read source paths after checking, while
    // opaque executable hits skipped codegen. Use fresh checked source,
    // even when the file length is unchanged from a prior successful run.
    let changed=initial.replace("marker 1","marker 2");
    assert_eq!(changed.len(),initial.len());
    fs::write(&source,&changed).unwrap();
    assert_marker(&run(root,false,None),"fresh marker 2",false);
    assert_marker(&run(root,true,Some(&legacy)),"fresh marker 2",true);
    assert_eq!(fs::read(&artifact).unwrap(),inert);
    assert_eq!(fs::read_dir(&legacy).unwrap().count(),1);

    // A path occupied by a non-directory would have caused the old cache
    // publication to fail. Ordinary execution must ignore it entirely.
    let occupied=root.join("legacy-occupied");
    fs::write(&occupied,b"keep").unwrap();
    assert_marker(&run(root,true,Some(&occupied)),"fresh marker 2",true);
    assert_eq!(fs::read(&occupied).unwrap(),b"keep");
}
