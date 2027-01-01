//! Actual mixed local-owner/exact installed Git consumer, tiny file origin.
#![cfg(unix)]
#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use sha2::{Digest,Sha256};

struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("git-mixed-owner"))}}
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
fn controlled(command:&mut Command,app:&Path,home:&Path,protocol:&str){
    command.current_dir(app).env("WANG_HOME",home).env("GIT_ALLOW_PROTOCOL",protocol)
        .env("GIT_TERMINAL_PROMPT","0").env("GIT_CONFIG_NOSYSTEM","1")
        .env("GIT_CONFIG_GLOBAL",app.join("empty.gitconfig")).env("GIT_CONFIG_COUNT","0")
        .env("CWANG","0");
}
fn wang(app:&Path,home:&Path,protocol:&str,args:&[&str])->Output{
    let mut command=Command::new(env!("CARGO_BIN_EXE_wang"));
    controlled(&mut command,app,home,protocol);
    command.args(args).output().unwrap()
}
fn package(dir:&Path,name:&str,deps:&str,source:&str){
    fs::create_dir_all(dir).unwrap();fs::write(dir.join("empty.gitconfig"),"").unwrap();
    fs::write(dir.join("wang.toml"),format!("[package]\nname='{name}'\nentry='main.wang'\n{deps}")).unwrap();
    fs::write(dir.join("main.wang"),source).unwrap();
}
fn pass(out:Output)->Output{assert!(out.status.success(),"{out:?}");out}
fn refused(out:Output){
    assert!(!out.status.success(),"{out:?}");
    let text=format!("{}{}",String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("E_GIT_PACKAGE_")||text.contains("local v3 lock"),"{text}");
}
#[test]
fn exact_local_owner_consumes_its_v3_git_lock_offline(){
    // Separate test process gives the direct loader witness the same isolated
    // environment as the real CLI, without changing process-wide variables.
    if let Some(root)=std::env::var_os("WANG_B1_RECEIPT_APP"){
        let app=PathBuf::from(root).canonicalize().unwrap();
        let declaring=app.parent().unwrap().join("bridge").canonicalize().unwrap();
        let project=wang_core::manifest::Project::discover(&app).unwrap();
        let loaded=wang_core::loader::load(&project,None).unwrap();
        let receipt=loaded.mixed_exact_owner_receipt().expect("same ordinary checked loader provenance");
        assert_eq!(receipt["scope"],"mixed-exact-local-owner/1");
        assert_eq!(receipt["application"],app.to_str().unwrap());
        assert_eq!(receipt["local_owner"],declaring.to_str().unwrap());
        assert_eq!(receipt["local_alias"],"BridgeFixture");
        assert_eq!(receipt["declaring_lock_sha256"],std::env::var("WANG_B1_LOCK").unwrap());
        assert_eq!(receipt["network"],false);
        let edges=receipt["git_edges"].as_array().unwrap();assert_eq!(edges.len(),3);
        let edge=edges.iter().find(|edge|edge["declaring"]==declaring.to_str().unwrap()&&edge["alias"]=="FixtureGit").unwrap();
        assert_eq!(edge["declaring"],declaring.to_str().unwrap());
        assert_eq!(edge["alias"],"FixtureGit");
        assert_eq!(edge["origin"],std::env::var("WANG_B1_ORIGIN").unwrap());
        assert_eq!(edge["selector"],"branch");assert_eq!(edge["reference"],"main");
        assert_eq!(edge["commit"],std::env::var("WANG_B1_COMMIT").unwrap());
        assert!(edge["subdir"].is_null());
        let root_unit=&loaded.modules[loaded.entry];
        let local=&loaded.modules[root_unit.aliases["BridgeFixture"]];
        let remote=&loaded.modules[local.aliases["FixtureGit"]];
        let relay=&loaded.modules[local.aliases["RelayFixture"]];
        assert_eq!(relay.aliases["FixtureGit"],local.aliases["FixtureGit"]);
        let relay_edge=edges.iter().find(|edge|edge["declaring"]==declaring.to_str().unwrap()&&edge["alias"]=="RelayFixture").unwrap();
        assert_eq!(relay_edge["package"],relay.package_root.to_str().unwrap());
        assert_eq!(relay_edge["origin"],std::env::var("WANG_B1_RELAY_ORIGIN").unwrap());
        assert_eq!(relay_edge["commit"],std::env::var("WANG_B1_RELAY_COMMIT").unwrap());
        assert_eq!(relay_edge["selector"],"branch");assert_eq!(relay_edge["reference"],"main");
        let shared=edges.iter().find(|edge|edge["declaring"]==relay.package_root.to_str().unwrap()&&edge["alias"]=="FixtureGit").unwrap();
        assert_eq!(shared["package"],edge["package"]);assert_eq!(shared["origin"],edge["origin"]);
        assert_eq!(shared["selector"],edge["selector"]);assert_eq!(shared["reference"],edge["reference"]);
        assert_eq!(shared["commit"],edge["commit"]);assert_eq!(shared["subdir"],edge["subdir"]);
        assert_eq!(local.package_root,declaring);
        assert_ne!(root_unit.package_root,local.package_root);
        assert_ne!(local.package_root,remote.package_root);
        assert_eq!(edge["package"],remote.package_root.to_str().unwrap());
        assert!(!app.join("wang.lock").exists());
        println!("mixed exact checked owner receipt: PASS");
        return
    }
    let s=Scratch::new();let origin=s.0.join("origin");let bridge=s.0.join("bridge");
    let relay=s.0.join("relay");let app=s.0.join("app");let home=s.0.join("home");
    package(&origin,"leaf","","pub class Token { value:int32; }\npub fn Make()->Token{return new Token{value:7};}\npub fn Read(t:Token)->int32{return t.value;}\n");
    git(&origin,&["init","-q","--initial-branch=main","--template="]);
    git(&origin,&["add","wang.toml","main.wang"]);git(&origin,&["commit","-qm","fixture"]);
    let commit=git(&origin,&["rev-parse","HEAD"]);
    let url=format!("file://{}",origin.canonicalize().unwrap().to_string_lossy().replace('%',"%25").replace(' ',"%20"));
    package(&relay,"relay",&format!("[dependencies]\nFixtureGit={{git='{url}',branch='main'}}\n"),
        "import FixtureGit;\npub fn Read(t:FixtureGit.Token)->int32{return FixtureGit.Read(t);}\n");
    fs::write(relay.join("wang.lock"),format!("version=3\n[[packages]]\nname='FixtureGit'\ngit='{url}'\nselector='branch'\ntag='main'\ncommit='{commit}'\n")).unwrap();
    git(&relay,&["init","-q","--initial-branch=main","--template="]);
    git(&relay,&["add","wang.toml","wang.lock","main.wang"]);git(&relay,&["commit","-qm","relay"]);
    let relay_commit=git(&relay,&["rev-parse","HEAD"]);
    let relay_url=format!("file://{}",relay.canonicalize().unwrap().to_string_lossy().replace('%',"%25").replace(' ',"%20"));
    package(&bridge,"bridge",&format!("[dependencies]\nFixtureGit={{git='{url}',branch='main'}}\nRelayFixture={{git='{relay_url}',branch='main'}}\n"),
        "import FixtureGit;\nimport RelayFixture;\npub fn Make()->FixtureGit.Token{return FixtureGit.Make();}\npub fn Read(t:FixtureGit.Token)->int32{return RelayFixture.Read(t);}\n");
    pass(wang(&bridge,&home,"file",&["get",".","--install","FixtureGit","--commit",&commit,"--install","RelayFixture","--commit",&relay_commit]));
    let lock=fs::read(bridge.join("wang.lock")).unwrap();
    let lock_text=std::str::from_utf8(&lock).unwrap();
    assert!(lock_text.contains("version = 3"));
    assert_eq!(lock_text.matches("[[packages]]").count(),2,"flat exact lock deduplicates the shared leaf key");
    package(&app,"app","[dependencies]\nBridgeFixture={path='../bridge'}\n",
        "import BridgeFixture;\nfn main(){const token=BridgeFixture.Make(); Io.Println(BridgeFixture.Read(token));}\n");
    pass(wang(&app,&home,"none",&["check",".","--ownership"]));
    let run=pass(wang(&app,&home,"none",&["run","."]));
    assert_eq!(run.stdout,b"7\n");
    let mut receipt=Command::new(std::env::current_exe().unwrap());
    controlled(&mut receipt,&app,&home,"none");
    receipt.env("WANG_B1_RECEIPT_APP",&app).env("WANG_B1_ORIGIN",&url)
        .env("WANG_B1_COMMIT",&commit).env("WANG_B1_LOCK",format!("{:x}",Sha256::digest(&lock)))
        .env("WANG_B1_RELAY_ORIGIN",&relay_url).env("WANG_B1_RELAY_COMMIT",&relay_commit);
    let child=pass(receipt.args(["--exact","exact_local_owner_consumes_its_v3_git_lock_offline","--nocapture"]).output().unwrap());
    assert!(String::from_utf8_lossy(&child.stdout).contains("mixed exact checked owner receipt: PASS"),"{child:?}");
    // Warm repeat remains exact and does not synthesize a root lock.
    assert_eq!(pass(wang(&app,&home,"none",&["run","."])).stdout,b"7\n");
    assert_eq!(fs::read(bridge.join("wang.lock")).unwrap(),lock);
    assert!(!app.join("wang.lock").exists());
    // Outer get is not a mixed install or lock writer.
    refused(wang(&app,&home,"none",&["get","."]));assert!(!app.join("wang.lock").exists());
    let local_only=wang(&app,&home,"none",&["package-graph",".","--json"]);
    assert!(!local_only.status.success(),"{local_only:?}");
    let graph:serde_json::Value=serde_json::from_slice(&local_only.stdout).unwrap();
    assert_eq!(graph["ok"],false);
    // Existing exact snapshots only: absent cache, wrong pin and redirected
    // local owner must fail without fetching or fabricating lock bytes.
    let empty=s.0.join("empty-home");
    refused(wang(&app,&empty,"none",&["check",".","--ownership"]));
    assert!(!empty.exists());
    let bad=String::from_utf8(lock.clone()).unwrap().replace(&commit,"1111111111111111111111111111111111111111");
    fs::write(bridge.join("wang.lock"),bad).unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    fs::write(bridge.join("wang.lock"),&lock).unwrap();
    let mut dormant=lock.clone();
    dormant.extend_from_slice(format!("\n[[packages]]\nname='DormantFixture'\ngit='{url}'\nselector='branch'\ntag='main'\ncommit='{commit}'\n").as_bytes());
    fs::write(bridge.join("wang.lock"),dormant).unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    fs::write(bridge.join("wang.lock"),"version = [\n").unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    // Metadata only: a sparse logical extent one byte over the 1 MiB cap.
    fs::File::create(bridge.join("wang.lock")).unwrap().set_len(1024*1024+1).unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    fs::remove_file(bridge.join("wang.lock")).unwrap();
    let redirected_lock=s.0.join("alternate.lock");
    fs::write(&redirected_lock,&lock).unwrap();
    std::os::unix::fs::symlink(&redirected_lock,bridge.join("wang.lock")).unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    assert_eq!(fs::read(&redirected_lock).unwrap(),lock);
    fs::remove_file(bridge.join("wang.lock")).unwrap();
    fs::write(bridge.join("wang.lock"),&lock).unwrap();
    fs::write(app.join("wang.lock"),"version=1\n").unwrap();
    refused(wang(&app,&home,"none",&["check",".","--ownership"]));
    fs::remove_file(app.join("wang.lock")).unwrap();
    let redirected=s.0.join("redirected");
    std::os::unix::fs::symlink(&bridge,s.0.join("link")).unwrap();
    package(&redirected,"redirected","[dependencies]\nBridgeFixture={path='../link'}\n",
        "import BridgeFixture;\nfn main(){const token=BridgeFixture.Make();Io.Println(BridgeFixture.Read(token));}\n");
    refused(wang(&redirected,&home,"none",&["check",".","--ownership"]));
    assert!(!redirected.join("wang.lock").exists());
    // Nearby ordinary path-only behavior and local package-graph stay intact.
    let pure=s.0.join("pure");let plain=pure.join("plain");
    package(&plain,"plain","","pub fn Value()->int32{return 3;}\n");
    package(&pure,"pure","[dependencies]\nPlainFixture={path='plain'}\n",
        "import PlainFixture;\nfn main(){Io.Println(PlainFixture.Value());}\n");
    pass(wang(&pure,&home,"none",&["check",".","--ownership"]));
    let graph:serde_json::Value=serde_json::from_slice(&pass(wang(&pure,&home,"none",&["package-graph",".","--json"])).stdout).unwrap();
    assert_eq!(graph["ok"],true);
    assert!(!pure.join("wang.lock").exists());assert!(!app.join("wang.lock").exists());
    assert_eq!(fs::read(bridge.join("wang.lock")).unwrap(),lock);
}
