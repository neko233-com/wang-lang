//! Initial actual stock0 Mac Metal offscreen provider; VM/WBC unsupported explicitly.
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("stock-gui-surface"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli(dir:&Path,args:&[&str])->Output{Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env_clear().env("HOME",dir.join("home")).env("PATH","").env("CWANG","0").env("WANG_HOME",dir.join("wang-home")).args(args).output().unwrap()}
const UNAVAILABLE:&str=r#"fn main(){
    AssertEq(Result.ErrorOr(Sys.GuiSurfaceOpen(24,16,1,0),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.GuiSubmitFrame(1,Bytes.New(32)),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.GuiReadback(1,1536),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.GuiSurfaceClose(1),""),"Unsupported");
    Io.Println("gui-provider-unavailable");
}"#;
#[test]fn gui_surface_vm_wbc_and_wrong_types_fail_closed(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("Main.wang"),UNAVAILABLE).unwrap();
    let vm=cli(d,&["run","Main.wang"]);assert!(vm.status.success(),"{vm:?}");assert_eq!(vm.stdout,b"gui-provider-unavailable\n");
    support::wbc_archive(d,"Main.wang","probe.wanglib");let wbc=cli(d,&["run","probe.wanglib"]);assert!(wbc.status.success(),"{wbc:?}");assert_eq!(wbc.stdout,vm.stdout);
    use wang_core::hybrid::{Lib2Image,Lib2Error,Op,bytecode::{BUILTIN_GUI_SURFACE_OPEN,BUILTIN_GUI_SUBMIT_FRAME,BUILTIN_GUI_READBACK,BUILTIN_GUI_SURFACE_CLOSE},vm::HybridRegistry};
    let bytes=fs::read(d.join("probe.wanglib")).unwrap();let image=Lib2Image::decode(&bytes).unwrap();let ids:std::collections::BTreeSet<_>=image.code.methods.iter().flat_map(|m|&m.code).filter(|i|i.op==Op::CallBuiltin).map(|i|i.imm).collect();
    assert!([BUILTIN_GUI_SURFACE_OPEN,BUILTIN_GUI_SUBMIT_FRAME,BUILTIN_GUI_READBACK,BUILTIN_GUI_SURFACE_CLOSE].iter().all(|id|ids.contains(id)));
    let mut missing=Lib2Image::decode(&bytes).unwrap();missing.required_capabilities.retain(|cap|cap!="Sys");assert!(matches!(Lib2Image::decode(&missing.encode().unwrap()),Err(Lib2Error::InvalidCapabilities(_))));
    let mut forged=Lib2Image::decode(&bytes).unwrap();forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_GUI_SURFACE_OPEN).unwrap().imm=u32::MAX;assert!(HybridRegistry::new().load(&forged.encode().unwrap()).is_err());
    let mut wrong=Lib2Image::decode(&bytes).unwrap();wrong.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_GUI_SURFACE_OPEN).unwrap().imm=BUILTIN_GUI_SUBMIT_FRAME;assert!(HybridRegistry::new().load(&wrong.encode().unwrap()).is_err());
    for (i,bad) in ["fn main(){const n:int64=1;Sys.GuiSurfaceOpen(n,1,1,0);}","fn main(){const n:int32=1;Sys.GuiReadback(n,10);}","fn main(){Sys.GuiSubmitFrame(1,\"fake bytes\");}","fn main(){Sys.GuiSurfaceOpen(1,2,3);}"].iter().enumerate(){let path=format!("Bad{i}.wang");fs::write(d.join(&path),bad).unwrap();let out=cli(d,&["check",&path]);assert!(!out.status.success(),"{out:?}");}
    let denied=cli(d,&["build","Main.wang","--target","x86_64-unknown-linux-musl","-o","denied"]);assert!(!denied.status.success(),"{denied:?}");assert!(!d.join("denied").exists());
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
#[test]fn stock_gui_surface_actual_metal_native_and_plain_profile(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("NativeProbe.wang"),include_str!("fixtures/gui-stock-surface/NativeProbe.wang")).unwrap();
    let check=cli(d,&["check","NativeProbe.wang"]);assert!(check.status.success(),"{check:?}");let build=cli(d,&["build","NativeProbe.wang","--no-plugins","-o","out"]);assert!(build.status.success(),"{build:?}");
    let image=d.join("out/NativeProbe");let native=Command::new(&image).current_dir(d).env_clear().env("HOME",d.join("home")).env("PATH","").env("CWANG","0").output().unwrap();assert!(native.status.success(),"{native:?}");assert!(String::from_utf8_lossy(&native.stdout).starts_with("stock0 actual Metal surface 24x16 RGBA8 "),"{native:?}");
    let bytes=fs::read(&image).unwrap();assert!(bytes.windows(b"/System/Library/Frameworks/Metal.framework/Versions/A/Metal".len()).any(|b|b==b"/System/Library/Frameworks/Metal.framework/Versions/A/Metal"));
    fs::write(d.join("Plain.wang"),"fn main(){Io.Println(\"plain\");}").unwrap();let plain=cli(d,&["build","Plain.wang","--no-plugins","-o","plain"]);assert!(plain.status.success(),"{plain:?}");let plain=fs::read(d.join("plain/Plain")).unwrap();assert!(!plain.windows(b"/System/Library/Frameworks/Metal.framework/Versions/A/Metal".len()).any(|b|b==b"/System/Library/Frameworks/Metal.framework/Versions/A/Metal"));
}
