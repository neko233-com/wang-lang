//! Exact captured wide Task<T> plans; no alternate carrier or live outcome spill.
use wang_core::{driver::build_sources, BufferHost, Vm};
use wang_core::ir::ResumeSlot;
const SOURCE: &str = include_str!("../../../tests/WideTaskContinuation.test.wang");
#[test]
fn wide_task_capture_requires_actual_checked_single_await() {
    let project = build_sources("Main.wang", &[("Main.wang".into(), SOURCE.into())]).unwrap();
    for name in ["ObserveSigned", "ObserveUnsigned", "ObserveFloat"] {
        let plan = project.continuation(&format!("m0::{name}")).expect("actual checked continuation");
        assert_eq!(plan.sites.len(), 1);
        assert_eq!(plan.slots, vec![ResumeSlot::Task, ResumeSlot::Channel]);
        assert!(plan.spills.is_empty());
        assert!(plan.counted_loop.is_none());
    }
    let (lib, _, _) = wang_core::hybrid::build::build_lib2_project(project.clone(), "wide-continuation").unwrap();
    for name in ["ObserveSigned", "ObserveUnsigned", "ObserveFloat"] {
        let method=lib.image.methods.iter().find(|m| m.name==name).unwrap();
        assert!(method.flags.contains(wang_core::hybrid::image::MethodFlags::SOURCE_ONLY));
        assert!(method.code.is_some());
        assert!(!lib.image.exports.iter().any(|e| e.handle==method.handle.0 && e.kind==wang_core::hybrid::image::ExportKind::Method));
    }
    let mut vm=Vm::new(BufferHost::default());
    vm.load(project,false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"wide task continuation passed\n");
}
#[test]
fn wide_task_capture_rejects_unsupported_context_kind_and_unproven_worker() {
    let source_prefix="async fn Producer()->int64 { return 7; } async fn Other()->uint64 { return 7; } ";
    for case in [
        "fn Invalid(t:Task<int64>) {} fn main() {}",
        "async fn Invalid(t:Task<int32>) {} fn main() {}",
        "async fn Invalid(t:Task<int64>)->int64 { return 1; } fn main() {}",
        "async fn Invalid(t:Task<int64>) { const a=await t; const b=await t; } fn main() { const p=Producer(); Invalid(p); }",
        "async fn Invalid(t:Task<int64>,u:Task<int64>) { const a=await t; } fn main() { const p=Producer(); Invalid(p,p); }",
        "async fn Unit() {} async fn Invalid(t:Task<int64>,u:Task) { const a=await u; } fn main() { const p=Producer(); const q=Unit(); Invalid(p,q); }",
        "async fn Observe(t:Task<int64>) { const a=await t; } fn main() { Observe(Producer()); }",
        "async fn Observe(t:Task<int64>) { const a=await t; } fn main() { const p=Other(); Observe(p); }",
        "async fn Observe(t:Task<int64>) { const a=await t; } fn main() { const p=Producer(); const observer=Observe(p); const callback=Observe; }",
        "async fn Observe(t:Task<int64>) { const a=await t; } fn main() { const p=Producer(); Task.Launch(Observe(p)); }",
    ] {
        assert!(build_sources("Main.wang", &[("Main.wang".into(), format!("{source_prefix}{case}"))]).is_err(),"{case}");
    }
}
