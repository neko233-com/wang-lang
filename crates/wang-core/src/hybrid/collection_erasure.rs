//! WBC typed erasure authority is born only at a fresh checked constructor.
//! It is attached to the real weak backing cell, not a user-supplied handle
//! or the contents of an untyped/empty collection. No ordinary slot expands.
use std::{cell::RefCell,collections::{HashMap,VecDeque},rc::{Rc,Weak}};
use crate::{ir::erased_collection::{Descriptor,ErasedCollection},value::Value};
use super::{bytecode::{self as bc,Value as BcValue},container::Lib2Error,vm::HostHandleTable};

type Seq=RefCell<Vec<Value>>;
type Queue=RefCell<VecDeque<Value>>;
type Map=RefCell<Vec<(Value,Value)>>;
#[derive(Clone,Debug)]
enum Cell{Seq(Weak<Seq>),Queue(Weak<Queue>),Map(Weak<Map>)}
impl Cell{
    fn of(v:&Value)->Option<(usize,Self)>{Some(match v{
        Value::Array(v)|Value::List(v)|Value::Set(v)=>(Rc::as_ptr(v)as usize,Self::Seq(Rc::downgrade(v))),
        Value::Queue(v)=>(Rc::as_ptr(v)as usize,Self::Queue(Rc::downgrade(v))),
        Value::Map(v)=>(Rc::as_ptr(v)as usize,Self::Map(Rc::downgrade(v))),
        _=>return None,
    })}
    fn same(&self,other:&Self)->bool{match(self,other){
        (Self::Seq(a),Self::Seq(b))=>Weak::ptr_eq(a,b),(Self::Queue(a),Self::Queue(b))=>Weak::ptr_eq(a,b),(Self::Map(a),Self::Map(b))=>Weak::ptr_eq(a,b),_=>false,
    }}
    fn alive(&self)->bool{match self{Self::Seq(v)=>v.strong_count()!=0,Self::Queue(v)=>v.strong_count()!=0,Self::Map(v)=>v.strong_count()!=0}}
}
#[derive(Debug,Default,Clone)]
pub(super) struct Stamps{cells:HashMap<usize,(Cell,Descriptor)>,inserted:usize}
impl Stamps{
    pub(super) fn is_empty(&self)->bool{self.cells.is_empty()}
    pub(super) fn create(&mut self,descriptor:Descriptor)->Option<Value>{
        self.record(descriptor,descriptor.fresh()?)
    }
    pub(super) fn create_u64_sequence(&mut self,descriptor:Descriptor)->Option<Value>{
        self.record(descriptor,descriptor.fresh_u64_sequence()?)
    }
    pub(super) fn u64_sequence(&self,value:&Value)->Option<Rc<Seq>>{
        let origin=self.origin(value)?;
        if !origin.u64_sequence()||!origin.matches_cell(value){return None;}
        match value{Value::Array(items)|Value::List(items)=>Some(items.clone()),_=>None}
    }
    pub(super) fn create_narrow_array(&mut self,descriptor:Descriptor)->Option<Value>{self.record(descriptor,descriptor.fresh_narrow_array()?)}
    pub(super) fn narrow_array(&self,value:&Value,wanted:Descriptor)->Option<Rc<Seq>>{
        if !wanted.narrow_array()||self.origin(value)!=Some(wanted)||!wanted.matches_cell(value){return None;}
        match value{Value::Array(items)=>Some(items.clone()),_=>None}
    }
    pub(super) fn retire_narrow_array(&mut self,value:&Value)->bool{
        let Some(descriptor)=self.origin(value)else{return false;};
        if !descriptor.narrow_array(){return false;}
        let Some((key,_))=Cell::of(value)else{return false;};
        self.cells.remove(&key).is_some()
    }
    pub(super) fn has_live_narrow_array(&self)->bool{self.cells.values().any(|(cell,descriptor)|descriptor.narrow_array()&&cell.alive())}
    pub(super) fn crosses_narrow_boundary(&self,args:&[BcValue],handles:&HostHandleTable)->bool{
        !self.is_empty()&&args.iter().any(|arg|match arg{
            BcValue::Ref(h)=>handles.resolve(*h).and_then(|value|self.origin(value)).is_some_and(Descriptor::narrow_array),
            _=>false,
        })
    }
    fn record(&mut self,descriptor:Descriptor,value:Value)->Option<Value>{
        let (key,cell)=Cell::of(&value)?;
        if self.cells.contains_key(&key){return None;}
        self.inserted+=1;if self.inserted>=64{self.cells.retain(|_,(cell,_)|cell.alive());self.inserted=0;}
        self.cells.insert(key,(cell,descriptor));Some(value)
    }
    fn origin(&self,value:&Value)->Option<Descriptor>{
        let (key,cell)=Cell::of(value)?;let (stored,descriptor)=self.cells.get(&key)?;
        stored.same(&cell).then_some(*descriptor)
    }
    pub(super) fn erase(&self,value:Value,wanted:Descriptor)->Option<Value>{
        let value=if let Value::ErasedCollection(existing)=&value{
            if !existing.descriptor().permits(wanted){return None;}
            existing.restore(wanted)?
        }else{value};
        let origin=self.origin(&value)?;
        if !origin.permits(wanted)||!wanted.matches_cell(&value)||!wanted.valid_contents(&value){return None;}
        Some(Value::ErasedCollection(Rc::new(ErasedCollection::new(wanted,value)?)))
    }
    pub(super) fn restore(&self,value:&Value,wanted:Descriptor)->Option<Value>{
        let Value::ErasedCollection(erased)=value else{return None};
        let origin=self.origin(erased.inner())?;
        if !origin.permits(wanted)||!erased.descriptor().permits(wanted)||!wanted.valid_contents(erased.inner()){return None;}
        let restored=erased.restore(wanted)?;
        // A read-only recovered carrier must remain guarded on subsequent
        // value copies/returns; never return the raw mutable cell for it.
        if wanted.readonly(){Some(Value::ErasedCollection(Rc::new(ErasedCollection::new(wanted,restored)?)))}else{Some(restored)}
    }
    pub(super) fn crosses_boundary(&self,args:&[BcValue],handles:&HostHandleTable)->bool{
        args.iter().any(|arg|match arg{BcValue::Ref(h)=>handles.resolve(*h).is_some_and(|value|matches!(value,Value::ErasedCollection(_))||self.origin(value).is_some()),_=>false})
    }
    pub(super) fn guard(&self,builtin:u32,args:&[BcValue],handles:&HostHandleTable)->bool{
        // No lookup cost beyond this branch in ordinary unmarked programs.
        if self.is_empty(){return true;}
        for (index,arg) in args.iter().enumerate(){
            let BcValue::Ref(h)=arg else{continue};let Some(value)=handles.resolve(*h)else{continue};
            let (descriptor,opaque)=if let Value::ErasedCollection(erased)=value{
                let Some(origin)=self.origin(erased.inner())else{continue};
                if !origin.permits(erased.descriptor()){return false;}
                (erased.descriptor(),true)
            }else{let Some(origin)=self.origin(value)else{continue};(origin,false)};
            if read_any(builtin){continue;}
            if index!=0||!allowed_operation(descriptor,opaque,builtin,args,handles){return false;}
        }
        true
    }
}

fn read_any(id:u32)->bool{
    matches!(id,bc::BUILTIN_REFLECT_TYPE_OF|bc::BUILTIN_REFLECT_IS_TYPE|bc::BUILTIN_REF_TO_STRING|bc::BUILTIN_ASSERT_EQ_REF|bc::BUILTIN_ASSERT_NE_REF|bc::BUILTIN_COLLECTION_LEN|bc::BUILTIN_SEQ_IS_EMPTY)
}
fn lane_arg(lane:u32,value:Option<&BcValue>,handles:&HostHandleTable)->bool{
    match(lane,value){
        (0,Some(BcValue::Ref(h)))=>matches!(handles.resolve(*h),Some(Value::Str(_))),
        (1,Some(BcValue::I32(_)))|(2,Some(BcValue::I64(_)))|(3,Some(BcValue::F64(_)))|(4,Some(BcValue::Bool(_)))=>true,
        (4,Some(BcValue::I64(0|1)))=>true,
        _=>false,
    }
}
/// Only a read operation may unwrap an erased/readonly carrier. Mutating a
/// raw certified owner goes through the exact existing five scalar lanes.
pub(super) fn unwrap_read(id:u32)->bool{
    read_any(id)||(bc::BUILTIN_SEQ_GET_REF..=bc::BUILTIN_SEQ_GET_BOOL).contains(&id)
        ||(bc::BUILTIN_SEQ_CONTAINS_REF..=bc::BUILTIN_SEQ_CONTAINS_BOOL).contains(&id)
        ||(bc::BUILTIN_MAP_GET_BASE..bc::BUILTIN_MAP_REMOVE_BASE).contains(&id)
        ||(bc::BUILTIN_SET_HAS_BASE..bc::BUILTIN_SET_REMOVE_BASE).contains(&id)
        ||matches!(id,bc::BUILTIN_MAP_GET_REF|bc::BUILTIN_MAP_GETOR_REF|bc::BUILTIN_MAP_HAS_REF|bc::BUILTIN_SET_HAS_REF)
}
fn allowed_operation(d:Descriptor,opaque:bool,id:u32,args:&[BcValue],handles:&HostHandleTable)->bool{
    let Some((key,lane))=d.wbc_lanes()else{return false};
    let mutable=!opaque&&!d.readonly();
    let arg=|lane,i|lane_arg(lane,args.get(i),handles);
    if d.sequence(){
        for (base,write,item) in [
            (bc::BUILTIN_SEQ_PUSH_REF,true,Some(1)),(bc::BUILTIN_SEQ_POP_REF,true,None),
            (bc::BUILTIN_SEQ_GET_REF,false,None),(bc::BUILTIN_SEQ_SET_REF,true,Some(2)),
            (bc::BUILTIN_SEQ_CONTAINS_REF,false,Some(1)),(bc::BUILTIN_SEQ_INSERT_REF,true,Some(2))]{
            if (base..base+5).contains(&id){return id==base+lane&&(!write||mutable)&&item.is_none_or(|i|arg(lane,i));}
        }
    }
    if d.map(){
        let key=key.expect("map descriptor key");let variant=key*5+lane;
        for (base,write,value) in [
            (bc::BUILTIN_MAP_SET_BASE,true,true),(bc::BUILTIN_MAP_GET_BASE,false,false),
            (bc::BUILTIN_MAP_GETOR_BASE,false,true),(bc::BUILTIN_MAP_HAS_BASE,false,false),
            (bc::BUILTIN_MAP_REMOVE_BASE,true,false)]{
            if (base..base+25).contains(&id){return id==base+variant&&(!write||mutable)&&arg(key,1)&&(!value||arg(lane,2));}
        }
        if key==0&&lane==0{
            return match id{bc::BUILTIN_MAP_SET_REF=>mutable&&arg(0,1)&&arg(0,2),bc::BUILTIN_MAP_GET_REF|bc::BUILTIN_MAP_HAS_REF=>arg(0,1),bc::BUILTIN_MAP_GETOR_REF=>arg(0,1)&&arg(0,2),bc::BUILTIN_MAP_REMOVE_REF=>mutable&&arg(0,1),_=>id==bc::BUILTIN_COLLECTION_CLEAR&&mutable};
        }
    }
    if d.set(){
        for (base,write) in [(bc::BUILTIN_SET_ADD_BASE,true),(bc::BUILTIN_SET_HAS_BASE,false),(bc::BUILTIN_SET_REMOVE_BASE,true)]{
            if (base..base+5).contains(&id){return id==base+lane&&(!write||mutable)&&arg(lane,1);}
        }
        if lane==0{
            return match id{bc::BUILTIN_SET_ADD_REF|bc::BUILTIN_SET_REMOVE_REF=>mutable&&arg(0,1),bc::BUILTIN_SET_HAS_REF=>arg(0,1),_=>id==bc::BUILTIN_COLLECTION_CLEAR&&mutable};
        }
    }
    id==bc::BUILTIN_COLLECTION_CLEAR&&mutable
}

/// Required archive section is the exact bounded list of new opcode sites;
/// descriptor operands are validated by the fresh/erase/restore runtime.
pub(super) fn section(code:&bc::CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    let mut rows=Vec::new();
    for (method,body) in code.methods.iter().enumerate(){
        for (pc,ins) in body.code.iter().enumerate(){
            if ins.op==bc::Op::CallBuiltin&&((bc::BUILTIN_TYPED_COLLECTION_NEW..=bc::BUILTIN_TYPED_COLLECTION_RESTORE).contains(&ins.imm)||(bc::BUILTIN_U64_SEQ_NEW..=bc::BUILTIN_U64_SEQ_GET).contains(&ins.imm)||(bc::BUILTIN_NARROW_ARRAY_NEW..=bc::BUILTIN_U16_ARRAY_GET).contains(&ins.imm)){
                if rows.len()>=65_536{return Err(Lib2Error::InvalidSchemaIdentities("too many typed collection erasure sites".into()));}
                rows.push((method as u32,pc as u32,ins.imm));
            }
        }
    }
    if rows.is_empty(){return Ok(None);}
    let mut out=b"wang.collection-erasure/1".to_vec();out.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for (method,pc,id) in rows{out.extend_from_slice(&method.to_le_bytes());out.extend_from_slice(&pc.to_le_bytes());out.extend_from_slice(&id.to_le_bytes());}
    Ok(Some(out))
}

#[cfg(test)]
mod tests{
    use super::*;use crate::types::{Type,IntTy};
    #[test]
    fn weak_certified_cells_sweep_without_retaining_contents(){
        let mut stamps=Stamps::default();let d=Descriptor::of(&Type::List(Box::new(Type::Int(IntTy::I32)))).unwrap();
        for _ in 0..512{let value=stamps.create(d).unwrap();let (_,cell)=Cell::of(&value).unwrap();drop(value);assert!(!cell.alive());}
        assert!(stamps.cells.len()<=64);
    }
}
