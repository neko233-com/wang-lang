//! Field-only ordinary unit Task provenance. Never an erased Ref ABI.
use super::{abi::{FieldHandle,TypeHandle},bytecode::{CodeUnit,Op},container::Lib2Error,image::{FieldAccess,MethodFlags,TypeKind,TypeRef,WangImage},program::{ProgramConst,WbcProgram}};
use std::collections::{HashMap,HashSet};
use crate::{checker::StructDef,types::Type};
pub(crate) const FIELD_TASK:TypeHandle=TypeHandle(u32::MAX-5);
pub(crate) fn is_field(ty:&TypeRef)->bool{matches!(ty,TypeRef::Ref(id) if *id==FIELD_TASK)}
fn contains(ty:&TypeRef)->bool{is_field(ty)||matches!(ty,TypeRef::Array(inner)|TypeRef::FixedArray(inner,_) if contains(inner))}
pub(crate) fn eligible(def:&StructDef,ty:&Type)->bool{*ty==Type::Task&&super::channel_field::eligible_class(def)&&def.implements.is_empty()}
fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_TASK_FIELD_IDENTITY: {message}"))}
#[derive(Debug,Clone,Default)]
pub(super) struct Plan{pub(super) fields:HashSet<FieldHandle>,pub(super) sites:HashSet<(usize,usize)>,pub(super) marker:Option<Vec<u8>>}
pub(super) fn plan(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Plan,Lib2Error>{
    if image.types.iter().any(|t|t.id==FIELD_TASK||t.interfaces.contains(&FIELD_TASK))||image.methods.iter().any(|m|m.owner==FIELD_TASK||contains(&m.ret)||m.params.iter().any(contains)){return Err(bad("field-only type used outside exact field"));}
    if let Some(p)=program{if p.types.iter().any(|t|t.id==FIELD_TASK||t.mirror_ref==FIELD_TASK.0||t.interfaces.contains(&FIELD_TASK))||p.constants.iter().any(|c|matches!(c,ProgramConst::TypeHandleConst(id) if *id==FIELD_TASK)){return Err(bad("reserved field type in program metadata"));}}
    let mut plan=Plan::default();let mut fields=Vec::new();let mut handle=0u32;
    for owner in &image.types{for (slot,field) in owner.fields.iter().enumerate(){
        if contains(&field.ty){
            if !is_field(&field.ty)||owner.kind!=TypeKind::Class||owner.generic_params!=0||!owner.interfaces.is_empty()||field.size!=8||field.offset%8!=0||!matches!(field.access,FieldAccess::Excluded|FieldAccess::Readonly){return Err(bad("invalid ordinary Task field layout"));}
            let p=program.ok_or_else(||bad("Task fields require exact program mirror"))?;
            let mut mirrors=p.types.iter().filter(|t|t.id==owner.id);
            if !mirrors.next().is_some_and(|t|t.mirror_ref==owner.id.0&&t.name==owner.name&&t.generic_params==0&&t.interfaces.is_empty())||mirrors.next().is_some(){return Err(bad("missing exact Task class mirror"));}
            if fields.len()>=4096{return Err(bad("too many Task fields"));}
            let slot=u32::try_from(slot).map_err(|_|bad("slot overflow"))?;
            fields.push((handle,owner.id.0,slot,owner.layout_hash));plan.fields.insert(FieldHandle(handle));
        }
        handle=handle.checked_add(1).ok_or_else(||bad("field handle overflow"))?;
    }}
    if fields.is_empty(){return Ok(plan);}
    let p=program.ok_or_else(||bad("missing Task field program"))?;
    let mut owners=HashMap::new();for m in &image.methods{if let Some(c)=m.code{let key=(c.unit,c.method);if owners.insert(key,Some(m)).is_some(){owners.insert(key,None);}}}
    let resumes:HashSet<_>=p.resumes.iter().map(|resume|resume.function).collect();
    let mut sites=Vec::new();
    for (method_index,body) in code.methods.iter().enumerate(){for (pc,ins) in body.code.iter().enumerate(){
        // Explicit ordinary Task.Launch is detached by language contract.
        // No linked/resumable, token or pair-wait launch may seed this field.
        if ins.op!=Op::TaskLaunch||!ins.detached_task()||ins.pair_wait_task(){continue;}
        let index=u32::try_from(method_index).map_err(|_|bad("code index overflow"))?;
        let m=owners.get(&(0,index)).and_then(|m|*m).ok_or_else(||bad("launch site lacks unique method owner"))?;
        let mirror=p.functions.get(m.handle.0 as usize).ok_or_else(||bad("launch site lacks function mirror"))?;
        if m.flags.contains(MethodFlags::NATIVE)||m.flags.contains(MethodFlags::SOURCE_ONLY)||mirror.id!=m.handle.0||mirror.name!=m.name||mirror.code_index!=index{return Err(bad("invalid ordinary Task launch mirror"));}
        if resumes.contains(&m.handle.0){continue;}
        if sites.len()>=65_536{return Err(bad("too many Task launch sites"));}
        sites.push((m.handle.0,index,u32::try_from(pc).map_err(|_|bad("PC overflow"))?,ins.a,ins.b,ins.c,ins.imm));
        plan.sites.insert((method_index,pc));
    }}
    let mut out=b"wang.task-field/1".to_vec();out.extend_from_slice(&(fields.len()as u32).to_le_bytes());
    for (field,owner,slot,hash) in fields{out.extend_from_slice(&field.to_le_bytes());out.extend_from_slice(&owner.to_le_bytes());out.extend_from_slice(&slot.to_le_bytes());out.extend_from_slice(&hash);}
    out.extend_from_slice(&(sites.len()as u32).to_le_bytes());
    for (method,index,pc,a,b,c,imm) in sites{out.extend_from_slice(&method.to_le_bytes());out.extend_from_slice(&index.to_le_bytes());out.extend_from_slice(&pc.to_le_bytes());out.extend_from_slice(&[a,b,c]);out.extend_from_slice(&imm.to_le_bytes());}
    plan.marker=Some(out);Ok(plan)
}
