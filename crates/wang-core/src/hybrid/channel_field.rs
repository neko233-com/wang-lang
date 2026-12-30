//! Field-only nominal WBC resource descriptors for Channel<int64> and Channel<string>.
//! A process handle's ordinary erased Ref does not establish its payload
//! kind, ownership or originating image. The reserved field TypeRef is
//! hashed into the existing layout, and mandatory section29 binds all exact
//! class slots and typed constructor sites. No public method ABI changes.
use crate::{checker::StructDef,types::{IntTy,Type}};
use super::{abi::TypeHandle,bytecode::{CodeUnit,Op,BUILTIN_CHANNEL_CREATE_FIELD_I64,BUILTIN_CHANNEL_CREATE_FIELD_STRING},container::Lib2Error,image::{FieldAccess,TypeKind,TypeRef,WangImage},program::{ProgramConst,WbcProgram}};
mod flow;
pub(crate) use flow::Flow as StringFieldFlow;
pub(crate) fn string_flow(project:&crate::checker::CheckedProject)->&StringFieldFlow{
    project.wbc_string_channel_field_flow.get_or_init(||{
        if project.structs.values().any(|d|eligible_class(d)&&d.fields.iter().any(|(_,ty,_)|source_kind(ty)==Some(Kind::String))){flow::prove(project)}
        else{StringFieldFlow::default()}
    })
}
pub(crate) const FIELD_I64_CHANNEL:TypeHandle=TypeHandle(u32::MAX-2);
pub(crate) const FIELD_STRING_CHANNEL:TypeHandle=TypeHandle(u32::MAX-3);
pub(crate) const PARAM_STRING_CHANNEL:TypeHandle=TypeHandle(u32::MAX-4);
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
#[repr(u8)]
pub(crate) enum Kind{I64=1,String=2}
impl Kind{
    pub(crate) fn sentinel(self)->TypeHandle{match self{Self::I64=>FIELD_I64_CHANNEL,Self::String=>FIELD_STRING_CHANNEL}}
    pub(crate) fn constructor(self)->u32{match self{Self::I64=>BUILTIN_CHANNEL_CREATE_FIELD_I64,Self::String=>BUILTIN_CHANNEL_CREATE_FIELD_STRING}}
}
fn reserved(id:TypeHandle)->bool{matches!(id,FIELD_I64_CHANNEL|FIELD_STRING_CHANNEL|PARAM_STRING_CHANNEL)}
pub(crate) fn is_string_param(ty:&TypeRef)->bool{matches!(ty,TypeRef::Ref(id) if *id==PARAM_STRING_CHANNEL)}
fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_CHANNEL_FIELD_IDENTITY: {message}"))}
pub(crate) fn field_kind(ty:&TypeRef)->Option<Kind>{match ty{TypeRef::Ref(id) if *id==FIELD_I64_CHANNEL=>Some(Kind::I64),TypeRef::Ref(id) if *id==FIELD_STRING_CHANNEL=>Some(Kind::String),_=>None}}
pub(crate) fn is_field(ty:&TypeRef)->bool{field_kind(ty).is_some()}
fn contains(ty:&TypeRef)->bool{
    is_field(ty)||is_string_param(ty)||matches!(ty,TypeRef::Array(inner)|TypeRef::FixedArray(inner,_) if contains(inner))
}
pub(crate) fn eligible_class(def:&StructDef)->bool{
    !def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none()&&!def.annotations.iter().any(|a|matches!(a.name.as_str(),"WangSchema"|"WangRecord"))
}
pub(crate) fn source_kind(ty:&Type)->Option<Kind>{match ty{Type::Channel(inner) if **inner==Type::Int(IntTy::I64)=>Some(Kind::I64),Type::Channel(inner) if **inner==Type::Str=>Some(Kind::String),_=>None}}
pub(crate) fn source_field_kind(project:&crate::checker::CheckedProject,ty:&Type)->Option<Kind>{
    let kind=source_kind(ty)?;
    project.structs.values().any(|d|eligible_class(d)&&d.fields.iter().any(|(_,ty,_)|source_kind(ty)==Some(kind))).then_some(kind)
}
pub(super) fn section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    if image.types.iter().any(|t|reserved(t.id)||t.interfaces.iter().copied().any(reserved))||image.methods.iter().any(|m|reserved(m.owner)||contains(&m.ret)||m.params.iter().any(|ty|contains(ty)&&!is_string_param(ty))){
        return Err(bad("reserved Channel field type cannot be a method or nominal type handle"));
    }
    if let Some(program)=program{
        if program.types.iter().any(|t|reserved(t.id)||reserved(TypeHandle(t.mirror_ref))||t.interfaces.iter().copied().any(reserved))||program.constants.iter().any(|c|matches!(c,ProgramConst::TypeHandleConst(id) if reserved(*id))){
            return Err(bad("reserved Channel field type cannot be a program type or constant"));
        }
    }
    let mut params=Vec::new();
    let mut parameter_slots=std::collections::HashSet::new();
    let mut code_owners=std::collections::HashMap::new();
    for method in &image.methods{
        if let Some(c)=method.code{*code_owners.entry((c.unit,c.method)).or_insert(0usize)+=1;}
    }
    for method in &image.methods{
        for (slot,ty) in method.params.iter().enumerate(){
            if !is_string_param(ty){continue;}
            let owner=image.types.iter().find(|t|t.id==method.owner).ok_or_else(||bad("typed Channel parameter owner absent"))?;
            let p=program.ok_or_else(||bad("typed Channel parameter requires exact program mirror"))?;
            let is_module=p.modules.iter().any(|m|m.id==owner.id.0);
            let concrete=owner.kind==TypeKind::Class&&owner.interfaces.is_empty()
                &&method.flags.contains(super::image::MethodFlags::VERIFIED_VIRTUAL)&&slot>0;
            let static_module=is_module&&method.flags.contains(super::image::MethodFlags::STATIC);
            if !(concrete||static_module)||owner.generic_params!=0
                ||method.abi.params.get(slot)!=Some(&super::abi::AbiType::Ref){return Err(bad("invalid exact Channel parameter ABI"));}
            let code_ref=method.code.filter(|c|c.unit==0).ok_or_else(||bad("typed Channel parameter requires checked code"))?;
            let body=code.methods.get(code_ref.method as usize).ok_or_else(||bad("typed Channel parameter code absent"))?;
            let mirror=p.functions.get(method.handle.0 as usize).ok_or_else(||bad("typed Channel parameter function mirror absent"))?;
            let register=u8::try_from(slot).map_err(|_|bad("typed Channel parameter slot overflow"))?;
            if code_owners.get(&(code_ref.unit,code_ref.method))!=Some(&1)
                ||mirror.id!=method.handle.0||mirror.name!=method.name||mirror.code_index!=code_ref.method
                ||p.resumes.iter().any(|resume|resume.function==method.handle.0)
                ||mirror.param_regs.get(slot).copied()!=Some(register)
                ||body.sig.params.get(slot)!=Some(&super::bytecode::RegType::Ref)||!parameter_slots.insert((code_ref.method,slot)){
                return Err(bad("invalid or duplicate typed Channel parameter slot"));
            }
            if params.len()>=65_536{return Err(bad("too many typed Channel parameter slots"));}
            params.push((method.handle.0,code_ref.method,slot as u32,Kind::String));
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
                rows.push((handle,owner.id.0,slot as u32,owner.layout_hash,field_kind(&field.ty).ok_or_else(||bad("missing exact Channel kind"))?));
            }
            handle=handle.checked_add(1).ok_or_else(||bad("field handle overflow"))?;
        }
    }
    let declared_kinds=rows.iter().fold(0u8,|bits,row|bits|(1u8<<(row.4 as u8)));
    if !params.is_empty()&&declared_kinds&(1u8<<(Kind::String as u8))==0{return Err(bad("typed String Channel parameter requires matching declared fields"));}
    let mut sites=Vec::new();
    for (method,body) in code.methods.iter().enumerate(){for (pc,ins) in body.code.iter().enumerate(){
        if ins.op==Op::CallBuiltin{
            let kind=match ins.imm{BUILTIN_CHANNEL_CREATE_FIELD_I64=>Kind::I64,BUILTIN_CHANNEL_CREATE_FIELD_STRING=>Kind::String,_=>continue};
            if sites.len()>=65_536{return Err(bad("too many typed Channel construction sites"));}
            if declared_kinds&(1u8<<(kind as u8))==0{return Err(bad("typed Channel constructor requires declared matching fields"));}
            sites.push((method as u32,pc as u32,kind));
        }
    }}
    if rows.is_empty(){if !sites.is_empty()||!params.is_empty(){return Err(bad("typed Channel field constructor/parameter requires declared fields"));}return Ok(None);}
    let mut out=b"wang.channel-field/typed/3".to_vec();out.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (field,owner,slot,hash,kind) in rows{out.extend_from_slice(&field.to_le_bytes());out.extend_from_slice(&owner.to_le_bytes());out.extend_from_slice(&slot.to_le_bytes());out.extend_from_slice(&hash);out.push(kind as u8);}
    out.extend_from_slice(&(sites.len()as u32).to_le_bytes());for (method,pc,kind) in sites{out.extend_from_slice(&method.to_le_bytes());out.extend_from_slice(&pc.to_le_bytes());out.push(kind as u8);}
    out.extend_from_slice(&(params.len()as u32).to_le_bytes());for (method,code,slot,kind) in params{out.extend_from_slice(&method.to_le_bytes());out.extend_from_slice(&code.to_le_bytes());out.extend_from_slice(&slot.to_le_bytes());out.push(kind as u8);}
    Ok(Some(out))
}
