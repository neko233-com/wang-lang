//! Stock Win64-only typed database authoring; no installation or platform fallback.
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("stock-msi-authoring"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli(dir:&Path,args:&[&str],mode:&str)->Output{Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env_clear().env("HOME",dir.join("home")).env("PATH","").env("CWANG",mode).env("WANG_HOME",dir.join("wang-home")).args(args).output().unwrap()}
const UNAVAILABLE:&str=r#"fn main(){AssertEq(Result.ErrorOr(Sys.MsiAuthoringDatabase(Bytes.New(1),"."),""),"Unsupported");Io.Println("msi-provider-unavailable");}"#;
#[test] fn stock_msi_vm_wbc_and_native_authoring_admission(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("Main.wang"),UNAVAILABLE).unwrap();
    let vm=cli(d,&["run","Main.wang"],"0");assert!(vm.status.success(),"{vm:?}");assert_eq!(vm.stdout,b"msi-provider-unavailable\n");
    support::wbc_archive(d,"Main.wang","probe.wanglib");let wbc=cli(d,&["run","probe.wanglib"],"0");assert!(wbc.status.success(),"{wbc:?}");assert_eq!(wbc.stdout,vm.stdout);
    use wang_core::hybrid::{Lib2Image,Lib2Error,Op,bytecode::{BUILTIN_MSI_AUTHORING_DATABASE,BUILTIN_GUI_SURFACE_OPEN},vm::HybridRegistry};
    let bytes=fs::read(d.join("probe.wanglib")).unwrap();
    let mut missing=Lib2Image::decode(&bytes).unwrap();missing.required_capabilities.retain(|cap|cap!="Sys");assert!(matches!(Lib2Image::decode(&missing.encode().unwrap()),Err(Lib2Error::InvalidCapabilities(_))));
    for id in [u32::MAX,BUILTIN_GUI_SURFACE_OPEN]{let mut forged=Lib2Image::decode(&bytes).unwrap();forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_MSI_AUTHORING_DATABASE).unwrap().imm=id;assert!(HybridRegistry::new().load(&forged.encode().unwrap()).is_err());}
    for (i,bad) in ["fn main(){Sys.MsiAuthoringDatabase(\"fake\",\".\");}","fn main(){Sys.MsiAuthoringDatabase(Bytes.New(1),1);}","fn main(){Sys.MsiAuthoringDatabase(Bytes.New(1));}"].iter().enumerate(){let path=format!("Bad{i}.wang");fs::write(d.join(&path),bad).unwrap();let out=cli(d,&["check",&path],"0");assert!(!out.status.success(),"{out:?}");}
    for (mode,target) in [("0","x86_64-unknown-linux-musl"),("1","x86_64-pc-windows-msvc")]{let denied=cli(d,&["build","Main.wang","--target",target,"-o","denied"],mode);assert!(!denied.status.success(),"{denied:?}");assert!(!d.join("denied").exists());}
    let build=cli(d,&["build","Main.wang","--target","x86_64-pc-windows-msvc","--no-plugins","-o","out"],"0");assert!(build.status.success(),"{build:?}");let pe=fs::read(d.join("out/Main.exe")).unwrap();assert_eq!(&pe[..2],b"MZ");
}
