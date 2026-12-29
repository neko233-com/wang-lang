//! Container / class-instance values crossing the C ABI.
//!
//! The registry lives on the engine: every `List` / `Map` / `Set` / `Queue` /
//! `Array` / `Obj` handed to the host is registered under an opaque
//! [`WangValueHandle`]. The host reads, writes, iterates and releases through
//! the `wang_embed_value_*` entry points; the engine drops its clone when the
//! host releases the handle or shuts the engine down.
//!
//! Lifecycle rules:
//!
//! * A handle is valid only on the engine that produced it.
//! * After `wang_embed_value_release` the handle is dead; every later op
//!   returns [`WangStatus::StaleHandle`] instead of crashing.
//! * Container entries are cloned across the boundary; mutating a registered
//!   value through the ABI mutates the same interpreter-side backing cell.

use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    Arc, Weak,
};

use wang_core::{checker::CheckedProject, value::{values_equal, Obj, Value}};

use crate::abi::{WangStatus, WangValueHandle,WangValue};
use crate::collection_contract::{CollectionRegistry,CollectionPlan,Projection,Mutation,is_collection};

// Only token allocation is shared. Registry data (and access) stays per-engine.
static LAST_TOKEN: AtomicU64 = AtomicU64::new(0);

fn issue(last: &AtomicU64) -> Result<WangValueHandle, WangStatus> {
    // Relaxed ordering only needed for uniqueness; no engine state is
    // published by this counter. Zero is reserved and exhaustion never wraps.
    let mut prior = last.load(Relaxed);
    loop {
        let next = prior.checked_add(1).ok_or(WangStatus::Unknown)?;
        match last.compare_exchange_weak(prior, next, Relaxed, Relaxed) {
            Ok(_) => return Ok(next),
            Err(actual) => prior = actual,
        }
    }
}

// Weak allocation identity does not retain a retired project or mistake a
// recycled ordinal/epoch for the same checked program.
use crate::field_write::SourceClassWrites;
use wang_core::hybrid::embed_fields::WbcClassWrites;

#[derive(Clone, Default)]
pub(crate) struct ValueOrigin {
    project: Option<Weak<CheckedProject>>,
    // Exact class declarations and nominal relations, never guest code or
    // a strong reference to the retired project. Shared per generation.
    pub(crate) source_fields: Option<Arc<SourceClassWrites>>,
    // A new ordinary archive installation owns a fresh token even when
    // wire identity repeats. Only an explicitly authenticated exact-surface
    // compatible transition may keep its already-admitted host session.
    archive_epoch: Option<Arc<()>>,
    pub(crate) wbc_fields: Option<Arc<WbcClassWrites>>,
}

impl ValueOrigin {
    pub(crate) fn from_project(project: Option<&Arc<CheckedProject>>) -> Self {
        Self { project:project.map(Arc::downgrade),..Self::default() }
    }
    pub(crate) fn from_archive(wbc_fields:Option<Arc<WbcClassWrites>>)->Self{
        Self{archive_epoch:Some(Arc::new(())),wbc_fields,..Self::default()}
    }

    #[cfg(feature="publisher-archives")]
    pub(crate) fn compatible_archive(&self,wbc_fields:Option<Arc<WbcClassWrites>>)->Self{
        Self{archive_epoch:self.archive_epoch.clone().or_else(||Some(Arc::new(()))),wbc_fields,..Self::default()}
    }
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        match (&self.archive_epoch,&other.archive_epoch){
            (Some(a),Some(b))=>return Arc::ptr_eq(a,b),
            (Some(_),None)|(None,Some(_))=>return false,
            (None,None)=>{}
        }
        match (&self.project, &other.project) {
            (Some(a), Some(b)) => Weak::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

struct Entry {
    value: Value,
    origin: ValueOrigin,
    collection_mutable:bool,
    host_managed:bool,
}

/// Engine-owned table of cross-boundary values.
#[derive(Default)]
pub struct ValueRegistry {
    entries: HashMap<WangValueHandle, Entry>,
    collections:CollectionRegistry,
    // Keep one metadata-only snapshot for the active source generation.
    // Released-object hot loops must not rebuild every class descriptor.
    // Historical children already carry their original strong snapshot.
    active_source:Option<(Weak<CheckedProject>,Arc<SourceClassWrites>)>,
}

enum HiddenFields<'a> {
    None,
    Source(&'a [String]),
    Wbc(Vec<u32>),
}

impl HiddenFields<'_> {
    fn contains(&self,index:usize,name:&str)->bool{
        match self{
            Self::None=>false,
            Self::Source(names)=>names.iter().any(|field|field==name),
            Self::Wbc(slots)=>u32::try_from(index).ok().is_some_and(|i|slots.binary_search(&i).is_ok()),
        }
    }
}

fn hidden_fields<'a>(entry:&'a Entry)->Result<HiddenFields<'a>,WangStatus>{
    let Value::Obj(cell)=&entry.value else{return Ok(HiddenFields::None)};
    if let Some(slots)=cell.abi_private_wbc_slots().map_err(|_|WangStatus::Invalid)?{
        return Ok(HiddenFields::Wbc(slots));
    }
    let object=cell.try_borrow().map_err(|_|WangStatus::Invalid)?;
    Ok(entry.origin.source_fields.as_ref().and_then(|classes|classes.private(&object.key))
        .map_or(HiddenFields::None,HiddenFields::Source))
}

fn project_wbc_field(entry:&Entry,cell:&wang_core::value::ObjectCell,name:&str,value:Value)->Result<Value,WangStatus>{
    let Some(authority)=&entry.origin.wbc_fields else{return Ok(value)};
    if !authority.owns(cell){
        // Host-created empty-key objects and legacy dynamic projections
        // have no declared scalar type. Never infer a kind from a name.
        return Ok(value);
    }
    let ty=authority.read_type(cell,name).map_err(|_|WangStatus::Invalid)?;
    wang_core::hybrid::embed_call::project_scalar_field(ty,value).map_err(|_|WangStatus::Invalid)
}

impl ValueRegistry {
    #[cfg(feature = "publisher-archives")]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Register a value and return its host-facing handle.
    pub fn register(&mut self, value: Value) -> Result<WangValueHandle, WangStatus> {
        self.register_from(value, ValueOrigin::default())
    }

    pub(crate) fn register_from(&mut self,value:Value,origin:ValueOrigin)->Result<WangValueHandle,WangStatus>{
        self.register_projected(value,origin,Projection::OpaqueGuest,false)
    }
    pub(crate) fn register_projected(
        &mut self,value:Value,mut origin:ValueOrigin,projection:Projection<'_>,host_managed:bool,
    )->Result<WangValueHandle,WangStatus>{
        // Covers explicit child retention as well as top-level results.
        // Refuse before issuing a token or changing the caller's slot.
        if crate::values::runtime_resource(&value) {
            return Err(WangStatus::UnsupportedValue);
        }
        if origin.source_fields.is_none(){
            if let Some(project)=&origin.project{
                let snapshot=if let Some((_,fields))=self.active_source.as_ref().filter(|(identity,_)|Weak::ptr_eq(identity,project)){
                    fields.clone()
                }else{
                    let current=project.upgrade().ok_or(WangStatus::Invalid)?;
                    let fields=Arc::new(SourceClassWrites::new(&current));
                    self.active_source=Some((project.clone(),fields.clone()));
                    fields
                };
                origin.source_fields=Some(snapshot);
            }
        }
        // An authenticated compatible update can return a retained
        // object from the prior image. Reuse its exact metadata only if a
        // live registry entry proves the same admitted host session and the
        // object's original pinned nominal namespace. Ordinary fresh calls
        // hit the active authority without searching the registry.
        if let (Some(active),Value::Obj(obj))=(&origin.wbc_fields,&value){
            if !active.owns(obj){
                if let Some(authority)=self.entries.values().filter(|entry|entry.origin.same_as(&origin))
                    .filter_map(|entry|entry.origin.wbc_fields.as_ref()).find(|authority|authority.owns(obj)){
                    origin.wbc_fields=Some(authority.clone());
                }
            }
        }
        let collection_mutable=self.collections.observe(&value,&origin,projection)?;
        let handle = issue(&LAST_TOKEN)?;
        self.entries.insert(handle, Entry { value, origin,collection_mutable,host_managed });
        Ok(handle)
    }

    pub(crate) fn register_child(&mut self,parent:WangValueHandle,value:Value,key:Option<&str>)->Result<WangValueHandle,WangStatus>{
        let entry=self.entries.get(&parent).ok_or(WangStatus::StaleHandle)?;
        let origin=entry.origin.clone();
        let host_managed=entry.host_managed;
        if let Some(raw)=value.erased_collection_inner(){
            return self.register_projected(raw.clone(),origin,Projection::OpaqueGuest,false);
        }
        let declared=if is_collection(&value){
            match (&entry.value,key,&origin.source_fields){
                (Value::Obj(obj),Some(key),Some(authority))=>authority.public_type(obj,key).ok().cloned(),
                _=>None,
            }
        }else{None};
        let projection=if let Some(ty)=declared.as_ref(){Projection::Source(ty)}
            else if host_managed{Projection::HostChild}else{Projection::OpaqueGuest};
        self.register_projected(value,origin,projection,host_managed)
    }
    pub(crate) fn plan_collection(&self,handle:WangValueHandle,ty:&wang_core::Type)->Result<CollectionPlan,WangStatus>{
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        // A read-only view may borrow an existing exact typed cell, but
        // cannot promote a conflicting or unknown contract.
        self.collections.plan_argument(&entry.value,ty,&entry.origin)
    }
    pub(crate) fn collection_mutable(&self,handle:WangValueHandle)->Result<bool,WangStatus>{
        self.entries.get(&handle).map(|entry|entry.collection_mutable).ok_or(WangStatus::StaleHandle)
    }
    pub(crate) fn commit_collections(&mut self,plans:Vec<CollectionPlan>)->Result<(),WangStatus>{self.collections.commit_plans(plans)}
    pub(crate) fn authorize_collection_mutation(&self,handle:WangValueHandle,route:Mutation,arg:&WangValue,item:&mut Value)->Result<(),WangStatus>{
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        self.collections.authorize_mutation(&entry.value,&entry.origin,entry.collection_mutable,route,arg,item)
    }
    pub(crate) fn get_index(&self,handle:WangValueHandle,index:usize)->Result<Value,WangStatus>{
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        let value=value_get_index(&entry.value,index)?;
        self.collections.authorize_read(&entry.value,None,&value)?;
        Ok(value)
    }
    pub(crate) fn clear_source_cache(&mut self){self.active_source=None;}
    pub fn get(&self, handle: WangValueHandle) -> Result<&Value, WangStatus> {
        self.entries.get(&handle).map(|entry| &entry.value).ok_or(WangStatus::StaleHandle)
    }

    pub fn get_mut(&mut self, handle: WangValueHandle) -> Result<&mut Value, WangStatus> {
        self.entries.get_mut(&handle).map(|entry| &mut entry.value).ok_or(WangStatus::StaleHandle)
    }

    pub(crate) fn origin(&self, handle: WangValueHandle) -> Result<&ValueOrigin, WangStatus> {
        self.entries.get(&handle).map(|entry| &entry.origin).ok_or(WangStatus::StaleHandle)
    }

    pub(crate) fn get_from(
        &self,
        handle: WangValueHandle,
        origin: &ValueOrigin,
    ) -> Result<&Value, WangStatus> {
        let entry = self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        if !entry.origin.same_as(origin) {
            return Err(WangStatus::Invalid);
        }
        Ok(&entry.value)
    }

    /// Drop the registered clone. Releasing twice is a stale-handle error.
    pub fn release(&mut self, handle: WangValueHandle) -> Result<(), WangStatus> {
        self.entries
            .remove(&handle)
            .ok_or(WangStatus::StaleHandle)?;
        Ok(())
    }

    pub(crate) fn authorize_key(&self,handle:WangValueHandle,key:&str)->Result<(),WangStatus>{
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        let Value::Obj(cell)=&entry.value else{return Ok(())};
        let hidden=hidden_fields(entry)?;
        let denied=match &hidden {
            HiddenFields::None=>false,
            HiddenFields::Source(names)=>names.iter().any(|name|name==key),
            HiddenFields::Wbc(slots)=>{
                let object=cell.try_borrow().map_err(|_|WangStatus::Invalid)?;
                slots.iter().any(|index|object.fields[*index as usize].0==key)
            }
        };
        if denied {return Err(WangStatus::Invalid);}
        Ok(())
    }

    pub(crate) fn get_key(&self,handle:WangValueHandle,key:&str)->Result<Value,WangStatus>{
        self.authorize_key(handle,key)?;
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        let value=value_get_key(&entry.value,key)?;
        self.collections.authorize_read(&entry.value,None,&value)?;
        if let Value::Obj(cell)=&entry.value{project_wbc_field(entry,cell,key,value)}else{Ok(value)}
    }

    pub(crate) fn accepts_wbc_result(&self,origin:&ValueOrigin,expected:wang_core::hybrid::abi::TypeHandle,value:&Value)->bool{
        origin.wbc_fields.as_ref().is_some_and(|authority|authority.accepts_ref(expected,value))
            ||self.entries.values().any(|entry|entry.origin.same_as(origin)&&entry.origin.wbc_fields.as_ref()
                .is_some_and(|authority|authority.accepts_ref(expected,value)))
    }

    pub fn len(&self, handle: WangValueHandle) -> Result<usize, WangStatus> {
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        if let Value::Obj(cell)=&entry.value{
            let hidden=hidden_fields(entry)?;
            let object=cell.try_borrow().map_err(|_|WangStatus::Invalid)?;
            return Ok(match &hidden{
                HiddenFields::None=>object.fields.len(),
                HiddenFields::Wbc(slots)=>object.fields.len()-slots.len(),
                HiddenFields::Source(_)=>object.fields.iter().enumerate().filter(|(i,(name,_))|!hidden.contains(*i,name)).count(),
            });
        }
        Ok(value_len(&entry.value))
    }

    pub(crate) fn next(&self,handle:WangValueHandle,cursor:usize)->Result<Option<(Value,Value)>,WangStatus>{
        let entry=self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        if let Value::Obj(cell)=&entry.value{
            let hidden=hidden_fields(entry)?;
            let object=cell.try_borrow().map_err(|_|WangStatus::Invalid)?;
            let field=match &hidden{
                HiddenFields::None=>object.fields.get(cursor),
                _=>object.fields.iter().enumerate().filter(|(i,(name,_))|!hidden.contains(*i,name))
                    .nth(cursor).map(|(_,field)|field),
            };
            return field.map(|(name,value)|Ok((Value::str(name.clone()),project_wbc_field(entry,cell,name,value.clone())?))).transpose();
        }
        let result=value_next(&entry.value,cursor);
        if let Some((key,item))=&result{self.collections.authorize_read(&entry.value,Some(key),item)?;}
        Ok(result)
    }

    pub fn live_count(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_wbc_key_without_pinned_authority_fails_closed() {
        let mut registry=ValueRegistry::default();
        for key in ["@wang.private-field/1:7:57:0:Vault","@wang.private-field/1:malformed"] {
            let handle=registry.register(Value::obj(Obj{
                key:key.into(),name:"Vault".into(),fields:vec![("secret".into(),Value::Bool(true))],
            })).unwrap();
            assert!(matches!(registry.len(handle),Err(WangStatus::Invalid)));
            assert!(matches!(registry.get_key(handle,"secret"),Err(WangStatus::Invalid)));
            assert!(matches!(registry.authorize_key(handle,"secret"),Err(WangStatus::Invalid)));
            assert!(matches!(registry.next(handle,0),Err(WangStatus::Invalid)));
        }
    }
    #[test]
    fn value_tokens_never_wrap_or_return_zero_at_exhaustion() {
        let last = AtomicU64::new(u64::MAX - 1);
        assert_eq!(issue(&last), Ok(u64::MAX));
        assert_eq!(issue(&last), Err(WangStatus::Unknown));
        assert_eq!(issue(&last), Err(WangStatus::Unknown));
        assert_eq!(last.load(Relaxed), u64::MAX);
    }
}

/// Number of elements / pairs / fields in a container.
pub fn value_len(value: &Value) -> usize {
    match value {
        Value::Array(v) => v.borrow().len(),
        Value::List(v) => v.borrow().len(),
        Value::Set(v) => v.borrow().len(),
        Value::Queue(v) => v.borrow().len(),
        Value::Map(v) => v.borrow().len(),
        Value::Obj(o) => o.borrow().fields.len(),
        Value::Json(_) => 1,
        _ => 0,
    }
}

/// Read an element by ordinal from a sequence (`Array`/`List`/`Set`/`Queue`).
pub fn value_get_index(value: &Value, index: usize) -> Result<Value, WangStatus> {
    match value {
        Value::Array(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::List(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::Set(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::Queue(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        _ => Err(WangStatus::Invalid),
    }
}

/// Write an element by ordinal into a sequence.
/// A Set replacement cannot duplicate another ordinal.
pub fn value_set_index(value: &mut Value, index: usize, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Array(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        Value::List(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        Value::Set(items) => {
            // Equality can follow shared nested values back to this set.
            // Check under a shared borrow, then mutate only after it ends.
            let duplicate = {
                let entries = items.borrow();
                if index >= entries.len() {
                    return Err(WangStatus::Invalid);
                }
                entries.iter().enumerate().any(|(position, existing)| {
                    position != index && values_equal(existing, &item)
                })
            };
            if duplicate {
                return Err(WangStatus::Invalid);
            }
            items.borrow_mut()[index] = item;
            Ok(())
        }
        Value::Queue(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        _ => Err(WangStatus::Invalid),
    }
}

/// Append to a sequence (`Array`/`List`/`Set`/`Queue`).
pub fn value_push(value: &mut Value, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Array(items) => items.borrow_mut().push(item),
        Value::List(items) => items.borrow_mut().push(item),
        Value::Set(items) => {
            let exists = items.borrow().iter().any(|existing| values_equal(existing, &item));
            if !exists {
                items.borrow_mut().push(item);
            }
        }
        Value::Queue(items) => items.borrow_mut().push_back(item),
        _ => return Err(WangStatus::Invalid),
    }
    Ok(())
}

/// Read a map pair by string key, or a class field by name.
pub fn value_get_key(value: &Value, key: &str) -> Result<Value, WangStatus> {
    match value {
        Value::Map(map) => map
            .borrow()
            .iter()
            .find(|(k, _)| values_equal(k, &Value::str(key)))
            .map(|(_, v)| v.clone())
            .ok_or(WangStatus::Invalid),
        Value::Obj(obj) => obj
            .borrow()
            .get(key)
            .cloned()
            .ok_or(WangStatus::Invalid),
        _ => Err(WangStatus::Invalid),
    }
}

/// Insert/replace a map pair or a class field.
pub fn value_set_key(value: &mut Value, key: &str, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Map(map) => {
            let mut map = map.borrow_mut();
            if let Some((_, slot)) = map.iter_mut().find(|(k, _)| values_equal(k, &Value::str(key)))
            {
                *slot = item;
            } else {
                map.push((Value::str(key), item));
            }
            Ok(())
        }
        Value::Obj(obj) => {
            let mut obj = obj.borrow_mut();
            if let Some(slot) = obj.fields.iter_mut().find(|(n, _)| n == key) {
                slot.1 = item;
            } else {
                obj.fields.push((key.to_string(), item));
            }
            Ok(())
        }
        _ => Err(WangStatus::Invalid),
    }
}

/// Iterate a container. Returns `(key, value)` for the entry at `cursor`:
/// sequences yield `(ordinal-as-string, element)`; maps/objs yield the stored
/// pair. Returns `None` past the end.
pub fn value_next(value: &Value, cursor: usize) -> Option<(Value, Value)> {
    match value {
        Value::Array(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::List(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Set(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Queue(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Map(map) => map
            .borrow()
            .get(cursor)
            .map(|(k, v)| (k.clone(), v.clone())),
        Value::Obj(obj) => obj
            .borrow()
            .fields
            .get(cursor)
            .map(|(n, v)| (Value::str(n.clone()), v.clone())),
        _ => None,
    }
}

/// Build a host-side class instance handle payload.
pub fn new_obj(class_name: &str) -> Value {
    Value::obj(Obj {
        key: String::new(),
        name: class_name.to_string(),
        fields: Vec::new(),
    })
}

