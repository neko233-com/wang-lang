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

#[cfg(any(target_os="linux",all(target_os="macos",target_arch="aarch64")))]
#[test]
fn cold_historical_root_member_closure_consumed_by_exact_local_owner(){
    let scratch=Scratch::new(); let root=&scratch.0;
    let leaf=root.join("leaf"); let parent=root.join("monorepo");
    let member=parent.join("member"); let bridge=root.join("bridge");
    let app=root.join("app"); let home=root.join("home");

    // Two tiny independent repositories with real named branch history.
    package(&leaf,"leaf","","pub class Token { value:int32; }\npub fn Make()->Token{return new Token{value:7};}\npub fn Read(t:Token)->int32{return t.value;}\n");
    init(&leaf); let leaf_old=commit(&leaf);
    fs::write(leaf.join("main.wang"),"pub class Token { value:int32; }\npub fn Make()->Token{return new Token{value:9};}\npub fn Read(t:Token)->int32{return t.value;}\n").unwrap();
    let leaf_tip=commit(&leaf); assert_ne!(leaf_old,leaf_tip); let leaf_url=url(&leaf);
    let deps=format!("[dependencies]\nFixtureLeaf={{git='{leaf_url}',branch='main'}}\n");
    let leaf_lock=format!("version=3\n[[packages]]\nname='FixtureLeaf'\ngit='{leaf_url}'\nselector='branch'\ntag='main'\ncommit='{leaf_old}'\n");
    package(&parent,"rootpkg",&deps,"import FixtureLeaf;\npub fn Make()->FixtureLeaf.Token{return FixtureLeaf.Make();}\npub fn Marker()->int32{return 10;}\n");
    package(&member,"memberpkg",&deps,"import FixtureLeaf;\npub fn Read(t:FixtureLeaf.Token)->int32{return FixtureLeaf.Read(t);}\npub fn Marker()->int32{return 20;}\n");
    fs::write(parent.join("wang.lock"),&leaf_lock).unwrap();
    fs::write(member.join("wang.lock"),&leaf_lock).unwrap();
    init(&parent);
    git(&parent,&["add","wang.toml","main.wang","wang.lock","member/wang.toml","member/main.wang","member/wang.lock"]);
    git(&parent,&["commit","-qm","two exact package owners"]);
    let parent_old=git(&parent,&["rev-parse","HEAD"]);
    fs::write(parent.join("main.wang"),"import FixtureLeaf;\npub fn Make()->FixtureLeaf.Token{return FixtureLeaf.Make();}\npub fn Marker()->int32{return 100;}\n").unwrap();
    let parent_tip=commit(&parent); assert_ne!(parent_old,parent_tip); let parent_url=url(&parent);

    // The local declaring owner owns its own exact Git lock. No path edge is
    // introduced inside a Git package, and no outer app owns transport.
    package(&bridge,"bridge",&format!("[dependencies]\nRootFixture={{git='{parent_url}',branch='main'}}\nMemberFixture={{git_package={{origin='{parent_url}',branch='main',subdir='member'}}}}\n"),
        "import RootFixture;\nimport MemberFixture;\npub fn Value()->int32{const t=RootFixture.Make();return MemberFixture.Read(t)+RootFixture.Marker()+MemberFixture.Marker();}\n");
    package(&app,"app","[dependencies]\nBridgeFixture={path='../bridge'}\n","import BridgeFixture;\nfn main(){Io.Println(BridgeFixture.Value());}\n");
    let request=["get",".","--install","RootFixture","--commit",&parent_old,"--install","MemberFixture","--commit",&parent_old,"--reachable","--closure-plan"];
    let plan=pass(wang(&bridge,&home,"none",&request)).stdout;
    let cold:serde_json::Value=serde_json::from_slice(&plan).unwrap();
    assert_eq!(cold["complete"],false); assert_eq!(cold["network"],false);
    assert_eq!(cold["sources"].as_array().unwrap().len(),1);
    assert_eq!(cold["packages"].as_array().unwrap().len(),2);
    assert_eq!(cold["edges"].as_array().unwrap().len(),2);
    assert_eq!(cold["sources"][0]["commit"],parent_old);
    assert!(!bridge.join("wang.lock").exists()&&!app.join("wang.lock").exists());
    assert!(!home.exists()); assert_eq!(published(&home),0);
    fs::write(bridge.join("plan.json"),&plan).unwrap();
    let mut policy=serde_json::json!({"format":"wang-git-closure-policy/1","plan_sha256":format!("{:x}",Sha256::digest(&plan)),
        "limits":{"sources":2,"stage_bytes":16777216,"file_bytes":2097152,"seconds":30},
        "sources":[{"origin":parent_url.clone(),"selector":"branch","reference":"main","commit":parent_old.clone(),"reachable":true}]});
    fs::write(bridge.join("policy.json"),serde_json::to_vec_pretty(&policy).unwrap()).unwrap();
    let apply=["get",".","--install","RootFixture","--commit",&parent_old,"--install","MemberFixture","--commit",&parent_old,"--reachable","--closure","--closure-plan-file","plan.json","--closure-policy","policy.json"];
    refuse(wang(&bridge,&home,"file",&apply),"E_GIT_CLOSURE_POLICY");
    assert!(!bridge.join("wang.lock").exists()&&!app.join("wang.lock").exists());
    assert_eq!(published(&home),0);
    let pkg=home.join("pkg");
    if pkg.exists(){assert!(!fs::read_dir(&pkg).unwrap().any(|e|e.unwrap().file_name().to_string_lossy().starts_with(".wang-git-install-")));}

    // Independently authorized leaf tuple, discovered from each committed
    // package owner's own exact lock, not inferred from the parent permit.
    policy["sources"].as_array_mut().unwrap().push(serde_json::json!({"origin":leaf_url.clone(),"selector":"branch","reference":"main","commit":leaf_old.clone(),"reachable":true}));
    fs::write(bridge.join("policy.json"),serde_json::to_vec_pretty(&policy).unwrap()).unwrap();
    pass(wang(&bridge,&home,"file",&apply));
    let lock=fs::read(bridge.join("wang.lock")).unwrap(); let lock_text=std::str::from_utf8(&lock).unwrap();
    assert!(lock_text.contains("version = 3")); assert_eq!(lock_text.matches("[[packages]]").count(),3);
    assert!(lock_text.contains(&parent_old)&&lock_text.contains(&leaf_old));
    assert!(!lock_text.contains(&parent_tip)&&!lock_text.contains(&leaf_tip));
    assert_eq!(published(&home),2);
    assert!(!app.join("wang.lock").exists());

    // Warm exact inventory proves physical source reuse but distinct root
    // and member package owners, sharing the same historical leaf package.
    let warm=pass(wang(&bridge,&home,"none",&request)).stdout;
    let closed:serde_json::Value=serde_json::from_slice(&warm).unwrap();
    assert_eq!(closed["complete"],true); assert_eq!(closed["network"],false);
    let sources=closed["sources"].as_array().unwrap(); let packages=closed["packages"].as_array().unwrap(); let edges=closed["edges"].as_array().unwrap();
    assert_eq!(sources.len(),2); assert_eq!(packages.len(),3); assert_eq!(edges.len(),4);
    let node=|alias:&str| edges.iter().find(|e|e["alias"]==alias&&e["owner"].is_null()).unwrap()["package"].as_u64().unwrap() as usize;
    let root_id=node("RootFixture"); let member_id=node("MemberFixture"); assert_ne!(root_id,member_id);
    assert!(packages[root_id]["subdir"].is_null()); assert_eq!(packages[member_id]["subdir"],"member");
    assert_eq!(packages[root_id]["source"],packages[member_id]["source"]);
    let b_source=packages[root_id]["source"].as_u64().unwrap() as usize;
    assert_eq!(sources[b_source]["commit"],parent_old);
    let shared=edges.iter().filter(|e|e["alias"]=="FixtureLeaf").collect::<Vec<_>>();
    assert_eq!(shared.len(),2); assert_ne!(shared[0]["owner"],shared[1]["owner"]);
    assert_eq!(shared[0]["package"],shared[1]["package"]);
    let leaf_id=shared[0]["package"].as_u64().unwrap() as usize;
    let c_source=packages[leaf_id]["source"].as_u64().unwrap() as usize;
    assert_ne!(b_source,c_source); assert_eq!(sources[c_source]["commit"],leaf_old);
    assert_eq!(pass(wang(&bridge,&home,"none",&request)).stdout,warm);

    // Real checked typed nominal Token crosses the root/member aliases in
    // the owner's dependency graph, and the outer app only uses its local path.
    pass(wang(&app,&home,"none",&["check",".","--ownership"]));
    assert_eq!(pass(wang(&app,&home,"none",&["run","."])).stdout,b"37\n");
    assert_eq!(fs::read(bridge.join("wang.lock")).unwrap(),lock);
    assert!(!app.join("wang.lock").exists()); assert_eq!(published(&home),2);

    let bad=["get",".","--install","RootFixture","--commit",&parent_tip,"--install","MemberFixture","--commit",&parent_old,"--reachable","--closure-plan"];
    refuse(wang(&bridge,&home,"none",&bad),"conflicting wang.lock pins");
    assert_eq!(fs::read(bridge.join("wang.lock")).unwrap(),lock);
    assert!(!app.join("wang.lock").exists()); assert_eq!(published(&home),2);
}
