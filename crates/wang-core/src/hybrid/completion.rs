//! Exact one-shot terminal notification; no thread or task watcher per entry.
use super::*;
use std::collections::VecDeque;
use std::sync::Weak;
use std::time::{Duration,Instant};

#[derive(Debug)]
struct Entry { task:u64, _pin:Pin, terminal:Option<WbcTaskState>, delivered:bool }
#[derive(Debug,Default)]
struct State {
    closed:bool,
    last:Option<i64>,
    entries:HashMap<i64,Entry>,
    by_task:HashMap<u64,i64>,
    ready:VecDeque<i64>,
    outstanding:usize,
}
#[derive(Debug)]
pub(super) struct CompletionQueue {
    capacity:usize,
    state:Mutex<State>,
    wake:Condvar,
}
impl CompletionQueue {
    fn publish(&self,task:u64,terminal:WbcTaskState){
        debug_assert_ne!(terminal,WbcTaskState::Pending);
        let mut state=self.state.lock().unwrap();
        let Some(&slot)=state.by_task.get(&task)else{return;};
        let Some(entry)=state.entries.get_mut(&slot)else{return;};
        if entry.terminal.is_none(){entry.terminal=Some(terminal);state.ready.push_back(slot);self.wake.notify_one();}
    }
    fn next(&self,timeout:i32)->Result<Option<i64>,VmError>{
        let deadline=Instant::now().checked_add(Duration::from_millis(timeout as u64)).ok_or_else(||VmError::Native("E_TASK_COMPLETION_RANGE: invalid deadline".into()))?;
        let mut state=self.state.lock().unwrap();
        loop{
            if state.closed{return Err(VmError::Native("E_TASK_COMPLETION_OWNER: owner closed".into()));}
            if let Some(slot)=state.ready.pop_front(){
                let entry=state.entries.get_mut(&slot).expect("indexed completion entry");
                debug_assert!(!entry.delivered&&entry.terminal.is_some());
                entry.delivered=true;state.outstanding-=1;return Ok(Some(slot));
            }
            if state.outstanding==0{return Ok(None);}
            let remaining=deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero(){return Ok(None);}
            let (next,_)=self.wake.wait_timeout(state,remaining).unwrap();
            state=next;
        }
    }
}
#[derive(Debug)]
pub(in crate::hybrid) struct CompletionOwner{queue:Arc<CompletionQueue>}
impl CompletionOwner{
    pub(in crate::hybrid) fn new(capacity:i32)->Option<Self>{
        (1..=256).contains(&capacity).then(||Self{queue:Arc::new(CompletionQueue{
            capacity:capacity as usize,state:Mutex::new(State::default()),wake:Condvar::new()
        })})
    }
    pub(in crate::hybrid) fn track(&self,slot:i64,raw:Value,pin:Pin,provenance:&TaskListProvenance)->bool{
        let Ok(id)=wbc_task_id(raw)else{return false;};
        let mut table=wbc_task_table().lock().unwrap();
        let mut state=self.queue.state.lock().unwrap();
        if state.closed||slot<0||state.last.is_some_and(|last|slot<=last)||state.entries.len()>=self.queue.capacity||state.by_task.contains_key(&id){return false;}
        let Some(task)=table.get_mut(&id)else{return false;};
        if task.completion_claimed||!(task.resumable||task.deadline_at.is_some())||
            !task.task_list_provenance.as_ref().is_some_and(|p|Arc::ptr_eq(&p.root,&provenance.root)&&Arc::ptr_eq(&p.namespace,&provenance.namespace)){return false;}
        let terminal=(task.state!=WbcTaskState::Pending).then_some(task.state);
        task.completion_claimed=true;
        state.last=Some(slot);state.by_task.insert(id,slot);state.outstanding+=1;
        state.entries.insert(slot,Entry{task:id,_pin:pin,terminal,delivered:false});
        if terminal.is_some(){state.ready.push_back(slot);self.queue.wake.notify_one();}
        else{table.subscribe_completion(id,Arc::downgrade(&self.queue));}
        true
    }
    pub(in crate::hybrid) fn next(&self,timeout:i32)->Result<Option<i64>,VmError>{self.queue.next(timeout)}
    pub(in crate::hybrid) fn status(&self,slot:i64)->Option<WbcTaskState>{
        let state=self.queue.state.lock().unwrap();
        let entry=state.entries.get(&slot)?;
        entry.delivered.then_some(entry.terminal?).filter(|_|!state.closed)
    }
    pub(in crate::hybrid) fn ack(&self,slot:i64)->bool{
        let entry={
            let mut state=self.queue.state.lock().unwrap();
            if state.closed||!state.entries.get(&slot).is_some_and(|e|e.delivered&&e.terminal.is_some()){return false;}
            let entry=state.entries.remove(&slot).expect("indexed entry");
            state.by_task.remove(&entry.task);
            entry
        };
        drop(entry);true
    }
    pub(in crate::hybrid) fn close(&self)->bool{
        let mut state=self.queue.state.lock().unwrap();
        if state.closed||!state.entries.is_empty(){return false;}
        state.closed=true;self.queue.wake.notify_all();true
    }
}
impl Drop for CompletionOwner{
    fn drop(&mut self){
        let entries={
            let mut table=wbc_task_table().lock().unwrap();
            let mut state=self.queue.state.lock().unwrap();
            state.closed=true;
            for entry in state.entries.values(){table.unsubscribe_completion(entry.task,&self.queue);}
            state.ready.clear();state.by_task.clear();
            self.queue.wake.notify_all();
            std::mem::take(&mut state.entries)
        };
        // Pins can retire tasks; drop outside both locks.
        drop(entries);
    }
}
pub(super) fn publish(weak:Weak<CompletionQueue>,task:u64,state:WbcTaskState){
    if let Some(queue)=weak.upgrade(){queue.publish(task,state);}
}
