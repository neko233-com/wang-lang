use std::{fs, path::PathBuf, process::{Command, Output}};

#[allow(dead_code)]
mod support;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(support::exclusive_temp_dir("wbc-sys-dominance"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(dir)
        .env("WANG_HOME", dir.join("wang-home"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn sys_builtin_op_names_are_dominating_across_branches() {
    let scratch = Scratch::new();
    let source = "fn main() {\n\
        const atom = Json.AsI64(Json.Get(Sys.SyncAtomI64New(0), \"value\"));\n\
        if (Time.NowMs() >= 0) {\n\
            const _first = Json.AsI64(Json.Get(Sys.SyncAtomI64Load(atom, \"seq_cst\"), \"value\"));\n\
        }\n\
        const second = Json.AsI64(Json.Get(Sys.SyncAtomI64Load(atom, \"seq_cst\"), \"value\"));\n\
        Io.Println(second);\n\
    }\n";
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    support::wbc_archive(&scratch.0, "main.wang", "sys.wanglib");
    let wbc = cli(&scratch.0, &["run", "sys.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(vm.stdout, wbc.stdout);
}

#[test]
fn sync_primitives_match_vm_and_wbc() {
    let scratch = Scratch::new();
    let source = r#"
fn ok(v: json) -> bool { return Json.AsBool(Json.Get(v, "ok")); }
fn num(v: json) -> int64 { return Json.AsI64(Json.Get(v, "value")); }
fn flag(v: json) -> bool { return Json.AsBool(Json.Get(v, "value")); }

fn main() {
    const wg = num(Sys.SyncWgNew());
    Assert(ok(Sys.SyncWgAdd(wg, 1)));
    Assert(!flag(Sys.SyncWgWait(wg, 0)));
    Assert(ok(Sys.SyncWgDone(wg)));
    Assert(flag(Sys.SyncWgWait(wg, 0)));

    const m = num(Sys.SyncMutexNew());
    Assert(flag(Sys.SyncMutexLock(m, 0)));
    Assert(ok(Sys.SyncMutexUnlock(m)));

    const rw = num(Sys.SyncRwlockNew());
    Assert(flag(Sys.SyncRlock(rw, 0)));
    Assert(ok(Sys.SyncRunlock(rw)));
    Assert(flag(Sys.SyncWlock(rw, 0)));
    Assert(ok(Sys.SyncWunlock(rw)));

    const sem = num(Sys.SyncSemNew(1));
    Assert(flag(Sys.SyncSemAcquire(sem, 0)));
    Assert(!flag(Sys.SyncSemAcquire(sem, 0)));
    Assert(ok(Sys.SyncSemRelease(sem, 1)));
    Assert(flag(Sys.SyncSemAcquire(sem, 0)));

    const once = num(Sys.SyncOnceNew());
    Assert(flag(Sys.SyncOnceEnter(once)));
    Assert(!flag(Sys.SyncOnceEnter(once)));
    Assert(flag(Sys.SyncOnceDone(once)));

    const cond = num(Sys.SyncCondNew());
    const cm = num(Sys.SyncMutexNew());
    Assert(flag(Sys.SyncMutexLock(cm, 0)));
    Assert(!flag(Sys.SyncCondWait(cond, cm, 0)));
    Assert(ok(Sys.SyncCondSignal(cond)));
    Assert(ok(Sys.SyncCondBroadcast(cond)));
    Assert(ok(Sys.SyncMutexUnlock(cm)));

    const barrier = num(Sys.SyncBarrierNew(1));
    Sys.SyncBarrierWait(barrier, 0);

    const atom = num(Sys.SyncAtomI64New(3));
    AssertEq(num(Sys.SyncAtomI64Add(atom, 4)), 3);
    AssertEq(num(Sys.SyncAtomI64Load(atom)), 7);
    AssertEq(num(Sys.SyncAtomI64Sub(atom, 2)), 7);
    AssertEq(num(Sys.SyncAtomI64Load(atom)), 5);
    Assert(ok(Sys.SyncAtomI64Store(atom, 11)));
    Assert(flag(Sys.SyncAtomI64Cas(atom, 11, 12)));
    AssertEq(num(Sys.SyncAtomI64Load(atom)), 12);
    const bits = num(Sys.SyncAtomBoolNew(false));
    Assert(!flag(Sys.SyncAtomBoolLoad(bits)));
    Assert(ok(Sys.SyncAtomBoolStore(bits, true)));
    Assert(flag(Sys.SyncAtomBoolLoad(bits)));
    Assert(flag(Sys.SyncAtomBoolCas(bits, true, false)));
    Assert(!flag(Sys.SyncAtomBoolLoad(bits)));
    Io.Println("sync-ok");
}
"#;
    fs::write(scratch.0.join("main.wang"), source).unwrap();
    let vm = cli(&scratch.0, &["run", "main.wang"]);
    assert!(vm.status.success(), "{vm:?}");
    assert_eq!(vm.stdout, b"sync-ok\n");
    support::wbc_archive(&scratch.0, "main.wang", "sync.wanglib");
    let wbc = cli(&scratch.0, &["run", "sync.wanglib"]);
    assert!(wbc.status.success(), "{wbc:?}");
    assert_eq!(wbc.stdout, vm.stdout);
}
