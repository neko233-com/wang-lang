//! Exact scalar C embedding conversion and explicit opaque-result admission.
//! Raw CLI/VM entrypoints retain their own existing execution contract.
use super::{abi::STRING_TYPE_HANDLE,bytecode::Value as BcValue,container::Lib2Error,image::{ExportKind,MethodDef,MethodFlags,TypeRef,WangImage},program::WbcProgram,vm::{HostHandleTable,host_to_bc,bc_to_host}};
use crate::{types::Type,value::Value};

const MARKER:&[u8]=b"wang.embed-opaque-result/1";
pub(crate) const OPAQUE_SHIFT:u32=9;
pub(crate) const OPAQUE_MASK:u32=7<<OPAQUE_SHIFT;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
#[repr(u8)]
pub enum OpaqueResult{Array=1,List=2,Map=3,Set=4,Queue=5,Json=6}
impl OpaqueResult{
    pub fn from_bits(bits:u8)->Option<Self>{
        Some(match bits{1=>Self::Array,2=>Self::List,3=>Self::Map,4=>Self::Set,5=>Self::Queue,6=>Self::Json,_=>return None})
    }
    pub(crate) fn from_type(ty:&Type)->Option<Self>{
        Some(match ty{
            Type::Array(_)=>Self::Array,Type::List(_)=>Self::List,Type::Map(..)=>Self::Map,
            Type::Set(_)=>Self::Set,Type::Queue(_)=>Self::Queue,Type::Json=>Self::Json,
            _=>return None,
        })
    }
    pub(crate) fn matches(self,value:&Value)->bool{
        matches!((self,value),(Self::Array,Value::Array(_))|(Self::List,Value::List(_))|(Self::Map,Value::Map(_))|
            (Self::Set,Value::Set(_))|(Self::Queue,Value::Queue(_))|(Self::Json,Value::Json(_)))
    }
}
pub fn opaque_result_bits(method:&MethodDef)->u8{((method.flags.0&OPAQUE_MASK)>>OPAQUE_SHIFT)as u8}
pub fn opaque_result(method:&MethodDef)->Option<OpaqueResult>{OpaqueResult::from_bits(opaque_result_bits(method))}
fn bad(detail:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(format!("E_EMBED_EXPORT_SIGNATURE: {detail}"))}
pub(crate) fn section(image:&WangImage,program:Option<&WbcProgram>)->Result<Option<Vec<u8>>,Lib2Error>{
    let mut methods=image.methods.iter().filter(|m|opaque_result_bits(m)!=0).collect::<Vec<_>>();
    if methods.is_empty(){return Ok(None);}
    let program=program.ok_or_else(||bad("opaque return marker needs exact program mirror"))?;
    let functions:std::collections::HashMap<_,_>=program.functions.iter().map(|f|(f.id,f)).collect();
    let exports:std::collections::HashSet<_>=image.exports.iter().filter(|e|e.kind==ExportKind::Method).map(|e|e.handle).collect();
    if functions.len()!=program.functions.len(){return Err(bad("duplicate function mirror"));}
    methods.sort_by_key(|m|m.handle.0);
    let mut out=MARKER.to_vec();
    out.extend_from_slice(&(u32::try_from(methods.len()).map_err(|_|bad("too many explicit opaque results"))?).to_le_bytes());
    for m in methods{
        if opaque_result(m).is_none()||!matches!(m.ret,TypeRef::Ref(id) if id.0==0)
            ||!m.flags.contains(MethodFlags::STATIC)||!exports.contains(&m.handle.0)
            ||m.flags.contains(MethodFlags::SOURCE_ONLY)||m.flags.contains(MethodFlags::NATIVE)||
            m.has_delegate_abi()||m.has_scoped_callable_abi()||m.has_private_wide_pod_abi()||m.has_private_nominal_bound()
            ||m.code.is_none()||functions.get(&m.handle.0).is_none_or(|f|f.module!=m.owner.0||f.name!=m.name||f.code_index!=m.code.unwrap().method){
            return Err(bad("opaque result requires exact executable public method and erased return carrier"));
        }
        let abi=m.abi.canonical_bytes();
        out.extend_from_slice(&m.handle.0.to_le_bytes());
        out.extend_from_slice(&m.owner.0.to_le_bytes());
        out.extend_from_slice(&m.flags.0.to_le_bytes());
        out.extend_from_slice(&m.code.unwrap().method.to_le_bytes());
        out.extend_from_slice(&(abi.len() as u32).to_le_bytes());out.extend_from_slice(&abi);
    }
    Ok(Some(out))
}
pub fn internal_signature(method:&MethodDef)->bool{
    method.has_private_class_owner_abi()||method.has_delegate_abi()||method.has_scoped_callable_abi()||method.has_private_wide_pod_abi()||method.has_private_nominal_bound()
        ||method.flags.contains(MethodFlags::SCOPED_CALLABLE_THUNK)||method.flags.contains(MethodFlags::SOURCE_ONLY)
}
pub(crate) fn encode_arg(ty:&TypeRef,value:&Value,handles:&mut HostHandleTable)->Result<BcValue,&'static str>{
    let invalid=||"incompatible exact WBC host argument";
    Ok(match (ty,value){
        (TypeRef::Bool,Value::Bool(v))=>BcValue::I64(i64::from(*v)),
        (TypeRef::I8,Value::Int(v))=>BcValue::I32(i32::from(i8::try_from(*v).map_err(|_|invalid())?)),
        (TypeRef::I16,Value::Int(v))=>BcValue::I32(i32::from(i16::try_from(*v).map_err(|_|invalid())?)),
        (TypeRef::I32,Value::Int(v))=>BcValue::I32(i32::try_from(*v).map_err(|_|invalid())?),
        (TypeRef::I64,Value::Int(v))=>BcValue::I64(*v),
        (TypeRef::U8,Value::UInt(v))=>BcValue::I32(i32::from(u8::try_from(*v).map_err(|_|invalid())?)),
        (TypeRef::U16,Value::UInt(v))=>BcValue::I32(i32::from(u16::try_from(*v).map_err(|_|invalid())?)),
        (TypeRef::U32,Value::UInt(v))=>BcValue::I32(u32::try_from(*v).map_err(|_|invalid())? as i32),
        (TypeRef::U64,Value::UInt(v))=>BcValue::I64(*v as i64),
        (TypeRef::F32,Value::Float(v))=>{
            let narrowed=*v as f32;
            if v.is_finite()&&!narrowed.is_finite(){return Err(invalid());}
            BcValue::F64(f64::from(narrowed))
        }
        (TypeRef::F64,Value::Float(v))=>BcValue::F64(*v),
        (TypeRef::Ref(id),Value::Str(_)) if *id==STRING_TYPE_HANDLE=>host_to_bc(value,handles),
        (TypeRef::Ref(id),Value::Obj(_)) if id.0!=0&&*id!=STRING_TYPE_HANDLE=>host_to_bc(value,handles),
        _=>return Err(invalid()),
    })
}
pub(crate) fn decode_result(method:&MethodDef,value:BcValue,handles:&HostHandleTable)->Result<Value,&'static str>{
    let invalid=||"incompatible exact WBC host result";
    Ok(match (&method.ret,value){
        (TypeRef::Void,BcValue::I64(0))=>Value::Void,
        (TypeRef::Bool,BcValue::I64(v)) if v==0||v==1=>Value::Bool(v!=0),
        (TypeRef::I8,BcValue::I32(v))=>Value::Int(i64::from(i8::try_from(v).map_err(|_|invalid())?)),
        (TypeRef::I16,BcValue::I32(v))=>Value::Int(i64::from(i16::try_from(v).map_err(|_|invalid())?)),
        (TypeRef::I32,BcValue::I32(v))=>Value::Int(i64::from(v)),
        (TypeRef::I64,BcValue::I64(v))=>Value::Int(v),
        (TypeRef::U8,BcValue::I32(v))=>Value::UInt(u64::from(u8::try_from(v).map_err(|_|invalid())?)),
        (TypeRef::U16,BcValue::I32(v))=>Value::UInt(u64::from(u16::try_from(v).map_err(|_|invalid())?)),
        (TypeRef::U32,BcValue::I32(v))=>Value::UInt(u64::from(v as u32)),
        (TypeRef::U64,BcValue::I64(v))=>Value::UInt(v as u64),
        (TypeRef::F32,BcValue::F64(v))=>{
            let narrowed=f64::from(v as f32);
            if v.is_finite()&&narrowed.to_bits()!=v.to_bits(){return Err(invalid());}
            Value::Float(narrowed)
        }
        (TypeRef::F64,BcValue::F64(v))=>Value::Float(v),
        (TypeRef::Ref(id),BcValue::Ref(_)) if id.0==0=>{
            let mode=opaque_result(method).ok_or_else(invalid)?;
            let output=bc_to_host(value,handles);
            if !mode.matches(&output){return Err(invalid());}
            output
        }
        (TypeRef::Ref(id),BcValue::Ref(_))=>{
            let output=bc_to_host(value,handles);
            if (*id==STRING_TYPE_HANDLE&&!matches!(output,Value::Str(_)))||
                (*id!=STRING_TYPE_HANDLE&&!matches!(output,Value::Obj(_))){return Err(invalid());}
            output
        }
        _=>return Err(invalid()),
    })
}

/// Convert only a public field whose exact WBC nominal layout has been
/// verified. WBC integer registers store bits in signed carriers; never infer
/// an unsigned/boolean kind from the raw runtime value without TypeRef.
pub fn project_scalar_field(ty:&TypeRef,value:Value)->Result<Value,&'static str>{
    let invalid=||"noncanonical typed WBC scalar field";
    let output=match ty{
        TypeRef::Bool=>match value{Value::Bool(v)=>Value::Bool(v),Value::Int(v) if v==0||v==1=>Value::Bool(v!=0),_=>return Err(invalid())},
        TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64=>{
            let bits=match value{
                Value::UInt(v)=>v,
                Value::Int(v)=>match ty{
                    TypeRef::U32=>u64::from(i32::try_from(v).map_err(|_|invalid())? as u32),
                    TypeRef::U64=>v as u64,
                    _=>u64::try_from(v).map_err(|_|invalid())?,
                },
                _=>return Err(invalid()),
            };
            if (matches!(ty,TypeRef::U8)&&bits>u8::MAX as u64)||(matches!(ty,TypeRef::U16)&&bits>u16::MAX as u64)||(matches!(ty,TypeRef::U32)&&bits>u32::MAX as u64){return Err(invalid());}
            Value::UInt(bits)
        }
        TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64=>{
            let Value::Int(v)=value else{return Err(invalid())};
            if (matches!(ty,TypeRef::I8)&&i8::try_from(v).is_err())||(matches!(ty,TypeRef::I16)&&i16::try_from(v).is_err())||(matches!(ty,TypeRef::I32)&&i32::try_from(v).is_err()){return Err(invalid());}
            Value::Int(v)
        }
        TypeRef::F32|TypeRef::F64=>{
            let Value::Float(v)=value else{return Err(invalid())};
            if matches!(ty,TypeRef::F32){
                let narrowed=f64::from(v as f32);
                if v.is_finite()&&v.to_bits()!=narrowed.to_bits(){return Err(invalid());}
                Value::Float(narrowed)
            }else{Value::Float(v)}
        }
        TypeRef::Ref(id) if *id==STRING_TYPE_HANDLE=>if matches!(value,Value::Str(_)){value}else{return Err(invalid());},
        // Erased containers and other non-scalar values preserve their
        // existing dynamic read projection. No unsigned/Bool inference.
        _=>value,
    };
    Ok(output)
}
