//! Private typed WBC container storage; generic HostValue insertion/FFI must
//! not admit this carrier. Each slot stores one Rc owner; class element edges
//! clone/move exact checked ObjectCell references, never raw handles.
use super::super::typed_collection_wire::{Action,Descriptor,Key};
use std::{cell::RefCell,collections::HashMap,rc::Rc,sync::Arc};
use crate::value::ObjectCell;
#[derive(Clone,Debug,PartialEq,Eq,Hash)]pub(super) enum KeyValue{I(i64),U(u64),Bool(bool),Text(String)}
impl KeyValue{pub(super) fn exact(&self,k:Key)->bool{match(self,k){(Self::I(v),Key::I32)=>i32::try_from(*v).is_ok(),(Self::I(_),Key::I64)=>true,(Self::U(v),Key::U32)=>u32::try_from(*v).is_ok(),(Self::U(_),Key::U64)|(Self::Bool(_),Key::Bool)|(Self::Text(_),Key::String)=>true,_=>false}}}
#[derive(Debug)]enum Storage{List(Vec<Rc<ObjectCell>>),Map(HashMap<KeyValue,Rc<ObjectCell>>)}
pub struct WbcClassCollection{descriptor:Descriptor,namespace:Arc<()>,storage:RefCell<Storage>}
impl std::fmt::Debug for WbcClassCollection{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("WbcClassCollection").field("descriptor",&self.descriptor).finish_non_exhaustive()}}
#[derive(Debug)]pub(super) enum ResultValue{Void,Length(i32),Bool(bool),Class(Rc<ObjectCell>)}
#[derive(Default)]pub(super) struct Operands{pub index:Option<i64>,pub second:Option<i64>,pub key:Option<KeyValue>,pub class:Option<Rc<ObjectCell>>}
impl WbcClassCollection{
 pub(super) fn new(descriptor:Descriptor,namespace:Arc<()>)->Rc<Self>{Rc::new(Self{descriptor,namespace,storage:RefCell::new(if descriptor.key==Key::Index{Storage::List(Vec::new())}else{Storage::Map(HashMap::new())})})}
 pub(super) fn exact(&self,d:Descriptor,ns:&Arc<()>)->bool{self.descriptor==d&&Arc::ptr_eq(&self.namespace,ns)}
 pub(super) fn descriptor(&self)->Descriptor{self.descriptor}
 pub(super) fn invoke(&self,a:Action,mut p:Operands)->Result<ResultValue,&'static str>{
  use Action::*;if a.arity(self.descriptor).is_none(){return Err("invalid typed collection action");}
  if p.class.as_ref().is_some_and(|cell|!cell.wbc_nominal.as_ref().is_some_and(|(ns,id)|Arc::ptr_eq(ns,&self.namespace)&&*id==self.descriptor.element)){return Err("foreign typed class collection element");}
  let mut data=self.storage.try_borrow_mut().map_err(|_|"borrowed typed collection storage")?;
  let index=|n:Option<i64>,len:usize,endpoint:bool|->Result<usize,&'static str>{let i=usize::try_from(n.ok_or("missing list index")?).map_err(|_|"list index out of bounds")?;if i>len||(!endpoint&&i==len){return Err("list index out of bounds");}Ok(i)};
  // The host proves complete class initialization and availability of an
  // output slot before invoking a mutating Remove/Pop. All ordinary
  // validation/allocation below precedes publication of a new edge.
  match &mut *data{
   Storage::List(items)=>match a{
    Push|Insert=>{let at=if a==Push{items.len()}else{index(p.index,items.len(),true)?};let value=p.class.take().ok_or("missing typed class value")?;if items.len()>=i32::MAX as usize{return Err("typed list length exceeds Int32 API");}items.try_reserve(1).map_err(|_|"collection allocation failed")?;items.insert(at,value);Ok(ResultValue::Void)},
    Set=>{let at=index(p.index,items.len(),false)?;let value=p.class.take().ok_or("missing typed class value")?;items[at]=value;Ok(ResultValue::Void)},
    Get=>{let at=index(p.index,items.len(),false)?;Ok(ResultValue::Class(items[at].clone()))},
    Remove=>{let at=index(p.index,items.len(),false)?;Ok(ResultValue::Class(items.remove(at)))},
    Pop=>items.pop().map(ResultValue::Class).ok_or("pop from empty collection"),
    Last=>items.last().cloned().map(ResultValue::Class).ok_or("last from empty collection"),
    Len=>Ok(ResultValue::Length(i32::try_from(items.len()).map_err(|_|"typed list length")?)),IsEmpty=>Ok(ResultValue::Bool(items.is_empty())),
    Clear=>{items.clear();Ok(ResultValue::Void)},Swap=>{let x=index(p.index,items.len(),false)?;let y=index(p.second,items.len(),false)?;items.swap(x,y);Ok(ResultValue::Void)},Reverse=>{items.reverse();Ok(ResultValue::Void)},_=>Err("invalid typed list action"),
   },
   Storage::Map(items)=>match a{
    Len=>Ok(ResultValue::Length(i32::try_from(items.len()).map_err(|_|"typed map length")?)),IsEmpty=>Ok(ResultValue::Bool(items.is_empty())),Clear=>{items.clear();Ok(ResultValue::Void)},
    Set|Get|Remove|Has=>{let key=p.key.take().filter(|k|k.exact(self.descriptor.key)).ok_or("wrong typed map key")?;match a{
      Set=>{let value=p.class.take().ok_or("missing typed class value")?;if !items.contains_key(&key){if items.len()>=i32::MAX as usize{return Err("typed map length exceeds Int32 API");}items.try_reserve(1).map_err(|_|"collection allocation failed")?;}items.insert(key,value);Ok(ResultValue::Void)},
      Get=>items.get(&key).cloned().map(ResultValue::Class).ok_or("map key not found"),
      Remove=>items.remove(&key).map(ResultValue::Class).ok_or("map key not found"),Has=>Ok(ResultValue::Bool(items.contains_key(&key))),_=>unreachable!(),}},
    _=>Err("invalid typed map action"),
   }
  }
 }
}
