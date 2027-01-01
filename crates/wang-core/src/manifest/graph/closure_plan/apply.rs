//! Opt-in exact closure apply. No ordinary loader or updater enters here.
//! Explicit root plan/policy authority stays independent from discovery.
use super::*;
use super::super::super::install::ClosureBudget;
fn root_unchanged(root:&LocalWorkspaceRoot,manifest_raw:&[u8],lock_raw:Option<&[u8]>,inputs:&policy::Inputs)->Result<(),String>{
    if bounded_root_input(root,"wang.toml",false)?.as_deref()!=Some(manifest_raw)||
       bounded_root_input(root,"wang.lock",true)?.as_deref()!=lock_raw{
        return Err("E_GIT_CLOSURE_LOCK: application inputs changed while acquiring".into());
    }
    inputs.verify_unchanged(root)
}
pub(in crate::manifest::graph) fn apply(path:&Path,requested:&[(&str,&str)],reachable:bool,
    plan_path:&Path,policy_path:&Path)->Result<Vec<PathBuf>,String>{
    // Linux cold acquisition only until a separately qualified supervisor.
    if !cfg!(target_os="linux"){return Err("E_GIT_CLOSURE_SCOPE: closure apply currently requires Linux".into());}
    let root=LocalWorkspaceRoot::open(path).map_err(|_|"E_GIT_CLOSURE_PATH: invalid application root")?;
    let inputs=policy::Inputs::read(&root,plan_path,policy_path)?;
    let expected=plan(root.path(),requested,reachable)?;
    let authority=inputs.authority(&expected)?;
    let manifest_raw=bounded_root_input(&root,"wang.toml",false)?.ok_or("E_GIT_CLOSURE_PATH: missing application manifest")?;
    let lock_raw=bounded_root_input(&root,"wang.lock",true)?;
    if expected["manifest_sha256"]!=serde_json::json!(hex::encode(Sha256::digest(&manifest_raw)))||
       expected["lock_sha256"]!=serde_json::json!(lock_raw.as_ref().map(|raw|hex::encode(Sha256::digest(raw)))){
        return Err("E_GIT_CLOSURE_LOCK: application inputs changed after planning".into());
    }
    let manifest=Manifest::parse(&root.path().join("wang.toml"),std::str::from_utf8(&manifest_raw).map_err(|_|"E_GIT_CLOSURE_PATH: application manifest not UTF-8")?)?;
    let lock=lock_raw.as_ref().map(|raw|super::super::super::parse_lock(&root.path().join("wang.lock"),
        std::str::from_utf8(raw).map_err(|_|"E_GIT_CLOSURE_PATH: application lock not UTF-8")?)).transpose()?;
    let direct=requested.iter().copied().collect::<BTreeMap<_,_>>();
    if direct.len()!=requested.len(){return Err("E_GIT_CLOSURE_SCOPE: duplicate exact root alias".into());}
    let mut root_sources=BTreeMap::new();
    for (&alias,&commit) in &direct{
        let dep=manifest.dependencies.get(alias).ok_or("E_GIT_CLOSURE_SCOPE: missing requested root alias")?;
        let (owner,_)=exact_owner(alias,dep,lock.as_ref(),None,Some(commit))?;
        // If this source is reached first through another owner, its root
        // historical policy still applies to any later actual acquisition.
        root_sources.insert(owner.source,reachable);
    }
    // Precheck every currently visible missing tuple before initializing the
    // shared cache. Newly discovered exact tuples require the same authority.
    for row in expected["sources"].as_array().ok_or("E_GIT_CLOSURE_POLICY: invalid plan source ledger")?{
        if row["state"]=="missing"{
            let get=|name:&str|row[name].as_str().ok_or("E_GIT_CLOSURE_POLICY: invalid plan source");
            let selector=match get("selector")?{"tag"=>"tag","branch"=>"branch",_=>return Err("E_GIT_CLOSURE_POLICY: invalid plan selector".into())};
            let source=Source{origin:get("origin")?.to_owned(),selector,reference:get("reference")?.to_owned(),commit:get("commit")?.to_owned()};
            authority.permit(&source,root_sources.get(&source).copied())?;
        }
    }
    let limits=&authority.limits;
    let mut budget=ClosureBudget::new(limits.sources,limits.stage_bytes,limits.file_bytes,limits.seconds)?;
    let guard=||root_unchanged(&root,&manifest_raw,lock_raw.as_deref(),&inputs);
    guard()?;
    let pkg=install::bootstrap_cache(root.path())?;
    if installed_application_root(root.path())?.path()!=root.path(){return Err("E_GIT_CLOSURE_PATH: application boundary changed".into());}
    let mut prepared=Vec::<(String,PreparedSource)>::new();
    let expected_lock={
        let mut resolve=|source:&Source,alias:&str|->Result<Option<PathBuf>,String>{
            guard()?;
            let exact=source.exact()?;
            let item=match PreparedSource::reuse_exact(pkg.clone(),exact.clone(),alias)?{
                Some(item)=>item,
                None=>{
                    let historical=authority.permit(source,root_sources.get(source).copied())?;
                    PreparedSource::prepare_supervised(pkg.clone(),exact,alias,historical,&mut budget)?
                }
            };
            let repo=item.repo.clone();
            prepared.push((alias.to_owned(),item));
            Ok(Some(repo))
        };
        let mut planner=Planner::new(lock.as_ref(),root.path())?;
        planner.resolver=Some(&mut resolve);
        let entry=manifest.entry_path(root.path());
        let admitted=root.admit_file(&entry).map_err(|_|"E_GIT_CLOSURE_PATH: invalid application entry")?;
        if admitted!=entry||entry.extension().and_then(|e|e.to_str())!=Some("wang"){
            return Err("E_GIT_CLOSURE_PATH: invalid application entry".into());
        }
        planner.entries.insert(root.path().to_owned(),entry);
        planner.visit(None,&manifest,None,&direct,reachable)?;
        planner.complete_lock()?
    };
    let validate=|locations:&[(ExactSource,PathBuf)]|->Result<(Vec<PathBuf>,String),String>{
        let mut selections=Selections::exact_application();
        selections.closure_prepared_only=true;
        selections.closure_entry_bounds=Some((limits.file_bytes,limits.stage_bytes));
        selections.prepared_sources=locations.to_vec();
        let mut walk=Walk::new(root.path(),selections,Mode::Get,lock.as_ref())?;
        walk.visit(root.path(),&manifest,None,false)?;
        walk.verify_installed_entries()?;
        let encoded=LockFile{version:MEMBER_LOCK_VERSION,packages:walk.rows}.encode()?;
        Ok((walk.packages,encoded))
    };
    let staged=prepared.iter().map(|(_,item)|(item.source.clone(),item.repo.clone())).collect::<Vec<_>>();
    let (_,staged_lock)=validate(&staged)?;
    if staged_lock!=expected_lock{return Err("E_GIT_CLOSURE_PIN: staged graph differs from exact discovery ledger".into());}
    guard()?;
    budget.verify_stage_roster(prepared.iter().filter(|(_,item)|item.is_staged()).map(|(_,item)|item.repo.as_path()))?;
    // Only complete immutable generations may now become reusable. A later
    // publication/lock refusal must not delete shared or concurrent snapshots.
    let mut published=Vec::with_capacity(prepared.len());
    for (alias,item) in &prepared{
        budget.check_deadline()?;guard()?;
        let (repo,_)=item.publish(alias)?;
        published.push((item.source.clone(),repo));
    }
    budget.check_deadline()?;
    let (packages,actual)=validate(&published)?;
    if actual!=expected_lock{return Err("E_GIT_CLOSURE_PIN: published graph differs from exact discovery ledger".into());}
    budget.check_deadline()?;guard()?;
    // Existing v3 atomic replacement semantics with the additional bounded
    // guarded root input checks. No claim of a cross-process lock protocol.
    write_member_lock_guarded(root.path(),lock_raw.as_deref(),&actual,Some(&manifest_raw),Some(&||{budget.check_deadline()?;guard()}))?;
    Ok(packages)
}
