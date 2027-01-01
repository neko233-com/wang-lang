//! Read-only exact Git closure planning. No acquisition or publication.
use super::*;
use sha2::{Digest,Sha256};
use std::io::{ErrorKind,Read};
use std::collections::BTreeSet;
mod policy;
mod apply;
pub(super) use apply::apply;

const MAX_METADATA:usize=1024*1024;
const MAX_SOURCES:usize=512;
const MAX_PLAN_BYTES:usize=4*1024*1024;
// Canonical pretty output includes its final LF; allow the bounded CRLF
// expansion on apply input without changing the logical plan authority.
const MAX_PLAN_INPUT_BYTES:usize=2*MAX_PLAN_BYTES;
fn check_pretty_plan_size(result:&serde_json::Value,cap:usize)->Result<(),String>{
    let pretty=serde_json::to_string_pretty(result).map_err(|_|"E_GIT_CLOSURE_BOUND: plan serialization")?;
    if pretty.len().checked_add(1).is_none_or(|bytes|bytes>cap){
        return Err("E_GIT_CLOSURE_BOUND: pretty plan output exceeds limit".into());
    }
    Ok(())
}
fn check_lock_size(encoded:String,cap:usize)->Result<String,String>{
    if encoded.len()>cap{return Err("E_GIT_CLOSURE_BOUND: exact closure lock exceeds metadata limit".into());}
    Ok(encoded)
}

#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,serde::Serialize)]
struct Source {
    origin:String,
    selector:&'static str,
    reference:String,
    commit:String,
}
impl Source {
    fn exact(&self)->Result<ExactSource,String>{
        let (tag,branch)=if self.selector=="tag"{(Some(self.reference.as_str()),None)}else{(None,Some(self.reference.as_str()))};
        ExactSource::new(&self.origin,tag,branch,&self.commit)
    }
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Owner {source:Source,subdir:Option<String>}
#[derive(serde::Serialize)]
struct PackageRow {source:usize,subdir:Option<String>}
#[derive(serde::Serialize)]
struct Edge {owner:Option<usize>,alias:String,package:usize,pin_from:&'static str}
#[derive(serde::Serialize)]
struct SourceRow {#[serde(flatten)] source:Source,state:&'static str}

fn exact_owner(name:&str,dep:&Dependency,app:Option<&LockFile>,declaring:Option<&LockFile>,
    explicit:Option<&str>)->Result<(Owner,&'static str),String>{
    dep.validate_source(name)?;
    if dep.path.is_some()||dep.local_package.is_some(){return Err("E_GIT_CLOSURE_SCOPE: local owner edges require the separate mixed-owner graph".into());}
    let (origin,subdir,tag,branch,requirement)=if let Some(member)=&dep.git_package{
        (member.origin.as_str(),Some(member.subdir.as_str()),member.tag.as_deref(),member.branch.as_deref(),member.require.as_deref())
    }else{
        (dep.git.as_deref().ok_or("E_GIT_CLOSURE_SCOPE: dependency has no exact Git origin")?,None,dep.tag.as_deref(),dep.branch.as_deref(),dep.require.as_deref())
    };
    if origin.len()>2048{return Err("E_GIT_CLOSURE_BOUND: origin exceeds plan limit".into());}
    let a=select_at(app,name,origin,subdir)?;
    let d=select_at(declaring,name,origin,subdir)?;
    if let (Some(a),Some(d))=(a,d){
        if a.selector!=d.selector||a.tag!=d.tag||a.commit!=d.commit{return Err(conflict(name));}
    }
    let pin=a.or(d);
    let (kind,reference)=if let Some(requirement)=requirement{
        let row=pin.ok_or_else(||format!("E_GIT_CLOSURE_PIN: version requirement for {name} has no exact named lock"))?;
        if row.selector!=Some(LockSelector::Tag){return Err(conflict(name));}
        let reference=row.tag.as_deref().ok_or_else(||conflict(name))?;
        super::super::version_select::locked_tag_matches(name,requirement,reference)?;
        (LockSelector::Tag,reference)
    }else{
        match (tag,branch){
            (Some(tag),None)=>(LockSelector::Tag,tag),
            (None,Some(branch))=>(LockSelector::Branch,branch),
            _=>return Err(format!("E_GIT_CLOSURE_PIN: dependency {name} requires an exact named tag or branch")),
        }
    };
    if reference.len()>256||!super::super::valid_lock_ref_name(reference){return Err("E_GIT_CLOSURE_BOUND: invalid or oversized named reference".into());}
    if pin.is_some_and(|p|p.selector!=Some(kind)||p.tag.as_deref()!=Some(reference)){return Err(conflict(name));}
    let locked=pin.and_then(|p|p.commit.as_deref());
    if explicit.is_some()&&locked.is_some()&&explicit!=locked{return Err(conflict(name));}
    let commit=explicit.or(locked).ok_or_else(||format!("E_GIT_CLOSURE_PIN: dependency {name} has no exact declared or application lock"))?;
    if !super::super::is_commit_id(commit)||commit.bytes().any(|b|b.is_ascii_uppercase()){
        return Err("E_GIT_CLOSURE_PIN: supply full lowercase exact commit IDs".into());
    }
    let source=Source{origin:origin.to_owned(),selector:if kind==LockSelector::Tag{"tag"}else{"branch"},reference:reference.to_owned(),commit:commit.to_owned()};
    source.exact()?.validate_origin_shape()?;
    Ok((Owner{source,subdir:subdir.map(str::to_owned)},if explicit.is_some(){"requested"}else if a.is_some()&&d.is_some(){"application-and-declaring"}else if a.is_some(){"application"}else{"declaring"}))
}

fn bounded_root_input(boundary:&LocalWorkspaceRoot,leaf:&str,optional:bool)->Result<Option<Vec<u8>>,String>{
    let path=boundary.path().join(leaf);
    match std::fs::symlink_metadata(&path){
        Err(e) if optional&&e.kind()==ErrorKind::NotFound=>return Ok(None),
        Ok(m) if m.is_file()&&m.len()<=MAX_METADATA as u64=>{},
        _=>return Err("E_GIT_CLOSURE_PATH: root input is not an ordinary bounded file".into()),
    }
    if boundary.admit_file(&path).ok().as_deref()!=Some(path.as_path())||path.canonicalize().ok().as_deref()!=Some(path.as_path()){
        return Err("E_GIT_CLOSURE_PATH: redirected root input".into());
    }
    let mut bytes=Vec::new();
    std::fs::File::open(&path).and_then(|file|file.take((MAX_METADATA+1) as u64).read_to_end(&mut bytes))
        .map_err(|_|"E_GIT_CLOSURE_PATH: cannot read bounded root input")?;
    if bytes.len()>MAX_METADATA{return Err("E_GIT_CLOSURE_BOUND: root input exceeds metadata limit".into());}
    Ok(Some(bytes))
}

struct Planner<'a>{
    app:Option<&'a LockFile>,
    by_origin:BTreeMap<String,usize>,
    sources:Vec<SourceRow>,
    repos:Vec<Option<PathBuf>>,
    by_owner:BTreeMap<Owner,usize>,
    packages:Vec<PackageRow>,
    edges:Vec<Edge>,
    active:HashSet<usize>,
    by_key:BTreeMap<(String,String,Option<String>),usize>,
    metadata_bytes:usize,
    owners:HashMap<PathBuf,Option<SelectedPin>>,
    owner_prefix:OwnerPrefixIndex,
    entries:BTreeMap<PathBuf,PathBuf>,
    resolver:Option<&'a mut dyn FnMut(&Source,&str)->Result<Option<PathBuf>,String>>,
}
impl<'a> Planner<'a>{
    fn new(app:Option<&'a LockFile>,root:&Path)->Result<Self,String>{
        let mut owner_prefix=OwnerPrefixIndex::default();owner_prefix.record(root,None)?;
        Ok(Self{app,by_origin:BTreeMap::new(),sources:Vec::new(),repos:Vec::new(),by_owner:BTreeMap::new(),packages:Vec::new(),
            edges:Vec::new(),active:HashSet::new(),by_key:BTreeMap::new(),metadata_bytes:0,
            owners:HashMap::from([(root.to_owned(),None)]),owner_prefix,entries:BTreeMap::new(),resolver:None})
    }
    fn package(&mut self,edge_owner:Option<usize>,alias:&str,owner:Owner,pin_from:&'static str)->Result<(),String>{
        if self.edges.len()>=16384||self.active.len()>=crate::loader::MAX_IMPORT_DEPTH{
            return Err("E_GIT_CLOSURE_BOUND: graph edge or depth limit".into());
        }
        let source_id=if let Some(&id)=self.by_origin.get(&owner.source.origin){
            // Conservative current install contract: never mix generations
            // for the same exact origin in one closure.
            if self.sources[id].source!=owner.source{return Err(conflict(alias));}
            id
        }else{
            if self.sources.len()>=MAX_SOURCES{return Err("E_GIT_CLOSURE_BOUND: source count".into());}
            let repo=match self.resolver.as_deref_mut(){
                Some(resolve)=>resolve(&owner.source,alias)?,
                None=>owner.source.exact()?.lookup_for_plan(alias)?,
            };
            let id=self.sources.len();self.by_origin.insert(owner.source.origin.clone(),id);
            self.sources.push(SourceRow{source:owner.source.clone(),state:if repo.is_some(){"installed"}else{"missing"}});
            self.repos.push(repo);id
        };
        let (package_id,new)=if let Some(&id)=self.by_owner.get(&owner){(id,false)}else{
            if self.packages.len()>=4095{return Err("E_GIT_CLOSURE_BOUND: package owner limit".into());}
            let id=self.packages.len();self.by_owner.insert(owner.clone(),id);
            self.packages.push(PackageRow{source:source_id,subdir:owner.subdir.clone()});(id,true)
        };
        let key=(alias.to_owned(),owner.source.origin.clone(),owner.subdir.clone());
        if self.by_key.insert(key,package_id).is_some_and(|prev|prev!=package_id){return Err(conflict(alias));}
        self.edges.push(Edge{owner:edge_owner,alias:alias.to_owned(),package:package_id,pin_from});
        if self.active.contains(&package_id){return Err(format!("E_GIT_PACKAGE_CYCLE: dependency {alias} closes an exact closure cycle"));}
        if !new{return Ok(());}
        let Some(repo)=self.repos[source_id].clone() else{return Ok(())};
        let boundary=LocalWorkspaceRoot::open(&repo).map_err(|_|"E_GIT_CLOSURE_PATH: installed snapshot boundary")?;
        if boundary.path()!=repo{return Err("E_GIT_CLOSURE_PATH: redirected installed snapshot".into());}
        let path=if let Some(subdir)=owner.subdir.as_deref(){
            boundary.admit_dir(&repo.join(subdir)).map_err(|_|"E_GIT_CLOSURE_PATH: invalid package member path")?
        }else{repo.clone()};
        if path.canonicalize().ok().as_deref()!=Some(path.as_path()){return Err("E_GIT_CLOSURE_PATH: member root redirected".into());}
        let selected=SelectedPin{checkout:repo.clone(),commit:owner.source.commit.clone(),strict:true};
        if self.owners.contains_key(&path)||self.owner_prefix.conflicts(&path,Some(&selected))||shadows_parent_entry(&self.entries,&path){
            return Err("E_GIT_CLOSURE_SCOPE: conflicting or overlapping installed package owner".into());
        }
        self.owner_prefix.record(&path,Some(&selected))?;self.owners.insert(path.clone(),Some(selected));
        let package=LocalWorkspaceRoot::open(&path).map_err(|_|"E_GIT_CLOSURE_PATH: package root invalid")?;
        let mut proof=super::super::identity_lock::PinnedCheckout::new_named(owner.source.commit);
        let manifest_path=package.admit_file(&path.join("wang.toml")).map_err(|_|"E_GIT_CLOSURE_PATH: invalid package manifest")?;
        let text=proof.read_bounded_text(&repo,&manifest_path,MAX_METADATA)?.ok_or("E_GIT_CLOSURE_PATH: package manifest is not in the selected Git tree")?;
        self.charge(text.len())?;
        let manifest=Manifest::parse(&manifest_path,&text)?;
        crate::loader::check_manifest_source_names(&manifest,false)?;
        let requested=manifest.entry_path(&path);
        let entry=package.admit_file(&requested).map_err(|_|"E_GIT_CLOSURE_PATH: package entry escapes its owner")?;
        if entry!=requested||entry.extension().and_then(|e|e.to_str())!=Some("wang")||
           entry.canonicalize().ok().as_deref()!=Some(entry.as_path())||!proof.has_regular_input(&repo,&entry)?{
            return Err("E_GIT_CLOSURE_PATH: entry is not an exact selected Git tree file".into());
        }
        // Reuse existing checked owner and entry-shadowing rules.
        if entry_is_owned_by_child(&self.owners,&path,&entry){
            return Err("E_GIT_CLOSURE_SCOPE: package entry belongs to another owner".into());
        }
        self.entries.insert(path.clone(),entry);
        let lock_path=package.admit_file(&path.join("wang.lock")).map_err(|_|"E_GIT_CLOSURE_PATH: invalid package lock path")?;
        let lock=proof.read_bounded_text(&repo,&lock_path,MAX_METADATA)?;
        self.charge(lock.as_ref().map_or(0,String::len))?;
        let lock=lock.as_ref().map(|s|super::super::parse_lock(&lock_path,s)).transpose()?;
        self.active.insert(package_id);
        self.visit(Some(package_id),&manifest,lock.as_ref(),&BTreeMap::new(),false)?;
        self.active.remove(&package_id);
        Ok(())
    }
    fn complete_lock(&self)->Result<String,String>{
        if self.sources.iter().any(|row|row.state!="installed"){
            return Err("E_GIT_CLOSURE_PIN: incomplete acquired graph".into());
        }
        let mut seen=BTreeSet::new();
        let mut rows=Vec::new();
        for edge in &self.edges{
            let pkg=self.packages.get(edge.package).ok_or("E_GIT_CLOSURE_PIN: invalid package ledger")?;
            let source=&self.sources.get(pkg.source).ok_or("E_GIT_CLOSURE_PIN: invalid source ledger")?.source;
            if seen.insert((edge.alias.clone(),source.origin.clone(),pkg.subdir.clone())){
                rows.push(LockPackage{name:edge.alias.clone(),git:Some(source.origin.clone()),
                    selector:Some(if source.selector=="tag"{LockSelector::Tag}else{LockSelector::Branch}),
                    tag:Some(source.reference.clone()),subdir:pkg.subdir.clone(),commit:Some(source.commit.clone())});
            }
        }
        check_lock_size(LockFile{version:MEMBER_LOCK_VERSION,packages:rows}.encode()?,MAX_METADATA)
    }
    fn charge(&mut self,n:usize)->Result<(),String>{
        self.metadata_bytes=self.metadata_bytes.checked_add(n).ok_or("E_GIT_CLOSURE_BOUND: metadata arithmetic")?;
        if self.metadata_bytes>32*1024*1024{return Err("E_GIT_CLOSURE_BOUND: total manifest/lock bytes".into());}
        Ok(())
    }
    fn visit(&mut self,parent:Option<usize>,manifest:&Manifest,lock:Option<&LockFile>,requested:&BTreeMap<&str,&str>,reachable:bool)->Result<(),String>{
        require_legacy_owner(manifest)?;
        // All descriptors in this owner are validated before any cache read.
        if manifest.dependencies.len()>16384-self.edges.len(){return Err("E_GIT_CLOSURE_BOUND: graph edge limit".into());}
        let mut edges=Vec::new();
        for (name,dep) in &manifest.dependencies{
            let root_request=requested.get(name.as_str()).copied();
            let (owner,from)=exact_owner(name,dep,self.app,lock,root_request)?;
            if root_request.is_some()&&reachable&&owner.source.selector!="branch"{
                return Err("E_GIT_CLOSURE_SCOPE: historical acquisition request requires branch roots".into());
            }
            edges.push((name.as_str(),owner,from));
        }
        for (alias,owner,from) in edges{self.package(parent,alias,owner,from)?;}
        Ok(())
    }
}
pub(super) fn plan(path:&Path,requested:&[(&str,&str)],reachable:bool)->Result<serde_json::Value,String>{
    if requested.is_empty()||requested.len()>32{return Err("E_GIT_CLOSURE_SCOPE: provide 1 to 32 exact root alias/commit pairs".into());}
    let root=LocalWorkspaceRoot::open(path).map_err(|_|"E_GIT_CLOSURE_PATH: invalid application root")?;
    let manifest_raw=bounded_root_input(&root,"wang.toml",false)?.ok_or("E_GIT_CLOSURE_PATH: missing application manifest")?;
    let lock_raw=bounded_root_input(&root,"wang.lock",true)?;
    let manifest=Manifest::parse(&root.path().join("wang.toml"),std::str::from_utf8(&manifest_raw).map_err(|_|"E_GIT_CLOSURE_PATH: application manifest not UTF-8")?)?;
    crate::loader::check_manifest_source_names(&manifest,false)?;
    let lock=lock_raw.as_ref().map(|raw|super::super::parse_lock(&root.path().join("wang.lock"),
        std::str::from_utf8(raw).map_err(|_|"E_GIT_CLOSURE_PATH: application lock not UTF-8")?)).transpose()?;
    let mut direct=BTreeMap::new();
    for &(alias,commit) in requested{
        if direct.insert(alias,commit).is_some()||!manifest.dependencies.contains_key(alias){
            return Err("E_GIT_CLOSURE_SCOPE: unique direct declared root aliases required".into());
        }
    }
    let mut planner=Planner::new(lock.as_ref(),root.path())?;
    let entry=manifest.entry_path(root.path());
    let admitted=root.admit_file(&entry).map_err(|_|"E_GIT_CLOSURE_PATH: invalid application entry")?;
    if admitted!=entry||entry.extension().and_then(|e|e.to_str())!=Some("wang"){
        return Err("E_GIT_CLOSURE_PATH: invalid application entry".into());
    }
    planner.entries.insert(root.path().to_owned(),entry);
    planner.visit(None,&manifest,None,&direct,reachable)?;
    if bounded_root_input(&root,"wang.toml",false)?.as_deref()!=Some(manifest_raw.as_slice())||
       bounded_root_input(&root,"wang.lock",true)?!=lock_raw{
        return Err("E_GIT_CLOSURE_LOCK: application inputs changed during read-only planning".into());
    }
    let result=serde_json::json!({
        "format":"wang-git-closure-plan/1","network":false,"complete":planner.sources.iter().all(|s|s.state=="installed"),
        "manifest_sha256":hex::encode(Sha256::digest(&manifest_raw)),
        "lock_sha256":lock_raw.as_ref().map(|b|hex::encode(Sha256::digest(b))),
        "requested":direct,"root_reachable_requested":reachable,
        "sources":planner.sources,"packages":planner.packages,"edges":planner.edges,
    });
    if serde_json::to_vec(&result).map_err(|_|"E_GIT_CLOSURE_BOUND: plan serialization")?.len()>MAX_PLAN_BYTES{
        return Err("E_GIT_CLOSURE_BOUND: plan output exceeds limit".into());
    }
    check_pretty_plan_size(&result,MAX_PLAN_BYTES)?;
    Ok(result)
}

#[cfg(test)]
#[test]
fn closure_encoded_lengths_include_cli_newline(){
    let value=serde_json::json!({"a":[1,2]});
    let len=serde_json::to_string_pretty(&value).unwrap().len()+1;
    assert!(check_pretty_plan_size(&value,len).is_ok());
    assert!(check_pretty_plan_size(&value,len-1).is_err());
    let encoded="version = 3\n".to_owned();let len=encoded.len();
    assert_eq!(check_lock_size(encoded.clone(),len).unwrap(),encoded);
    assert!(check_lock_size(encoded,len-1).is_err());
    assert_eq!(super::closure_entry_read_cap(4,7,0).unwrap(),4);
    assert_eq!(super::closure_entry_read_cap(4,7,4).unwrap(),3);
    assert_eq!(super::closure_entry_read_cap(4,7,7).unwrap(),0);
    assert!(super::closure_entry_read_cap(4,7,8).is_err());
}
