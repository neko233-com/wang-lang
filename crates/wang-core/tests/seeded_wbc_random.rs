use std::{num::NonZeroU64, sync::Arc};
use wang_core::{
    driver::build_sources, hybrid::build::build_lib2_project, BufferHost, CheckedProject, Value, Vm,
};

const PROGRAM: &str = r#"
pub fn sample() -> int32 { return Random.Int(-7, 41); }
pub fn wide() -> int32 { return Random.Int(-2147483648, 2147483647); }
pub fn empty() -> int32 { return Random.Int(7, 7); }
pub fn reversed() -> int32 { return Random.Int(9, 2); }
pub fn math() -> float64 { return Math.Random(); }
pub fn unit() -> float64 { return Random.Float(); }
pub fn uuid() -> string { return Uuid.New(); }
pub fn uuid7() -> string { return Uuid.V7(); }
fn main() {}
"#;

fn project(extra: &str) -> Arc<CheckedProject> {
    build_sources(
        "main.wang",
        &[("main.wang".into(), format!("{extra}\n{PROGRAM}"))],
    )
    .unwrap()
}

fn image(project: Arc<CheckedProject>) -> Vec<u8> {
    build_lib2_project(project, "room").unwrap().1
}

fn room(seed: u64, source: Arc<CheckedProject>, wbc: &[u8]) -> Vm<BufferHost> {
    let mut vm = Vm::with_random_seed(BufferHost::new(), NonZeroU64::new(seed).unwrap());
    vm.load(source, false).unwrap();
    vm.load_hybrid_module(wbc).unwrap();
    vm
}

fn export(vm: &mut Vm<BufferHost>, name: &str) -> Value {
    let export = vm
        .hybrid_exports()
        .into_iter()
        .find(|key| key == name || key.ends_with(&format!(".{name}")))
        .unwrap();
    vm.call_hybrid_export(&export, &[]).unwrap()
}

fn same_draw(actual: Value, expected: &Value, name: &str) {
    match (actual, expected) {
        (Value::Int(a), Value::Int(b)) => assert_eq!(a, *b, "{name}"),
        (Value::Float(a), Value::Float(b)) => assert_eq!(a.to_bits(), b.to_bits(), "{name}"),
        (Value::Str(a), Value::Str(b)) if name == "uuid7" => assert_eq!(&a[14..], &b[14..]),
        (Value::Str(a), Value::Str(b)) => assert_eq!(a.as_ref(), b.as_ref(), "{name}"),
        (a, b) => panic!("{name}: {a:?} vs {b:?}"),
    }
}

#[test]
fn interleaved_rooms_share_source_and_wbc_draws_only_within_one_vm() {
    let source = project("");
    let bytes = image(source.clone());
    for seed in [2, 3, u64::MAX] {
        let mut control = room(seed, source.clone(), &bytes);
        let mut a = room(seed, source.clone(), &bytes);
        let mut b = room(seed, source.clone(), &bytes);
        for (index, name) in [
            "empty", "reversed", "sample", "math", "unit", "wide", "uuid", "uuid7", "unit",
        ]
        .iter()
        .enumerate()
        {
            let expected = control.run_function(0, name, vec![]).unwrap();
            same_draw(export(&mut a, name), &expected, name);
            let mixed = if index % 2 == 0 {
                b.run_function(0, name, vec![]).unwrap()
            } else {
                export(&mut b, name)
            };
            same_draw(mixed, &expected, name);
        }
        assert_eq!(a.hybrid_handle_count(), 0);
        assert_eq!(b.hybrid_handle_count(), 0);
    }
}

#[test]
fn wbc_initializers_commit_draws_only_on_success() {
    let source = project("");
    let bytes = image(source.clone());
    let mut vm = room(2, source.clone(), &bytes);
    let mut control = room(2, source, &bytes);
    let bad = image(project(
        r#"
fn fail(x: float64) -> int32 {
    if (x >= 0.0) { Panic("candidate rejected"); }
    return 0;
}

const rejected: int32 = fail(Math.Random());
"#,
    ));
    let good = image(project("const consumed: float64 = Random.Float();"));
    for _ in 0..2 {
        let error = vm.reload_hybrid_module(&bad).unwrap_err();
        assert!(error.message.contains("candidate rejected"), "{error:?}");
        assert_eq!(vm.hybrid_handle_count(), 0);
        same_draw(
            export(&mut vm, "math"),
            &control.run_function(0, "math", vec![]).unwrap(),
            "after rejection",
        );
        vm.reload_hybrid_module(&good).unwrap();
        control.run_function(0, "unit", vec![]).unwrap();
        same_draw(
            export(&mut vm, "unit"),
            &control.run_function(0, "unit", vec![]).unwrap(),
            "after commit",
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wbc_task_draws_leave_the_callers_stream_untouched() {
    let source = project(
        r#"
fn worker() {
    Assert(Random.Float() >= 0.0);
    Assert(Math.Random() < 1.0);
    AssertEq(Random.Int(-3, -2), -3);
}
pub fn after_join() -> int32 {
    const task = Task.Launch(worker);
    Assert(task.Join());
    return sample();
}
"#,
    );
    let mut vm = room(2, source.clone(), &image(source));
    same_draw(
        export(&mut vm, "after_join"),
        &Value::Int(11),
        "after worker",
    );
}
