//! Checked C ABI collection authority follows the actual backing cell.
//! No guest object/layout allocation changes; weak identities are held only
//! for C-exposed containers, with bounded amortized dead-entry sweep.
use std::{cell::RefCell,collections::{HashMap,HashSet,VecDeque},rc::{Rc,Weak}};
use wang_core::{Type,Value};
use crate::{abi::{WangStatus,WangValue},values_abi::ValueOrigin};
type Seq=RefCell<Vec<Value>>;
type Queue=RefCell<VecDeque<Value>>;
type Map=RefCell<Vec<(Value,Value)>>;
const MAX_ADMISSION_ITEMS:usize=1_048_576;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum Kind{Array,List,Set,Queue,Map}
#[derive(Clone)]
enum Cell{Seq(Kind,Rc<Seq>),Queue(Rc<Queue>),Map(Rc<Map>)}
enum WeakCell{Seq(Weak<Seq>),Queue(Weak<Queue>),Map(Weak<Map>)}
impl Cell{
    fn of(value:&Value)->Option<Self>{Some(match value{
        Value::Array(v)=>Self::Seq(Kind::Array,v.clone()),
        Value::List(v)=>Self::Seq(Kind::List,v.clone()),
        Value::Set(v)=>Self::Seq(Kind::Set,v.clone()),
        Value::Queue(v)=>Self::Queue(v.clone()),
        Value::Map(v)=>Self::Map(v.clone()),
        _=>return None,
    })}
    fn kind(&self)->Kind{match self{Self::Seq(kind,_)=>*kind,Self::Queue(_)=>Kind::Queue,Self::Map(_)=>Kind::Map}}
    fn key(&self)->usize{match self{Self::Seq(_,v)=>Rc::as_ptr(v)as usize,Self::Queue(v)=>Rc::as_ptr(v)as usize,Self::Map(v)=>Rc::as_ptr(v)as usize}}
    fn weak(&self)->WeakCell{match self{Self::Seq(_,v)=>WeakCell::Seq(Rc::downgrade(v)),Self::Queue(v)=>WeakCell::Queue(Rc::downgrade(v)),Self::Map(v)=>WeakCell::Map(Rc::downgrade(v))}}
    fn matches(&self,weak:&WeakCell)->bool{match (self,weak){
        (Self::Seq(_,v),WeakCell::Seq(w))=>Rc::as_ptr(v)==w.as_ptr(),
        (Self::Queue(v),WeakCell::Queue(w))=>Rc::as_ptr(v)==w.as_ptr(),
        (Self::Map(v),WeakCell::Map(w))=>Rc::as_ptr(v)==w.as_ptr(),
        _=>false,
    }}
}
impl WeakCell{fn alive(&self)->bool{match self{Self::Seq(v)=>v.strong_count()!=0,Self::Queue(v)=>v.strong_count()!=0,Self::Map(v)=>v.strong_count()!=0}}}
#[derive(Clone,PartialEq)]
pub(crate) struct Shape{kind:Kind,pub(crate) element:Type,key:Option<Type>}
fn scalar_key(ty:&Type)->bool{matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Str)}
#[derive(Hash,PartialEq,Eq)]
enum MapKey<'a>{Bool(bool),Int(i64),UInt(u64),Float(u64),Str(&'a str)}
fn map_key(value:&Value)->Option<MapKey<'_>>{
    Some(match value{
        Value::Bool(v)=>MapKey::Bool(*v),Value::Int(v)=>MapKey::Int(*v),Value::UInt(v)=>MapKey::UInt(*v),
        // Wang scalar equality treats +/-0 as equal, NaN as unequal.
        Value::Float(v) if !v.is_nan()=>MapKey::Float(if *v==0.0{0}else{v.to_bits()}),
        Value::Str(v)=>MapKey::Str(v.as_ref()),
        _=>return None,
    })
}
pub(crate) fn is_collection(value:&Value)->bool{matches!(value,Value::Array(_)|Value::List(_)|Value::Set(_)|Value::Queue(_)|Value::Map(_))}
pub(crate) fn source_collection(ty:&Type)->bool{matches!(ty,Type::Array(_)|Type::List(_)|Type::Set(_)|Type::Queue(_)|Type::Map(..)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(..)|Type::ReadOnlySet(_))}
pub(crate) fn mutable_source_collection(ty:&Type)->bool{matches!(ty,Type::Array(_)|Type::List(_)|Type::Set(_)|Type::Queue(_)|Type::Map(..))}

/// Exact admitted source shapes: mutable one-level primitive/nominal cells
/// and scalar-key Maps, with read-only sequence/map/set aliases. C keyed
/// mutation supplies only exact UTF-8 keys; non-string maps support checked
/// ingress/iteration but refuse string-key writes. Erased shapes are opaque. The caller separately validates the element's checked type.
pub(crate) fn source_shape(ty:&Type,value:&Value)->Result<(Shape,bool),WangStatus>{
    let cell=Cell::of(value).ok_or(WangStatus::Invalid)?;
    let actual=cell.kind();
    let (kind,element,key,mutable)=match ty{
        Type::Array(t)=>(Kind::Array,t,None,true),Type::List(t)=>(Kind::List,t,None,true),
        Type::Set(t)=>(Kind::Set,t,None,true),Type::Queue(t)=>(Kind::Queue,t,None,true),
        Type::Map(key,t) if scalar_key(key)=>(Kind::Map,t,Some((**key).clone()),true),
        Type::ReadOnlyList(t) if matches!(actual,Kind::Array|Kind::List)=>(actual,t,None,false),
        Type::ReadOnlySet(t)=>(Kind::Set,t,None,false),
        Type::ReadOnlyMap(key,t) if scalar_key(key)=>(Kind::Map,t,Some((**key).clone()),false),
        Type::Map(..)|Type::ReadOnlyMap(..)=>return Err(WangStatus::UnsupportedValue),
        Type::ReadOnlyList(_)=>return Err(WangStatus::Invalid),
        _=>return Err(WangStatus::UnsupportedValue),
    };
    if kind!=actual{return Err(WangStatus::Invalid);}
    Ok((Shape{kind,element:(**element).clone(),key},mutable))
}
enum Access{Dynamic,Typed{shape:Shape,origin:ValueOrigin},Opaque}
struct Binding{cell:WeakCell,access:Access}
#[derive(Default)]
pub(crate) struct CollectionRegistry{bindings:HashMap<usize,Binding>,inserted:usize}
pub(crate) struct CollectionPlan{cell:Cell,shape:Shape,origin:ValueOrigin}
#[derive(Clone,Copy)]
pub(crate) enum Projection<'a>{HostNew,HostChild,Source(&'a Type),OpaqueGuest}
#[derive(Clone,Copy)]
pub(crate) enum Mutation{Index,Push,StringKey}

impl CollectionRegistry{
    fn binding(&self,cell:&Cell)->Option<&Binding>{self.bindings.get(&cell.key()).filter(|b|cell.matches(&b.cell))}
    fn insert(&mut self,cell:&Cell,access:Access){
        self.inserted+=1;if self.inserted>=64{self.bindings.retain(|_,binding|binding.cell.alive());self.inserted=0;}
        self.bindings.insert(cell.key(),Binding{cell:cell.weak(),access});
    }
    fn check_contents(cell:&Cell,shape:&Shape,origin:&ValueOrigin)->Result<(),WangStatus>{
        let authority=origin.source_fields.as_ref().ok_or(WangStatus::UnsupportedValue)?;
        let valid=|v:&Value|authority.exact_collection_item(&shape.element,v);
        match cell{
            Cell::Seq(_,values)=>{
                let values=values.try_borrow().map_err(|_|WangStatus::Invalid)?;
                if values.len()>MAX_ADMISSION_ITEMS{return Err(WangStatus::UnsupportedValue);}
                if !values.iter().all(valid){return Err(WangStatus::Invalid);}
            }
            Cell::Queue(values)=>{
                let values=values.try_borrow().map_err(|_|WangStatus::Invalid)?;
                if values.len()>MAX_ADMISSION_ITEMS{return Err(WangStatus::UnsupportedValue);}
                if !values.iter().all(valid){return Err(WangStatus::Invalid);}
            }
            Cell::Map(values)=>{
                let values=values.try_borrow().map_err(|_|WangStatus::Invalid)?;
                if values.len()>MAX_ADMISSION_ITEMS{return Err(WangStatus::UnsupportedValue);}
                let key_type=shape.key.as_ref().ok_or(WangStatus::Invalid)?;
                let mut seen=HashSet::with_capacity(values.len());
                for (key,value) in values.iter(){
                    if !authority.exact_collection_item(key_type,key)||!valid(value){return Err(WangStatus::Invalid);}
                    if let Some(key)=map_key(key){if !seen.insert(key){return Err(WangStatus::Invalid);}}
                }
            }
        }
        Ok(())
    }
    fn plan(&self,value:&Value,shape:Shape,origin:&ValueOrigin,trusted:bool)->Result<CollectionPlan,WangStatus>{
        let cell=Cell::of(value).ok_or(WangStatus::Invalid)?;
        let authority=origin.source_fields.as_ref().ok_or(WangStatus::UnsupportedValue)?;
        if cell.kind()!=shape.kind{return Err(WangStatus::Invalid);}
        if !authority.collection_element_supported(&shape.element){return Err(WangStatus::UnsupportedValue);}
        match self.binding(&cell).map(|b|&b.access){
            Some(Access::Typed{shape:old,origin:old_origin})=>{
                if old!=&shape||!old_origin.same_as(origin){return Err(WangStatus::Invalid);}
            }
            Some(Access::Dynamic)|None if trusted||self.binding(&cell).is_some()=>Self::check_contents(&cell,&shape,origin)?,
            _=>return Err(WangStatus::UnsupportedValue),
        }
        Ok(CollectionPlan{cell,shape,origin:origin.clone()})
    }
    pub(crate) fn plan_argument(&self,value:&Value,ty:&Type,origin:&ValueOrigin)->Result<CollectionPlan,WangStatus>{
        let (shape,_)=source_shape(ty,value)?;self.plan(value,shape,origin,false)
    }
    pub(crate) fn commit_plans(&mut self,plans:Vec<CollectionPlan>)->Result<(),WangStatus>{
        let mut unique=HashMap::<usize,CollectionPlan>::new();
        for plan in plans{
            let key=plan.cell.key();
            if let Some(old)=unique.get(&key){
                if old.shape!=plan.shape||!old.origin.same_as(&plan.origin){return Err(WangStatus::Invalid);}
            }else{unique.insert(key,plan);}
        }
        for plan in unique.into_values(){
            if matches!(self.binding(&plan.cell).map(|b|&b.access),Some(Access::Typed{..})){continue;}
            self.insert(&plan.cell,Access::Typed{shape:plan.shape,origin:plan.origin});
        }
        Ok(())
    }
    fn opaque(&mut self,cell:&Cell){
        if !matches!(self.binding(cell).map(|b|&b.access),Some(Access::Typed{..}|Access::Opaque)){self.insert(cell,Access::Opaque);}
    }
    pub(crate) fn observe(&mut self,value:&Value,origin:&ValueOrigin,projection:Projection<'_>)->Result<bool,WangStatus>{
        let Some(cell)=Cell::of(value) else{return Ok(false)};
        match projection{
            Projection::HostNew=>{
                if self.binding(&cell).is_some(){return Err(WangStatus::Invalid);}
                self.insert(&cell,Access::Dynamic);Ok(true)
            }
            Projection::HostChild=>Ok(matches!(self.binding(&cell).map(|b|&b.access),Some(Access::Dynamic|Access::Typed{..}))),
            Projection::Source(ty) if source_collection(ty)=>{
                let (shape,mutable)=match source_shape(ty,value){
                    Ok(value)=>value,Err(WangStatus::UnsupportedValue)=>{self.opaque(&cell);return Ok(false);}
                    Err(status)=>return Err(status),
                };
                if !origin.source_fields.as_ref().is_some_and(|authority|authority.collection_element_supported(&shape.element)){
                    self.opaque(&cell);return Ok(false);
                }
                let plan=self.plan(value,shape,origin,true)?;self.commit_plans(vec![plan])?;Ok(mutable)
            }
            Projection::Source(_)|Projection::OpaqueGuest=>{self.opaque(&cell);Ok(false)}
        }
    }
    pub(crate) fn authorize_mutation(&self,target:&Value,origin:&ValueOrigin,mutable:bool,route:Mutation,arg:&WangValue,item:&mut Value)->Result<(),WangStatus>{
        let Some(cell)=Cell::of(target) else{return Ok(())};
        if !mutable{return Err(WangStatus::UnsupportedValue);}
        if (cell.kind()==Kind::Map)!=matches!(route,Mutation::StringKey){return Err(WangStatus::Invalid);}
        match self.binding(&cell).map(|b|&b.access){
            Some(Access::Dynamic)=>Ok(()),
            Some(Access::Typed{shape,origin:bound})=>{
                if shape.kind!=cell.kind()||!bound.same_as(origin){return Err(WangStatus::Invalid);}
                // The public keyed mutation API carries only UTF-8 keys.
                // Never parse a C string into another declared scalar key.
                if shape.kind==Kind::Map&&shape.key.as_ref()!=Some(&Type::Str){return Err(WangStatus::Invalid);}
                bound.source_fields.as_ref().ok_or(WangStatus::Invalid)?.check_collection_item(&shape.element,arg,item)
            }
            _=>Err(WangStatus::UnsupportedValue),
        }
    }
    pub(crate) fn authorize_read(&self,target:&Value,key:Option<&Value>,item:&Value)->Result<(),WangStatus>{
        let Some(cell)=Cell::of(target) else{return Ok(())};
        if let Some(Access::Typed{shape,origin})=self.binding(&cell).map(|b|&b.access){
            let authority=origin.source_fields.as_ref().ok_or(WangStatus::Invalid)?;
            if shape.kind!=cell.kind()||!authority.exact_collection_item(&shape.element,item){
                return Err(WangStatus::Invalid);
            }
            if shape.kind==Kind::Map&&key.is_some_and(|value|shape.key.as_ref().is_none_or(|ty|!authority.exact_collection_item(ty,value))){
                return Err(WangStatus::Invalid);
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn weak_collection_cells_do_not_retain_guest_contents_and_dead_bindings_are_swept(){
        let mut registry=CollectionRegistry::default();
        let origin=ValueOrigin::default();
        for index in 0..512{
            let value=match index%3{
                0=>Value::list(vec![Value::Int(7)]),
                1=>Value::map(vec![(Value::str("k"),Value::Int(9))]),
                _=>Value::queue(VecDeque::from([Value::Int(11)])),
            };
            let cell=Cell::of(&value).unwrap();
            let weak=cell.weak();
            assert!(registry.observe(&value,&origin,Projection::HostNew).unwrap());
            drop(value);drop(cell);assert!(!weak.alive());
        }
        assert!(registry.bindings.len()<=64);
    }
}
