//! Canonical private nominal-bound specialization boundary metadata.
use super::{abi::{AbiScalar,AbiType,TypeHandle},image::{ExportKind,ImageError,MethodFlags,TypeKind,TypeRef,WangImage},program::WbcProgram,wire::Writer};
use std::collections::{HashMap,HashSet};
const MARKER:&str="wang.private-nominal-bound/1";

#[derive(Debug,Clone,Copy)]
pub(crate) struct Row{
    pub method:u32,pub code:usize,pub slot:usize,pub class:TypeHandle,pub layout:[u8;32],
}

fn scalar(ty:&TypeRef,abi:AbiType)->bool{
    matches!((ty,abi),
        (TypeRef::Bool,AbiType::Scalar(AbiScalar::Bool))|
        (TypeRef::I8,AbiType::Scalar(AbiScalar::I8))|(TypeRef::I16,AbiType::Scalar(AbiScalar::I16))|
        (TypeRef::I32,AbiType::Scalar(AbiScalar::I32))|(TypeRef::I64,AbiType::Scalar(AbiScalar::I64))|
        (TypeRef::U8,AbiType::Scalar(AbiScalar::U8))|(TypeRef::U16,AbiType::Scalar(AbiScalar::U16))|
        (TypeRef::U32,AbiType::Scalar(AbiScalar::U32))|(TypeRef::U64,AbiType::Scalar(AbiScalar::U64))|
        (TypeRef::F32,AbiType::Scalar(AbiScalar::F32))|(TypeRef::F64,AbiType::Scalar(AbiScalar::F64)))
}

pub(crate) fn rows(image:&WangImage)->Result<Vec<Row>,ImageError>{
    if !image.methods.iter().any(|m|m.has_private_nominal_bound()||crate::checker::is_nominal_bound_instance_name(&m.name)){return Ok(Vec::new());}
    let types:HashMap<_,_>=image.types.iter().map(|ty|(ty.id,ty)).collect();
    let exported:HashSet<_>=image.exports.iter().filter_map(|e|(e.kind==ExportKind::Method).then_some(e.handle)).collect();
    let mut counts=HashMap::new();
    for m in &image.methods{if let Some(c)=m.code{*counts.entry((c.unit,c.method)).or_insert(0usize)+=1;}}
    let mut rows=Vec::new();
    for m in &image.methods{
        let named=crate::checker::is_nominal_bound_instance_name(&m.name);
        let marked=m.has_private_nominal_bound();
        if !(named||marked){continue;}
        let invalid=||ImageError::NominalBoundBoundary(m.handle.0);
        let code=m.code.ok_or_else(invalid)?;
        if !named||!marked||!m.flags.contains(MethodFlags::STATIC)
            ||m.flags.0&!(MethodFlags::STATIC|MethodFlags::PRIVATE_NOMINAL_BOUND)!=0
            ||code.unit!=0||counts.get(&(code.unit,code.method))!=Some(&1)
            ||exported.contains(&m.handle.0)||m.params.len()!=m.abi.params.len()||!scalar(&m.ret,m.abi.ret)
            ||types.get(&m.owner).is_none_or(|ty|ty.kind!=TypeKind::Interface||!ty.fields.is_empty()){
            return Err(invalid());
        }
        let before=rows.len();
        for (slot,(ty,abi)) in m.params.iter().zip(&m.abi.params).enumerate(){
            if let (TypeRef::Ref(class),AbiType::Ref)=(ty,abi){
                let def=types.get(class).filter(|def|def.kind==TypeKind::Class&&def.generic_params==0&&!def.interfaces.is_empty()).ok_or_else(invalid)?;
                rows.push(Row{method:m.handle.0,code:code.method as usize,slot,class:*class,layout:def.layout_hash});
            }else if !scalar(ty,*abi){return Err(invalid());}
        }
        if rows.len()==before{return Err(invalid());}
    }
    rows.sort_by_key(|r|(r.method,r.slot));
    Ok(rows)
}

pub(crate) fn section(image:&WangImage,program:Option<&WbcProgram>)->Result<Option<Vec<u8>>,ImageError>{
    let rows=rows(image)?;
    if rows.is_empty(){return Ok(None);}
    let invalid=||ImageError::NominalBoundBoundary(rows[0].method);
    let program=program.ok_or_else(invalid)?;
    let methods:HashMap<_,_>=image.methods.iter().map(|m|(m.handle.0,m)).collect();
    let functions:HashMap<_,_>=program.functions.iter().map(|f|(f.id,f)).collect();
    let modules:HashMap<_,_>=program.modules.iter().map(|m|(m.id,m)).collect();
    let types:HashMap<_,_>=image.types.iter().map(|t|(t.id,t)).collect();
    let mirrors:HashMap<_,_>=program.types.iter().map(|t|(t.id,t)).collect();
    if functions.len()!=program.functions.len()||modules.len()!=program.modules.len()||mirrors.len()!=program.types.len(){return Err(invalid());}
    for row in &rows{
        let m=methods.get(&row.method).ok_or_else(invalid)?;
        let f=functions.get(&row.method).ok_or_else(invalid)?;
        let owner=types.get(&m.owner).ok_or_else(invalid)?;
        let module=modules.get(&m.owner.0).ok_or_else(invalid)?;
        let class=types.get(&row.class).ok_or_else(invalid)?;
        let mirror=mirrors.get(&row.class).ok_or_else(invalid)?;
        if f.module!=m.owner.0||f.code_index as usize!=row.code||f.name!=m.name||owner.name!=module.name
            ||mirror.name!=class.name||mirror.mirror_ref!=row.class.0||mirror.interfaces!=class.interfaces{
            return Err(ImageError::NominalBoundBoundary(row.method));
        }
    }
    let mut writer=Writer::new();
    writer.str(MARKER);writer.u32(rows.len().try_into().map_err(|_|invalid())?);
    for row in rows{
        writer.u32(row.method);writer.u32(row.code as u32);writer.u32(row.slot as u32);writer.u32(row.class.0);writer.bytes(&row.layout);
    }
    Ok(Some(writer.buf))
}
