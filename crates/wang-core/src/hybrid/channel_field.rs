//! Field-only nominal WBC resource descriptor for Channel<int64>.
//! A process handle's ordinary erased Ref does not establish its payload
//! kind, ownership or originating image. The reserved field TypeRef is
//! hashed into the existing layout, and mandatory section29 binds all exact
//! class slots and typed constructor sites. No public method ABI changes.
use crate::{checker::StructDef,types::{IntTy,Type}};
use super::{abi::TypeHandle,bytecode::{CodeUnit,Op,BUILTIN_CHANNEL_CREATE_FIELD_I64},container::Lib2Error,image::{FieldAccess,TypeKind,TypeRef,WangImage},program::{ProgramConst,WbcProgram}};
pub(crate) const FIELD_I64_CHANNEL:TypeHandle=TypeHandle(u32::MAX-2);
fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_CHANNEL_FIELD_IDENTITY: {message}"))}
pub(crate) fn is_field(ty:&TypeRef)->bool{matches!(ty,TypeRef::Ref(id) if *id==FIELD_I64_CHANNEL)}
fn contains(ty:&TypeRef)->bool{
    is_field(ty)||matches!(ty,TypeRef::Array(inner)|TypeRef::FixedArray(inner,_) if contains(inner))
}
pub(crate) fn eligible_class(def:&StructDef)->bool{
    !def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none()&&!def.annotations.iter().any(|a|matches!(a.name.as_str(),"WangSchema"|"WangRecord"))
}
pub(crate) fn i64_channel(ty:&Type)->bool{matches!(ty,Type::Channel(inner) if **inner==Type::Int(IntTy::I64))}
pub(crate) fn project_has_fields(project:&crate::checker::CheckedProject)->bool{
    project.structs.values().any(|d|eligible_class(d)&&d.fields.iter().any(|(_,ty,_)|i64_channel(ty)))
}
pub(super) fn section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    if image.types.iter().any(|t|t.id==FIELD_I64_CHANNEL||t.interfaces.contains(&FIELD_I64_CHANNEL))||image.methods.iter().any(|m|m.owner==FIELD_I64_CHANNEL||contains(&m.ret)||m.params.iter().any(contains)){
        return Err(bad("reserved Channel field type cannot be a method or nominal type handle"));
    }
    if let Some(program)=program{
        if program.types.iter().any(|t|t.id==FIELD_I64_CHANNEL||t.mirror_ref==FIELD_I64_CHANNEL.0||t.interfaces.contains(&FIELD_I64_CHANNEL))||program.constants.iter().any(|c|matches!(c,ProgramConst::TypeHandleConst(id) if *id==FIELD_I64_CHANNEL)){
            return Err(bad("reserved Channel field type cannot be a program type or constant"));
        }
    }
    let mut rows=Vec::new();let mut handle=0u32;
    for owner in &image.types{
        for (slot,field) in owner.fields.iter().enumerate(){
            if contains(&field.ty){
                if !is_field(&field.ty)||owner.kind!=TypeKind::Class||owner.generic_params!=0||field.size!=8||field.offset%8!=0||!matches!(field.access,FieldAccess::Excluded|FieldAccess::Readonly){return Err(bad("invalid field-only Channel layout"));}
                let p=program.ok_or_else(||bad("Channel fields require exact program mirror"))?;
                let mut mirrors=p.types.iter().filter(|t|t.id==owner.id);
                if !mirrors.next().is_some_and(|row|row.mirror_ref==owner.id.0&&row.name==owner.name&&row.generic_params==0)||mirrors.next().is_some(){return Err(bad("missing or contradictory Channel class mirror"));}
                if rows.len()>=4096{return Err(bad("too many typed Channel fields"));}
                rows.push((handle,owner.id.0,slot as u32,owner.layout_hash));
            }
            handle=handle.checked_add(1).ok_or_else(||bad("field handle overflow"))?;
        }
    }
    let mut sites=Vec::new();
    for (method,body) in code.methods.iter().enumerate(){for (pc,ins) in body.code.iter().enumerate(){
        if ins.op==Op::CallBuiltin&&ins.imm==BUILTIN_CHANNEL_CREATE_FIELD_I64{
            if sites.len()>=65_536{return Err(bad("too many typed Channel construction sites"));}
            sites.push((method as u32,pc as u32));
        }
    }}
    if rows.is_empty(){if !sites.is_empty(){return Err(bad("typed Channel field constructor requires declared fields"));}return Ok(None);}
    let mut out=b"wang.channel-field/i64/1".to_vec();out.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (field,owner,slot,hash) in rows{out.extend_from_slice(&field.to_le_bytes());out.extend_from_slice(&owner.to_le_bytes());out.extend_from_slice(&slot.to_le_bytes());out.extend_from_slice(&hash);}
    out.extend_from_slice(&(sites.len()as u32).to_le_bytes());for (method,pc) in sites{out.extend_from_slice(&method.to_le_bytes());out.extend_from_slice(&pc.to_le_bytes());}
    Ok(Some(out))
}
