//! Exact one-level collection descriptor for a checked Any erasure. No type
//! is inferred from contents (an empty List<int32> and List<int64> are not
//! evidence of the same type). Read-only admission cannot mint a mutable view.
use crate::{types::{FloatTy,IntTy,Type,UIntTy},value::Value};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct Descriptor(u16);
const ARRAY:u16=1;
const LIST:u16=2;
const MAP:u16=3;
const SET:u16=4;
const QUEUE:u16=5;
const READ_LIST:u16=6;
const READ_MAP:u16=7;
const READ_SET:u16=8;

fn scalar(ty:&Type)->Option<u16>{
    Some(match ty{
        Type::Bool=>1,
        Type::Int(IntTy::I8)=>2,Type::Int(IntTy::I16)=>3,Type::Int(IntTy::I32)=>4,Type::Int(IntTy::I64)=>5,
        Type::UInt(UIntTy::U8)=>6,Type::UInt(UIntTy::U16)=>7,Type::UInt(UIntTy::U32)=>8,Type::UInt(UIntTy::U64)=>9,
        Type::Float(FloatTy::F32)=>10,Type::Float(FloatTy::F64)=>11,Type::Str=>12,
        _=>return None,
    })
}

pub fn is_collection(ty:&Type)->bool{
    matches!(ty,Type::Array(_)|Type::List(_)|Type::Map(..)|Type::Set(_)|Type::Queue(_)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(..)|Type::ReadOnlySet(_))
}
impl Descriptor{
    pub fn of(ty:&Type)->Option<Self>{
        let (kind,element,key)=match ty{
            Type::Array(t)=>(ARRAY,t,None),Type::List(t)=>(LIST,t,None),Type::Set(t)=>(SET,t,None),Type::Queue(t)=>(QUEUE,t,None),
            Type::Map(k,t)=>(MAP,t,Some(scalar(k)?)),Type::ReadOnlyList(t)=>(READ_LIST,t,None),
            Type::ReadOnlyMap(k,t)=>(READ_MAP,t,Some(scalar(k)?)),Type::ReadOnlySet(t)=>(READ_SET,t,None),
            _=>return None,
        };
        Some(Self(kind|scalar(element)?<<4|key.unwrap_or(0)<<8))
    }
    pub fn code(self)->u16{self.0}
    pub fn from_code(code:u16)->Option<Self>{
        let kind=code&15;let element=(code>>4)&15;let key=(code>>8)&15;
        if code>>12!=0||!(1..=8).contains(&kind)||!(1..=12).contains(&element){return None;}
        if if matches!(kind,MAP|READ_MAP){!(1..=12).contains(&key)}else{key!=0}{return None;}
        Some(Self(code))
    }
    fn kind(self)->u16{self.0&15}
    /// Same element/key identity, with the existing Array->List zero-copy
    /// compatibility and one-way read-only adaptation. No reverse kind cast.
    pub fn permits(self,target:Self)->bool{
        if self.0>>4!=target.0>>4{return false;}
        self.kind()==target.kind()||matches!((self.kind(),target.kind()),
            (ARRAY,LIST|READ_LIST)|(LIST,READ_LIST)|(MAP,READ_MAP)|(SET,READ_SET))
    }
    pub fn matches_cell(self,value:&Value)->bool{
        match self.kind(){
            ARRAY=>matches!(value,Value::Array(_)),LIST=>matches!(value,Value::List(_)),
            READ_LIST=>matches!(value,Value::Array(_)|Value::List(_)),
            MAP|READ_MAP=>matches!(value,Value::Map(_)),SET|READ_SET=>matches!(value,Value::Set(_)),QUEUE=>matches!(value,Value::Queue(_)),
            _=>false,
        }
    }
}

/// The metadata is attached only to an actually erased value. Copying this
/// value acquires the same backing cell; no contents are cloned or inferred.
/// Construction is restricted to a checked backend erasure certificate.
#[derive(Debug)]
pub struct ErasedCollection{
    descriptor:Descriptor,
    inner:Value,
}
impl ErasedCollection{
    pub(crate) fn new(descriptor:Descriptor,inner:Value)->Option<Self>{
        descriptor.matches_cell(&inner).then_some(Self{descriptor,inner})
    }
    pub fn inner(&self)->&Value{&self.inner}
    pub fn descriptor(&self)->Descriptor{self.descriptor}
    pub(crate) fn restore(&self,target:Descriptor)->Option<Value>{
        if !self.descriptor.permits(target)||!self.descriptor.matches_cell(&self.inner){return None;}
        Some(match (&self.inner,target.kind()){
            (Value::Array(items),LIST)=>Value::List(items.clone()),
            (value,_)=>value.clone(),
        })
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_descriptor_refuses_width_key_kind_and_readonly_changes(){
        let int=Type::Int(IntTy::I32);let wide=Type::Int(IntTy::I64);
        let descriptor=|ty|Descriptor::of(&ty).unwrap();
        let a=descriptor(Type::Array(Box::new(int.clone())));let l=descriptor(Type::List(Box::new(int.clone())));
        let r=descriptor(Type::ReadOnlyList(Box::new(int.clone())));let bad=descriptor(Type::List(Box::new(wide.clone())));
        assert!(a.permits(l)&&a.permits(r)&&l.permits(r));assert!(!l.permits(a)&&!r.permits(l)&&!a.permits(bad));
        let k=descriptor(Type::Map(Box::new(Type::Str),Box::new(int.clone())));
        let other=descriptor(Type::Map(Box::new(wide),Box::new(int)));
        assert!(!k.permits(other));
        for code in 0..=u16::MAX{if let Some(d)=Descriptor::from_code(code){assert_eq!(d.code(),code);}}
        assert!(Descriptor::from_code(0).is_none());assert!(Descriptor::from_code(a.code()|1<<8).is_none());
        let source=Value::array(Vec::new());let erased=ErasedCollection::new(a,source.clone()).unwrap();
        let restored=erased.restore(l).unwrap();
        let (Value::Array(first),Value::List(second))=(source,restored)else{panic!("wrong sequence kind")};
        assert!(std::rc::Rc::ptr_eq(&first,&second));assert!(erased.restore(bad).is_none());
    }
}
