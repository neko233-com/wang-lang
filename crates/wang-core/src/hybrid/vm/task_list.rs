//! Compiler-owned lexical List<Task> cells. Numeric task IDs never become
//! generic HostSlot values; every stored entry carries its actual process Pin.
use super::*;
use std::cell::RefCell;
const CAP:usize=65536;
#[derive(Debug,Default)]
pub(super) struct Authority(Option<Arc<()>>);
impl Clone for Authority{fn clone(&self)->Self{Self::default()}}
#[derive(Debug)]
struct Entry{raw:u64,pin:Pin}
#[derive(Debug)]
pub struct WbcTaskList{
    authority:Arc<()>,
    provenance:Arc<super::super::bytecode::TaskListProvenance>,
    depth:usize,
    entries:RefCell<Vec<Entry>>,
    completion:Option<super::super::bytecode::completion::CompletionOwner>,
}
fn invalid()->VmError{VmError::Native("E_TASK_LIST_OWNER: invalid, foreign, expired or unverified Task list or task".into())}
fn range()->VmError{VmError::Native("E_TASK_LIST_RANGE: index outside Task list".into())}
fn capacity()->VmError{VmError::Native("E_TASK_LIST_CAPACITY: bounded Task list capacity exceeded".into())}
pub(super) fn is_builtin(id:u32)->bool{
    use super::super::bytecode::*;
    (BUILTIN_TASK_LIST_NEW..=BUILTIN_TASK_LIST_CLEAR).contains(&id)||(BUILTIN_TASK_COMPLETION_NEW..=BUILTIN_TASK_COMPLETION_CLOSE).contains(&id)
}
fn index(value:BcValue,len:usize)->Result<usize,VmError>{
    let BcValue::I32(i)=value else{return Err(range());};
    let i=usize::try_from(i).map_err(|_|range())?;
    (i<len).then_some(i).ok_or_else(range)
}
fn entry(value:BcValue,provenance:&super::super::bytecode::TaskListProvenance)->Result<Entry,VmError>{
    let BcValue::Ref(raw)=value else{return Err(invalid());};
    if (raw>>32)as u32!=resource::TASK||!super::super::bytecode::task_list_provenance_matches(value,provenance){return Err(invalid());}
    let pin=resource::borrow(value).ok_or_else(invalid)?;
    Ok(Entry{raw,pin})
}
fn handoff(entry:Entry)->BcValue{
    let raw=entry.raw;resource::handoff(Some(entry.pin));BcValue::Ref(raw)
}
impl HybridHost<'_>{
    pub(super) fn is_task_list(&self,value:BcValue)->bool{
        self.handles.task_list_seen&&matches!(value,BcValue::Ref(h) if matches!(self.handles.resolve(h),Some(HostValue::WbcTaskList(_))))
    }
    pub(super) fn task_list_provenance(&mut self)->Result<Arc<super::super::bytecode::TaskListProvenance>,VmError>{
        let ns=self.symbols.filter(|s|s.task_list_enabled||s.task_completion_enabled).ok_or_else(invalid)?.nominal_namespace.clone();
        let root=self.handles.task_root.get_or_insert_with(||Arc::new(())).clone();
        if let Some(p)=&self.handles.task_list_provenance{
            if Arc::ptr_eq(&p.root,&root)&&Arc::ptr_eq(&p.namespace,&ns){return Ok(p.clone());}
        }
        let p=Arc::new(super::super::bytecode::TaskListProvenance{root,namespace:ns});
        self.handles.task_list_provenance=Some(p.clone());Ok(p)
    }
    pub(super) fn task_list_resolve(&self,value:BcValue)->Result<Rc<WbcTaskList>,VmError>{
        let BcValue::Ref(handle)=value else{return Err(invalid());};
        let Some(HostValue::WbcTaskList(list))=self.handles.resolve(handle)else{return Err(invalid());};
        let Some(ns)=self.symbols.filter(|s|s.task_list_enabled||s.task_completion_enabled).map(|s|&s.nominal_namespace)else{return Err(invalid());};
        if !self.handles.task_list_authority.0.as_ref().is_some_and(|a|Arc::ptr_eq(&list.authority,a))||!self.handles.task_root.as_ref().is_some_and(|r|Arc::ptr_eq(&list.provenance.root,r))||!Arc::ptr_eq(&list.provenance.namespace,ns)||list.depth!=self.handles.owner_depth||!self.handles.owner_frames.last().is_some_and(|f|f.depth==list.depth&&(f.locals.contains(&handle)||f.temps.contains(&handle))){return Err(invalid());}
        Ok(list.clone())
    }
    pub(super) fn task_list_builtin(&mut self,id:u32,args:&[BcValue])->Result<BcValue,VmError>{
        use super::super::bytecode::*;
        if id==BUILTIN_TASK_LIST_NEW||id==BUILTIN_TASK_COMPLETION_NEW{
            let completion=if id==BUILTIN_TASK_COMPLETION_NEW{
                if super::super::bytecode::in_coroutine_worker()||!self.symbols.is_some_and(|s|s.task_completion_enabled){return Err(invalid());}
                let [BcValue::I32(cap)]=args else{return Err(invalid());};
                Some(super::super::bytecode::completion::CompletionOwner::new(*cap).ok_or_else(capacity)?)
            }else{
                if !args.is_empty()||!self.symbols.is_some_and(|s|s.task_list_enabled){return Err(invalid());}
                None
            };
            if self.handles.owner_depth==0{return Err(invalid());}
            let provenance=self.task_list_provenance()?;
            let cell=Rc::new(WbcTaskList{authority:self.handles.task_list_authority.0.get_or_insert_with(||Arc::new(())).clone(),provenance,depth:self.handles.owner_depth,entries:RefCell::new(Vec::new()),completion});
            return Ok(BcValue::Ref(self.handles.insert(HostValue::WbcTaskList(cell),TypeHandle(0))));
        }
        let list=self.task_list_resolve(*args.first().ok_or_else(invalid)?)?;
        if (BUILTIN_TASK_COMPLETION_TRACK..=BUILTIN_TASK_COMPLETION_CLOSE).contains(&id){
            use super::super::bytecode::WbcTaskState;
            if super::super::bytecode::in_coroutine_worker()||!self.symbols.is_some_and(|s|s.task_completion_enabled){return Err(invalid());}
            let owner=list.completion.as_ref().ok_or_else(invalid)?;
            return match (id,args){
                (BUILTIN_TASK_COMPLETION_TRACK,[_,BcValue::I64(slot),task])=>{
                    let Ok(value)=entry(*task,&list.provenance)else{return Ok(BcValue::I64(0));};
                    Ok(BcValue::I64(i64::from(owner.track(*slot,*task,value.pin,&list.provenance))))
                }
                (BUILTIN_TASK_COMPLETION_WAIT,[_,BcValue::I32(timeout)])=>{
                    if !(0..=60000).contains(timeout){return Err(range());}
                    Ok(BcValue::I64(owner.next(*timeout)?.unwrap_or(-1)))
                }
                (BUILTIN_TASK_COMPLETION_STATUS,[_,BcValue::I64(slot)])=>{
                    let status=owner.status(*slot).ok_or_else(invalid)?;
                    let tag=match status{WbcTaskState::Completed=>1,WbcTaskState::Cancelled=>2,WbcTaskState::Failed=>3,WbcTaskState::Pending=>return Err(invalid())};
                    Ok(BcValue::I64(tag<<32))
                }
                (BUILTIN_TASK_COMPLETION_ACK,[_,BcValue::I64(slot)])=>Ok(BcValue::I64(i64::from(owner.ack(*slot)))),
                (BUILTIN_TASK_COMPLETION_CLOSE,[_])=>Ok(BcValue::I64(i64::from(owner.close()))),
                _=>Err(invalid()),
            };
        }
        if list.completion.is_some()||!self.symbols.is_some_and(|s|s.task_list_enabled){return Err(invalid());}

        match (id,args){
            (BUILTIN_TASK_LIST_LEN,[_])=>Ok(BcValue::I32(list.entries.try_borrow().map_err(|_|invalid())?.len() as i32)),
            (BUILTIN_TASK_LIST_PUSH,[_,value])=>{
                let mut entries=list.entries.try_borrow_mut().map_err(|_|invalid())?;
                if entries.len()>=CAP{return Err(capacity());}
                let value=entry(*value,&list.provenance)?;
                entries.try_reserve(1).map_err(|_|capacity())?;entries.push(value);Ok(BcValue::I64(0))
            }
            (BUILTIN_TASK_LIST_GET,[_,i])=>{
                let entries=list.entries.try_borrow().map_err(|_|invalid())?;
                let value=&entries[index(*i,entries.len())?];
                Ok(handoff(Entry{raw:value.raw,pin:value.pin.clone()}))
            }
            (BUILTIN_TASK_LIST_SET,[_,i,value])=>{
                let old={let mut entries=list.entries.try_borrow_mut().map_err(|_|invalid())?;let i=index(*i,entries.len())?;let value=entry(*value,&list.provenance)?;std::mem::replace(&mut entries[i],value)};
                drop(old);Ok(BcValue::I64(0))
            }
            (BUILTIN_TASK_LIST_POP,[_])=>{
                let value=list.entries.try_borrow_mut().map_err(|_|invalid())?.pop().ok_or_else(range)?;Ok(handoff(value))
            }
            (BUILTIN_TASK_LIST_REMOVE,[_,i])=>{
                let value={let mut entries=list.entries.try_borrow_mut().map_err(|_|invalid())?;let i=index(*i,entries.len())?;entries.remove(i)};Ok(handoff(value))
            }
            (BUILTIN_TASK_LIST_CLEAR,[_])=>{
                let values=std::mem::take(&mut *list.entries.try_borrow_mut().map_err(|_|invalid())?);drop(values);Ok(BcValue::I64(0))
            }
            _=>Err(invalid()),
        }
    }
}
