#![cfg(not(target_arch = "wasm32"))]

use wang_core::{driver::build_sources, host::BufferHost, Vm};

#[test]
fn grants_belong_to_one_vm_and_its_workers() {
    let source = r#"
import FileSystem;
fn standard() {
    const caps = FileSystem.caps();
    AssertEq(caps.Len(), 3);
    AssertEq(caps.Get(0), "read");
    AssertEq(caps.Get(1), "write");
    AssertEq(caps.Get(2), "traverse");
}
fn allow() { FileSystem.grant("delete"); }
fn full() { AssertEq(FileSystem.caps().Len(), 4); }
fn clear() { FileSystem.revoke("all"); }
fn empty() { AssertEq(FileSystem.caps().Len(), 0); }
fn worker() {
    if (FileSystem.caps().Len() == 4) { FileSystem.revoke("delete"); }
}
fn dispatch() {
    const t: Task = Task.Launch(worker);
    t.Join();
    standard();
}
fn main() {}
"#;
    let files = [("main.wang".to_string(), source.to_string())];
    let project = build_sources("main.wang", &files).unwrap();
    let mut a = Vm::new(BufferHost::new());
    let mut b = Vm::new(BufferHost::new());
    a.load(project.clone(), false).unwrap();
    b.load(project.clone(), false).unwrap();
    let call = |vm: &mut Vm<BufferHost>, name: &str| {
        vm.run_function(project.entry, name, vec![]).unwrap();
    };
    call(&mut a, "allow");
    call(&mut b, "standard");
    call(&mut b, "clear");
    a.load(project.clone(), true).unwrap();
    call(&mut a, "full");
    call(&mut a, "dispatch");
    call(&mut b, "empty");
}
