//! Closed B1 mixed owner: one explicit disjoint local path owner with its
//! own exact v3 Git graph. No fetch, lock creation or legacy-cache fallback.
use crate::manifest::{self, Manifest, Project, SelectedPin, LockFile};
use crate::project::LocalWorkspaceRoot;
use sha2::{Digest,Sha256};
use std::{collections::HashMap,io::{Read,ErrorKind},path::{Path,PathBuf,Component}};

const METADATA_CAP:usize=1024*1024;
type Digest32=[u8;32];

pub(super) struct State{
    app:LocalWorkspaceRoot,
    declaring:LocalWorkspaceRoot,
    app_manifest:Digest32,
    declaring_manifest:Digest32,
    declaring_lock:Digest32,
    pub(super) receipt:serde_json::Value,
}
pub(super) struct Prepared{
    pub(super) state:State,
    pub(super) manifests:HashMap<PathBuf,Manifest>,
    pub(super) pins:HashMap<PathBuf,SelectedPin>,
    pub(super) edges:HashMap<PathBuf,HashMap<String,PathBuf>>,
    pub(super) lock:LockFile,
    pub(super) lock_digest:Digest32,
}
impl State{
    pub(super) fn boundary(&self,root:&Path)->Option<&LocalWorkspaceRoot>{
        if root==self.app.path(){Some(&self.app)}
        else if root==self.declaring.path(){Some(&self.declaring)}else{None}
    }
    pub(super) fn roots(&self)->[&Path;2]{[self.app.path(),self.declaring.path()]}
    pub(super) fn verify_inputs(&self)->Result<(),String>{
        if bounded(&self.app,"wang.toml",false)?.as_ref().map(|b|digest(b))!=Some(self.app_manifest)||
           bounded(&self.app,"wang.lock",true)?.is_some()||
           bounded(&self.declaring,"wang.toml",false)?.as_ref().map(|b|digest(b))!=Some(self.declaring_manifest)||
           bounded(&self.declaring,"wang.lock",false)?.as_ref().map(|b|digest(b))!=Some(self.declaring_lock){
            return Err("E_GIT_PACKAGE_LOCK: mixed exact owner inputs changed while checking".into());
        }
        Ok(())
    }
}
fn digest(bytes:&[u8])->Digest32{Sha256::digest(bytes).into()}
fn bounded(boundary:&LocalWorkspaceRoot,leaf:&str,optional:bool)->Result<Option<Vec<u8>>,String>{
    let p=boundary.path().join(leaf);
    if boundary.admit_file(&p).ok().as_deref()!=Some(p.as_path()){
        return Err("E_GIT_PACKAGE_PATH: mixed owner input redirected".into());
    }
    match std::fs::symlink_metadata(&p){
        Err(e) if optional&&e.kind()==ErrorKind::NotFound=>return Ok(None),
        Ok(m) if m.is_file()&&m.len()<=METADATA_CAP as u64=>{},
        _=>return Err("E_GIT_PACKAGE_PATH: mixed owner input not an ordinary bounded file".into()),
    }
    if p.canonicalize().ok().as_deref()!=Some(p.as_path()){
        return Err("E_GIT_PACKAGE_PATH: mixed owner input not exact".into());
    }
    let mut bytes=Vec::new();
    std::fs::File::open(&p).and_then(|f|f.take((METADATA_CAP+1) as u64).read_to_end(&mut bytes))
        .map_err(|_|"E_GIT_PACKAGE_PATH: cannot read bounded mixed owner input")?;
    if bytes.len()>METADATA_CAP||p.canonicalize().ok().as_deref()!=Some(p.as_path())||
        boundary.admit_file(&p).ok().as_deref()!=Some(p.as_path()){
        return Err("E_GIT_PACKAGE_PATH: mixed owner input changed or exceeded the metadata bound".into());
    }
    Ok(Some(bytes))
}
fn parse_manifest(boundary:&LocalWorkspaceRoot,bytes:&[u8])->Result<Manifest,String>{
    Manifest::parse(&boundary.path().join("wang.toml"),
        std::str::from_utf8(bytes).map_err(|_|"E_GIT_PACKAGE_PATH: invalid mixed owner manifest UTF-8")?)
}
fn exact_relative_owner(app:&LocalWorkspaceRoot,declared:&str)->Result<LocalWorkspaceRoot,String>{
    let invalid=||"E_GIT_PACKAGE_PATH: expected one exact relative local owner".to_owned();
    if declared.is_empty()||declared.len()>4096{return Err(invalid());}
    let mut p=app.path().to_owned();let mut count=0;
    for component in Path::new(declared).components(){
        count+=1;if count>64{return Err(invalid());}
        match component{
            Component::CurDir=>{},
            Component::ParentDir=>{if !p.pop(){return Err(invalid());}},
            Component::Normal(name)=>p.push(name),
            _=>return Err(invalid()),
        }
        // Check each original lexical prefix, including before a subsequent
        // ParentDir. Canonicalizing just the final directory hides redirects.
        let checked=LocalWorkspaceRoot::open(&p).map_err(|_|invalid())?;
        if checked.path()!=p{return Err(invalid());}
    }
    LocalWorkspaceRoot::open(&p).map_err(|_|invalid())
}
fn exact_entry(boundary:&LocalWorkspaceRoot,path:&Path)->Result<(),String>{
    if boundary.admit_file(path).ok().as_deref()!=Some(path)||
       path.extension().and_then(|e|e.to_str())!=Some("wang")||
       path.canonicalize().ok().as_deref()!=Some(path){
        return Err("E_GIT_PACKAGE_PATH: mixed owner entry is not exact in its owner".into());
    }
    Ok(())
}

/// Probe only an ordinary local owner after the root entry parsed without a
/// diagnostic. No actual v3 lock means no change to the existing local path
/// loader; a v3 lock which cannot be admitted never falls back to legacy.
pub(super) fn prepare(root:&Path,project:&Project,loaded_entry:&Path)->Result<Option<Prepared>,String>{
    if project.manifest.dependencies.len()!=1{return Ok(None);}
    let (alias,dep)=project.manifest.dependencies.iter().next().expect("one path");
    let Some(declared)=dep.path.as_deref()else{return Ok(None)};
    let app=match LocalWorkspaceRoot::open(root){Ok(b) if b.path()==root=>b,_=>return Ok(None)};
    let declaring=match exact_relative_owner(&app,declared){Ok(b)=>b,Err(_)=>return Ok(None)};
    // An exact relative owner with an absent lock can retain ordinary local
    // behavior. A present input is bounded and parsed before choosing the
    // mode; malformed, oversized or redirected input must never fall through
    // to an unbounded ordinary reader.
    let Some(lock_bytes)=bounded(&declaring,"wang.lock",true)?else{return Ok(None)};
    let lock=manifest::parse_lock(&declaring.path().join("wang.lock"),
        std::str::from_utf8(&lock_bytes).map_err(|_|"E_GIT_PACKAGE_LOCK: invalid mixed owner lock UTF-8")?)?;
    if !lock.uses_exact_snapshots(){return Ok(None)}
    // Once a v3 owner is observed there is no legacy fallback.
    if app.path().starts_with(declaring.path())||declaring.path().starts_with(app.path()){
        return Err("E_GIT_PACKAGE_SCOPE: mixed local owners must be disjoint".into());
    }
    let app_checked=manifest::installed_application_root(app.path())?;
    let declaring_checked=manifest::installed_application_root(declaring.path())?;
    if app_checked.path()!=app.path()||declaring_checked.path()!=declaring.path(){
        return Err("E_GIT_PACKAGE_PATH: mixed owner root changed".into());
    }
    let selected=std::path::absolute(&project.entry).map_err(|_|"E_GIT_PACKAGE_PATH: invalid selected mixed entry")?;
    let project_root=std::path::absolute(&project.root).map_err(|_|"E_GIT_PACKAGE_PATH: invalid selected mixed root")?;
    let relative=selected.strip_prefix(&project_root).ok()
        .filter(|p|!p.as_os_str().is_empty()&&p.components().all(|c|matches!(c,Component::Normal(_))))
        .ok_or("E_GIT_PACKAGE_PATH: mixed entry leaves its application owner")?;
    let entry=app.path().join(relative);
    exact_entry(&app,&entry)?;
    if entry!=loaded_entry{return Err("E_GIT_PACKAGE_PATH: root entry redirected before mixed owner admission".into());}
    let app_bytes=bounded(&app,"wang.toml",false)?.ok_or("missing mixed application manifest")?;
    if bounded(&app,"wang.lock",true)?.is_some(){
        return Err("E_GIT_PACKAGE_SCOPE: mixed path-only application requires no root lock".into());
    }
    let observed=parse_manifest(&app,&app_bytes)?;
    let observed_value=serde_json::to_value(&observed).map_err(|_|"E_GIT_PACKAGE_SCOPE: cannot encode mixed application manifest")?;
    let initial_value=serde_json::to_value(&project.manifest).map_err(|_|"E_GIT_PACKAGE_SCOPE: cannot encode initial application manifest")?;
    if observed_value!=initial_value{
        return Err("E_GIT_PACKAGE_LOCK: mixed application manifest changed".into());
    }
    let child_bytes=bounded(&declaring,"wang.toml",false)?.ok_or("missing mixed declaring manifest")?;
    let child=parse_manifest(&declaring,&child_bytes)?;
    exact_entry(&declaring,&child.entry_path(declaring.path()))?;
    let graph=manifest::installed_source_graph_exact_owner(declaring.path(),&child,&lock)?;
    if graph.pins.is_empty()||graph.exact_edges.is_empty()||
        graph.pins.keys().any(|p|p.starts_with(app.path())||app.path().starts_with(p)||
            p.starts_with(declaring.path())||declaring.path().starts_with(p)){
        return Err("E_GIT_PACKAGE_SCOPE: mixed owner graph lacks disjoint exact Git edges".into());
    }
    let app_path=app.path().to_owned();let child_path=declaring.path().to_owned();let lock_digest=digest(&lock_bytes);
    let receipt=serde_json::json!({
        "scope":"mixed-exact-local-owner/1",
        "application":&app_path,"local_owner":&child_path,"local_alias":alias,
        "declaring_lock_sha256":hex::encode(lock_digest),
        "git_edges":&graph.exact_edges,"network":false,
    });
    let state=State{app,declaring,app_manifest:digest(&app_bytes),declaring_manifest:digest(&child_bytes),declaring_lock:lock_digest,receipt};
    state.verify_inputs()?;
    let mut manifests=graph.manifests;manifests.insert(child_path.clone(),child);
    let mut edges=graph.edges;edges.insert(app_path,HashMap::from([(alias.clone(),child_path)]));
    Ok(Some(Prepared{state,manifests,pins:graph.pins,edges,lock,lock_digest}))
}
