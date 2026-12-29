//! Exact C embedding write authority for verified ordinary WBC class fields.
//! The immutable snapshot belongs to one loaded nominal namespace, not an
//! object display name, wire ordinal reused by another image, or host value.
use super::{abi::{TypeHandle,STRING_TYPE_HANDLE},container::Lib2Error,image::{FieldAccess,FieldDef,TypeKind,TypeRef,WangImage},program::WbcProgram};
use crate::value::{ObjectCell,Value};
use std::{collections::HashMap,sync::Arc};

const MARKER:&[u8]=b"wang.embed-class-fields/1";

fn bad(detail:&str)->Lib2Error{
    Lib2Error::InvalidSchemaIdentities(format!("E_EMBED_FIELD_AUTHORITY: {detail}"))
}

fn supported_type(types:&HashMap<TypeHandle,TypeKind>,ty:&TypeRef)->bool{
    match ty{
        TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|
        TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64=>true,
        TypeRef::Ref(id) if *id==STRING_TYPE_HANDLE=>true,
        TypeRef::Ref(id) if id.0!=0=>types.get(id).is_some_and(|kind|matches!(kind,TypeKind::Class|TypeKind::Interface)),
        _=>false,
    }
}

/// Reconstruct the canonical required feature section from the already
/// hash-bound per-field access flags. A missing/forged side section cannot
/// grant or remove admission. Legacy images have no flags and no section.
pub(crate) fn section(image:&WangImage,program:Option<&WbcProgram>)->Result<Option<Vec<u8>>,Lib2Error>{
    let mut marked=image.types.iter().filter(|ty|ty.fields.iter().any(|f|f.access!=FieldAccess::Legacy)).collect::<Vec<_>>();
    if marked.is_empty(){return Ok(None);}
    let program=program.ok_or_else(||bad("marked fields require exact program mirrors"))?;
    let mirrors:HashMap<_,_>=program.types.iter().map(|row|(row.id,row)).collect();
    if mirrors.len()!=program.types.len(){return Err(bad("duplicate type mirrors"));}
    let types:HashMap<_,_>=image.types.iter().filter(|ty|ty.generic_params==0).map(|ty|(ty.id,ty.kind)).collect();
    marked.sort_by_key(|ty|ty.id.0);
    let mut bytes=MARKER.to_vec();
    bytes.extend_from_slice(&(u32::try_from(marked.len()).map_err(|_|bad("too many marked class types"))?).to_le_bytes());
    for ty in marked{
        let mut offset=0u32;
        let mut layout_inputs=Vec::with_capacity(ty.fields.len());
        for field in &ty.fields{
            let input=super::build::field_layout(&field.ty);
            let aligned=offset.checked_add(input.align-1).ok_or_else(||bad("field layout overflow"))?&!(input.align-1);
            if field.offset!=aligned||field.size!=input.size{return Err(bad("noncanonical marked logical field size or offset"));}
            offset=aligned.checked_add(input.size).ok_or_else(||bad("field layout overflow"))?;
            layout_inputs.push(input);
        }
        if super::image::compute_struct_layout(&layout_inputs).map_err(|_|bad("invalid marked class layout"))?!=ty.layout{
            return Err(bad("marked class layout differs from exact fields"));
        }
        if ty.kind!=TypeKind::Class||ty.generic_params!=0||ty.fields.iter().any(|f|f.access==FieldAccess::Legacy||
            (f.access==FieldAccess::Writable&&!supported_type(&types,&f.ty)))||
            mirrors.get(&ty.id).is_none_or(|row|row.mirror_ref!=ty.id.0||row.name!=ty.name||row.generic_params!=ty.generic_params||row.interfaces!=ty.interfaces){
            return Err(bad("marked class field type, coverage or program mirror mismatch"));
        }
        bytes.extend_from_slice(&ty.id.0.to_le_bytes());
        bytes.extend_from_slice(&ty.layout_hash);
        bytes.extend_from_slice(&(u32::try_from(ty.fields.len()).map_err(|_|bad("too many marked fields"))?).to_le_bytes());
        bytes.extend(ty.fields.iter().map(|f|f.access as u8));
    }
    Ok(Some(bytes))
}

/// Immutable data retained once per installed C embedding generation.
/// It contains checked metadata only, never live objects or guest code.
#[doc(hidden)]
pub struct WbcClassWrites{
    namespace:Arc<()>,
    types:HashMap<TypeHandle,ClassWriteRow>,
}
struct ClassWriteRow{
    id:TypeHandle,
    name:String,
    kind:TypeKind,
    fields:Vec<FieldDef>,
    interfaces:Vec<TypeHandle>,
}

#[doc(hidden)]
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WbcWriteError{Invalid,Unsupported}

impl WbcClassWrites{
    pub(crate) fn new(image:&WangImage,namespace:Arc<()>)->Self{
        Self{namespace,types:image.types.iter().filter(|t|t.generic_params==0&&matches!(t.kind,TypeKind::Class|TypeKind::Interface)).map(|t|(t.id,ClassWriteRow{id:t.id,name:t.name.clone(),kind:t.kind,fields:t.fields.clone(),interfaces:t.interfaces.clone()})).collect()}
    }
    pub fn owns(&self,obj:&ObjectCell)->bool{
        obj.wbc_nominal.as_ref().is_some_and(|(namespace,_)|Arc::ptr_eq(namespace,&self.namespace))
    }
    fn class(&self,obj:&ObjectCell)->Result<&ClassWriteRow,WbcWriteError>{
        let (namespace,id)=obj.wbc_nominal.as_ref().ok_or(WbcWriteError::Invalid)?;
        if !Arc::ptr_eq(namespace,&self.namespace){return Err(WbcWriteError::Invalid);}
        let row=self.types.get(&TypeHandle(*id)).filter(|ty|ty.kind==TypeKind::Class).ok_or(WbcWriteError::Invalid)?;
        let actual=obj.try_borrow().map_err(|_|WbcWriteError::Invalid)?;
        if actual.key!=row.name||actual.fields.len()!=row.fields.len()||
            actual.fields.iter().zip(&row.fields).any(|((name,_),field)|name!=&field.name){
            return Err(WbcWriteError::Invalid);
        }
        Ok(row)
    }
    fn public_field(&self,obj:&ObjectCell,key:&str)->Result<(usize,&FieldDef),WbcWriteError>{
        let row=self.class(obj)?;
        let (slot,field)=row.fields.iter().enumerate().find(|(_,f)|f.name==key).ok_or(WbcWriteError::Invalid)?;
        if obj.abi_private_wbc_slots().map_err(|_|WbcWriteError::Invalid)?.is_some_and(|slots|slots.binary_search(&(slot as u32)).is_ok()){
            return Err(WbcWriteError::Invalid);
        }
        Ok((slot,field))
    }
    pub fn read_type(&self,obj:&ObjectCell,key:&str)->Result<&TypeRef,WbcWriteError>{
        Ok(&self.public_field(obj,key)?.1.ty)
    }
    pub fn nominal_type(&self,id:TypeHandle)->bool{id.0!=0&&self.types.contains_key(&id)}
    pub fn resolve(&self,obj:&ObjectCell,key:&str)->Result<(usize,&TypeRef),WbcWriteError>{
        let (slot,field)=self.public_field(obj,key)?;
        match field.access{
            FieldAccess::Readonly=>Err(WbcWriteError::Invalid),
            FieldAccess::Legacy|FieldAccess::Excluded=>Err(WbcWriteError::Unsupported),
            FieldAccess::Writable=>Ok((slot,&field.ty)),
        }
    }
    pub fn accepts_ref(&self,expected:TypeHandle,value:&Value)->bool{
        if expected==STRING_TYPE_HANDLE{return matches!(value,Value::Str(_));}
        let Value::Obj(obj)=value else{return false};
        let Ok(actual)=self.class(obj) else{return false};
        let Some(declared)=self.types.get(&expected) else{return false};
        match declared.kind{
            TypeKind::Class=>actual.id==expected,
            TypeKind::Interface=>actual.interfaces.contains(&expected),
            _=>false,
        }
    }
}
