//! Closed scalar signature for runtime-selected named delegates. This is an
//! internal local carrier, not a public C ABI or a general function type.
use crate::{checker::FnDef,types::{Type,IntTy,UIntTy,FloatTy}};
use crate::hybrid::{abi::{AbiScalar,AbiType},bytecode::RegType,image::{TypeRef,MethodDef,MethodFlags}};

#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
#[repr(u8)]
pub enum DelegateScalar{Void=0,Bool=1,I8=2,I16=3,I32=4,I64=5,U8=6,U16=7,U32=8,U64=9,F32=10,F64=11}
impl DelegateScalar{
    fn from_code(code:u32)->Option<Self>{Some(match code{0=>Self::Void,1=>Self::Bool,2=>Self::I8,3=>Self::I16,4=>Self::I32,5=>Self::I64,6=>Self::U8,7=>Self::U16,8=>Self::U32,9=>Self::U64,10=>Self::F32,11=>Self::F64,_=>return None})}
    fn from_type(ty:&Type)->Option<Self>{Some(match ty{Type::Void=>Self::Void,Type::Bool=>Self::Bool,Type::Int(IntTy::I8)=>Self::I8,Type::Int(IntTy::I16)=>Self::I16,Type::Int(IntTy::I32)=>Self::I32,Type::Int(IntTy::I64)=>Self::I64,Type::UInt(UIntTy::U8)=>Self::U8,Type::UInt(UIntTy::U16)=>Self::U16,Type::UInt(UIntTy::U32)=>Self::U32,Type::UInt(UIntTy::U64)=>Self::U64,Type::Float(FloatTy::F32)=>Self::F32,Type::Float(FloatTy::F64)=>Self::F64,_=>return None})}
    fn from_image(ty:&TypeRef)->Option<Self>{Some(match ty{TypeRef::Void=>Self::Void,TypeRef::Bool=>Self::Bool,TypeRef::I8=>Self::I8,TypeRef::I16=>Self::I16,TypeRef::I32=>Self::I32,TypeRef::I64=>Self::I64,TypeRef::U8=>Self::U8,TypeRef::U16=>Self::U16,TypeRef::U32=>Self::U32,TypeRef::U64=>Self::U64,TypeRef::F32=>Self::F32,TypeRef::F64=>Self::F64,_=>return None})}
    pub fn ty(self)->Type{match self{Self::Void=>Type::Void,Self::Bool=>Type::Bool,Self::I8=>Type::Int(IntTy::I8),Self::I16=>Type::Int(IntTy::I16),Self::I32=>Type::Int(IntTy::I32),Self::I64=>Type::Int(IntTy::I64),Self::U8=>Type::UInt(UIntTy::U8),Self::U16=>Type::UInt(UIntTy::U16),Self::U32=>Type::UInt(UIntTy::U32),Self::U64=>Type::UInt(UIntTy::U64),Self::F32=>Type::Float(FloatTy::F32),Self::F64=>Type::Float(FloatTy::F64)}}
    fn abi(self)->AbiType{AbiType::Scalar(match self{Self::Void=>return AbiType::Void,Self::Bool=>AbiScalar::Bool,Self::I8=>AbiScalar::I8,Self::I16=>AbiScalar::I16,Self::I32=>AbiScalar::I32,Self::I64=>AbiScalar::I64,Self::U8=>AbiScalar::U8,Self::U16=>AbiScalar::U16,Self::U32=>AbiScalar::U32,Self::U64=>AbiScalar::U64,Self::F32=>AbiScalar::F32,Self::F64=>AbiScalar::F64})}
    /// Exact primitive bit representation across the physically wider WBC
    /// register lanes. Unsigned32/64 use the corresponding signed word bits.
    pub fn canonical_word(self,value:crate::hybrid::bytecode::Value)->Option<crate::hybrid::bytecode::Value>{
        use crate::hybrid::bytecode::Value;
        Some(match (self,value){
            (Self::Bool,Value::Bool(v))=>Value::I64(i64::from(v)),
            (Self::Bool,Value::I64(v @ (0|1)))=>Value::I64(v),
            (Self::I8,Value::I32(v)) if i8::try_from(v).is_ok()=>value,
            (Self::I16,Value::I32(v)) if i16::try_from(v).is_ok()=>value,
            (Self::U8,Value::I32(v)) if u8::try_from(v).is_ok()=>value,
            (Self::U16,Value::I32(v)) if u16::try_from(v).is_ok()=>value,
            (Self::I32|Self::U32,Value::I32(_))|(Self::I64|Self::U64,Value::I64(_))|(Self::F64,Value::F64(_))=>value,
            (Self::F32,Value::F64(v)) if f64::from(v as f32).to_bits()==v.to_bits()=>value,
            _=>return None,
        })
    }
    pub fn register(self)->RegType{match self{Self::Void=>RegType::Void,Self::Bool|Self::I64|Self::U64=>RegType::I64,Self::I8|Self::I16|Self::I32|Self::U8|Self::U16|Self::U32=>RegType::I32,Self::F32|Self::F64=>RegType::F64}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
pub struct DelegateSig{arity:u8,params:[DelegateScalar;4],ret:DelegateScalar}
impl DelegateSig{
    fn new(params:impl IntoIterator<Item=DelegateScalar>,ret:DelegateScalar)->Option<Self>{let mut result=Self{arity:0,params:[DelegateScalar::Void;4],ret};for scalar in params{if scalar==DelegateScalar::Void||result.arity==4{return None;}result.params[result.arity as usize]=scalar;result.arity+=1;}Some(result)}
    pub fn from_type(ty:&Type)->Option<Self>{let Type::Fn(params,ret)=ty else{return None;};let params=params.iter().map(DelegateScalar::from_type).collect::<Option<Vec<_>>>()?;Self::new(params,DelegateScalar::from_type(ret)?) }
    pub fn from_def(def:&FnDef)->Option<Self>{
        if def.name.starts_with('$')||def.is_async||def.is_extern||def.body.is_none()||!def.type_params.is_empty()||def.generic_instance.is_some()||!def.take_params.is_empty()||!def.mutable_params.is_empty()||def.key!=format!("m{}::{}",def.module,def.name){return None;}
        Self::new(def.params.iter().map(|(_,ty)|DelegateScalar::from_type(ty)).collect::<Option<Vec<_>>>()?,DelegateScalar::from_type(&def.ret)?)
    }
    pub fn from_method(def:&MethodDef)->Option<Self>{
        if def.name.starts_with('$')||!def.flags.contains(MethodFlags::STATIC)||def.flags.contains(MethodFlags::NATIVE)||def.flags.contains(MethodFlags::SOURCE_ONLY)||def.code.is_none(){return None;}
        let sig=Self::new(def.params.iter().map(DelegateScalar::from_image).collect::<Option<Vec<_>>>()?,DelegateScalar::from_image(&def.ret)?)?;
        if def.abi.params.as_slice()!=sig.params().iter().map(|p|p.abi()).collect::<Vec<_>>().as_slice()||def.abi.ret!=sig.ret.abi(){return None;}Some(sig)
    }
    pub fn params(&self)->&[DelegateScalar]{&self.params[..self.arity as usize]}
    pub fn ret(self)->DelegateScalar{self.ret}
    pub fn arity(self)->u8{self.arity}
    /// Low nibble return, four ordered param nibbles, high three bits arity.
    /// All unused lanes must be zero; the descriptor uses exactly 23 bits.
    pub fn code(self)->u32{let mut code=(self.ret as u32)|(u32::from(self.arity)<<20);for (i,p) in self.params().iter().enumerate(){code|=(*p as u32)<<(4+4*i);}code}
    pub fn decode(code:u32)->Option<Self>{if code>>23!=0{return None;}let arity=(code>>20)as usize;if arity>4{return None;}let ret=DelegateScalar::from_code(code&15)?;let mut params=Vec::with_capacity(arity);for i in 0..4{let lane=DelegateScalar::from_code((code>>(4+4*i))&15)?;if i<arity{if lane==DelegateScalar::Void{return None;}params.push(lane);}else if lane!=DelegateScalar::Void{return None;}}let sig=Self::new(params,ret)?;(sig.code()==code).then_some(sig)}
    pub fn packed_call(self,base:u8)->u32{(self.code()<<8)|u32::from(base)}
    pub fn decode_call(imm:u32,arity:u8)->Option<(Self,u8)>{let sig=Self::decode(imm>>8)?;(sig.arity()==arity).then_some((sig,imm as u8))}
}
pub(crate) fn has_typed_boundary(params:&[(String,Type)],ret:&Type)->bool{
    matches!(ret,Type::Fn(..))||params.iter().any(|(_,ty)|matches!(ty,Type::Fn(..)))
}
pub(crate) fn valid_boundary_types(params:&[(String,Type)],ret:&Type)->bool{
    let valid=|ty:&Type|DelegateScalar::from_type(ty).is_some()||DelegateSig::from_type(ty).is_some();
    valid(ret)&&params.iter().all(|(_,ty)|*ty!=Type::Void&&valid(ty))
}
#[cfg(test)]
mod tests{use super::*;
    #[test]fn scalar_delegate_descriptor_preserves_semantic_width_and_signedness(){
        let sig=DelegateSig::new([DelegateScalar::U64,DelegateScalar::I32,DelegateScalar::F32,DelegateScalar::Bool],DelegateScalar::F64).unwrap();assert_eq!(DelegateSig::decode(sig.code()),Some(sig));assert_eq!(DelegateSig::decode_call(sig.packed_call(251),4),Some((sig,251)));assert!(DelegateSig::decode_call(sig.packed_call(251),3).is_none());assert!(DelegateSig::decode(sig.code()|(1<<23)).is_none());assert!(DelegateSig::decode(1<<4).is_none());assert_ne!(DelegateSig::new([DelegateScalar::I64],DelegateScalar::Void).unwrap().code(),DelegateSig::new([DelegateScalar::U64],DelegateScalar::Void).unwrap().code());
    }
}
