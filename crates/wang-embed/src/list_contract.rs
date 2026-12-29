//! C ABI List authority follows the actual backing cell, never just a
//! token. Only host-owned unattached Lists are dynamically mutable. Typed
//! source admissions bind an immutable exact element/generation contract.
use std::{cell::RefCell,collections::HashMap,rc::{Rc,Weak}};
use wang_core::{Type,Value};
use crate::{abi::{WangStatus,WangValue},values_abi::ValueOrigin};
type Cell=RefCell<Vec<Value>>;
const MAX_ADMISSION_ITEMS:usize=1_048_576;

enum Access{
    Dynamic,
    Typed{element:Type,origin:ValueOrigin},
    Opaque,
}
struct Binding{cell:Weak<Cell>,access:Access}
#[derive(Default)]
pub(crate) struct ListRegistry{
    bindings:HashMap<usize,Binding>,
    inserted:usize,
}
pub(crate) struct ListPlan{
    cell:Rc<Cell>,
    element:Type,
    origin:ValueOrigin,
}
#[derive(Clone,Copy)]
pub(crate) enum Projection<'a>{HostNew,HostChild,Source(&'a Type),OpaqueGuest}

impl ListRegistry{
    fn key(cell:&Rc<Cell>)->usize{Rc::as_ptr(cell) as usize}
    fn binding(&self,cell:&Rc<Cell>)->Option<&Binding>{
        // The weak reference itself keeps the backing allocation identity
        // from being reused; this comparison needs no weak-count churn.
        self.bindings.get(&Self::key(cell)).filter(|binding|binding.cell.as_ptr()==Rc::as_ptr(cell))
    }
    fn insert(&mut self,cell:&Rc<Cell>,access:Access){
        self.inserted+=1;
        if self.inserted>=64{
            self.bindings.retain(|_,binding|binding.cell.strong_count()!=0);
            self.inserted=0;
        }
        self.bindings.insert(Self::key(cell),Binding{cell:Rc::downgrade(cell),access});
    }
    /// Prepare without changing custody, including whole-list validation
    /// for first admission. Already typed aliases share the same invariant.
    fn plan(&self,value:&Value,element:&Type,origin:&ValueOrigin,trusted:bool)->Result<ListPlan,WangStatus>{
        let Value::List(cell)=value else{return Err(WangStatus::Invalid)};
        let authority=origin.source_fields.as_ref().ok_or(WangStatus::UnsupportedValue)?;
        if !authority.list_element_supported(element){return Err(WangStatus::UnsupportedValue);}
        match self.binding(cell).map(|binding|&binding.access){
            Some(Access::Typed{element:old,origin:old_origin})=>{
                if old!=element||!old_origin.same_as(origin){return Err(WangStatus::Invalid);}
            }
            Some(Access::Dynamic)|None if trusted||self.binding(cell).is_some()=>{
                let items=cell.try_borrow().map_err(|_|WangStatus::Invalid)?;
                if items.len()>MAX_ADMISSION_ITEMS{return Err(WangStatus::UnsupportedValue);}
                if !items.iter().all(|item|authority.exact_list_item(element,item)){return Err(WangStatus::Invalid);}
            }
            _=>return Err(WangStatus::UnsupportedValue),
        }
        Ok(ListPlan{cell:cell.clone(),element:element.clone(),origin:origin.clone()})
    }
    pub(crate) fn plan_argument(&self,value:&Value,element:&Type,origin:&ValueOrigin)->Result<ListPlan,WangStatus>{
        self.plan(value,element,origin,false)
    }
    /// Multiple parameters may alias one cell. Refuse contradictory plans
    /// before committing any of them, even for empty host-created Lists.
    pub(crate) fn commit_plans(&mut self,plans:Vec<ListPlan>)->Result<(),WangStatus>{
        let mut unique=HashMap::<usize,ListPlan>::new();
        for plan in plans{
            let key=Self::key(&plan.cell);
            if let Some(old)=unique.get(&key){
                if old.element!=plan.element||!old.origin.same_as(&plan.origin){return Err(WangStatus::Invalid);}
            }else{unique.insert(key,plan);}
        }
        for plan in unique.into_values(){
            if matches!(self.binding(&plan.cell).map(|b|&b.access),Some(Access::Typed{..})){continue;}
            self.insert(&plan.cell,Access::Typed{element:plan.element,origin:plan.origin});
        }
        Ok(())
    }
    fn opaque(&mut self,cell:&Rc<Cell>){
        // A typed binding is never downgraded or dropped. When an
        // unattached dynamic cell flows through an erased guest exposure,
        // no exact mutable contract is known, so block raw mutation.
        if !matches!(self.binding(cell).map(|b|&b.access),Some(Access::Typed{..}|Access::Opaque)){
            self.insert(cell,Access::Opaque);
        }
    }
    pub(crate) fn observe(&mut self,value:&Value,origin:&ValueOrigin,projection:Projection<'_>)->Result<bool,WangStatus>{
        let Value::List(cell)=value else{return Ok(false)};
        match projection{
            Projection::HostNew=>{
                if self.binding(cell).is_some(){return Err(WangStatus::Invalid);}
                self.insert(cell,Access::Dynamic);Ok(true)
            }
            Projection::HostChild=>{
                Ok(matches!(self.binding(cell).map(|b|&b.access),Some(Access::Dynamic|Access::Typed{..})))
            }
            Projection::Source(Type::List(element))|Projection::Source(Type::ReadOnlyList(element))=>{
                let mutable=matches!(projection,Projection::Source(Type::List(_)));
                if !origin.source_fields.as_ref().is_some_and(|authority|authority.list_element_supported(element)){
                    self.opaque(cell);return Ok(false);
                }
                let plan=self.plan(value,element,origin,true)?;
                self.commit_plans(vec![plan])?;
                Ok(mutable)
            }
            Projection::Source(_)|Projection::OpaqueGuest=>{self.opaque(cell);Ok(false)}
        }
    }
    pub(crate) fn authorize_mutation(&self,target:&Value,origin:&ValueOrigin,mutable:bool,arg:&WangValue,item:&mut Value)->Result<(),WangStatus>{
        let Value::List(cell)=target else{return Ok(())};
        if !mutable{return Err(WangStatus::UnsupportedValue);}
        match self.binding(cell).map(|binding|&binding.access){
            Some(Access::Dynamic)=>Ok(()),
            Some(Access::Typed{element,origin:bound})=>{
                if !bound.same_as(origin){return Err(WangStatus::Invalid);}
                bound.source_fields.as_ref().ok_or(WangStatus::Invalid)?.check_list_item(element,arg,item)
            }
            _=>Err(WangStatus::UnsupportedValue),
        }
    }
    pub(crate) fn authorize_read(&self,target:&Value,item:&Value)->Result<(),WangStatus>{
        let Value::List(cell)=target else{return Ok(())};
        if let Some(Access::Typed{element,origin})=self.binding(cell).map(|binding|&binding.access){
            if !origin.source_fields.as_ref().is_some_and(|authority|authority.exact_list_item(element,item)){return Err(WangStatus::Invalid);}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn weak_list_cells_do_not_retain_guest_contents_and_dead_bindings_are_swept(){
        let mut registry=ListRegistry::default();
        let origin=ValueOrigin::default();
        for _ in 0..512{
            let value=Value::list(vec![Value::Int(7)]);
            let Value::List(cell)=&value else{unreachable!()};
            let weak=Rc::downgrade(cell);
            assert!(registry.observe(&value,&origin,Projection::HostNew).unwrap());
            assert_eq!(Rc::strong_count(cell),1,"metadata must not keep a guest cell alive");
            drop(value);
            assert!(weak.upgrade().is_none());
        }
        assert!(registry.bindings.len()<=64,"dead registry metadata must be amortized bounded");
    }
}
