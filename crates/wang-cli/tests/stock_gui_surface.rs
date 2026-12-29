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
    AssertEq(Result.ErrorOr(Sys.GuiTextureUpload(1,2,2,Bytes.New(16)),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.GuiTextureClose(1,2),""),"Unsupported");
    Io.Println("gui-provider-unavailable");
}"#;
#[test]fn gui_surface_vm_wbc_and_wrong_types_fail_closed(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("Main.wang"),UNAVAILABLE).unwrap();
    let vm=cli(d,&["run","Main.wang"]);assert!(vm.status.success(),"{vm:?}");assert_eq!(vm.stdout,b"gui-provider-unavailable\n");
    support::wbc_archive(d,"Main.wang","probe.wanglib");let wbc=cli(d,&["run","probe.wanglib"]);assert!(wbc.status.success(),"{wbc:?}");assert_eq!(wbc.stdout,vm.stdout);
    use wang_core::hybrid::{Lib2Image,Lib2Error,Op,bytecode::{BUILTIN_GUI_SURFACE_OPEN,BUILTIN_GUI_SUBMIT_FRAME,BUILTIN_GUI_READBACK,BUILTIN_GUI_SURFACE_CLOSE,BUILTIN_GUI_TEXTURE_UPLOAD,BUILTIN_GUI_TEXTURE_CLOSE},vm::HybridRegistry};
    let bytes=fs::read(d.join("probe.wanglib")).unwrap();let image=Lib2Image::decode(&bytes).unwrap();let ids:std::collections::BTreeSet<_>=image.code.methods.iter().flat_map(|m|&m.code).filter(|i|i.op==Op::CallBuiltin).map(|i|i.imm).collect();
    assert!([BUILTIN_GUI_SURFACE_OPEN,BUILTIN_GUI_SUBMIT_FRAME,BUILTIN_GUI_READBACK,BUILTIN_GUI_SURFACE_CLOSE,BUILTIN_GUI_TEXTURE_UPLOAD,BUILTIN_GUI_TEXTURE_CLOSE].iter().all(|id|ids.contains(id)));
    let mut missing=Lib2Image::decode(&bytes).unwrap();missing.required_capabilities.retain(|cap|cap!="Sys");assert!(matches!(Lib2Image::decode(&missing.encode().unwrap()),Err(Lib2Error::InvalidCapabilities(_))));
    let mut forged=Lib2Image::decode(&bytes).unwrap();forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_GUI_SURFACE_OPEN).unwrap().imm=u32::MAX;assert!(HybridRegistry::new().load(&forged.encode().unwrap()).is_err());
    let mut wrong=Lib2Image::decode(&bytes).unwrap();wrong.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_GUI_SURFACE_OPEN).unwrap().imm=BUILTIN_GUI_SUBMIT_FRAME;assert!(HybridRegistry::new().load(&wrong.encode().unwrap()).is_err());
    for (i,bad) in ["fn main(){const n:int64=1;Sys.GuiSurfaceOpen(n,1,1,0);}","fn main(){const n:int32=1;Sys.GuiReadback(n,10);}","fn main(){Sys.GuiSubmitFrame(1,\"fake bytes\");}","fn main(){Sys.GuiSurfaceOpen(1,2,3);}","fn main(){Sys.GuiTextureUpload(1,2,2,\"fake\");}","fn main(){const h:int32=1;Sys.GuiTextureClose(h,2);}"].iter().enumerate(){let path=format!("Bad{i}.wang");fs::write(d.join(&path),bad).unwrap();let out=cli(d,&["check",&path]);assert!(!out.status.success(),"{out:?}");}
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

#[cfg(all(target_os="macos",target_arch="aarch64"))]
#[test]fn stock_gui_texture_actual_v2_and_combined_secure_profile(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();let source=include_str!("fixtures/gui-stock-surface/TextureProbe.wang");fs::write(d.join("TextureProbe.wang"),source).unwrap();
    let check=cli(d,&["check","TextureProbe.wang"]);assert!(check.status.success(),"{check:?}");let build=cli(d,&["build","TextureProbe.wang","--no-plugins","-o","out"]);assert!(build.status.success(),"{build:?}");
    let run=|image:&Path|Command::new(image).current_dir(d).env_clear().env("HOME",d.join("home")).env("PATH","").env("CWANG","0").output().unwrap();let native=run(&d.join("out/TextureProbe"));assert!(native.status.success(),"{native:?}");assert!(String::from_utf8_lossy(&native.stdout).starts_with("stock0 actual Metal v2 texture RGBA "),"{native:?}");
    // Exact RFC8032 test vector for the existing secure provider; same actual
    // textured app compiled with the regenerated combined GUI+secure union.
    let mixed=source.replacen("fn main(){",r#"fn main(){
        const key=Crypto.HexDecodeBytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        const sig=Crypto.HexDecodeBytes("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"+"5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b");
        Assert(Result.UnwrapOr(Crypto.VerifyEd25519(key,Bytes.New(0),sig),false));
    "#,1);
    fs::write(d.join("Mixed.wang"),mixed).unwrap();let mixed_build=cli(d,&["build","Mixed.wang","--no-plugins","-o","mixed"]);assert!(mixed_build.status.success(),"{mixed_build:?}");let both=run(&d.join("mixed/Mixed"));assert!(both.status.success(),"{both:?}");assert_eq!(both.stdout,native.stdout);assert!(fs::metadata(d.join("mixed/Mixed")).unwrap().len()>fs::metadata(d.join("out/TextureProbe")).unwrap().len());
}

#[test]fn append_only_wbc_builtin_numeric_ids_are_unique(){
    let source=include_str!("../../wang-core/src/hybrid/bytecode.rs");let mut ids=std::collections::BTreeMap::new();
    for line in source.lines(){let Some(tail)=line.trim().strip_prefix("pub const BUILTIN_")else{continue;};let Some((name,rest))=tail.split_once(':')else{continue;};if name.ends_with("_LIMIT"){continue;}let Some((ty,value))=rest.split_once('=')else{continue;};if ty.trim()!="u32"{continue;}let Ok(id)=value.trim().trim_end_matches(';').trim().parse::<u32>()else{continue;};assert!(ids.insert(id,name).is_none(),"duplicate WBC builtin numeric ID {id}: {name}");}
    assert_eq!(ids.get(&816),Some(&"USING_ACQUIRE_READER"));assert_eq!(ids.get(&821),Some(&"USING_READER_RANGE"));assert_eq!(ids.get(&822),Some(&"GUI_TEXTURE_UPLOAD"));assert_eq!(ids.get(&823),Some(&"GUI_TEXTURE_CLOSE"));
}
