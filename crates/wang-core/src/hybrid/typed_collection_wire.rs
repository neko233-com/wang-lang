//! Typed WBC class-collection instruction authority.
//! Descriptor is checked against the existing image nominal table. Wire never
//! infers a type from a pointer; local owners use the exact generational slot.
const NOMINAL_MASK:u32=(1<<20)-1;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Ord,PartialOrd)]pub(crate) enum Key{Index=0,String=1,I32=2,I64=3,Bool=4,U32=5,U64=6}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Ord,PartialOrd)]pub(crate) struct Descriptor{pub element:u32,pub key:Key}
impl Descriptor{
 pub(crate) fn encode(self)->Option<u32>{(self.element!=0&&self.element<=NOMINAL_MASK).then_some(self.element|((self.key as u32)<<20))}
 pub(crate) fn decode(raw:u32)->Option<Self>{if raw>>23!=0{return None;}let element=raw&NOMINAL_MASK;if element==0{return None;}let key=match raw>>20{0=>Key::Index,1=>Key::String,2=>Key::I32,3=>Key::I64,4=>Key::Bool,5=>Key::U32,6=>Key::U64,_=>return None};Some(Self{element,key})}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Action{Push=1,Get=2,Set=3,Insert=4,Remove=5,Pop=6,Clear=7,Len=8,IsEmpty=9,Has=10,Last=11,Swap=12,Reverse=13}
impl Action{
 pub(crate) fn decode(raw:u32)->Option<Self>{Some(match raw{1=>Self::Push,2=>Self::Get,3=>Self::Set,4=>Self::Insert,5=>Self::Remove,6=>Self::Pop,7=>Self::Clear,8=>Self::Len,9=>Self::IsEmpty,10=>Self::Has,11=>Self::Last,12=>Self::Swap,13=>Self::Reverse,_=>return None})}
 pub(crate) fn arity(self,d:Descriptor)->Option<u8>{use Action::*;let list=d.key==Key::Index;Some(match self{Push if list=>2,Get|Remove=>2,Set=>3,Insert|Swap if list=>3,Pop|Last if list=>1,Clear|Len|IsEmpty=>1,Has if !list=>2,Reverse if list=>1,_=>return None})}
 pub(crate) fn class_arg(self,d:Descriptor)->Option<u8>{use Action::*;match self{Push if d.key==Key::Index=>Some(1),Set|Insert=>Some(2),_=>None}}
 pub(crate) fn scalar_result(self)->bool{matches!(self,Self::Len|Self::IsEmpty|Self::Has)}
 pub(crate) fn class_result(self)->bool{matches!(self,Self::Get|Self::Remove|Self::Pop|Self::Last)}
 pub(crate) fn encode(self,d:Descriptor)->Option<u32>{self.arity(d)?;Some(d.encode()?|((self as u32)<<23))}
 pub(crate) fn descriptor(raw:u32)->Option<(Self,Descriptor)>{let d=Descriptor::decode(raw&((1<<23)-1))?;let a=Self::decode(raw>>23)?;a.arity(d)?;Some((a,d))}
}

pub(crate) const COLLECTION_FLAG:u32=1<<31;
pub(crate) fn owner_code(d:Descriptor)->Option<u32>{Some(COLLECTION_FLAG|d.encode()?)}
pub(crate) fn owner_descriptor(raw:u32)->Option<Descriptor>{if raw&COLLECTION_FLAG==0{return None;}Descriptor::decode(raw&!COLLECTION_FLAG)}
impl Key{pub(crate) fn reg(self)->super::bytecode::RegType{use super::bytecode::RegType::*;match self{Key::Index|Key::I32|Key::U32=>I32,Key::I64|Key::U64|Key::Bool=>I64,Key::String=>Ref}}}
impl Action{pub(crate) fn result(self)->Option<super::bytecode::RegType>{use super::bytecode::RegType::*;if self.class_result(){Some(Ref)}else if self==Self::Len{Some(I32)}else if self.scalar_result(){Some(I64)}else{None}}
 pub(crate) fn operand(self,d:Descriptor,offset:u8)->Option<super::bytecode::RegType>{use super::bytecode::RegType::*;if offset>=self.arity(d)?{return None;}Some(if offset==0||Some(offset)==self.class_arg(d){Ref}else{d.key.reg()})}}
