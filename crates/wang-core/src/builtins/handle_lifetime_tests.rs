use super::*;
use crate::{driver::build_sources, BufferHost};

#[test]
fn channel_lifetime_follows_the_last_alias_and_queued_transfer() {
    let mut vm = Vm::new(BufferHost::new());
    let channel = channel_create(1);
    let id = handle_id(&channel, "Channel").unwrap();
    let weak = Arc::downgrade(&channel_slot(id).unwrap());
    let alias = channel.clone();
    let sent = SendValue::from_value(&channel).unwrap();
    drop(channel);
    assert!(channel_send_value(&mut vm, 0, Span::default(), id, Value::Int(73), false).unwrap());
    channel_close(&vm, 0, Span::default(), id).unwrap();
    drop(alias);
    let received = sent.into_value();
    assert!(matches!(
        channel_try_recv_value(&vm, id),
        Some(SendValue::Int(73))
    ));
    assert_eq!(channel_is_closed(id), Some(true));
    drop(received);
    assert!(
        channel_slot(id).is_none(),
        "closed dead channel must leave registry"
    );
    assert!(weak.upgrade().is_none());
}

#[test]
fn rejected_and_abandoned_transfers_do_not_retain_channels() {
    let mut vm = Vm::new(BufferHost::new());
    let holder = channel_create(1);
    let id = handle_id(&holder, "Channel").unwrap();
    let child = channel_create(1);
    let child_id = handle_id(&child, "Channel").unwrap();
    assert!(channel_send_value(&mut vm, 0, Span::default(), id, child, false).unwrap());
    assert!(channel_slot(child_id).is_some());
    let rejected = channel_create(1);
    let rejected_id = handle_id(&rejected, "Channel").unwrap();
    assert!(!channel_send_value(&mut vm, 0, Span::default(), id, rejected, false).unwrap());
    assert!(channel_slot(rejected_id).is_none());
    drop(holder);
    assert!(channel_slot(id).is_none());
    assert!(channel_slot(child_id).is_none());
}

#[test]
fn task_lifetime_keeps_real_source_observers_until_last_alias() {
    let source = r#"
        fn leaf() {}
        fn create() -> Task { return Task.Launch(leaf); }
        fn main() {}
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project.clone(), false).unwrap();
    let handle = vm.run_function(project.entry, "create", vec![]).unwrap();
    let id = handle_id(&handle, "Task").unwrap();
    let weak = Arc::downgrade(&task_record(id).unwrap());
    let captured = SendValue::from_value(&handle).unwrap();
    drop(handle);
    let alias = captured.into_value();
    for _ in 0..2 {
        assert!(matches!(
            call_task_method(&mut vm, "Join", &alias, 0, Span::default()),
            Ok(Value::Bool(true))
        ));
    }
    assert!(task_record(id).is_some());
    drop(alias);
    drop(vm);
    assert!(
        task_record(id).is_none(),
        "terminal task must leave registry"
    );
    assert!(weak.upgrade().is_none());
}

#[test]
fn repeated_worker_blocking_reuses_compensation() {
    let mut vm = Vm::with_executor(BufferHost::new(), 1);
    vm.mark_worker();
    for _ in 0..12 {
        let _wait = vm.grow_scheduler();
    }
    assert_eq!(vm.executor_descriptor().unwrap().2, 1, "no runnable work");
    let first = vm.grow_scheduler();
    let second = vm.grow_scheduler();
    assert_eq!(vm.executor_descriptor().unwrap().2, 1);
    drop((first, second));
    let _wait = vm.grow_scheduler();
    assert_eq!(vm.executor_descriptor().unwrap().2, 1);
}

#[test]
fn unobserved_parent_and_child_retire_after_linked_publication() {
    let (parent, _) = create_task_state(None, None, 0);
    let (child, _) = create_task_state(None, Some(parent), 0);
    let early = publish_task(parent);
    let later = publish_task(child);
    drop(early);
    task_finish(parent);
    assert!(task_record(parent).is_some(), "child still active");
    assert!(task_cancel(child));
    task_finish(child);
    assert!(task_record(parent).is_none());
    assert!(task_is_cancelled(child));
    drop(later);
    assert!(task_record(child).is_none());
}

#[test]
fn one_worker_nested_join_and_channel_progress() {
    let source = r#"
        fn child(q: Channel<int64>) { q.Send(47); }
        fn parent(q: Channel<int64>) {
            const job = Task.Launch(child, q);
            Assert(job.Join());
        }
        fn main() {
            const q: Channel<int64> = Channel.Create(1);
            const t = Task.Launch(parent, q);
            AssertEq(q.Receive(), 47);
            Assert(t.Join());
        }
    "#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::with_executor(BufferHost::new(), 1);
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.executor_descriptor().unwrap().2, 2);
}
