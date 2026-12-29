use std::sync::Arc;

use super::{Declined, Eligibility};
use crate::checker::CheckedProject;
use crate::driver::build_sources;

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
}

fn assert_declines(source: &str, reason: Declined) {
    let project = checked(source); // The proof never becomes a language diagnostic.
    assert_eq!(Eligibility::prove(&project).err(), Some(reason));
}

const ORDINARY: &str = r#"
fn initial() -> int64 { return 19; }
const initial_value: int64 = initial();

fn leaf(out: Channel<int64>) { out.TrySend(initial_value); }
fn worker(out: Channel<int64>) {
    const child = Task.LaunchScoped(leaf, out);
    Assert(child.Join());
}
fn main() {
    const out: Channel<int64> = Channel.Create(1);
    const parent = Task.LaunchWith(Cancel.Token(), worker, out);
    Assert(parent.Join());
}
"#;

#[test]
fn live_source_proves_its_own_entry() {
    let source = checked(ORDINARY);
    let entry = &source.functions[&source.main_key().unwrap()];
    let proof = Eligibility::prove(&source).unwrap();
    assert!(proof.matches(&source, entry));
    let copied_entry = (*entry).clone();
    assert!(!proof.matches(&source, &copied_entry));
}

#[test]
fn actual_fallible_frame_and_locally_produced_deadline_sites_are_closed() {
    let project = checked(r#"
        fn leaf() { Assert(true); }
        async fn observe(target: Task) {
            const ready = await target.Join();
        }
        async fn local(ms: int32, output: Channel<int64>, owner: Arc<int64>) {
            const d = Task.AfterMs(ms);
            const ready = await d.Join();
            if (ready) { output.TrySend(owner.Get()); }
        }
        fn main() {
            const finite = Task.LaunchFallible(leaf);
            const resumed = Task.LaunchResumable(observe, finite);
            const out: Channel<int64> = Channel.Create(1);
            const value: int64 = 17;
            const ms: int32 = 0;
            const owner = Arc.New(value);
            const taken = Task.LaunchResumable(local, ms, out, owner);
            Assert(resumed.Join() && taken.Join());
        }
    "#);
    assert_eq!(project.resumable_tasks.len(), 2);
    assert!(project.resumable_tasks.values().any(|plan| plan.deadline_start.is_some()));
    assert!(Eligibility::prove(&project).is_ok());
}

#[test]
fn a_known_work_producer_may_run_in_main_but_not_in_a_replayed_initializer() {
    const VALUES: &str = r#"
        fn leaf() {}
        fn setup() -> int64 {
            const child = Task.Launch(leaf);
            return 9;
        }
    "#;
    let owned = checked(&format!("{VALUES}\nfn main() {{ const value = setup(); }}"));
    assert!(Eligibility::prove(&owned).is_ok());
    assert_declines(
        &format!("{VALUES}\nconst early: int64 = setup();\nfn main() {{ const value = setup(); }}"),
        Declined::UnownedProducer,
    );
}

#[test]
fn detached_work_is_a_boundary_only_when_in_the_executable_closure() {
    let unrelated = checked(r#"
        fn idle() {}
        fn not_called() { wang func idle(); }
        fn main() { return; wang func idle(); }
    "#);
    assert!(Eligibility::prove(&unrelated).is_ok());
    assert_declines(r#"
        fn idle() {}
        fn a_worker() { wang func idle(); }
        fn main() { Task.Launch(a_worker); }
    "#, Declined::Detached);
}

#[test]
fn legitimate_reentry_and_opaque_callbacks_do_not_become_empty_edges() {
    assert_declines(r#"
        fn handler(request: string) -> string { return request; }
        fn main() { Http.Serve(8080, "handler"); }
    "#, Declined::Reentry);
    assert_declines(r#"
        extern fn host_value() -> int64;
        fn main() { const value = host_value(); }
    "#, Declined::Opaque);
    assert_declines(r#"
        fn transform(value: int32) -> int32 { return value + 1; }
        fn main() {
            const values: List<int32> = [1, 2];
            const result = values.Map(transform);
        }
    "#, Declined::Opaque);
}

#[test]
fn unproven_callback_and_type_application_are_opaque_operands() {
    use super::{Expr, ExprKind, Mode, Pass, MAX_NODES};
    let project = checked("fn main() { const n = 1; }");
    assert!(Eligibility::prove(&project).is_ok());
    let mut pass = Pass {
        project: &project, remaining: MAX_NODES, seen: Default::default(), staged_deadline: false,
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        helper_calls: Default::default(),
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        linked: None,
    };
    let ident = || Box::new(Expr { id: 0, span: Default::default(), kind: ExprKind::Ident("x".into()) });
    for kind in [
        ExprKind::Lambda { param: "x".into(), body: ident() },
        ExprKind::TypeApply { callee: ident(), type_args: vec![crate::ast::TypeRef::named("int32", Default::default())] },
    ] {
        let operand = Expr { id: 0, span: Default::default(), kind };
        assert_eq!(pass.expr(&operand, Mode::Root, 0), Err(Declined::Opaque));
    }
}
