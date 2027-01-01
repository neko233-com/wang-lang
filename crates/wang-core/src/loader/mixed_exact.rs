//! Closed mixed owner: one explicit disjoint local path owner with its own
//! exact v3 Git graph (B1), optionally independent ordinary leaves (B2a).
//! No fetch, root lock creation or legacy-cache fallback in selected modes.
use crate::manifest::{self, Manifest, Project, SelectedPin, LockFile};
use crate::project::LocalWorkspaceRoot;
use sha2::{Digest,Sha256};
use std::{collections::HashMap,io::{Read,ErrorKind},path::{Path,PathBuf,Component}};

const METADATA_CAP:usize=1024*1024;
const MAX_LOCAL_OWNERS:usize=16;
type Digest32=[u8;32];
struct LeafState{
    root:LocalWorkspaceRoot,
    manifest:Digest32,
}
struct ExactState{
    root:LocalWorkspaceRoot,
    manifest:Digest32,
    lock:Digest32,
}
struct LeafCandidate{
    alias:String,
    root:LocalWorkspaceRoot,
    manifest:Manifest,
    digest:Digest32,
}
struct ProbedOwner{
    alias:String,
    root:LocalWorkspaceRoot,
    lock:Option<(LockFile,Vec<u8>)>,
}

pub(super) struct State{
    app:LocalWorkspaceRoot,
    declaring:LocalWorkspaceRoot,
    additional_exact:Vec<ExactState>,
    leaves:Vec<LeafState>,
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
    pub(super) additional_locks:Vec<(PathBuf,LockFile,Digest32)>,
}
impl State{
    pub(super) fn boundary(&self,root:&Path)->Option<&LocalWorkspaceRoot>{
        if root==self.app.path(){Some(&self.app)}
        else if root==self.declaring.path(){Some(&self.declaring)}
        else{self.additional_exact.iter().find(|owner|owner.root.path()==root).map(|owner|&owner.root)
            .or_else(||self.leaves.iter().find(|leaf|leaf.root.path()==root).map(|leaf|&leaf.root))}
    }
    pub(super) fn declaring_path(&self)->&Path{self.declaring.path()}
    pub(super) fn leaf_paths(&self)->impl Iterator<Item=&Path> + '_{
        self.leaves.iter().map(|leaf|leaf.root.path())
    }
    pub(super) fn roots(&self)->impl Iterator<Item=&Path> + '_{
        std::iter::once(self.app.path()).chain(std::iter::once(self.declaring.path()))
            .chain(self.additional_exact.iter().map(|owner|owner.root.path())).chain(self.leaf_paths())
    }
    pub(super) fn verify_inputs(&self)->Result<(),String>{
        if !self.additional_exact.is_empty(){return self.verify_multi_inputs();}
        if bounded(&self.app,"wang.toml",false)?.as_ref().map(|b|digest(b))!=Some(self.app_manifest)||
           bounded(&self.app,"wang.lock",true)?.is_some()||
           bounded(&self.declaring,"wang.toml",false)?.as_ref().map(|b|digest(b))!=Some(self.declaring_manifest)||
           bounded(&self.declaring,"wang.lock",false)?.as_ref().map(|b|digest(b))!=Some(self.declaring_lock){
            return Err("E_GIT_PACKAGE_LOCK: mixed exact owner inputs changed while checking".into());
        }
        for leaf in &self.leaves{
            if bounded(&leaf.root,"wang.toml",false)?.as_ref().map(|b|digest(b))!=Some(leaf.manifest)||
               bounded(&leaf.root,"wang.lock",true)?.is_some(){
                return Err("E_GIT_PACKAGE_LOCK: mixed ordinary leaf inputs changed while checking".into());
            }
        }
        Ok(())
    }
    fn verify_multi_inputs(&self)->Result<(),String>{
        let mut remaining=32usize*1024*1024;
        let mut check=|root:&LocalWorkspaceRoot,leaf:&str,expected:Option<Digest32>|->Result<(),String>{
            let bytes=bounded_limited(root,leaf,expected.is_none(),remaining)?;
            if bytes.as_ref().map(|b|digest(b))!=expected{
                return Err("E_GIT_PACKAGE_LOCK: mixed exact local owner inputs changed".into());
            }
            remaining=remaining.checked_sub(bytes.as_ref().map_or(0,Vec::len))
                .ok_or("E_GIT_PACKAGE_SCOPE: mixed exact aggregate metadata limit")?;
            Ok(())
        };
        check(&self.app,"wang.toml",Some(self.app_manifest))?;check(&self.app,"wang.lock",None)?;
        check(&self.declaring,"wang.toml",Some(self.declaring_manifest))?;check(&self.declaring,"wang.lock",Some(self.declaring_lock))?;
        for owner in &self.additional_exact{
            check(&owner.root,"wang.toml",Some(owner.manifest))?;check(&owner.root,"wang.lock",Some(owner.lock))?;
        }
        for leaf in &self.leaves{
            check(&leaf.root,"wang.toml",Some(leaf.manifest))?;check(&leaf.root,"wang.lock",None)?;
        }
        Ok(())
    }
}
fn digest(bytes:&[u8])->Digest32{Sha256::digest(bytes).into()}
fn bounded(boundary:&LocalWorkspaceRoot,leaf:&str,optional:bool)->Result<Option<Vec<u8>>,String>{
    bounded_limited(boundary,leaf,optional,METADATA_CAP)
}
fn bounded_limited(boundary:&LocalWorkspaceRoot,leaf:&str,optional:bool,remaining:usize)->Result<Option<Vec<u8>>,String>{
    let cap=METADATA_CAP.min(remaining);
    let p=boundary.path().join(leaf);
    if boundary.admit_file(&p).ok().as_deref()!=Some(p.as_path()){
        return Err("E_GIT_PACKAGE_PATH: mixed owner input redirected".into());
    }
    match std::fs::symlink_metadata(&p){
        Err(e) if optional&&e.kind()==ErrorKind::NotFound=>return Ok(None),
        Ok(m) if m.is_file()&&m.len()<=cap as u64=>{},
        _=>return Err("E_GIT_PACKAGE_PATH: mixed owner input not an ordinary bounded file".into()),
    }
    if p.canonicalize().ok().as_deref()!=Some(p.as_path()){
        return Err("E_GIT_PACKAGE_PATH: mixed owner input not exact".into());
    }
    let mut bytes=Vec::new();
    std::fs::File::open(&p).and_then(|f|f.take((cap+1) as u64).read_to_end(&mut bytes))
        .map_err(|_|"E_GIT_PACKAGE_PATH: cannot read bounded mixed owner input")?;
    if bytes.len()>cap||p.canonicalize().ok().as_deref()!=Some(p.as_path())||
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
    if project.manifest.dependencies.len()!=1{
        return prepare_with_leaves(root,project,loaded_entry);
    }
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
    finish_prepare(project,loaded_entry,app,declaring,alias,lock,lock_bytes,Vec::new()).map(Some)
}

fn prepare_with_leaves(root:&Path,project:&Project,loaded_entry:&Path)->Result<Option<Prepared>,String>{
    if !(2..=MAX_LOCAL_OWNERS).contains(&project.manifest.dependencies.len())||
       project.manifest.dependencies.values().any(|dep|dep.path.is_none()||dep.git.is_some()||dep.git_package.is_some()||
           dep.local_package.is_some()||dep.tag.is_some()||dep.branch.is_some()||dep.require.is_some()||dep.invalid_bare_subdir.is_some()){
        return Ok(None);
    }
    let app=match LocalWorkspaceRoot::open(root){Ok(b) if b.path()==root=>b,_=>return Ok(None)};
    // Only a valid genuine v3 owner selects this new scope. Ordinary-only
    // multi-path applications keep their old loader. Once v3 is observed,
    // all additional declared path owners are mandatory and fail closed.
    let probes=project.manifest.dependencies.iter().map(|(alias,dep)|->Result<ProbedOwner,String>{
        let root=exact_relative_owner(&app,dep.path.as_deref().expect("checked local path"))?;
        let input=bounded(&root,"wang.lock",true)?;
        let lock=input.map(|bytes|->Result<_,String>{
            let parsed=manifest::parse_lock(&root.path().join("wang.lock"),
                std::str::from_utf8(&bytes).map_err(|_|"E_GIT_PACKAGE_LOCK: invalid mixed owner lock UTF-8")?)?;
            Ok((parsed,bytes))
        }).transpose()?;
        Ok(ProbedOwner{alias:alias.clone(),root,lock})
    }).collect::<Vec<_>>();
    let selected_count=probes.iter().filter(|probe|probe.as_ref().is_ok_and(|p|
        p.lock.as_ref().is_some_and(|(lock,_)|lock.uses_exact_snapshots()))).count();
    if selected_count==0{return Ok(None);}
    let probes=probes.into_iter().collect::<Result<Vec<_>,_>>()?;
    // Before reading any leaf manifest, all explicit local paths are
    // physically disjoint from app, cache and one another.
    let app_checked=manifest::installed_application_root(app.path())?;
    if app_checked.path()!=app.path(){return Err("E_GIT_PACKAGE_PATH: mixed application root changed".into());}
    let mut roots=vec![app.path()];
    for owner in &probes{
        let checked=manifest::installed_application_root(owner.root.path())?;
        if checked.path()!=owner.root.path()||roots.iter().any(|prior|overlaps(owner.root.path(),prior)){
            return Err("E_GIT_PACKAGE_SCOPE: mixed local owners must be disjoint".into());
        }
        roots.push(owner.root.path());
    }
    drop(roots);
    if selected_count>1{return finish_prepare_multi(project,loaded_entry,app,probes).map(Some);}
    let mut declaring=None;let mut leaves=Vec::new();
    for probe in probes{
        let ProbedOwner{alias,root,lock}=probe;
        match lock{
            Some((lock,bytes)) if lock.uses_exact_snapshots()=>declaring=Some((alias,root,lock,bytes)),
            Some(_)=>return Err("E_GIT_PACKAGE_SCOPE: mixed ordinary leaf requires no lock".into()),
            None=>{
                let bytes=bounded(&root,"wang.toml",false)?.ok_or("missing mixed ordinary leaf manifest")?;
                let manifest=parse_manifest(&root,&bytes)?;
                crate::loader::check_manifest_source_names(&manifest,false)?;
                if !manifest.dependencies.is_empty(){return Err("E_GIT_PACKAGE_SCOPE: mixed ordinary leaf must have no declared dependencies".into());}
                exact_entry(&root,&manifest.entry_path(root.path()))?;
                leaves.push(LeafCandidate{alias,root,manifest,digest:digest(&bytes)});
            }
        }
    }
    let (alias,declaring,lock,bytes)=declaring.ok_or("E_GIT_PACKAGE_SCOPE: missing selected v3 declaring owner")?;
    finish_prepare(project,loaded_entry,app,declaring,&alias,lock,bytes,leaves).map(Some)
}

fn finish_prepare(project:&Project,loaded_entry:&Path,app:LocalWorkspaceRoot,declaring:LocalWorkspaceRoot,
    alias:&str,lock:LockFile,lock_bytes:Vec<u8>,leaves:Vec<LeafCandidate>)->Result<Prepared,String>{
    // Once a v3 owner is observed there is no legacy fallback.
    if app.path().starts_with(declaring.path())||declaring.path().starts_with(app.path()){
        return Err("E_GIT_PACKAGE_SCOPE: mixed local owners must be disjoint".into());
    }
    let app_checked=manifest::installed_application_root(app.path())?;
    let declaring_checked=manifest::installed_application_root(declaring.path())?;
    if app_checked.path()!=app.path()||declaring_checked.path()!=declaring.path(){
        return Err("E_GIT_PACKAGE_PATH: mixed owner root changed".into());
    }
    for (index,leaf) in leaves.iter().enumerate(){
        let checked=manifest::installed_application_root(leaf.root.path())?;
        if checked.path()!=leaf.root.path()||overlaps(leaf.root.path(),app.path())||overlaps(leaf.root.path(),declaring.path())||
           leaves[..index].iter().any(|prior|overlaps(leaf.root.path(),prior.root.path())){
            return Err("E_GIT_PACKAGE_SCOPE: mixed local owners must be disjoint".into());
        }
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
            p.starts_with(declaring.path())||declaring.path().starts_with(p)||
            leaves.iter().any(|leaf|overlaps(p,leaf.root.path()))){
        return Err("E_GIT_PACKAGE_SCOPE: mixed owner graph lacks disjoint exact Git edges".into());
    }
    let app_path=app.path().to_owned();let child_path=declaring.path().to_owned();let lock_digest=digest(&lock_bytes);
    let mut receipt=serde_json::json!({
        "scope":"mixed-exact-local-owner/1",
        "application":&app_path,"local_owner":&child_path,"local_alias":alias,
        "declaring_lock_sha256":hex::encode(lock_digest),
        "git_edges":&graph.exact_edges,"network":false,
    });
    if !leaves.is_empty(){
        receipt["scope"]="mixed-exact-local-owner-plus-leaves/1".into();
        receipt["local_leaf_owners"]=serde_json::Value::Array(leaves.iter().map(|leaf|serde_json::json!({
            "local_alias":&leaf.alias,"local_owner":leaf.root.path(),"manifest_sha256":hex::encode(leaf.digest),"lock_present":false,
        })).collect());
    }
    let mut manifests=graph.manifests;manifests.insert(child_path.clone(),child);
    let mut edges=graph.edges;
    let mut app_edges=HashMap::from([(alias.to_owned(),child_path)]);
    let mut leaf_states=Vec::with_capacity(leaves.len());
    for leaf in leaves{
        let path=leaf.root.path().to_owned();
        if manifests.insert(path.clone(),leaf.manifest).is_some()||app_edges.insert(leaf.alias,path.clone()).is_some(){
            return Err("E_GIT_PACKAGE_SCOPE: duplicate mixed owner identity".into());
        }
        leaf_states.push(LeafState{root:leaf.root,manifest:leaf.digest});
    }
    edges.insert(app_path,app_edges);
    let state=State{app,declaring,additional_exact:Vec::new(),leaves:leaf_states,app_manifest:digest(&app_bytes),declaring_manifest:digest(&child_bytes),declaring_lock:lock_digest,receipt};
    state.verify_inputs()?;
    Ok(Prepared{state,manifests,pins:graph.pins,edges,lock,lock_digest,additional_locks:Vec::new()})
}
fn finish_prepare_multi(project:&Project,loaded_entry:&Path,app:LocalWorkspaceRoot,
    probes:Vec<ProbedOwner>)->Result<Prepared,String>{
    // This scope is selected only after two or more genuine v3 owners, and
    // all original declared local roots were checked disjoint before entry.
    let mut budget=manifest::ExactOwnerBudget::new(probes.len()+1,probes.len())?;
    for probe in &probes{
        if let Some((_,bytes))=&probe.lock{budget.charge_metadata(bytes.len())?;}
    }
    let selected=std::path::absolute(&project.entry).map_err(|_|"E_GIT_PACKAGE_PATH: invalid selected mixed entry")?;
    let project_root=std::path::absolute(&project.root).map_err(|_|"E_GIT_PACKAGE_PATH: invalid selected mixed root")?;
    let relative=selected.strip_prefix(&project_root).ok()
        .filter(|p|!p.as_os_str().is_empty()&&p.components().all(|c|matches!(c,Component::Normal(_))))
        .ok_or("E_GIT_PACKAGE_PATH: mixed entry leaves its application owner")?;
    let entry=app.path().join(relative);
    exact_entry(&app,&entry)?;
    if entry!=loaded_entry{return Err("E_GIT_PACKAGE_PATH: root entry redirected before mixed owner admission".into());}
    let app_bytes=bounded_limited(&app,"wang.toml",false,budget.remaining_metadata())?
        .ok_or("missing mixed application manifest")?;
    budget.charge_metadata(app_bytes.len())?;
    if bounded_limited(&app,"wang.lock",true,budget.remaining_metadata())?.is_some(){
        return Err("E_GIT_PACKAGE_SCOPE: mixed path-only application requires no root lock".into());
    }
    let observed=parse_manifest(&app,&app_bytes)?;
    let encode=|m:&Manifest|serde_json::to_value(m).map_err(|_|"E_GIT_PACKAGE_SCOPE: cannot compare mixed application manifest");
    if encode(&observed)?!=encode(&project.manifest)?{
        return Err("E_GIT_PACKAGE_LOCK: mixed application manifest changed".into());
    }
    let mut merged=manifest::ExactOwnerMerge::new(std::iter::once(app.path())
        .chain(probes.iter().map(|probe|probe.root.path())))?;
    let mut local_manifests=HashMap::new();let mut app_edges=HashMap::new();
    let mut exact_receipts=Vec::new();let mut leaf_receipts=Vec::new();
    let mut first=None;let mut additional_exact=Vec::new();let mut additional_locks=Vec::new();
    let mut leaf_states=Vec::new();
    for probe in probes{
        let ProbedOwner{alias,root,lock}=probe;
        let bytes=bounded_limited(&root,"wang.toml",false,budget.remaining_metadata())?
            .ok_or("missing mixed local owner manifest")?;
        budget.charge_metadata(bytes.len())?;
        let manifest=parse_manifest(&root,&bytes)?;
        exact_entry(&root,&manifest.entry_path(root.path()))?;
        let path=root.path().to_owned();let manifest_digest=digest(&bytes);
        if app_edges.insert(alias.clone(),path.clone()).is_some(){
            return Err("E_GIT_PACKAGE_SCOPE: duplicate mixed local alias".into());
        }
        match lock{
            Some((lock,lock_bytes)) if lock.uses_exact_snapshots()=>{
                let graph=manifest::installed_source_graph_exact_owner_bounded(root.path(),&manifest,&lock,&mut budget)?;
                let git_edges=merged.add(graph)?;
                let lock_digest=digest(&lock_bytes);
                exact_receipts.push(serde_json::json!({
                    "local_alias":alias,"local_owner":&path,"manifest_sha256":hex::encode(manifest_digest),
                    "declaring_lock_sha256":hex::encode(lock_digest),"git_edges":git_edges,
                }));
                if first.is_none(){first=Some((root,manifest_digest,lock,lock_digest));}
                else{
                    additional_exact.push(ExactState{root,manifest:manifest_digest,lock:lock_digest});
                    additional_locks.push((path.clone(),lock,lock_digest));
                }
            },
            Some(_)=>return Err("E_GIT_PACKAGE_SCOPE: mixed ordinary leaf requires no lock".into()),
            None=>{
                crate::loader::check_manifest_source_names(&manifest,false)?;
                if !manifest.dependencies.is_empty(){return Err("E_GIT_PACKAGE_SCOPE: mixed ordinary leaf must have no declared dependencies".into());}
                leaf_receipts.push(serde_json::json!({
                    "local_alias":alias,"local_owner":&path,"manifest_sha256":hex::encode(manifest_digest),"lock_present":false,
                }));
                leaf_states.push(LeafState{root,manifest:manifest_digest});
            }
        }
        if local_manifests.insert(path,manifest).is_some(){return Err("E_GIT_PACKAGE_SCOPE: duplicate mixed local owner".into());}
    }
    let (declaring,declaring_manifest,lock,lock_digest)=first.ok_or("E_GIT_PACKAGE_SCOPE: missing mixed exact owner")?;
    if additional_exact.is_empty(){return Err("E_GIT_PACKAGE_SCOPE: missing second mixed exact owner".into());}
    let graph=merged.finish()?;
    let mut manifests=graph.manifests;
    for (path,manifest) in local_manifests{
        if manifests.insert(path,manifest).is_some(){return Err("E_GIT_PACKAGE_SCOPE: mixed local/Git owner alias".into());}
    }
    let mut edges=graph.edges;
    if edges.insert(app.path().to_owned(),app_edges).is_some(){return Err("E_GIT_PACKAGE_SCOPE: mixed application edge collision".into());}
    let receipt=serde_json::json!({
        "scope":"mixed-exact-local-owners/1","application":app.path(),
        "exact_local_owners":exact_receipts,"local_leaf_owners":leaf_receipts,"network":false,
    });
    let state=State{app,declaring,additional_exact,leaves:leaf_states,
        app_manifest:digest(&app_bytes),declaring_manifest,declaring_lock:lock_digest,receipt};
    state.verify_inputs()?;
    Ok(Prepared{state,manifests,pins:graph.pins,edges,lock,lock_digest,additional_locks})
}

fn overlaps(a:&Path,b:&Path)->bool{a.starts_with(b)||b.starts_with(a)}
