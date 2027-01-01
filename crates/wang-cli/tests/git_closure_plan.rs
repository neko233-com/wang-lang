//! Exact read-only closure plan; local synthetic repositories only.
#![cfg(unix)]
#[allow(dead_code)]
mod support;
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};

struct Scratch(PathBuf);
impl Scratch { fn new()->Self{Self(support::exclusive_temp_dir("git-closure-plan"))} }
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
fn wang(app:&Path,home:&Path,protocol:&str,args:&[&str])->Output{
    Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(app)
        .env("WANG_HOME",home).env("GIT_ALLOW_PROTOCOL",protocol)
        .env("GIT_TERMINAL_PROMPT","0").env("GIT_CONFIG_NOSYSTEM","1")
        .env("GIT_CONFIG_GLOBAL",app.join("empty.gitconfig"))
        .env("GIT_CONFIG_COUNT","0").args(args).output().unwrap()
}
fn write_pkg(dir:&Path,name:&str,dependencies:&str){
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("empty.gitconfig"),"").unwrap();
    fs::write(dir.join("wang.toml"),format!("[package]\nname='{name}'\nentry='main.wang'\n{dependencies}")).unwrap();
    fs::write(dir.join("main.wang"),"fn main() { }\n").unwrap();
}
fn origin(dir:&Path,name:&str,dependencies:&str,lock:Option<&str>)->(String,String){
    write_pkg(dir,name,dependencies);
    git(dir,&["init","-q","--initial-branch=main","--template="]);
    git(dir,&["add","wang.toml","main.wang"]);
    if let Some(lock)=lock{fs::write(dir.join("wang.lock"),lock).unwrap();git(dir,&["add","wang.lock"]);}
    git(dir,&["commit","-qm","fixture"]);
    let url=format!("file://{}",dir.canonicalize().unwrap().to_string_lossy().replace('%',"%25").replace(' ',"%20"));
    (url,git(dir,&["rev-parse","HEAD"]))
}
fn plan(out:Output)->serde_json::Value{
    assert!(out.status.success(),"{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn cold_missing_frontier_does_not_acquire_or_write(){
    let s=Scratch::new();let home=s.0.join("empty-home");let app=s.0.join("app");
    let (url,commit)=origin(&s.0.join("origin"),"library","",None);
    write_pkg(&app,"app",&format!("[dependencies]\nFixtureLib = {{ git='{url}', branch='main' }}\n"));
    let args=["get",".","--install","FixtureLib","--commit",&commit,"--closure-plan"];
    let first=wang(&app,&home,"none",&args);let raw=first.stdout.clone();let p=plan(first);
    assert_eq!(p["format"],"wang-git-closure-plan/1");
    assert_eq!(p["network"],false);assert_eq!(p["complete"],false);
    assert_eq!(p["sources"][0]["commit"],commit);assert_eq!(p["sources"][0]["state"],"missing");
    assert_eq!(p["edges"][0]["pin_from"],"requested");assert_eq!(p["edges"].as_array().unwrap().len(),1);
    assert!(!home.exists());assert!(!app.join("wang.lock").exists());
    assert_eq!(wang(&app,&home,"none",&args).stdout,raw);
}
#[test]
fn warm_exact_transitive_graph_keeps_application_lock_and_refuses_conflict(){
    let s=Scratch::new();let home=s.0.join("home");let app=s.0.join("app");
    let (child,child_commit)=origin(&s.0.join("child"),"child","",None);
    let child_lock=format!("version=3\n[[packages]]\nname='Child'\ngit='{child}'\nselector='branch'\ntag='main'\ncommit='{child_commit}'\n");
    let (parent,parent_commit)=origin(&s.0.join("parent"),"parent",&format!("[dependencies]\nChild={{git='{child}',branch='main'}}\n"),Some(&child_lock));
    write_pkg(&app,"app",&format!("[dependencies]\nChild={{git='{child}',branch='main'}}\nParent={{git='{parent}',branch='main'}}\n"));
    let installed=wang(&app,&home,"file",&["get",".","--install","Child","--commit",&child_commit,"--install","Parent","--commit",&parent_commit]);
    assert!(installed.status.success(),"{installed:?}");
    let before=fs::read(app.join("wang.lock")).unwrap();
    // Parent-only request is sufficient: other application edges are exact lock-pinned.
    let args=["get",".","--install","Parent","--commit",&parent_commit,"--closure-plan"];
    let first=wang(&app,&home,"none",&args);let raw=first.stdout.clone();let p=plan(first);
    assert_eq!(p["complete"],true);assert_eq!(p["sources"].as_array().unwrap().len(),2);
    assert_eq!(p["packages"].as_array().unwrap().len(),2);assert_eq!(p["edges"].as_array().unwrap().len(),3);
    assert!(p["edges"].as_array().unwrap().iter().any(|e|e["alias"]=="Child"&&e["owner"].is_number()&&e["pin_from"]=="application-and-declaring"));
    assert_eq!(wang(&app,&home,"none",&args).stdout,raw);
    let wrong="1111111111111111111111111111111111111111";
    let refused=wang(&app,&home,"none",&["get",".","--install","Parent","--commit",wrong,"--closure-plan"]);
    assert!(!refused.status.success());assert_eq!(fs::read(app.join("wang.lock")).unwrap(),before);
}
