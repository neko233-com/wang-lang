//! Process-wide WBC coroutine executor. Only checked resumable frames use
//! this pool; ordinary blocking Task.Launch remains a separate adapter.
use super::*;
use std::collections::{BTreeSet, VecDeque};
use std::ops::{Deref, DerefMut};
use std::time::Instant;

#[cfg(any(unix,windows))]
#[path="readiness.rs"]
mod readiness;
#[cfg(any(unix,windows))]
pub(super) fn register_socket(id:u64,socket:std::net::TcpStream,lease:Arc<crate::net::SocketWait>,interest:i32)->bool{readiness::register(id,socket,lease,interest)}
#[cfg(any(unix,windows))]
pub(super) fn retire_socket(id:u64){readiness::retire(id);}
#[cfg(any(unix,windows))]
pub(super) fn remove_socket_now(id:u64){readiness::remove_now(id);}
const WORKERS: usize = 4;
type Job = Box<dyn FnOnce() + Send>;
struct Queue { jobs: VecDeque<Job>, affine:[VecDeque<Job>;WORKERS], closed: bool }
struct Pool { queue: Mutex<Queue>, wake: Condvar }

fn pool() -> Option<&'static Arc<Pool>> {
    static POOL: OnceLock<Option<Arc<Pool>>> = OnceLock::new();
    POOL.get_or_init(|| {
        let pool = Arc::new(Pool { queue: Mutex::new(Queue { jobs: VecDeque::new(), affine:std::array::from_fn(|_|VecDeque::new()), closed: false }), wake: Condvar::new() });
        for index in 0..WORKERS {
            let worker = pool.clone();
            if std::thread::Builder::new().name(format!("wang-wbc-coroutine-{index}")).spawn(move || {
                WORKER.with(|slot|slot.set(Some(index)));
                let mut prefer_affine=true;
                loop{
                    let job = {
                        let mut q = worker.queue.lock().expect("WBC coroutine queue poisoned");
                        while q.jobs.is_empty()&&q.affine[index].is_empty()&&!q.closed {
                            q = worker.wake.wait(q).expect("WBC coroutine queue poisoned");
                        }
                        if q.closed{return;}
                        let chosen=if prefer_affine{q.affine[index].pop_front().or_else(||q.jobs.pop_front())}
                                   else{q.jobs.pop_front().or_else(||q.affine[index].pop_front())};
                        prefer_affine=!prefer_affine;
                        chosen.expect("nonempty coroutine queue")
                    };
                    job();
                }
            }).is_err() {
                pool.queue.lock().unwrap().closed = true;
                pool.wake.notify_all();
                return None;
            }
        }
        Some(pool)
    }).as_ref()
}
pub(super) fn submit(job: Job) -> bool {
    let Some(pool) = pool() else { return false };
    let mut q = pool.queue.lock().expect("WBC coroutine queue poisoned");
    // Never block a worker submitting a child. Admissions are separately
    // bounded by MAX_RESUMABLE_TASKS, including parked/running jobs.
    if q.closed || q.jobs.len() >= crate::ir::MAX_RESUMABLE_TASKS { return false; }
    q.jobs.push_back(job);
    pool.wake.notify_one();
    true
}

// An affine frame already occupies a live resumable admission. Reserve
// its one exact owner-ready slot separately from initial/migrating work.
fn submit_affine(owner:usize,job:Job){
    let pool=pool().expect("affine owner pool is live");
    let mut q=pool.queue.lock().unwrap();
    assert!(!q.closed&&owner<WORKERS&&q.affine.iter().map(VecDeque::len).sum::<usize>()<crate::ir::MAX_RESUMABLE_TASKS,"affine ready ownership invariant");
    q.affine[owner].push_back(job);
    pool.wake.notify_all();
}
thread_local!{
    static WORKER:Cell<Option<usize>>=const{Cell::new(None)};
    static EPOCH:Cell<u64>=const{Cell::new(0)};
}
pub(super) fn worker_id()->Option<usize>{WORKER.with(|slot|slot.get())}
pub(super) fn next_affine_key()->Option<AffineFrameKey>{
    let worker=worker_id()?;let task=wbc_current_task_id()?;
    let epoch=EPOCH.with(|slot|{let next=slot.get().checked_add(1)?;slot.set(next);Some(next)})?;
    Some(AffineFrameKey{worker,task,epoch})
}
pub(super) fn matches_affine_key(key:AffineFrameKey)->bool{worker_id()==Some(key.worker)&&wbc_current_task_id()==Some(key.task)}

#[derive(Default)]
pub(super) struct WbcTaskTable {
    tasks: HashMap<u64, WbcTask>,
    resumables: usize,
    pending: usize,
    lazy: BTreeSet<u64>,
    timers: BTreeSet<(Instant, u64)>,
    token_timers: BTreeSet<(Instant, u64)>,
    children: HashMap<u64, BTreeSet<u64>>,
    tokens: HashMap<u64, BTreeSet<u64>>,
    waiters: HashMap<u64, BTreeSet<u64>>,
    waiting: HashMap<u64, u64>,
    ready: VecDeque<u64>,
    ready_set: BTreeSet<u64>,
    completion_watchers:HashMap<u64,std::sync::Weak<completion::CompletionQueue>>,
    test_unobserved: Option<BTreeSet<u64>>,
}
impl Deref for WbcTaskTable {
    type Target = HashMap<u64, WbcTask>;
    fn deref(&self) -> &Self::Target { &self.tasks }
}
impl DerefMut for WbcTaskTable {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.tasks }
}
fn remove_edge(map: &mut HashMap<u64, BTreeSet<u64>>, key: u64, value: u64) {
    if let Some(set) = map.get_mut(&key) {
        set.remove(&value);
        if set.is_empty() { map.remove(&key); }
    }
}
impl WbcTaskTable {
    pub(super) fn begin_test_tasks(&mut self) { self.test_unobserved = Some(BTreeSet::new()); }
    pub(super) fn finish_test_tasks(&mut self) -> usize { self.test_unobserved.take().map_or(0, |ids| ids.len()) }
    pub(super) fn test_failed_root(&mut self, id: u64) {
        if let Some(ids) = &mut self.test_unobserved { ids.insert(id); }
    }
    pub(super) fn test_observe(&mut self, id: u64) {
        if let Some(ids) = &mut self.test_unobserved { ids.remove(&id); }
    }
    pub(super) fn insert(&mut self, id: u64, task: WbcTask) {
        debug_assert!(!self.tasks.contains_key(&id));
        self.pending += 1;
        if task.resumable { self.resumables += 1; }
        if !task.started && !task.spawned && task.deadline_at.is_none() && !task.body_done { self.lazy.insert(id); }
        if let Some(parent) = task.parent { self.children.entry(parent).or_default().insert(id); }
        if let Some(raw) = task.token {
            let token = raw & 0xffff_ffff;
            self.tokens.entry(token).or_default().insert(id);
            if let Some(deadline) = wbc_cancel_table().lock().unwrap().get(&token).and_then(|c| c.deadline_at()) {
                self.token_timers.insert((deadline, token));
            }
        }
        if let Some(deadline) = task.deadline_at { self.timers.insert((deadline, id)); }
        self.tasks.insert(id, task);
        signal();
    }
    pub(super) fn subscribe_completion(&mut self,id:u64,queue:std::sync::Weak<completion::CompletionQueue>){
        debug_assert!(!self.completion_watchers.contains_key(&id));self.completion_watchers.insert(id,queue);
    }
    pub(super) fn unsubscribe_completion(&mut self,id:u64,owner:&Arc<completion::CompletionQueue>){
        if self.completion_watchers.get(&id).is_some_and(|weak|weak.ptr_eq(&Arc::downgrade(owner))){self.completion_watchers.remove(&id);}
    }
    pub(super) fn publish_completion(&mut self,id:u64,state:WbcTaskState){
        if let Some(queue)=self.completion_watchers.remove(&id){completion::publish(queue,id,state);}
    }
    pub(super) fn pending(&self)->usize { self.pending }
    pub(super) fn lazy_ids(&self)->Vec<u64>{self.lazy.iter().copied().collect()}
    pub(super) fn mark_started(&mut self,id:u64){self.lazy.remove(&id);}
    pub(super) fn capacity(&self) -> bool { self.resumables < crate::ir::MAX_RESUMABLE_TASKS }
    pub(super) fn timer_capacity(&self) -> Result<(), crate::ir::DeadlineFailure> {
        let limit = crate::ir::active_timer_capacity()?;
        if self.timers.len() >= limit { Err(crate::ir::DeadlineFailure::Capacity) } else { Ok(()) }
    }
    fn enqueue(&mut self, id: u64) {
        if self.ready_set.insert(id) { self.ready.push_back(id); }
    }
    pub(super) fn park(&mut self, id: u64, frame: WbcResumeFrame) {
        let target = frame.target;
        let channel_ready=frame.channel_wait.as_ref().map(|lease|lease.ready());
        if let Some(task) = self.tasks.get_mut(&id) {
            if task.body_done { return; }
            task.suspended = Some(frame);
            task.resuming = false;
            self.waiting.insert(id,target);
            self.waiters.entry(target).or_default().insert(id);
            if channel_ready.unwrap_or_else(||self.tasks.get(&target).is_none_or(|t| t.state != WbcTaskState::Pending))
                || wbc_cancelled_locked(self, id) { self.enqueue(id); }
            signal();
        }
    }
    pub(super) fn channel_ready(&mut self,lease:&Arc<crate::hybrid::channel_wait::ChannelWaitLease>){
        let id=lease.id();
        let exact=self.waiting.get(&id)==Some(&lease.target())&&self.tasks.get(&id).and_then(|t|t.suspended.as_ref()).and_then(|f|f.channel_wait.as_ref()).is_some_and(|current|Arc::ptr_eq(current,lease));
        if exact&&lease.ready(){self.enqueue(id);signal();}
    }
    pub(super) fn unpark(&mut self, id: u64) {
        if let Some(lease)=self.tasks.get(&id).and_then(|t|t.suspended.as_ref()).and_then(|f|f.channel_wait.as_ref()){lease.unregister();}
        if let Some(target) = self.waiting.remove(&id) { remove_edge(&mut self.waiters,target,id); }
        // Stale FIFO entries are consumed and ignored by the event service.
    }
    pub(super) fn terminal(&mut self, id: u64) {
        let Some(task) = self.tasks.get(&id) else { return };
        let (resumable, deadline, token, parent) = (task.resumable, task.deadline_at, task.token, task.parent);
        self.pending -= 1;
        self.lazy.remove(&id);
        if resumable { self.resumables -= 1; }
        if let Some(deadline) = deadline { self.timers.remove(&(deadline,id)); }
        if let Some(raw) = token {
            let token = raw & 0xffff_ffff;
            remove_edge(&mut self.tokens,token,id);
            if !self.tokens.contains_key(&token) {
                if let Some(deadline) = wbc_cancel_table().lock().unwrap().get(&token).and_then(|c| c.deadline_at()) {
                    self.token_timers.remove(&(deadline,token));
                }
            }
        }
        if let Some(parent) = parent { remove_edge(&mut self.children,parent,id); }
        self.unpark(id);
        if let Some(waiters) = self.waiters.remove(&id) {
            for waiter in waiters { self.enqueue(waiter); }
        }
        signal();
    }
    /// Cancellation walks only the exact parent subtree, never the registry.
    pub(super) fn cancel_tree(&mut self, root: u64) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if self.waiting.contains_key(&id) || self.tasks.get(&id).is_some_and(|t| t.deadline_at.is_some() && !t.body_done) {
                self.enqueue(id);
            }
            if let Some(children) = self.children.get(&id) {
                stack.extend(children.iter().rev().copied());
            }
        }
        signal();
    }
    pub(super) fn cancel_token(&mut self, token: u64) {
        let affected = self.tokens.get(&token).cloned().unwrap_or_default();
        for id in affected { self.cancel_tree(id); }
    }
    fn due(&mut self) {
        let now = Instant::now();
        while let Some(&(deadline, id)) = self.timers.first() {
            if deadline > now { break; }
            self.timers.pop_first();
            self.enqueue(id);
        }
        while let Some(&(deadline, token)) = self.token_timers.first() {
            if deadline > now { break; }
            self.token_timers.pop_first();
            self.cancel_token(token);
        }
    }
    fn next_deadline(&self) -> Option<Instant> {
        self.timers.first().map(|p| p.0).into_iter().chain(self.token_timers.first().map(|p| p.0)).min()
    }
}

// Separate notification epoch closes the wake-before-wait race even for
// recursive resource retirement hooks unable to lock the task table.
fn event() -> &'static (Mutex<u64>, Condvar) {
    static EVENT: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();
    EVENT.get_or_init(|| (Mutex::new(0), Condvar::new()))
}
pub(super) fn signal() {
    let (epoch, wake) = event();
    let mut epoch = epoch.lock().unwrap();
    *epoch = epoch.wrapping_add(1);
    wake.notify_one();
    drop(epoch);
    #[cfg(any(unix,windows))]
    readiness::wake();
}
pub(super) fn ensure_service() -> bool {
    static SERVICE: OnceLock<bool> = OnceLock::new();
    *SERVICE.get_or_init(|| {
        #[cfg(any(unix,windows))]
        readiness::prepare();
        std::thread::Builder::new().name("wang-wbc-events".into()).spawn(service).is_ok()
    })
}
fn service() {
    let (epoch, wake) = event();
    loop {
        let observed = *epoch.lock().unwrap();
        let (jobs, deadline) = {
            let mut table = wbc_task_table().lock().expect("task table poisoned");
            let retired = std::mem::take(&mut *RETIRING.lock().unwrap());
            for id in retired { retire_task(&mut table,id); }
            table.due();
            let mut jobs = Vec::new();
            while let Some(id) = table.ready.pop_front() {
                table.ready_set.remove(&id);
                if table.get(&id).is_none_or(|t| t.body_done || t.state != WbcTaskState::Pending) { continue; }
                if table.get(&id).is_some_and(|t| t.deadline_at.is_some()) {
                    refresh_wbc_deadline(&mut table,id);
                    continue;
                }
                if !table.waiting.contains_key(&id) { continue; }
                let cancelled=wbc_cancelled_locked(&table,id);
                let affine=table.get(&id).and_then(|t|t.suspended.as_ref()).and_then(|f|f.affine);
                if cancelled&&affine.is_none() {
                    table.unpark(id);
                    if let Some(task) = table.get_mut(&id) {
                        task.suspended = None;
                        task.body_done = true;
                        task.body_cancelled_before_run = true;
                    }
                    finalize_wbc_tasks(&mut table,id);
                    continue;
                }
                let target = table.waiting[&id];
                let channel_ready=table.get(&id).and_then(|t|t.suspended.as_ref()).and_then(|f|f.channel_wait.as_ref()).map(|lease|lease.ready());
                if !cancelled&&!channel_ready.unwrap_or_else(||table.get(&target).is_none_or(|t|t.state!=WbcTaskState::Pending)){continue;}
                table.unpark(id);
                let entry = table.get_mut(&id).and_then(|t| {
                    t.resuming = true;
                    Some((t.suspended.take()?, t.resumer.clone()?))
                });
                if let Some((frame,resumer)) = entry {
                    if !cancelled && table.get(&target).is_some_and(|t| t.state == WbcTaskState::Failed) {
                        table.test_observe(target);
                    }
                    jobs.push((id,frame,resumer));
                }
                else { store_wbc_task_body(&mut table,id,Err(VmError::Native("missing WBC continuation".into()))); }
            }
            wbc_task_condvar().notify_all();
            (jobs, table.next_deadline())
        };
        for (id,frame,resumer) in jobs {
            let affine=frame.affine;
            let job=Box::new(move || execute(id,true,affine,||resumer(frame)));
            if let Some(key)=affine{submit_affine(key.worker,job);}
            else if !submit(job) {
                let mut table = wbc_task_table().lock().unwrap();
                store_wbc_task_body(&mut table,id,Err(VmError::Native("WBC coroutine ready queue unavailable".into())));
                wbc_task_condvar().notify_all();
            }
        }
        let guard = epoch.lock().unwrap();
        #[cfg(any(unix,windows))]
        {
            let timeout=if *guard!=observed{Some(std::time::Duration::ZERO)}else{deadline.map(|d|d.saturating_duration_since(Instant::now()))};
            drop(guard);
            if let Some(events)=readiness::wait(timeout){
                for (id,status) in events{complete_socket_readiness(id,status);}
                continue;
            }
        }
        #[cfg(any(unix,windows))]
        let guard = epoch.lock().unwrap();
        if *guard != observed { continue; }
        if let Some(deadline) = deadline {
            let _wait = wake.wait_timeout(guard,deadline.saturating_duration_since(Instant::now())).unwrap();
        } else {
            let _wait = wake.wait(guard).unwrap();
        }
    }
}
#[cfg(test)]
static ACTIVE_WORKERS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
static PEAK_WORKERS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
fn worker_ids()->&'static Mutex<std::collections::HashSet<std::thread::ThreadId>>{
    static IDS:OnceLock<Mutex<std::collections::HashSet<std::thread::ThreadId>>>=OnceLock::new();
    IDS.get_or_init(||Mutex::new(Default::default()))
}
thread_local! { static FUEL: Cell<Option<usize>> = const { Cell::new(None) }; }
pub(super) fn active() -> bool { FUEL.with(|f| f.get().is_some()) }
const STEP_FUEL: usize = 1_000_000;
fn permitted_builtin(id:u32)->bool {
    (is_suspendable_await(id)&&id!=BUILTIN_TASK_AWAIT_REF) || matches!(id,
        BUILTIN_MATH_ABS..=BUILTIN_MATH_PI | BUILTIN_FLOAT64_TO_BITS..=BUILTIN_FLOAT32_FROM_BITS
        | BUILTIN_ASSERT_BOOL..=BUILTIN_ASSERT_NE_REF | BUILTIN_PANIC
        | BUILTIN_I32_TO_STRING | BUILTIN_I64_TO_STRING | BUILTIN_CHANNEL_RECEIVE_I64
        | BUILTIN_TIME_NOW_MS | BUILTIN_TIME_NOW_US | BUILTIN_THREAD_ID
        | BUILTIN_IO_PRINT | BUILTIN_IO_PRINTLN | BUILTIN_IO_EPRINTLN
        | BUILTIN_TASK_AFTER_MS | BUILTIN_TASK_COOPERATIVE_AFTER_MS | BUILTIN_TASK_DEADLINE_FAILURE_CODE | BUILTIN_TASK_CANCEL..=BUILTIN_TASK_IS_FAILED
        | BUILTIN_CANCEL_TOKEN..=BUILTIN_CANCEL_THROW_IF_CANCELLED | BUILTIN_CANCEL_WITH_TIMEOUT
        | BUILTIN_CHANNEL_CREATE..=BUILTIN_CHANNEL_TRY_SEND_BOOL
        | BUILTIN_CHANNEL_CAPACITY | BUILTIN_CHANNEL_CLOSED | BUILTIN_CHANNEL_LENGTH | BUILTIN_CHANNEL_CLOSE
        | BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64 | BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_U64 | BUILTIN_CHANNEL_TRY_RECEIVE_ANY
        | BUILTIN_CHANNEL_SEND_U32..=BUILTIN_CHANNEL_TRY_SEND_U64
        | BUILTIN_TASK_WIDE_TAG..=BUILTIN_TASK_WIDE_READ_F64
        | BUILTIN_OWNER_BIND..=BUILTIN_OWNER_END_TEMPS | BUILTIN_SCALAR_SUM_BIND..=BUILTIN_SCALAR_SUM_END_TEMPS | BUILTIN_RC_OPTION_PARAM_BIND | BUILTIN_OWNER_DEMOTE_TEMP
        | BUILTIN_OWNERSHIP_REF..=BUILTIN_OWNERSHIP_F64
        | BUILTIN_REF_EQUALS | BUILTIN_STRING_COMPARE | BUILTIN_STRING_EQUALS | BUILTIN_STRING_LEN
        | BUILTIN_TASK_LIST_NEW..=BUILTIN_TASK_LIST_CLEAR
        | BUILTIN_NET_MONOTONIC_MS | BUILTIN_NET_TCP_AWAIT_READY | BUILTIN_NET_TCP_SEND_WINDOW | BUILTIN_NET_TCP_RECV_INTO
        | BUILTIN_BYTES_NEW | BUILTIN_BYTES_FROM_STRING | BUILTIN_BYTES_LEN | BUILTIN_BYTES_AS_STRING
        | BUILTIN_BYTES_SLICE | BUILTIN_BYTES_VIEW | BUILTIN_MEMVIEW_SUB | BUILTIN_MEMVIEW_GET
        | BUILTIN_BYTES_GET | BUILTIN_BYTES_SET)
}
fn permitted_instruction(ins:Instruction)->bool {
    match ins.op {
        Op::CallBuiltin => permitted_builtin(ins.imm),
        // RegisteredNative/dynamic dispatch and arbitrary shared global
        // effects do not enter the checked cooperative domain.
        Op::CallNative | Op::CallIndirect | Op::CallDelegate | Op::CallScopedCallable
        | Op::TaskLaunch | Op::TaskLaunchWith | Op::SpillLoad | Op::SpillStore | Op::SpillClear
        | Op::GetGlobalI32 | Op::GetGlobalI64 | Op::GetGlobalF64 | Op::GetGlobalRef
        | Op::SetGlobalI32 | Op::SetGlobalI64 | Op::SetGlobalF64 | Op::SetGlobalRef => false,
        _ => true,
    }
}
pub(super) fn preflight(unit:&CodeUnit, local:usize,virtual_targets:&HashMap<MethodHandle,Vec<usize>>)->Result<(),VmError>{
    let root=local;
    let root_receive=unit.methods.get(root).is_some_and(|m|m.code.iter().any(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_CHANNEL_RECEIVE_I64));
    let mut visited = BTreeSet::new();
    let mut stack = vec![local];
    let mut instructions = 0usize;
    while let Some(local)=stack.pop(){
        if !visited.insert(local){continue;}
        let method=unit.methods.get(local).ok_or_else(||VmError::Native("E_WBC_COROUTINE_BLOCKING: missing local method".into()))?;
        instructions=instructions.saturating_add(method.code.len());
        if instructions>STEP_FUEL {return Err(VmError::Native("E_WBC_COROUTINE_FUEL: checked graph exceeds budget".into()));}
        for &instruction in &method.code {
            if !permitted_instruction(instruction) {
                return Err(VmError::Native(format!("E_WBC_COROUTINE_BLOCKING: unsupported cooperative instruction {:?}/{}",instruction.op,instruction.imm)));
            }
            if instruction.op==Op::CallBuiltin&&instruction.imm==BUILTIN_CHANNEL_RECEIVE_I64&&local!=root {
                return Err(VmError::Native("E_WBC_COROUTINE_CHANNEL: receive requires direct root frame".into()));
            }
            if instruction.op==Op::CallLocal {
                if root_receive&&instruction.imm as usize==root{return Err(VmError::Native("E_WBC_COROUTINE_CHANNEL: recursive receive root cannot suspend".into()));}
                stack.push(instruction.imm as usize);
            }
            if instruction.op==Op::CallVirtual {
                let targets=virtual_targets.get(&MethodHandle(instruction.imm)).filter(|t|!t.is_empty()).ok_or_else(||VmError::Native("E_WBC_COROUTINE_BLOCKING: unproved virtual target".into()))?;
                if root_receive&&targets.contains(&root){return Err(VmError::Native("E_WBC_COROUTINE_CHANNEL: recursive receive root cannot suspend".into()));}
                stack.extend(targets.iter().copied());
            }
        }
    }
    Ok(())
}
pub(super) fn step(ins:Instruction)->Result<(),VmError>{
    if !permitted_instruction(ins) { return Err(VmError::Native("E_WBC_COROUTINE_BLOCKING: unproved effect".into())); }
    FUEL.with(|f| {
        let remaining=f.get().unwrap_or(0);
        if remaining==0 {return Err(VmError::Native("E_WBC_COROUTINE_FUEL: non-yielding step exceeded instruction budget".into()));}
        f.set(Some(remaining-1));
        Ok(())
    })
}
pub(super) fn execute(id:u64, pooled:bool, affine:Option<AffineFrameKey>, runner: impl FnOnce()->WbcStepOutcome) {
    FUEL.with(|f| f.set(pooled.then_some(STEP_FUEL)));
    #[cfg(test)]
    if pooled{
        worker_ids().lock().unwrap().insert(std::thread::current().id());
        let active=ACTIVE_WORKERS.fetch_add(1,Ordering::SeqCst)+1;
        PEAK_WORKERS.fetch_max(active,Ordering::SeqCst);
    }
    let _transfer = resource::TransferScope::enter();
    WBC_CURRENT_TASK.with(|slot| slot.set(Some(id)));
    let mut runner=Some(runner);
    let outcome = if wbc_current_task_cancelled() {
        WbcStepOutcome::Done(Err(VmError::Native("operation cancelled".into())))
    } else { run_task_step(runner.take().expect("one ready turn")) };
    // On cancellation (or a malformed resume that failed before taking its
    // TLS entry), drop the exact old frame on its owner before publication.
    if let Some(key)=affine{super::super::vm::discard_affine_frame(key);}
    drop(runner);
    let mut table = wbc_task_table().lock().expect("task table poisoned");
    if let Some(task) = table.get_mut(&id) { task.resuming = false; }
    match outcome {
        WbcStepOutcome::Done(result) => store_wbc_task_body(&mut table,id,result),
        WbcStepOutcome::Suspended(frame) => table.park(id,frame),
    }
    drop(table);
    wbc_task_condvar().notify_all();
    WBC_CURRENT_TASK.with(|slot| slot.set(None));
    FUEL.with(|f| f.set(None));
    #[cfg(test)]
    if pooled{ACTIVE_WORKERS.fetch_sub(1,Ordering::SeqCst);}
}
#[cfg(all(test,any(unix,windows)))]
#[path="coroutine_readiness_tests.rs"]
mod readiness_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;
    fn until(mut ok: impl FnMut()->bool) {
        let end=Instant::now()+Duration::from_secs(5);
        while !ok(){ assert!(Instant::now()<end,"coroutine did not settle"); std::thread::sleep(Duration::from_millis(1)); }
    }
    fn frame(target:u64,pin:Pin)->WbcResumeFrame {
        WbcResumeFrame { channel_wait:None,charge:None,affine:None,pins:vec![pin],pc:0,target,random:crate::interp::GameRandom::default(),nominal_namespace:None,regs:vec![],shared:vec![],owners:vec![] }
    }
    #[test]
    fn direct_receive_preflight_rejects_nested_and_recursive_only() {
        fn method(code:Vec<Instruction>)->MethodCode{
            MethodCode{sig:MethodSig::new(vec![],RegType::I64),num_regs:1,pool:vec![],handlers:vec![],code}
        }
        let recv=Instruction::new(Op::CallBuiltin,0,0,1,BUILTIN_CHANNEL_RECEIVE_I64);
        let call=|target|Instruction::new(Op::CallLocal,0,0,0,target);
        let ret=Instruction::new(Op::Ret,0,1,0,0);
        let paths=HashMap::new();
        for code in [vec![method(vec![recv,call(0),ret])],
                     vec![method(vec![recv,call(1),ret]),method(vec![call(0),ret])],
                     vec![method(vec![call(1),ret]),method(vec![recv,ret])]]{
            let error=preflight(&CodeUnit{methods:code},0,&paths).unwrap_err();
            assert!(matches!(error,VmError::Native(text) if text.starts_with("E_WBC_COROUTINE_CHANNEL:")));
        }
        assert!(preflight(&CodeUnit{methods:vec![method(vec![recv,ret])]},0,&paths).is_ok());
        assert!(preflight(&CodeUnit{methods:vec![method(vec![call(0),ret])]},0,&paths).is_ok());
    }
    #[test]
    fn indexed_coroutine_pool_parks_128_and_reuses_four_workers() {
        let scope=resource::TransferScope::enter();
        let workers=Arc::new(Mutex::new(std::collections::HashSet::new()));
        let active=Arc::new(AtomicUsize::new(0));
        let peak=Arc::new(AtomicUsize::new(0));
        let token_id=next_task_id().unwrap();
        wbc_cancel_table().lock().unwrap().insert(token_id,crate::value::CancellationState::with_timeout(850));
        let token=resource::publish(WBC_CANCEL_HANDLE_BASE|token_id);
        let token_pin=resource::claim(Value::Ref(token)).unwrap();
        let mut handles=Vec::new();
        for n in 0..128 {
            let started=(workers.clone(),active.clone(),peak.clone());
            let resumed=workers.clone();
            let resumer:WbcResumer=Arc::new(move |_frame|{
                resumed.lock().unwrap().insert(std::thread::current().id());
                WbcStepOutcome::Done(Ok(Value::I64(7)))
            });
            let raw=spawn_wbc_task_with(1,Some(TaskOutcomeKind::Unit),vec![],(n<32).then_some(token),move ||{
                started.0.lock().unwrap().insert(std::thread::current().id());
                let now=started.1.fetch_add(1,Ordering::SeqCst)+1;
                started.2.fetch_max(now,Ordering::SeqCst);
                let timer=create_wbc_after_ms_task(1800).unwrap();
                let pin=resource::claim(Value::Ref(timer)).unwrap();
                started.1.fetch_sub(1,Ordering::SeqCst);
                WbcStepOutcome::Suspended(frame(timer&0xffff_ffff,pin))
            },Some(resumer),true,false,None).unwrap();
            handles.push((raw&0xffff_ffff,resource::claim(Value::Ref(raw)).unwrap()));
        }
        until(|| {
            let t=wbc_task_table().lock().unwrap();
            handles.iter().all(|(id,_)|t.waiting.contains_key(id))
        });
        {
            let mut t=wbc_task_table().lock().unwrap();
            assert_eq!(handles.iter().filter(|(id,_)|t.get(id).is_some_and(|x|x.suspended.is_some())).count(),128);
            for (id,_) in &handles[32..64] {
                t.get_mut(id).unwrap().cancel_requested=true;
                t.cancel_tree(*id);
            }
        }
        until(||{
            let t=wbc_task_table().lock().unwrap();
            handles.iter().all(|(id,_)|t.get(id).is_some_and(|x|x.state!=WbcTaskState::Pending))
        });
        {
            let t=wbc_task_table().lock().unwrap();
            for (n,(id,_)) in handles.iter().enumerate() {
                assert_eq!(t[id].state,if n<64{WbcTaskState::Cancelled}else{WbcTaskState::Completed});
                assert!(!t.waiting.contains_key(id));
                assert!(!t.children.contains_key(id));
            }
        }
        let count=workers.lock().unwrap().len();
        let peak=peak.load(Ordering::SeqCst);
        assert!((1..=WORKERS).contains(&count));
        assert!((1..=WORKERS).contains(&peak));
        eprintln!("actual 128 parked, 64 cancelled, 64 completed; unique OS worker IDs={count}, peak active={peak}, configured={WORKERS}");
        let ids=handles.iter().map(|(id,_)|*id).collect::<Vec<_>>();
        drop(handles);drop(token_pin);drop(scope);
        until(||{let t=wbc_task_table().lock().unwrap();ids.iter().all(|id|!t.contains_key(id))});
    }
}
