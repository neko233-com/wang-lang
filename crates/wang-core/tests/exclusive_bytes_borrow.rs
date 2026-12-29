//! Mandatory exclusivity and source-only WBC boundary for scoped var bytes.
use wang_core::{driver::build_sources, BufferHost, Vm};
use wang_core::hybrid::image::MethodFlags;
const SOURCE: &str = include_str!("../../../tests/ExclusiveBytesBorrow.test.wang");
const PATCH: &str = "fn Patch(var data:bytes) { data[0]=7; } ";

#[test]
fn exclusive_bytes_borrow_actual_source_only_and_mutation() {
    let project = build_sources("Main.wang", &[("Main.wang".into(), SOURCE.into())]).unwrap();
    let (lib, _, _) = wang_core::hybrid::build::build_lib2_project(project.clone(), "exclusive-bytes").unwrap();
    for name in ["Patch", "Fill", "Distinct"] {
        let method = lib.image.methods.iter().find(|m| m.name == name).expect("source-only var method");
        assert!(method.flags.contains(MethodFlags::SOURCE_ONLY));
        assert!(!method.flags.contains(MethodFlags::EXPORTED));
        assert!(method.code.is_some(), "{name} must not be AOT-only");
        assert!(!lib.image.exports.iter().any(|e| e.handle == method.handle.0 && e.kind == wang_core::hybrid::image::ExportKind::Method));
    }
    let patch = lib.image.methods.iter().find(|m| m.name == "Patch").unwrap().handle;
    let mut forged = lib.clone();
    forged.image.exports.push(wang_core::hybrid::image::ExportEntry {
        name: "forged.Patch".into(), kind: wang_core::hybrid::image::ExportKind::Method, handle: patch.0,
    });
    assert!(matches!(wang_core::hybrid::vm::LoadedLib::from_image(forged), Err(wang_core::hybrid::vm::VmModuleError::SourceOnlyMethod(handle)) if handle == patch));
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "exclusive bytes borrow passed\n");
}

#[test]
fn exclusive_bytes_borrow_rejects_alias_reservation_and_escape() {
    let cases = [
        ("fn main() { const owner=Bytes.New(16); const alias=owner; Patch(owner); }", Some("E_VAR_OWNER")),
        ("fn main() { Patch(Bytes.New(16)); }", Some("E_VAR_OWNER")),
        ("fn Pair(var a:bytes,var b:bytes) {} fn main() { const owner=Bytes.New(16); Pair(owner,owner); }", Some("E_VAR_EXCLUSIVE")),
        ("fn Pair(var a:bytes,b:int32) {} fn main() { const owner=Bytes.New(16); Pair(owner,owner.Get(0) as int32); }", Some("E_VAR_EXCLUSIVE")),
        ("fn Pair(a:bytes,var b:bytes) {} fn main() { const owner=Bytes.New(16); Pair(owner,owner); }", Some("E_VAR_OWNER")),
        ("fn Escape(var data:bytes) { const alias=data; } fn main() {}", Some("E_BORROW_ESCAPE")),
        ("fn Read(data:bytes)->int32 { return data.Get(0) as int32; } fn Escape(var data:bytes) { Read(data); } fn main() {}", Some("E_BORROW_ESCAPE")),
        ("fn Escape(var data:bytes)->bytes { return data; } fn main() {}", Some("E_VAR_SIGNATURE")),
        ("fn Escape(var data:bytes) { data=Bytes.New(16); } fn main() {}", None),
        ("class Holder { data:bytes; } fn main() { const holder=new Holder {data:Bytes.New(16)}; Patch(holder.data); }", Some("E_VAR_OWNER")),
        ("fn make()->bytes { return Bytes.New(16); } fn main() { const owner=make(); Patch(owner); }", Some("E_VAR_OWNER")),
        ("fn main() { const callback=Patch; }", Some("E_VAR_TARGET")),
        ("async fn Escape(var data:bytes) {} fn main() {}", Some("E_VAR_SIGNATURE")),
        ("fn Worker(data:bytes) {} fn Escape(var data:bytes) { Task.Launch(Worker,data); } fn main() {}", None),
        ("fn Escape(var data:bytes) { Task.Launch(() => data.Get(0)); } fn main() {}", None),
    ];
    for (case, code) in cases {
        let source=format!("{PATCH}{case}");
        let errors=build_sources("Main.wang", &[("Main.wang".into(), source)]).unwrap_err();
        if let Some(code)=code { assert!(errors.iter().any(|e| e.code.as_deref()==Some(code)), "{case}: {errors:?}"); }
    }
}
