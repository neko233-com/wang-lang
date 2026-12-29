//! Fixed append-only checked lexical PackedList WBC operations.
//! No ordinary collection carrier; only exact frame-local private handles.
use crate::types::{PackedElement as E,IntTy,UIntTy,FloatTy};
use crate::hybrid::bytecode::{BuiltinSig,RegType as R};
use crate::ir::{Integer,register::Kind};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Op{New(E),Len,Capacity,Get(E),Set(E),Push(E),Read,Write,End,SpanLen,SpanGet(E),SpanSet(E),Copy,Within,Load4,Store4}
pub(crate) const FIRST:u32=824;
pub(crate) const LAST:u32=851;
const _:()=assert!(FIRST>crate::hybrid::bytecode::BUILTIN_GUI_TEXTURE_CLOSE);
fn element(n:u32)->Option<E>{Some(match n{0=>E::F32,1=>E::I32,2=>E::U32,_=>return None})}
fn lane(e:E)->u32{match e{E::F32=>0,E::I32=>1,E::U32=>2}}
impl Op{
    pub(crate) fn id(self)->u32{FIRST+match self{Self::New(e)=>lane(e),Self::Len=>3,Self::Capacity=>4,Self::Get(e)=>5+lane(e),Self::Set(e)=>8+lane(e),Self::Push(e)=>11+lane(e),Self::Read=>14,Self::Write=>15,Self::End=>16,Self::SpanLen=>17,Self::SpanGet(e)=>18+lane(e),Self::SpanSet(e)=>21+lane(e),Self::Copy=>24,Self::Within=>25,Self::Load4=>26,Self::Store4=>27}}
    pub(crate) fn decode(id:u32)->Option<Self>{let n=id.checked_sub(FIRST)?;Some(match n{0..=2=>Self::New(element(n)?),3=>Self::Len,4=>Self::Capacity,5..=7=>Self::Get(element(n-5)?),8..=10=>Self::Set(element(n-8)?),11..=13=>Self::Push(element(n-11)?),14=>Self::Read,15=>Self::Write,16=>Self::End,17=>Self::SpanLen,18..=20=>Self::SpanGet(element(n-18)?),21..=23=>Self::SpanSet(element(n-21)?),24=>Self::Copy,25=>Self::Within,26=>Self::Load4,27=>Self::Store4,_=>return None})}
    pub(crate) fn wire(self)->BuiltinSig{
        use R::{Ref as H,I32 as I,I64 as B,F64 as F};use E::F32;
        let (params,ret):(&'static [R],R)=match self{
            Self::New(_)=>(&[I],H),Self::Len|Self::Capacity|Self::SpanLen=>(&[H],I),
            Self::Get(F32)|Self::SpanGet(F32)=>(&[H,I],F),Self::Get(_)|Self::SpanGet(_)=>(&[H,I],I),
            Self::Set(F32)|Self::SpanSet(F32)=>(&[H,I,F],H),Self::Set(_)|Self::SpanSet(_)=>(&[H,I,I],H),
            Self::Push(F32)=>(&[H,F],B),Self::Push(_)=>(&[H,I],B),
            Self::Read|Self::Write=>(&[H,I,I],H),Self::End=>(&[H],H),
            Self::Copy=>(&[H,H,I,I,I],B),Self::Within=>(&[H,I,I,I],B),
            Self::Load4=>(&[H,I],H),Self::Store4=>(&[H,I,H],H)
        };BuiltinSig{params,ret}
    }
    pub(crate) fn kinds(self)->(Vec<Kind>,Kind){
        let h=Kind::Ref;let i=Kind::Integer(Integer::Signed(IntTy::I32));let b=Kind::Bool;
        let k=|e|match e{E::F32=>Kind::Float(FloatTy::F32),E::I32=>i,E::U32=>Kind::Integer(Integer::Unsigned(UIntTy::U32))};
        match self{
            Self::New(_)=>(vec![i],h),Self::Len|Self::Capacity|Self::SpanLen=>(vec![h],i),
            Self::Get(e)|Self::SpanGet(e)=>(vec![h,i],k(e)),Self::Set(e)|Self::SpanSet(e)=>(vec![h,i,k(e)],h),
            Self::Push(e)=>(vec![h,k(e)],b),Self::Read|Self::Write=>(vec![h,i,i],h),Self::End=>(vec![h],h),
            Self::Copy=>(vec![h,h,i,i,i],b),Self::Within=>(vec![h,i,i,i],b),Self::Load4=>(vec![h,i],h),Self::Store4=>(vec![h,i,h],h)
        }
    }
}
#[cfg(test)]
#[test]fn packed_ids_append_unique(){for id in FIRST..=LAST{assert_eq!(Op::decode(id).unwrap().id(),id);}assert!(Op::decode(FIRST-1).is_none()&&Op::decode(LAST+1).is_none());}
