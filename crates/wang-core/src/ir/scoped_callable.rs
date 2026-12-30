//! Internal bounded borrowed scalar callable descriptor.
//!
//! This is not an owning named delegate or general capturing closure. The
//! actual environment belongs to the creator's synchronous lexical frame.
use crate::{
    hybrid::{abi::{AbiScalar,AbiType}, image::{MethodDef,MethodFlags,TypeRef}},
    ir::delegate::{DelegateScalar,DelegateSig},
    types::Type,
};

pub const MAX_CAPTURES:usize=4;
pub const MAX_CREATOR_SITES:usize=4;
pub const THUNK_PREFIX:&str="$wang-scoped-callable$";
pub const OWNED_THUNK_PREFIX:&str="$wang-owned-callable$";
pub const OWNED_SIGNATURE_BIT:u32=1<<31;
pub const MAX_OWNED_FRAME_VALUES:usize=64;
pub fn thunk_name(name:&str)->bool{name.starts_with(THUNK_PREFIX)||name.starts_with(OWNED_THUNK_PREFIX)}
pub const NATIVE_ENV_BYTES:u32=40; // thunk pointer plus 4 exact scalar lanes
pub const THUNK_POINTER_OFFSET:i32=0;
pub const CAPTURE_OFFSET:i32=8;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct ScopedCallableSig(DelegateSig,bool);

impl ScopedCallableSig {
    pub fn from_return(ret:&Type)->Option<Self>{
        let sig=DelegateSig::from_type(&Type::Fn(Vec::new(),Box::new(ret.clone())))?;
        (sig.ret()!=DelegateScalar::Void).then_some(Self(sig,false))
    }
    pub fn decode(code:u32)->Option<Self>{
        let owned=code&OWNED_SIGNATURE_BIT!=0;
        let sig=DelegateSig::decode(code&!OWNED_SIGNATURE_BIT)?;
        (sig.arity()==0&&sig.ret()!=DelegateScalar::Void).then_some(Self(sig,owned))
    }
    pub fn code(self)->u32{self.0.code()|if self.1{OWNED_SIGNATURE_BIT}else{0}}
    pub fn owned(self)->bool{self.1}
    pub fn from_owned_return(ret:&Type)->Option<Self>{Self::from_return(ret).map(|sig|Self(sig.0,true))}
    pub fn from_type(ty:&Type)->Option<Self>{match ty{Type::ScopedCallable(ret)=>Self::from_return(ret),Type::OwnedCallable(ret)=>Self::from_owned_return(ret),_=>None}}
    pub fn matches_thunk(self,name:&str)->bool{if self.owned(){name.starts_with(OWNED_THUNK_PREFIX)}else{name.starts_with(THUNK_PREFIX)}}
    pub fn result(self)->DelegateScalar{self.0.ret()}
    pub fn from_capture_signature(signature:DelegateSig)->Option<Self>{
        Self::from_return(&signature.ret().ty())
    }
    pub fn capture_signature(self,captures:&[Type])->Option<DelegateSig>{
        DelegateSig::from_type(&Type::Fn(captures.to_vec(),Box::new(self.result().ty())))
            .filter(|sig|sig.arity()>0&&usize::from(sig.arity())<=MAX_CAPTURES)
    }
}

/// Distinct from the named delegate target gate: only compiler-emitted
/// private scalar thunks with the reserved flag and name may own captures.
/// This predicate will be called by the loaded image and runtime.
pub fn verified_thunk(def:&MethodDef)->Option<DelegateSig>{
    if !thunk_name(&def.name)
        || !def.flags.contains(MethodFlags::SCOPED_CALLABLE_THUNK)
        || !def.flags.contains(MethodFlags::STATIC)
        || def.flags.0&(MethodFlags::EXPORTED|MethodFlags::VIRTUAL|MethodFlags::HOT_UPDATABLE|MethodFlags::SOURCE_ONLY|MethodFlags::NATIVE)!=0
        || def.code.is_none(){return None;}
    let scalar=|ty:&TypeRef,abi:AbiType|Some(match (ty,abi){
        (TypeRef::Bool,AbiType::Scalar(AbiScalar::Bool))=>DelegateScalar::Bool,
        (TypeRef::I8,AbiType::Scalar(AbiScalar::I8))=>DelegateScalar::I8,
        (TypeRef::I16,AbiType::Scalar(AbiScalar::I16))=>DelegateScalar::I16,
        (TypeRef::I32,AbiType::Scalar(AbiScalar::I32))=>DelegateScalar::I32,
        (TypeRef::I64,AbiType::Scalar(AbiScalar::I64))=>DelegateScalar::I64,
        (TypeRef::U8,AbiType::Scalar(AbiScalar::U8))=>DelegateScalar::U8,
        (TypeRef::U16,AbiType::Scalar(AbiScalar::U16))=>DelegateScalar::U16,
        (TypeRef::U32,AbiType::Scalar(AbiScalar::U32))=>DelegateScalar::U32,
        (TypeRef::U64,AbiType::Scalar(AbiScalar::U64))=>DelegateScalar::U64,
        (TypeRef::F32,AbiType::Scalar(AbiScalar::F32))=>DelegateScalar::F32,
        (TypeRef::F64,AbiType::Scalar(AbiScalar::F64))=>DelegateScalar::F64,
        _=>return None,
    });
    if def.params.len()!=def.abi.params.len()||def.params.is_empty()||def.params.len()>MAX_CAPTURES{return None;}
    let ret=scalar(&def.ret,def.abi.ret)?;
    let captures=def.params.iter().zip(&def.abi.params).map(|(ty,abi)|scalar(ty,*abi).map(DelegateScalar::ty)).collect::<Option<Vec<_>>>()?;
    ScopedCallableSig::from_return(&ret.ty())?.capture_signature(&captures)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn descriptor_is_nonvoid_zero_argument_and_exact_capture_signature(){
        let sig=ScopedCallableSig::from_return(&DelegateScalar::I64.ty()).unwrap();
        assert_eq!(ScopedCallableSig::decode(sig.code()),Some(sig));
        assert!(ScopedCallableSig::decode(0).is_none());
        assert!(ScopedCallableSig::decode(sig.code()|(1<<20)).is_none());
        let captures=sig.capture_signature(&[DelegateScalar::I32.ty(),DelegateScalar::F32.ty(),DelegateScalar::U64.ty()]).unwrap();
        assert_eq!(captures.params(),&[DelegateScalar::I32,DelegateScalar::F32,DelegateScalar::U64]);
        assert_eq!(captures.ret(),DelegateScalar::I64);
        assert!(sig.capture_signature(&[]).is_none());
        assert!(sig.capture_signature(&[Type::Str]).is_none());
        assert!(sig.capture_signature(&[Type::Void]).is_none());
        let option=Type::RcOption(Box::new(Type::Rc(Box::new(DelegateScalar::I64.ty()))));
        assert!(sig.capture_signature(&[option.clone()]).is_none());
        assert!(ScopedCallableSig::from_return(&option).is_none());
    }
}
