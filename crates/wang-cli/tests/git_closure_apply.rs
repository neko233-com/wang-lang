//! Exact recursive closure apply; local named origins only, no public transport.
#![cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64"),windows))]
#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use sha2::{Digest,Sha256};

struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("git-closure-apply"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn git(dir:&Path,args:&[&str])->String{
    let out=Command::new("git").current_dir(dir).env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
        .env("GIT_CONFIG_COUNT","0").env("GIT_TERMINAL_PROMPT","0").env("GIT_ALLOW_PROTOCOL","file")
        .env("GIT_AUTHOR_NAME","fixture").env("GIT_AUTHOR_EMAIL","fixture@example.invalid")
        .env("GIT_COMMITTER_NAME","fixture").env("GIT_COMMITTER_EMAIL","fixture@example.invalid")
        .args(args).output().unwrap();
    assert!(out.status.success(),"{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
fn wang(app:&Path,home:&Path,protocol:&str,args:&[&str])->Output{
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(app).env("WANG_HOME",home).env("GIT_ALLOW_PROTOCOL",protocol)
        .env("GIT_TERMINAL_PROMPT","0").env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL","/dev/null")
        .env("GIT_CONFIG_COUNT","0").env("CWANG","0").args(args).output().unwrap()
}
fn pass(out:Output)->Output{assert!(out.status.success(),"{out:?}");out}
fn refuse(out:Output,code:&str){
    assert!(!out.status.success(),"{out:?}");
    let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
    assert!(text.contains(code),"{text}");
}
fn package(dir:&Path,name:&str,deps:&str,source:&str){
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("wang.toml"),format!("[package]\nname='{name}'\nentry='main.wang'\n{deps}")).unwrap();
    fs::write(dir.join("main.wang"),source).unwrap();
}
fn init(dir:&Path){git(dir,&["init","-q","--initial-branch=main","--template="]);}
fn commit(dir:&Path)->String{git(dir,&["add","wang.toml","main.wang"]);if dir.join("wang.lock").exists(){git(dir,&["add","wang.lock"]);}git(dir,&["commit","-qm","fixture"]);git(dir,&["rev-parse","HEAD"])}
fn url(dir:&Path)->String{format!("file://{}",dir.canonicalize().unwrap().to_string_lossy().replace('%',"%25").replace(' ',"%20"))}
fn published(home:&Path)->usize{
    match fs::read_dir(home.join("pkg").join("installed-v1")){Ok(entries)=>entries.count(),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>0,Err(e)=>panic!("{e}")}
}
#[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
#[test]
fn exact_recursive_apply_requires_each_tuple_before_publish(){
    let scratch=Scratch::new();let root=&scratch.0;
    let leaf=root.join("leaf");let parent=root.join("parent");let app=root.join("app");let home=root.join("home");
    package(&leaf,"leaf","","pub fn Value()->int32{return 7;}\n");init(&leaf);let old=commit(&leaf);
    fs::write(leaf.join("main.wang"),"pub fn Value()->int32{return 9;}\n").unwrap();
    let tip=commit(&leaf);assert_ne!(old,tip);let leaf_url=url(&leaf);
    package(&parent,"parent",&format!("[dependencies]\nLeafFixture={{git='{leaf_url}',branch='main'}}\n"),
        "import LeafFixture;\npub fn Value()->int32{return LeafFixture.Value();}\n");
    fs::write(parent.join("wang.lock"),format!("version=3\n[[packages]]\nname='LeafFixture'\ngit='{leaf_url}'\nselector='branch'\ntag='main'\ncommit='{old}'\n")).unwrap();
    init(&parent);let parent_commit=commit(&parent);git(&parent,&["tag","v1.0.0"]);let parent_url=url(&parent);
    package(&app,"app",&format!("[dependencies]\nParentFixture={{git='{parent_url}',tag='v1.0.0'}}\n"),
        "import ParentFixture;\nfn main(){Io.Println(ParentFixture.Value());}\n");
    let plan=pass(wang(&app,&home,"file",&["get",".","--install","ParentFixture","--commit",&parent_commit,"--closure-plan"])).stdout;
    let parsed:serde_json::Value=serde_json::from_slice(&plan).unwrap();
    assert_eq!(parsed["complete"],false);assert_eq!(parsed["sources"].as_array().unwrap().len(),1);
    assert!(!app.join("wang.lock").exists());assert_eq!(published(&home),0);
    fs::write(app.join("plan.json"),&plan).unwrap();
    let mut policy=serde_json::json!({"format":"wang-git-closure-policy/1","plan_sha256":format!("{:x}",Sha256::digest(&plan)),
        "limits":{"sources":2,"stage_bytes":16777216,"file_bytes":2097152,"seconds":30},
        "sources":[{"origin":parent_url.clone(),"selector":"tag","reference":"v1.0.0","commit":parent_commit.clone(),"reachable":false}]});
    fs::write(app.join("policy.json"),serde_json::to_vec_pretty(&policy).unwrap()).unwrap();
    let apply=["get",".","--install","ParentFixture","--commit",&parent_commit,"--closure","--closure-plan-file","plan.json","--closure-policy","policy.json"];
    // Parent stage may be fully acquired, but discovered missing leaf must
    // have its own exact authorization before contacting that origin.
    refuse(wang(&app,&home,"file",&apply),"E_GIT_CLOSURE_POLICY");
    assert!(!app.join("wang.lock").exists());assert_eq!(published(&home),0);
    let pkg=home.join("pkg");
    if pkg.exists(){assert!(!fs::read_dir(&pkg).unwrap().any(|entry|entry.unwrap().file_name().to_string_lossy().starts_with(".wang-git-install-")));}
    policy["sources"].as_array_mut().unwrap().push(serde_json::json!({"origin":leaf_url.clone(),"selector":"branch","reference":"main","commit":old.clone(),"reachable":true}));
    fs::write(app.join("policy.json"),serde_json::to_vec_pretty(&policy).unwrap()).unwrap();
    pass(wang(&app,&home,"file",&apply));
    let bytes=fs::read(app.join("wang.lock")).unwrap();let lock=String::from_utf8(bytes.clone()).unwrap();
    assert!(lock.contains("version = 3"));assert_eq!(lock.matches("[[packages]]").count(),2);
    assert!(lock.contains(&parent_commit)&&lock.contains(&old)&&!lock.contains(&tip));assert_eq!(published(&home),2);
    pass(wang(&app,&home,"none",&["check",".","--ownership"]));
    assert_eq!(pass(wang(&app,&home,"none",&["run","."])).stdout,b"7\n");
    let warm=pass(wang(&app,&home,"none",&["get",".","--install","ParentFixture","--commit",&parent_commit,"--closure-plan"])).stdout;
    let parsed:serde_json::Value=serde_json::from_slice(&warm).unwrap();
    assert_eq!(parsed["complete"],true);assert_eq!(parsed["sources"].as_array().unwrap().len(),2);
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(),bytes);
    // The cold plan is now stale; never reacquire or rewrite the lock.
    refuse(wang(&app,&home,"file",&apply),"E_GIT_CLOSURE_POLICY");
    assert_eq!(fs::read(app.join("wang.lock")).unwrap(),bytes);assert_eq!(published(&home),2);
}

#[cfg(windows)]
#[test]
fn cold_closure_windows_refuses_before_root_or_cache_effects(){
    let scratch=Scratch::new();let app=scratch.0.join("app");let home=scratch.0.join("home");
    package(&app,"app","[dependencies]\nParentFixture={git='https://example.invalid/owner/repo',tag='v1.0.0'}\n","fn main(){}\n");
    let commit="a".repeat(40);
    // Intentionally absent plan/policy. Platform refusal must win before
    // reading them or creating any Wang home, lock, stage or network client.
    refuse(wang(&app,&home,"none",&["get",".","--install","ParentFixture","--commit",&commit,"--closure",
        "--closure-plan-file","plan.json","--closure-policy","policy.json"]),"E_GIT_CLOSURE_SCOPE");
    assert!(!home.exists());assert!(!app.join("wang.lock").exists());
    assert!(!app.join("plan.json").exists()&&!app.join("policy.json").exists());
}
