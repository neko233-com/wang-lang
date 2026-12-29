//! Exact module provenance for ordinary-class module-private fields.
//! Reserved names are not source names: public display spelling is retained.
//! The required container section is derived, never trusted as an authority.
use super::{Lib2Error,Writer};
use crate::hybrid::{image::{TypeKind,WangImage},program::WbcProgram};
use crate::hybrid::abi::TypeHandle;
use std::collections::{BTreeMap,BTreeSet,HashMap,HashSet};

pub(crate) const PREFIX:&str="@wang.private-field/1:";
const MARKER:&str="wang.private-field.module/1";
const MAX_TYPES:usize=4096;
const MAX_FIELDS:usize=4096;
const MAX_PATH:usize=4096;

#[derive(Debug,Clone,PartialEq,Eq)]
pub(crate) struct Scope {
    pub module:u32,
    pub path:String,
    pub fields:Vec<u32>,
    pub display:String,
}

fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_PRIVATE_FIELD_SCOPE: {message}"))}

pub(crate) fn qualified(module:u32,path:&str,display:&str,fields:&[u32])->String{
    let indices=fields.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    format!("{PREFIX}{module}:{}:{indices}:{display}",hex::encode(path))
}

pub(crate) fn display(name:&str)->&str{
    if let Some(marked)=name.strip_prefix(PREFIX){marked.splitn(4,':').nth(3).unwrap_or(name)}else{name}
}

pub(crate) fn parse(name:&str)->Result<Option<Scope>,Lib2Error>{
    let Some(marked)=name.strip_prefix(PREFIX) else{return Ok(None)};
    if marked.len()>MAX_PATH*3+MAX_FIELDS*11+32{return Err(bad("private class marker too long"));}
    let mut parts=marked.splitn(4,':');
    let module=parts.next().and_then(|part|part.parse::<u32>().ok()).ok_or_else(||bad("invalid private class module ID"))?;
    let path_hex=parts.next().ok_or_else(||bad("missing private class module path"))?;
    if path_hex.len()>MAX_PATH*2{return Err(bad("private class module path too long"));}
    let path=String::from_utf8(hex::decode(path_hex).map_err(|_|bad("invalid private class module path"))?).map_err(|_|bad("invalid private class module UTF8"))?;
    let selected=parts.next().ok_or_else(||bad("missing private slot selection"))?;
    let display=parts.next().filter(|d|!d.is_empty()&&!d.contains(':')).ok_or_else(||bad("invalid private class display name"))?;
    if display.len()>MAX_PATH||path.is_empty()||path.contains('\0'){return Err(bad("invalid private class display or module path"));}
    let mut fields=Vec::new();
    if !selected.is_empty(){
        for part in selected.split(','){
            let index=part.parse::<u32>().map_err(|_|bad("invalid private slot index"))?;
            if fields.len()>=MAX_FIELDS||fields.last().is_some_and(|last|*last>=index){return Err(bad("private slot indices must be bounded, unique, sorted"));}
            fields.push(index);
        }
    }
    if qualified(module,&path,display,&fields)!=name{return Err(bad("noncanonical private class marker"));}
    Ok(Some(Scope{module,path,fields,display:display.into()}))
}

/// The module synthetic type has the same numeric ID and exact logical
/// path as its program entry. A free function's owner is that type.
/// Ordinary sibling-class methods can prove module ownership only if their
/// owning TypeDef has the same reserved canonical provenance.
pub(crate) fn section(image:&WangImage,program:Option<&WbcProgram>)->Result<Option<Vec<u8>>,Lib2Error>{
    let mut marked=BTreeMap::new();
    for ty in &image.types{
        if let Some(scope)=parse(&ty.name)?{
            if marked.len()>=MAX_TYPES||ty.kind!=TypeKind::Class||ty.generic_params!=0||scope.fields.iter().any(|index|*index as usize>=ty.fields.len()){
                return Err(bad("private class scope requires a bounded concrete class and actual field slots"));
            }
            if marked.insert(ty.id,(ty,scope)).is_some(){return Err(bad("duplicate private class scope"));}
        }
    }
    if marked.is_empty(){return Ok(None);}
    let program=program.ok_or_else(||bad("private classes require program module metadata"))?;
    let private_modules: BTreeSet<u32>=marked.values().filter_map(|(_,scope)|(!scope.fields.is_empty()).then_some(scope.module)).collect();
    if private_modules.is_empty(){return Err(bad("private class scope requires at least one private field"));}
    let modules:HashMap<_,_>=program.modules.iter().map(|m|(m.id,m)).collect();
    let type_defs:HashMap<_,_>=image.types.iter().map(|t|(t.id,t)).collect();
    let type_mirrors:HashMap<_,_>=program.types.iter().map(|t|(t.id,t)).collect();
    if modules.len()!=program.modules.len()||type_defs.len()!=image.types.len()||type_mirrors.len()!=program.types.len(){
        return Err(bad("duplicate module/type identity"));
    }
    let mut qualified_classes=BTreeSet::new();
    for (handle,(ty,scope)) in &marked{
        let Some(module)=modules.get(&scope.module) else{return Err(bad("private class module missing"));};
        if !private_modules.contains(&scope.module)||module.name!=scope.path||
            type_defs.get(&TypeHandle(scope.module)).is_none_or(|t| t.kind!=TypeKind::Interface||t.name!=scope.path||!t.fields.is_empty())||
            !qualified_classes.insert((scope.module,scope.display.as_str()))||
            type_mirrors.get(handle).is_none_or(|entry|entry.mirror_ref!=handle.0||entry.name!=ty.name||entry.generic_params!=ty.generic_params||entry.interfaces!=ty.interfaces){
            return Err(bad("private class module, nominal name or program mirror mismatch"));
        }
    }
    // Check exact method/code pairing, not merely a caller-controlled code
    // index or Program.module label. Unqualified class methods don't gain
    // access just because a program row names an allowed module.
    let functions:HashMap<_,_>=program.functions.iter().map(|f|(f.id,f)).collect();
    let mut program_codes=HashSet::new();
    for entry in &program.functions{
        if entry.code_index!=u32::MAX&&!program_codes.insert(entry.code_index){return Err(bad("duplicate program code ownership"));}
    }
    if functions.len()!=program.functions.len(){return Err(bad("duplicate function identity"));}
    let mut codes=HashSet::new();
    for (index,method) in image.methods.iter().enumerate(){
        let Some(code)=method.code else{continue;};
        if !codes.insert(code.method){return Err(bad("duplicate code owner in private class archive"));}
        let Some(entry)=functions.get(&(index as u32)) else{return Err(bad("method/code/module mirror missing"));};
        if entry.code_index!=code.method||entry.name!=method.name{return Err(bad("method/code/name mirror mismatch"));}
        if let Some((_,scope))=marked.get(&method.owner){
            if entry.module!=scope.module{return Err(bad("class method module ownership mismatch"));}
        }else if modules.contains_key(&method.owner.0){
            if entry.module!=method.owner.0{return Err(bad("free method module ownership mismatch"));}
        }
    }
    if codes!=program_codes{return Err(bad("program has unowned code"));}
    let mut w=Writer::new();
    w.str(MARKER);w.u32(marked.len() as u32);
    for (handle,(ty,scope)) in marked{
        w.u32(handle.0);w.u32(scope.module);w.str(&scope.path);w.str(&scope.display);w.bytes(&ty.layout_hash);
        w.u32(scope.fields.len() as u32);
        for index in scope.fields{w.u32(index);}
    }
    Ok(Some(w.buf))
}
