//! Dormant closure-apply authority parser. No acquisition or cache writes here.
//! User-owned plan and policy are root-bound ordinary files; each transport
//! tuple is explicit and the exact plan bytes are separately committed.
use super::*;
use std::collections::BTreeSet;
use std::path::Component;
const MAX_POLICY_BYTES:usize=1024*1024;
const MAX_NETWORK_SOURCES:usize=32;
const INVALID:&str="E_GIT_CLOSURE_POLICY: invalid exact closure policy";
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DiskPolicy{
    format:String,
    plan_sha256:String,
    limits:Limits,
    sources:Vec<SourcePermit>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits{
    pub(super) sources:usize,
    pub(super) stage_bytes:u64,
    pub(super) file_bytes:u64,
    pub(super) seconds:u64,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePermit{
    origin:String,selector:String,reference:String,commit:String,reachable:bool,
}
pub(super) struct Authority{
    pub(super) limits:Limits,
    sources:BTreeMap<Source,bool>,
}
fn read_input(root:&LocalWorkspaceRoot,path:&Path,cap:usize)->Result<Vec<u8>,String>{
    // One explicit direct child only: no redirected paths, subdirs, or
    // arbitrary host files. An absolute path is not an admitted selector.
    let mut parts=path.components();
    if !matches!(parts.next(),Some(Component::Normal(_)))||parts.next().is_some(){
        return Err(INVALID.into());
    }
    let full=root.path().join(path);
    let m=std::fs::symlink_metadata(&full).map_err(|_|INVALID)?;
    if !m.is_file()||m.len()>cap as u64||
       root.admit_direct_child(path).ok().as_deref()!=Some(full.as_path())||
       full.canonicalize().ok().as_deref()!=Some(full.as_path()){
        return Err(INVALID.into());
    }
    let mut bytes=Vec::new();
    std::fs::File::open(&full).and_then(|file|file.take((cap+1) as u64).read_to_end(&mut bytes)).map_err(|_|INVALID)?;
    if bytes.len()>cap{return Err(INVALID.into());}
    Ok(bytes)
}
pub(super) struct Inputs{
    plan_path:PathBuf,policy_path:PathBuf,plan:Vec<u8>,policy:Vec<u8>,
}
impl Inputs{
    pub(super) fn read(root:&LocalWorkspaceRoot,plan_path:&Path,policy_path:&Path)->Result<Self,String>{
        if plan_path==policy_path||[plan_path,policy_path].iter().any(|path|matches!(path.to_str(),Some("wang.toml"|"wang.lock"))){
            return Err(INVALID.into());
        }
        Ok(Self{plan_path:plan_path.to_owned(),policy_path:policy_path.to_owned(),
            plan:read_input(root,plan_path,MAX_PLAN_INPUT_BYTES)?,policy:read_input(root,policy_path,MAX_POLICY_BYTES)?})
    }
    pub(super) fn verify_unchanged(&self,root:&LocalWorkspaceRoot)->Result<(),String>{
        if read_input(root,&self.plan_path,MAX_PLAN_INPUT_BYTES)?!=self.plan||
           read_input(root,&self.policy_path,MAX_POLICY_BYTES)?!=self.policy{
            return Err("E_GIT_CLOSURE_POLICY: plan or policy changed during apply".into());
        }
        Ok(())
    }
    pub(super) fn authority(&self,expected:&serde_json::Value)->Result<Authority,String>{
        verify(&self.plan,&self.policy,expected)
    }
}
fn verify(plan_raw:&[u8],policy_raw:&[u8],expected:&serde_json::Value)->Result<Authority,String>{
    if plan_raw.len()>MAX_PLAN_INPUT_BYTES||policy_raw.len()>MAX_POLICY_BYTES{return Err(INVALID.into());}
    check_pretty_plan_size(expected,MAX_PLAN_BYTES)?;
    // Exact CLI pretty JSON, ignoring logical LF/CRLF and optional final LF
    // only. No duplicate keys, reordered authority or arbitrary JSON accepted.
    // Policy digest still binds the original raw bytes, not normalized text.
    let plan=std::str::from_utf8(plan_raw).map_err(|_|INVALID)?.replace("\r\n","\n");
    let canonical=serde_json::to_string_pretty(expected).map_err(|_|INVALID)?;
    if plan!=canonical&&plan.strip_suffix('\n')!=Some(canonical.as_str()){
        return Err("E_GIT_CLOSURE_POLICY: plan does not match current read-only exact inventory".into());
    }
    let parsed:DiskPolicy=serde_json::from_slice(policy_raw).map_err(|_|INVALID)?;
    if parsed.format!="wang-git-closure-policy/1"||parsed.plan_sha256!=hex::encode(Sha256::digest(plan_raw))||
       parsed.sources.len()>MAX_NETWORK_SOURCES||
       !(1..=MAX_NETWORK_SOURCES).contains(&parsed.limits.sources)||parsed.sources.len()>parsed.limits.sources||
       !(1024*1024..=1024*1024*1024).contains(&parsed.limits.stage_bytes)||
       !(1024..=256*1024*1024).contains(&parsed.limits.file_bytes)||parsed.limits.file_bytes>parsed.limits.stage_bytes||
       !(1..=300).contains(&parsed.limits.seconds){return Err(INVALID.into());}
    let mut by_origin=BTreeSet::new();
    let mut sources=BTreeMap::new();
    for row in parsed.sources{
        if row.origin.len()>2048||row.reference.len()>256||!super::super::super::valid_lock_ref_name(&row.reference)||
           !super::super::super::is_commit_id(&row.commit)||row.commit.bytes().any(|b|b.is_ascii_uppercase()){
            return Err(INVALID.into());
        }
        let selector=match row.selector.as_str(){"tag" if !row.reachable=>"tag","branch"=>"branch",_=>return Err(INVALID.into())};
        let source=Source{origin:row.origin,selector,reference:row.reference,commit:row.commit};
        source.exact().and_then(|s|s.validate_origin_shape()).map_err(|_|INVALID)?;
        if !by_origin.insert(source.origin.clone())||sources.insert(source,row.reachable).is_some(){
            return Err(INVALID.into());
        }
    }
    Ok(Authority{limits:parsed.limits,sources})
}
impl Authority{
    pub(super) fn permit(&self,source:&Source,root_reachable:Option<bool>)->Result<bool,String>{
        let reachable=*self.sources.get(source)
            .ok_or("E_GIT_CLOSURE_POLICY: missing exact transport tuple authorization")?;
        if root_reachable.is_some_and(|requested|requested!=reachable){
            return Err("E_GIT_CLOSURE_POLICY: root historical branch authority differs from plan".into());
        }
        Ok(reachable)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn base()->(serde_json::Value,Vec<u8>,serde_json::Value,Source){
        let expected=serde_json::json!({"format":"wang-git-closure-plan/1","network":false});
        let plan=format!("{}\n",serde_json::to_string_pretty(&expected).unwrap()).into_bytes();
        let source=Source{origin:"https://example.invalid/owner/repo".into(),selector:"branch",reference:"main".into(),commit:"a".repeat(40)};
        let policy=serde_json::json!({"format":"wang-git-closure-policy/1","plan_sha256":hex::encode(Sha256::digest(&plan)),
            "limits":{"sources":2,"stage_bytes":1048576,"file_bytes":1024,"seconds":5},
            "sources":[{"origin":source.origin.clone(),"selector":"branch","reference":"main","commit":source.commit.clone(),"reachable":true}]});
        (expected,plan,policy,source)
    }
    #[test]fn authority_exact_plan_and_tuple(){
        let (expected,plan,policy,source)=base();
        let p=serde_json::to_vec(&policy).unwrap();
        let auth=verify(&plan,&p,&expected).unwrap();
        assert_eq!(auth.permit(&source,Some(true)),Ok(true));
        assert!(auth.permit(&source,Some(false)).is_err());
        assert!(auth.permit(&Source{commit:"b".repeat(40),..source.clone()},None).is_err());
        let crlf=std::str::from_utf8(&plan).unwrap().replace('\n',"\r\n").into_bytes();
        assert!(verify(&crlf,&p,&expected).is_err());
        let mut updated=policy.clone();updated["plan_sha256"]=hex::encode(Sha256::digest(&crlf)).into();
        assert!(verify(&crlf,&serde_json::to_vec(&updated).unwrap(),&expected).is_ok());
        assert!(verify(&plan,&p,&serde_json::json!({"format":"changed","network":false})).is_err());
        for edit in [("selector",serde_json::json!("tag")),("origin",serde_json::json!("https://user:pass@example.invalid/x")),("commit",serde_json::json!("123"))]{
            let mut invalid=policy.clone();invalid["sources"][0][edit.0]=edit.1;
            assert!(verify(&plan,&serde_json::to_vec(&invalid).unwrap(),&expected).is_err());
        }
        let mut duplicate=policy.clone();let row=duplicate["sources"][0].clone();
        duplicate["sources"].as_array_mut().unwrap().push(row);
        assert!(verify(&plan,&serde_json::to_vec(&duplicate).unwrap(),&expected).is_err());
    }
}
