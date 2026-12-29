use super::*;
use crate::hybrid::vm::HybridRegistry;
use std::time::{Duration, Instant};

thread_local! {
    static THIS_CASE: std::cell::RefCell<Option<Vec<u64>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn track(raw: u64) {
    THIS_CASE.with(|cell| {
        if let Some(ids) = &mut *cell.borrow_mut() {
            ids.push(raw)
        }
    });
}

const SOURCE: &str = r#"
fn child(q:Channel<int>) { q.Send(71); }
pub fn fresh() -> Channel<int> {
    const q: Channel<int> = Channel.Create(2);
    return q;
}
pub fn send(q: Channel<int>) -> int {
    const t = Task.Launch(child,q);
    Assert(t.Join());
    Assert(t.Join());
    q.Close();
    return q.Receive();
}
pub fn token() -> CancellationToken { return Cancel.Token(); }
pub fn timer() -> Task { return Task.AfterMs(0); }
pub fn delayed() -> Task { return Task.AfterMs(40); }
pub fn wrap() -> Channel<int> { return fresh(); }
pub fn valid(q:Channel<int>) -> int { return q.Len(); }
pub fn transmit() -> Channel<Task> {
    const carrier: Channel<Task> = Channel.Create(1);
    carrier.Send(timer());
    carrier.Close();
    return carrier;
}
pub fn unpack(carrier: Channel<Task>) -> Task { return carrier.Receive(); }
fn blocked(q:Channel<int>) { q.Receive(); }
pub fn waiting() -> Task {
    const q:Channel<int> = Channel.Create(1);
    return Task.Launch(blocked,q);
}
pub fn cancel(t:Task) -> int {
    Assert(t.Cancel());
    Assert(!t.Join());
    Assert(t.IsCancelled());
    return 23;
}
pub fn completed(t:Task) -> int {
    Assert(t.Join());
    Assert(t.IsCompleted());
    Assert(!t.Cancel());
    return 17;
}
pub fn spin() -> int {
    var n:int64=0;
    for i in 0..16 {
        const q:Channel<int> = Channel.Create(1);
        const token = Cancel.Token();
        const task = Task.LaunchWith(token,child,q);
        Assert(task.Join());
        n+=q.Receive();
    }
    return n;
}
"#;

fn fixture() -> (HybridRegistry, Vec<String>) {
    let program =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), SOURCE.into())]).unwrap();
    let (_, bytes, report) =
        crate::hybrid::build::build_lib2_project(program, "resources").unwrap();
    assert!(report.aot_only.is_empty(), "{report:?}");
    let mut reg = HybridRegistry::new();
    let names = reg.load(&bytes).unwrap().exports;
    (reg, names)
}
fn name<'a>(names: &'a [String], suffix: &str) -> &'a str {
    names.iter().find(|s| s.ends_with(suffix)).unwrap()
}
fn eventually(mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(3);
    while !f() {
        assert!(Instant::now() < end, "resource still retained");
        std::thread::yield_now();
    }
}

#[test]
fn channel_escaped_from_registry_has_caller_owned_lifetime() {
    let (mut reg, names) = fixture();
    let ch = reg.call_export(name(&names, ".fresh"), &[]).unwrap();
    let Value::Ref(handle) = ch else {
        panic!("no channel")
    };
    assert_eq!(
        reg.call_export(name(&names, ".send"), &[ch]).unwrap(),
        Value::I64(71)
    );
    assert!(reg.release_handle(handle));
    assert!(!reg.release_handle(handle));
    assert!(reg.call_export(name(&names, ".send"), &[ch]).is_err());
}

#[test]
fn wbc_task_and_token_release_on_registry_exit() {
    let (mut reg, names) = fixture();
    let timer = reg.call_export(name(&names, ".timer"), &[]).unwrap();
    let id = wbc_task_id(timer).unwrap();
    assert_eq!(
        reg.call_export(name(&names, ".completed"), &[timer])
            .unwrap(),
        Value::I64(17)
    );
    let token = reg.call_export(name(&names, ".token"), &[]).unwrap();
    let token_id = wbc_cancel_id(token).unwrap();
    assert!(wbc_cancel_table().lock().unwrap().contains_key(&token_id));
    assert!(wbc_task_table().lock().unwrap().contains_key(&id));
    drop(reg);
    eventually(|| {
        !wbc_task_table().lock().unwrap().contains_key(&id)
            && !wbc_cancel_table().lock().unwrap().contains_key(&token_id)
    });
}

#[test]
fn wbc_register_overwrite_does_not_retain_each_completed_task() {
    let (mut reg, names) = fixture();
    THIS_CASE.with(|c| c.replace(Some(vec![])));
    assert_eq!(
        reg.call_export(name(&names, ".spin"), &[]).unwrap(),
        Value::I64(16 * 71)
    );
    let ids = THIS_CASE.with(|c| c.take().unwrap());
    assert_eq!(ids.len(), 48);
    for h in ids {
        assert!(resource::borrow(Value::Ref(h)).is_none());
        let id = h & 0xffff_ffff;
        match (h >> 32) as u32 {
            resource::TASK => eventually(|| !wbc_task_table().lock().unwrap().contains_key(&id)),
            resource::CANCEL => assert!(!wbc_cancel_table().lock().unwrap().contains_key(&id)),
            resource::CHANNEL => assert!(reg
                .call_export(name(&names, ".valid"), &[Value::Ref(h)])
                .is_err()),
            _ => panic!("unexpected handle"),
        }
    }
}

#[test]
fn wbc_queued_task_is_owned_across_registry_handoff_and_drain() {
    let (mut owner, names) = fixture();
    let (mut caller, other) = fixture();
    let q = owner.call_export(name(&names, ".transmit"), &[]).unwrap();
    let task = caller.call_export(name(&other, ".unpack"), &[q]).unwrap();
    drop(owner);
    assert_eq!(
        caller
            .call_export(name(&other, ".completed"), &[task])
            .unwrap(),
        Value::I64(17)
    );
    let id = wbc_task_id(task).unwrap();
    drop(caller);
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&id));
}

#[test]
fn wbc_unobserved_deadline_cancelled_worker_and_nested_returns() {
    let (mut reg, names) = fixture();
    let task = reg.call_export(name(&names, ".waiting"), &[]).unwrap();
    assert_eq!(
        reg.call_export(name(&names, ".cancel"), &[task]).unwrap(),
        Value::I64(23)
    );
    let q = reg.call_export(name(&names, ".wrap"), &[]).unwrap();
    assert_eq!(
        reg.call_export(name(&names, ".valid"), &[q]).unwrap(),
        Value::I64(0)
    );
    let delayed = reg.call_export(name(&names, ".delayed"), &[]).unwrap();
    let timer = wbc_task_id(delayed).unwrap();
    let worker = wbc_task_id(task).unwrap();
    drop(reg);
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&timer));
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&worker));
}

#[test]
fn handoff_scope_cleans_replaced_and_unwound_return_handles() {
    let parent = resource::TransferScope::enter();
    let outer = create_wbc_after_ms_task(-1).unwrap();
    let outer_id = outer & 0xffff_ffff;
    let mut inner = 0;
    let mut replaced = 0;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _child = resource::TransferScope::enter();
        replaced = create_wbc_after_ms_task(-1).unwrap() & 0xffff_ffff;
        inner = create_wbc_after_ms_task(-1).unwrap() & 0xffff_ffff;
        panic!("fixture unwind")
    }));
    assert!(outcome.is_err());
    eventually(|| {
        let table = wbc_task_table().lock().unwrap();
        !table.contains_key(&inner) && !table.contains_key(&replaced)
    });
    assert!(resource::borrow(Value::Ref(outer)).is_some());
    drop(parent);
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&outer_id));
}

#[test]
fn lock_held_final_release_and_task_worker_panic_settle() {
    let _scope = resource::TransferScope::enter();
    let handle = spawn_wbc_task_with(
        1,
        Some(TaskOutcomeKind::Unit),
        vec![],
        None,
        || panic!("fixture panic"),
        None,
        false,
        false,
        None,
    )
    .unwrap();
    let id = handle & 0xffff_ffff;
    let pin = resource::claim(Value::Ref(handle)).unwrap();
    eventually(|| wbc_task_table().lock().unwrap()[&id].state == WbcTaskState::Failed);
    {
        let table = wbc_task_table().lock().unwrap();
        drop(pin);
        assert!(table.contains_key(&id));
    }
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&id));
}

#[test]
fn thread_exit_releases_handoff_and_id_space_never_wraps() {
    let counter = AtomicU64::new(u32::MAX as u64);
    assert_eq!(resource::next_id(&counter), Some(u32::MAX as u64));
    assert_eq!(resource::next_id(&counter), None);
    assert_eq!(resource::next_id(&counter), None);
    let id = std::thread::spawn(|| create_wbc_after_ms_task(-1).unwrap() & 0xffff_ffff)
        .join()
        .unwrap();
    eventually(|| !wbc_task_table().lock().unwrap().contains_key(&id));
}

#[test]
fn wbc_hot_channel_survives_candidate_reload_without_stale_rebinding() {
    let source = r#"
hot var active:Channel<int> = Channel.Create(1);
pub fn get() -> Channel<int> { return active; }
pub fn release() -> int { active=Channel.Create(1); return active.Len(); }
"#;
    let program =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let (_, bytes, report) =
        crate::hybrid::build::build_lib2_project(program, "hot-resource").unwrap();
    assert!(report.aot_only.is_empty(), "{report:?}");
    let mut reg = HybridRegistry::new();
    let names = reg.load(&bytes).unwrap().exports;
    let value = reg.call_export(name(&names, ".get"), &[]).unwrap();
    let Value::Ref(raw) = value else {
        panic!("channel")
    };
    assert!(reg.release_handle(raw));
    assert!(resource::borrow(value).is_some());
    reg.load(&bytes).unwrap();
    reg.drain_archived();
    assert_eq!(reg.call_export(name(&names, ".get"), &[]).unwrap(), value);
    assert!(reg.release_handle(raw));
    assert_eq!(
        reg.call_export(name(&names, ".release"), &[]).unwrap(),
        Value::I64(0)
    );
    assert!(resource::borrow(value).is_none());
}

#[test]
fn wbc_task_list_pins_release_after_lexical_clear_and_scope_exit(){
    let src=r#"
    pub fn Probe()->int64{
        var count:int64=0;
        for i in 0..8{
            const handles:List<Task> =List.New();
            for j in 0..32{handles.Push(Task.AfterMs(0));}
            for j in 0..handles.Len(){Assert(handles.Get(j).Join());count+=1;}
            if(i%2==0){handles.Clear();}
        }
        return count;
    }"#;
    let program=crate::driver::build_sources("main.wang",&[("main.wang".into(),src.into())]).unwrap();
    let(_,bytes,report)=crate::hybrid::build::build_lib2_project(program,"task-list-lifetime").unwrap();
    assert!(report.aot_only.is_empty(),"{report:?}");
    let mut reg=HybridRegistry::new();let names=reg.load(&bytes).unwrap().exports;
    THIS_CASE.with(|c|c.replace(Some(vec![])));
    assert_eq!(reg.call_export(name(&names,".Probe"),&[]).unwrap(),Value::I64(256));
    let ids=THIS_CASE.with(|c|c.take().unwrap());
    assert_eq!(ids.len(),256);
    for h in ids{assert!(resource::borrow(Value::Ref(h)).is_none());let id=h&0xffff_ffff;eventually(||!wbc_task_table().lock().unwrap().contains_key(&id));}
}

#[test]
fn completion_owner_refill_retires_every_exact_process_pin(){
    let source=include_str!("../../../../tests/CheckedTaskCompletions.test.wang");
    let program=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let(_,bytes,report)=crate::hybrid::build::build_lib2_project(program,"completion-pins").unwrap();
    assert!(report.aot_only.is_empty(),"{report:?}");
    let mut reg=HybridRegistry::new();let names=reg.load(&bytes).unwrap().exports;
    let before=reg.handles().live();
    THIS_CASE.with(|c|c.replace(Some(vec![])));
    assert_eq!(reg.call_export(name(&names,".RefillCompletions"),&[Value::I32(128)]).unwrap(),Value::I32(128));
    let ids=THIS_CASE.with(|c|c.take().unwrap());
    assert_eq!(ids.len(),256);
    assert_eq!(reg.handles().live(),before);
    for h in ids{
        assert!(resource::borrow(Value::Ref(h)).is_none());
        eventually(||!wbc_task_table().lock().unwrap().contains_key(&(h&0xffff_ffff)));
    }
}
