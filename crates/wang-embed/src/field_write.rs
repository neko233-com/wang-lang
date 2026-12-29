//! Immutable checked source class projection/write metadata retained per
//! generation. Historical handles never consult a newer same-name class.
use std::collections::{HashMap,HashSet};
use wang_core::{checker::CheckedProject,hybrid::{abi::STRING_TYPE_HANDLE,image::TypeRef,embed_fields::{WbcClassWrites,WbcWriteError}},types::{Type,IntTy,UIntTy,FloatTy},value::{ObjectCell,Value}};
use crate::{abi::{WangStatus,WangValue,WangValueKind},values::check_call_argument};

pub(crate) struct SourceClassWrites{
    classes:HashMap<String,SourceClass>,
    interfaces:HashSet<String>,
}
struct SourceClass{
    fields:Vec<SourceField>,
    private:Vec<String>,
    implements:Vec<String>,
}
struct SourceField{
    name:String,
    ty:Type,
    readonly:bool,
}

impl SourceClassWrites{
    pub(crate) fn new(project:&CheckedProject)->Self{
        let classes=project.structs.iter().filter(|(_,def)|!def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none())
            .map(|(key,def)|(key.clone(),SourceClass{
                fields:def.fields.iter().map(|(name,ty,_)|SourceField{name:name.clone(),ty:ty.clone(),readonly:def.readonly_fields.contains(name)}).collect(),
                private:def.private_fields.clone(),implements:def.implements.clone(),
            })).collect();
        Self{classes,interfaces:project.interfaces.keys().cloned().collect()}
    }
    pub(crate) fn private(&self,key:&str)->Option<&[String]>{
        self.classes.get(key).and_then(|row|(!row.private.is_empty()).then_some(row.private.as_slice()))
    }
    fn class(&self,obj:&ObjectCell)->Result<&SourceClass,WangStatus>{
        let actual=obj.try_borrow().map_err(|_|WangStatus::Invalid)?;
        let row=self.classes.get(&actual.key).ok_or(WangStatus::UnsupportedValue)?;
        if actual.fields.len()!=row.fields.len()||actual.fields.iter().zip(&row.fields).any(|((name,_),field)|name!=&field.name){
            return Err(WangStatus::Invalid);
        }
        Ok(row)
    }
    fn accepts_ref(&self,key:&str,value:&Value)->bool{
        let Value::Obj(obj)=value else{return false};
        let Ok(actual)=self.class(obj) else{return false};
        if self.interfaces.contains(key){return actual.implements.iter().any(|interface|interface==key);}
        obj.try_borrow().is_ok_and(|obj|obj.key==key)
    }
    pub(crate) fn public_type(&self,obj:&ObjectCell,key:&str)->Result<&Type,WangStatus>{
        let row=self.class(obj)?;
        if row.private.iter().any(|name|name==key){return Err(WangStatus::Invalid);}
        row.fields.iter().find(|field|field.name==key).map(|field|&field.ty).ok_or(WangStatus::Invalid)
    }
    pub(crate) fn collection_element_supported(&self,ty:&Type)->bool{
        scalar(ty)||matches!(ty,Type::Struct(key) if self.classes.contains_key(key)||self.interfaces.contains(key))
    }
    pub(crate) fn exact_collection_item(&self,ty:&Type,value:&Value)->bool{
        if let Type::Struct(key)=ty{self.accepts_ref(key,value)}else{exact_scalar(ty,value)}
    }
    pub(crate) fn check_collection_item(&self,ty:&Type,arg:&WangValue,value:&mut Value)->Result<(),WangStatus>{
        if scalar(ty){check_call_argument(ty,arg,value).map_err(|_|WangStatus::Invalid)}
        else if let Type::Struct(key)=ty{
            if arg.kind==WangValueKind::Handle as i32&&self.accepts_ref(key,value){Ok(())}else{Err(WangStatus::Invalid)}
        }else{Err(WangStatus::UnsupportedValue)}
    }
    pub(crate) fn authorize(&self,obj:&ObjectCell,key:&str,arg:&WangValue,value:&mut Value)->Result<usize,WangStatus>{
        let row=self.class(obj)?;
        let (slot,field)=row.fields.iter().enumerate().find(|(_,field)|field.name==key).ok_or(WangStatus::Invalid)?;
        if field.readonly||row.private.iter().any(|name|name==key){return Err(WangStatus::Invalid);}
        match &field.ty{
            ty if scalar(ty)=>check_call_argument(ty,arg,value).map_err(|_|WangStatus::Invalid)?,
            Type::Struct(key)=>{
                if arg.kind!=WangValueKind::Handle as i32||!self.accepts_ref(key,value){return Err(WangStatus::Invalid);}
            }
            ty if crate::collection_contract::mutable_source_collection(ty)=>{
                // Exact element/key and cell custody are staged by the
                // registry before the containing field's one-slot commit.
                if arg.kind!=WangValueKind::Handle as i32{return Err(WangStatus::Invalid);}
                let (shape,_)=crate::collection_contract::source_shape(ty,value)?;
                if !self.collection_element_supported(&shape.element){return Err(WangStatus::UnsupportedValue);}
            }
            _=>return Err(WangStatus::UnsupportedValue),
        }
        Ok(slot)
    }
}

fn scalar(ty:&Type)->bool{matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Str)}
pub(crate) fn exact_scalar(ty:&Type,value:&Value)->bool{
    match (ty,value){
        (Type::Bool,Value::Bool(_))|(Type::Str,Value::Str(_))|(Type::Float(FloatTy::F64),Value::Float(_))=>true,
        (Type::Int(width),Value::Int(v))=>(width.min()..=width.max()).contains(v),
        (Type::UInt(width),Value::UInt(v))=>*v<=width.max(),
        (Type::Float(FloatTy::F32),Value::Float(v))=>v.is_nan()||f64::from(*v as f32).to_bits()==v.to_bits(),
        _=>false,
    }
}
pub(crate) fn wbc_scalar(ty:&TypeRef)->Option<Type>{
    Some(match ty{
        TypeRef::Bool=>Type::Bool,
        TypeRef::I8=>Type::Int(IntTy::I8),TypeRef::I16=>Type::Int(IntTy::I16),TypeRef::I32=>Type::Int(IntTy::I32),TypeRef::I64=>Type::Int(IntTy::I64),
        TypeRef::U8=>Type::UInt(UIntTy::U8),TypeRef::U16=>Type::UInt(UIntTy::U16),TypeRef::U32=>Type::UInt(UIntTy::U32),TypeRef::U64=>Type::UInt(UIntTy::U64),
        TypeRef::F32=>Type::Float(FloatTy::F32),TypeRef::F64=>Type::Float(FloatTy::F64),
        TypeRef::Ref(id) if *id==STRING_TYPE_HANDLE=>Type::Str,
        _=>return None,
    })
}
pub(crate) fn authorize_wbc(authority:&WbcClassWrites,obj:&ObjectCell,key:&str,arg:&WangValue,value:&mut Value)->Result<usize,WangStatus>{
    let (slot,ty)=authority.resolve(obj,key).map_err(|error|match error{
        WbcWriteError::Invalid=>WangStatus::Invalid,
        WbcWriteError::Unsupported=>WangStatus::UnsupportedValue,
    })?;
    if let Some(ty)=wbc_scalar(ty){
        check_call_argument(&ty,arg,value).map_err(|_|WangStatus::Invalid)?;
    }else if let TypeRef::Ref(id)=ty{
        if arg.kind!=WangValueKind::Handle as i32||!authority.accepts_ref(*id,value){return Err(WangStatus::Invalid);}
    }else{return Err(WangStatus::UnsupportedValue);}
    Ok(slot)
}
