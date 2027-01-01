//! One exact v3 local owner plus a separately ordinary dependency-free leaf.
#![cfg(unix)]
#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use sha2::{Digest,Sha256};
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("git-mixed-leaves"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn git(dir:&Path,args:&[&str])->String{
    let out=Command::new("git").current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM","1").env("GIT_CONFIG_GLOBAL",dir.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT","0").env("GIT_TERMINAL_PROMPT","0")
        .env("GIT_AUTHOR_NAME","fixture").env("GIT_AUTHOR_EMAIL","fixture@example.invalid")
        .env("GIT_COMMITTER_NAME","fixture").env("GIT_COMMITTER_EMAIL","fixture@example.invalid")
        .args(args).output().unwrap();
    assert!(out.status.success(),"{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
fn controlled(cmd:&mut Command,app:&Path,home:&Path,protocol:&str){
    cmd.current_dir(app).env("WANG_HOME",home).env("GIT_ALLOW_PROTOCOL",protocol)
        .env("GIT_TERMINAL_PROMPT","0").env("GIT_CONFIG_NOSYSTEM","1")
        .env("GIT_CONFIG_GLOBAL",app.join("empty.gitconfig")).env("GIT_CONFIG_COUNT","0").env("CWANG","0");
}
fn wang(app:&Path,home:&Path,protocol:&str,args:&[&str])->Output{
    let mut cmd=Command::new(env!("CARGO_BIN_EXE_wang"));controlled(&mut cmd,app,home,protocol);cmd.args(args).output().unwrap()
}
fn pass(out:Output)->Output{assert!(out.status.success(),"{out:?}");out}
fn refuse(out:Output){
    assert!(!out.status.success(),"{out:?}");
    let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("E_GIT_PACKAGE_")||text.contains("mixed ordinary leaf"),"{text}");
}
fn package(dir:&Path,name:&str,deps:&str,source:&str){
    fs::create_dir_all(dir).unwrap();fs::write(dir.join("empty.gitconfig"),"").unwrap();
    fs::write(dir.join("wang.toml"),format!("[package]\nname='{name}'\nentry='main.wang'\n{deps}")).unwrap();
    fs::write(dir.join("main.wang"),source).unwrap();
}
#[test]
fn exact_local_owner_and_ordinary_leaf_share_only_declared_edges(){
    if let Some(root)=std::env::var_os("WANG_B2_RECEIPT_APP"){
        let app=PathBuf::from(root).canonicalize().unwrap();
        let bridge=app.parent().unwrap().join("bridge").canonicalize().unwrap();
        let leaf=app.parent().unwrap().join("leaf").canonicalize().unwrap();
        let project=wang_core::manifest::Project::discover(&app).unwrap();
        let loaded=wang_core::loader::load(&project,None).unwrap();
        let receipt=loaded.mixed_exact_owner_receipt().expect("same checked mixed local owner receipt");
        assert_eq!(receipt["scope"],"mixed-exact-local-owner-plus-leaves/1");
        assert_eq!(receipt["application"],app.to_str().unwrap());
        assert_eq!(receipt["local_owner"],bridge.to_str().unwrap());
        assert_eq!(receipt["local_alias"],"BridgeFixture");assert_eq!(receipt["network"],false);
        assert_eq!(receipt["declaring_lock_sha256"],format!("{:x}",Sha256::digest(fs::read(bridge.join("wang.lock")).unwrap())));
        let edges=receipt["git_edges"].as_array().unwrap();assert_eq!(edges.len(),1);
        assert_eq!(edges[0]["declaring"],bridge.to_str().unwrap());assert_eq!(edges[0]["alias"],"FixtureGit");
        assert_eq!(edges[0]["commit"],std::env::var("WANG_B2_COMMIT").unwrap());
        let leaves=receipt["local_leaf_owners"].as_array().unwrap();assert_eq!(leaves.len(),1);
        assert_eq!(leaves[0]["local_alias"],"LeafFixture");assert_eq!(leaves[0]["local_owner"],leaf.to_str().unwrap());
        assert_eq!(leaves[0]["lock_present"],false);
        assert_eq!(leaves[0]["manifest_sha256"],format!("{:x}",Sha256::digest(fs::read(leaf.join("wang.toml")).unwrap())));
        let root=&loaded.modules[loaded.entry];let b=&loaded.modules[root.aliases["BridgeFixture"]];
        let l=&loaded.modules[root.aliases["LeafFixture"]];let remote=&loaded.modules[b.aliases["FixtureGit"]];
        assert_eq!(b.package_root,bridge);assert_eq!(l.package_root,leaf);
        assert_eq!(edges[0]["package"],remote.package_root.to_str().unwrap());
        assert_ne!(l.package_root,remote.package_root);
        assert!(!app.join("wang.lock").exists());assert!(!leaf.join("wang.lock").exists());
        println!("mixed exact plus independent ordinary leaf receipt: PASS");return
    }
    let scratch=Scratch::new();let root=&scratch.0;
    let origin=root.join("origin");let bridge=root.join("bridge");let leaf=root.join("leaf");let app=root.join("app");let home=root.join("home");
    package(&origin,"remote","","pub fn Value()->int32{return 7;}\n");
    git(&origin,&["init","-q","--initial-branch=main","--template="]);git(&origin,&["add","wang.toml","main.wang"]);git(&origin,&["commit","-qm","fixture"]);
    let commit=git(&origin,&["rev-parse","HEAD"]);
    let url=format!("file://{}",origin.canonicalize().unwrap().to_string_lossy().replace('%',"%25").replace(' ',"%20"));
    package(&bridge,"bridge",&format!("[dependencies]\nFixtureGit={{git='{url}',branch='main'}}\n"),"import FixtureGit;\npub fn Value()->int32{return FixtureGit.Value();}\n");
    pass(wang(&bridge,&home,"file",&["get",".","--install","FixtureGit","--commit",&commit]));
    let owner_lock=fs::read(bridge.join("wang.lock")).unwrap();
    package(&leaf,"leaf","","pub fn Double(value:int32)->int32{return value*2;}\n");
    let deps="[dependencies]\nBridgeFixture={path='../bridge'}\nLeafFixture={path='../leaf'}\n";
    let source="import BridgeFixture;\nimport LeafFixture;\nfn main(){Io.Println(LeafFixture.Double(BridgeFixture.Value()));}\n";
    package(&app,"app",deps,source);
    pass(wang(&app,&home,"none",&["check",".","--ownership"]));
    assert_eq!(pass(wang(&app,&home,"none",&["run","."])).stdout,b"14\n");
    let mut receipt=Command::new(std::env::current_exe().unwrap());controlled(&mut receipt,&app,&home,"none");
    receipt.env("WANG_B2_RECEIPT_APP",&app).env("WANG_B2_COMMIT",&commit);
    let child=pass(receipt.args(["--exact","exact_local_owner_and_ordinary_leaf_share_only_declared_edges","--nocapture"]).output().unwrap());
    assert!(String::from_utf8_lossy(&child.stdout).contains("mixed exact plus independent ordinary leaf receipt: PASS"),"{child:?}");
    let leaf_manifest=fs::read(leaf.join("wang.toml")).unwrap();
    fs::write(leaf.join("wang.toml"),"[package]\nname='leaf'\nentry='main.wang'\n[dependencies]\nExtraFixture={path='../bridge'}\n").unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::write(leaf.join("wang.toml"),&leaf_manifest).unwrap();
    fs::write(leaf.join("wang.lock"),"version = 2\n").unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::remove_file(leaf.join("wang.lock")).unwrap();
    let manifest=fs::read(app.join("wang.toml")).unwrap();
    fs::write(app.join("wang.toml"),format!("[package]\nname='app'\nentry='main.wang'\n{deps}DuplicateFixture={{path='../leaf'}}\n")).unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::write(app.join("wang.toml"),&manifest).unwrap();
    fs::write(app.join("wang.toml"),format!("[package]\nname='app'\nentry='main.wang'\n{deps}SecondOwnerFixture={{path='../bridge'}}\n")).unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::write(app.join("wang.toml"),&manifest).unwrap();
    let redirected=root.join("redirected");std::os::unix::fs::symlink(&leaf,&redirected).unwrap();
    fs::write(app.join("wang.toml"),"[package]\nname='app'\nentry='main.wang'\n[dependencies]\nBridgeFixture={path='../bridge'}\nLeafFixture={path='../redirected'}\n").unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::write(app.join("wang.toml"),&manifest).unwrap();
    fs::write(app.join("main.wang"),"import BridgeFixture;\nimport \"../leaf/main.wang\" as Escaped;\nfn main(){Io.Println(Escaped.Double(BridgeFixture.Value()));}\n").unwrap();
    refuse(wang(&app,&home,"none",&["check",".","--ownership"]));fs::write(app.join("main.wang"),source).unwrap();
    assert_eq!(pass(wang(&app,&home,"none",&["run","."])).stdout,b"14\n");
    assert_eq!(fs::read(bridge.join("wang.lock")).unwrap(),owner_lock);
    assert!(!app.join("wang.lock").exists());assert!(!leaf.join("wang.lock").exists());
    // Pure-local two-leaf app remains on the ordinary path resolver.
    let other=root.join("other");let pure=root.join("pure");
    package(&other,"other","","pub fn Value()->int32{return 2;}\n");
    package(&pure,"pure","[dependencies]\nLeafFixture={path='../leaf'}\nOtherFixture={path='../other'}\n",
        "import LeafFixture;\nimport OtherFixture;\nfn main(){Io.Println(LeafFixture.Double(OtherFixture.Value()));}\n");
    assert_eq!(pass(wang(&pure,&home,"none",&["run","."])).stdout,b"4\n");
}
