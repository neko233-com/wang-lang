//! Worker-local owned object continuation. Nothing in this table is Send.
use super::*;
use crate::hybrid::bytecode::{AffineFrameKey,WbcResumeFrame,WbcSuspend};
use std::cell::RefCell;

pub(super) struct LocalFrame {
    pub(super) handles:HostHandleTable,
    pub(super) suspend:WbcSuspend,
    pub(super) random:GameRandom,
    #[cfg(test)]
    identities:Vec<usize>,
}
thread_local!{
    static FRAMES:RefCell<HashMap<AffineFrameKey,LocalFrame>>=RefCell::new(HashMap::new());
}
#[cfg(test)]
static LIVE:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static DROPS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
pub(super) fn observations()->(usize,usize,usize){
    (LIVE.load(std::sync::atomic::Ordering::Relaxed),DROPS.load(std::sync::atomic::Ordering::Relaxed),PARKS.load(std::sync::atomic::Ordering::Relaxed))
}
#[cfg(test)]
static PARKS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
struct Graph<'h,'a>{
    host:&'h HybridHost<'a>,
    objects:HashSet<usize>,
    active:HashSet<usize>,
    bytes:HashSet<usize>,
    text:HashSet<usize>,
    byte_total:usize,
    text_total:usize,
    memory:usize,
    over_budget:bool,
    forbidden:Option<usize>,
}
impl<'h,'a> Graph<'h,'a>{
    fn new(host:&'h HybridHost<'a>,forbidden:Option<usize>)->Self{
        Self{host,objects:HashSet::new(),active:HashSet::new(),bytes:HashSet::new(),text:HashSet::new(),byte_total:0,text_total:0,memory:0,over_budget:false,forbidden}
    }
    fn charge(&mut self, amount:usize)->bool {
        let Some(next)=self.memory.checked_add(amount)else{self.over_budget=true;return false;};
        if next>crate::hybrid::bytecode::FRAME_MEMORY_LIMIT{self.over_budget=true;return false;}
        self.memory=next;true
    }
    fn value(&mut self,value:&HostValue,depth:usize)->bool{
        if depth>16{return false;}
        match value{
            HostValue::Void|HostValue::Bool(_)|HostValue::Int(_)|HostValue::UInt(_)|HostValue::Float(_)|HostValue::WideTaskOutcome(_)|HostValue::CancellationToken(_)|HostValue::Arc(_)=>true,
            HostValue::Str(text)=>{
                let key=Rc::as_ptr(text) as *const () as usize;
                if self.text.insert(key){self.text_total=self.text_total.saturating_add(text.len());if !self.charge(text.len().saturating_add(64)){return false;}}
                if self.text_total>1_048_576{self.over_budget=true;return false;}true
            }
            HostValue::Bytes(cell)=>{
                let key=Rc::as_ptr(cell) as usize;
                let Ok(bytes)=cell.try_borrow()else{return false;};
                if bytes.capacity()>1_048_576{self.over_budget=true;return false;}
                if self.bytes.insert(key){self.byte_total=self.byte_total.saturating_add(bytes.capacity());if !self.charge(bytes.capacity().saturating_add(96)){return false;}}
                if self.byte_total>8*1_048_576{self.over_budget=true;return false;}true
            }
            HostValue::Obj(cell)=>{
                let key=Rc::as_ptr(cell) as usize;
                if self.forbidden==Some(key)||self.active.contains(&key)||cell.lease.is_some(){return false;}
                if !self.host.handles.affine_objects.get(&key).and_then(|weak|weak.upgrade()).is_some_and(|local|Rc::ptr_eq(&local,cell)){return false;}
                let Some(symbols)=self.host.symbols else{return false;};
                let Some((namespace,ty))=&cell.wbc_nominal else{return false;};
                if !Arc::ptr_eq(namespace,&symbols.nominal_namespace){return false;}
                let Some(def)=symbols.type_def(TypeHandle(*ty)).filter(|d|d.kind==TypeKind::Class)else{return false;};
                if self.objects.contains(&key){return true;}
                let Ok(obj)=cell.try_borrow()else{return false;};
                if obj.key!=def.name||obj.fields.len()!=def.fields.len()||!obj.fields.iter().zip(&def.fields).all(|((name,_),field)|name==&field.name){return false;}
                self.objects.insert(key);
                // Count unique owned allocations and conservative container/index overhead.
                let weight=std::mem::size_of::<crate::value::ObjectCell>().saturating_add(128)
                    .saturating_add(obj.key.capacity()).saturating_add(obj.name.capacity())
                    .saturating_add(obj.fields.capacity().saturating_mul(std::mem::size_of::<(String,HostValue)>()));
                if !self.charge(weight)||!obj.fields.iter().all(|(name,_)|self.charge(name.capacity())){return false;}
                self.active.insert(key);
                let valid=obj.fields.iter().all(|(_,value)|self.value(value,depth+1));
                self.active.remove(&key);
                valid
            }
            _=>false,
        }
    }
}
pub(super) fn can_set_object(host:&HybridHost<'_>,target:&Rc<crate::value::ObjectCell>,value:&HostValue)->bool{
    // An exact local class can never acquire an object containing itself.
    let mut graph=Graph::new(host,Some(Rc::as_ptr(target) as usize));
    graph.value(value,0)
}
fn roots(host:&HybridHost<'_>,regs:&[BcValue])->Option<HashSet<u64>>{
    let mut keep=HashSet::new();
    for &value in regs{
        if let BcValue::Ref(handle)=value{
            if handle==0||host.is_wbc_method_ref(handle){continue;}
            if wbc_process_handle(handle){resource::borrow(value)?;continue;}
            let slot=host.handles.slot(handle)?;
            if slot.pinned{return None;}
            keep.insert(handle);
        }
    }
    for frame in &host.handles.owner_frames{
        for &handle in frame.locals.iter().chain(&frame.temps){keep.insert(handle);}
    }
    Some(keep)
}
pub(super) fn measure(host:&HybridHost<'_>,regs:&[BcValue])->Result<Option<usize>,VmError>{
    if crate::hybrid::bytecode::coroutine_worker_id().is_none()||host.handles.owner_depth!=1||host.symbols.is_none(){return Ok(None);}
    let Some(keep)=roots(host,regs)else{return Ok(None);};
    if !keep.iter().any(|&h|matches!(host.handles.resolve(h),Some(HostValue::Obj(_)))){return Ok(None);}
    let mut graph=Graph::new(host,None);
    let table=&host.handles;
    // Even vacant slots and allocator-reserved index buckets remain on the owner.
    let backing=std::mem::size_of::<HostHandleTable>().saturating_add(4096)
        .saturating_add(table.slots.capacity().saturating_mul(std::mem::size_of::<HostSlot>()))
        .saturating_add(table.free.capacity().saturating_mul(4))
        .saturating_add(table.affine_objects.capacity().saturating_mul(64))
        .saturating_add(table.strings.capacity().saturating_mul(96))
        .saturating_add(table.delegates.capacity().saturating_mul(96))
        .saturating_add(table.owner_frames.capacity().saturating_mul(std::mem::size_of::<OwnerFrame>()))
        .saturating_add(regs.len().saturating_mul(64));
    let valid=graph.charge(backing)
        &&table.strings.keys().all(|key|graph.charge(key.capacity()))
        &&table.owner_frames.iter().all(|f|graph.charge(f.locals.capacity().saturating_add(f.temps.capacity()).saturating_mul(32)))
        &&keep.iter().all(|&h|host.handles.resolve(h).is_some_and(|value|graph.value(value,0)));
    if graph.over_budget{return Err(crate::hybrid::bytecode::frame_admission_error());}
    Ok(valid.then_some(graph.memory))
}
pub(super) fn can_park(host:&HybridHost<'_>,regs:&[BcValue])->bool{
    measure(host,regs).ok().flatten().is_some()
}
pub(super) fn park(host:&mut HybridHost<'_>,suspend:WbcSuspend)->Option<WbcResumeFrame>{
    if !can_park(host,&suspend.regs){return None;}
    let key=crate::hybrid::bytecode::next_affine_key()?;
    let keep=roots(host,&suspend.regs)?;
    let namespace=host.symbols?.nominal_namespace.clone();
    // Dead ordinary slots are not retained by a parked frame. Class-field
    // edges keep their own exact local Rc children, even without a slot.
    let stale=host.handles.slots.iter().enumerate().filter_map(|(index,slot)|{
        let handle=pack_handle(index as u32,slot.generation);
        (slot.occupied&&!keep.contains(&handle)).then_some(handle)
    }).collect::<Vec<_>>();
    for handle in stale{host.handles.remove(handle);}
    host.handles.affine_objects.retain(|_,weak|weak.strong_count()!=0);
    host.handles.owner_depth=0;
    let target=suspend.target;let pc=suspend.pc;let random=host.random;
    #[cfg(test)]
    let identities=host.handles.affine_objects.keys().copied().collect();
    let frame=LocalFrame{handles:std::mem::take(host.handles),suspend,random,#[cfg(test)]identities};
    FRAMES.with(|frames|{let mut frames=frames.borrow_mut();assert!(!frames.contains_key(&key));frames.insert(key,frame);});
    #[cfg(test)]
    {
        LIVE.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        PARKS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        assert!(take(AffineFrameKey{worker:(key.worker+1)%4,..key}).is_none());
        assert!(take(AffineFrameKey{epoch:key.epoch.wrapping_add(1),..key}).is_none());
    }
    Some(WbcResumeFrame{charge:None,affine:Some(key),pins:vec![],pc,target,random,nominal_namespace:Some(namespace),regs:vec![],shared:vec![],owners:vec![]})
}
pub(super) fn take(key:AffineFrameKey)->Option<LocalFrame>{
    if !crate::hybrid::bytecode::matches_affine_key(key){return None;}
    let result=FRAMES.with(|frames|frames.borrow_mut().remove(&key));
    #[cfg(test)]
    if let Some(frame)=&result{
        LIVE.fetch_sub(1,std::sync::atomic::Ordering::Relaxed);
        for &identity in &frame.identities{
            assert!(frame.handles.affine_objects.get(&identity).and_then(|w|w.upgrade()).is_some_and(|cell|Rc::as_ptr(&cell) as usize==identity),"local object allocation changed while parked");
        }
    }
    result
}
pub(super) fn discard(key:AffineFrameKey){
    let frame=take(key);
    #[cfg(test)]
    if frame.is_some(){DROPS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);}
    #[cfg(test)]
    let weak=frame.as_ref().map(|f|f.handles.affine_objects.values().cloned().collect::<Vec<_>>()).unwrap_or_default();
    // Drop pins and the Rc graph outside the TLS RefCell borrow.
    drop(frame);
    #[cfg(test)]
    assert!(weak.iter().all(|w|w.upgrade().is_none()),"cancelled local Rc graph retained after exact owner cleanup");
}
