//! Exact font-only stock0 Apple source provider. VM/WBC explicitly unavailable.
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
#[allow(dead_code)] mod support;
struct Scratch(PathBuf);
impl Scratch{fn new()->Self{Self(support::exclusive_temp_dir("stock-font-provider"))}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn cli_mode(dir:&Path,args:&[&str],mode:&str)->Output{Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(dir).env_clear().env("HOME",dir.join("home")).env("PATH","").env("CWANG",mode).env("WANG_HOME",dir.join("wang-home")).args(args).output().unwrap()}
fn cli(dir:&Path,args:&[&str])->Output{cli_mode(dir,args,"0")}
const UNAVAILABLE:&str=r#"fn main(){
    AssertEq(Result.ErrorOr(Sys.FontFaceBegin(12,"",0),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceAppend(1,0,Bytes.New(0)),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceFinish(1),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceAbort(1),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceClose(1),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceInfo(1),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceShape(1,48,1,1281455214,"en",Bytes.New(0),"A",0),""),"Unsupported");
    AssertEq(Result.ErrorOr(Sys.FontFaceRaster(1,1,48,0,0,0),""),"Unsupported");
    Io.Println("font-provider-unavailable");
}"#;
#[test]fn font_vm_wbc_and_wrong_types_fail_closed(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("Main.wang"),UNAVAILABLE).unwrap();
    let vm=cli(d,&["run","Main.wang"]);assert!(vm.status.success(),"{vm:?}");assert_eq!(vm.stdout,b"font-provider-unavailable\n");
    support::wbc_archive(d,"Main.wang","probe.wanglib");let wbc=cli(d,&["run","probe.wanglib"]);assert!(wbc.status.success(),"{wbc:?}");assert_eq!(wbc.stdout,vm.stdout);
    use wang_core::hybrid::{Lib2Image,Lib2Error,Op,bytecode::*,vm::HybridRegistry};
    let bytes=fs::read(d.join("probe.wanglib")).unwrap();let image=Lib2Image::decode(&bytes).unwrap();let ids:std::collections::BTreeSet<_>=image.code.methods.iter().flat_map(|m|&m.code).filter(|i|i.op==Op::CallBuiltin).map(|i|i.imm).collect();
    assert!((852..=859).all(|id|ids.contains(&id)&&builtin_sig(id).is_some()));assert_eq!(BUILTIN_FONT_FACE_BEGIN,852);assert_eq!(BUILTIN_FONT_FACE_RASTER,859);
    let mut missing=Lib2Image::decode(&bytes).unwrap();missing.required_capabilities.retain(|cap|cap!="Sys");assert!(matches!(Lib2Image::decode(&missing.encode().unwrap()),Err(Lib2Error::InvalidCapabilities(_))));
    let mut forged=Lib2Image::decode(&bytes).unwrap();forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_FONT_FACE_BEGIN).unwrap().imm=BUILTIN_FONT_FACE_RASTER;assert!(HybridRegistry::new().load(&forged.encode().unwrap()).is_err());
    for(i,bad)in ["fn main(){const n:int32=12;Sys.FontFaceBegin(n,\"\",0);}","fn main(){Sys.FontFaceAppend(1,0,\"bytes\");}","fn main(){const b=Bytes.New(8);const v=b.View();Sys.FontFaceAppend(1,0,v);}","fn main(){Sys.FontFaceShape(1,48,1,0,Bytes.New(0),Bytes.New(0),\"A\",0);}","fn main(){const n:int64=48;Sys.FontFaceRaster(1,1,n,0,0,0);}"].iter().enumerate(){let path=format!("Bad{i}.wang");fs::write(d.join(&path),bad).unwrap();assert!(!cli(d,&["check",&path]).status.success());}
    for(target,out)in [("x86_64-unknown-linux-musl","linux"),("x86_64-pc-windows-msvc","win")]{let denied=cli(d,&["build","Main.wang","--target",target,"-o",out]);assert!(!denied.status.success(),"{denied:?}");assert!(!d.join(out).exists());}
    let denied=cli_mode(d,&["build","Main.wang","--target","aarch64-apple-darwin","-o","external"],"1");assert!(!denied.status.success(),"{denied:?}");assert!(!d.join("external").exists());
}
#[cfg(all(target_os="macos",target_arch="aarch64"))]
#[test]fn stock_font_actual_synthetic_cff_and_plain_profile(){
    let s=Scratch::new();let d=&s.0;fs::create_dir_all(d.join("home")).unwrap();fs::write(d.join("SyntheticProbe.wang"),include_str!("fixtures/font-stock/SyntheticProbe.wang")).unwrap();
    let check=cli(d,&["check","SyntheticProbe.wang"]);assert!(check.status.success(),"{check:?}");let build=cli(d,&["build","SyntheticProbe.wang","--no-plugins","-o","out"]);assert!(build.status.success(),"{build:?}");
    let image=d.join("out/SyntheticProbe");let native=Command::new(&image).current_dir(d).env_clear().env("HOME",d.join("home")).env("PATH","").env("CWANG","0").output().unwrap();assert!(native.status.success(),"{native:?}");assert_eq!(native.stdout,b"stock0 synthetic CFF face/shape/hinted grayscale/upload/close PASS\n");
    let marker=b"This software is based in part on the work of the FreeType Team.";let bytes=fs::read(&image).unwrap();assert!(bytes.windows(marker.len()).any(|b|b==marker));
    fs::write(d.join("Plain.wang"),"fn main(){Io.Println(\"plain\");}").unwrap();let plain=cli(d,&["build","Plain.wang","--no-plugins","-o","plain"]);assert!(plain.status.success(),"{plain:?}");assert!(!fs::read(d.join("plain/Plain")).unwrap().windows(marker.len()).any(|b|b==marker));
    // The same real synthetic face remains valid after signature verification;
    // exercise both newly admitted provider unions under empty PATH.
    let source=include_str!("fixtures/font-stock/SyntheticProbe.wang");
    let secure=r#"const key=Crypto.HexDecodeBytes("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");const sig=Crypto.HexDecodeBytes("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"+"5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b");Assert(Result.UnwrapOr(Crypto.VerifyEd25519(key,Bytes.New(0),sig),false));Assert(!Result.UnwrapOr(Crypto.VerifyEd25519(key,Bytes.New(1),sig),true));"#;
    for (name,gui) in [("FontSecure",false),("GuiFontSecure",true)]{
        let graphics=if gui{r#"const surface=Result.UnwrapOr(Sys.GuiSurfaceOpen(24,16,1,0),0 as int64);Assert(surface>0);const rgba=Bytes.New(448);for i in 0..112{rgba[i*4]=255;rgba[i*4+1]=255;rgba[i*4+2]=255;rgba[i*4+3]=mask[28+i];}const tex=Result.UnwrapOr(Sys.GuiTextureUpload(surface,8,14,rgba),0 as int64);Assert(tex>0);Assert(Result.UnwrapOr(Sys.GuiTextureClose(surface,tex),false));Assert(Result.UnwrapOr(Sys.GuiSurfaceClose(surface),false));"#}else{""};
        let mixed=source.replacen("const info=",&format!("{secure} const info="),1).replacen("const incomplete=",&format!("{graphics} const incomplete="),1);
        let file=format!("{name}.wang");let out=format!("out-{name}");fs::write(d.join(&file),mixed).unwrap();let b=cli(d,&["build",&file,"--no-plugins","-o",&out]);assert!(b.status.success(),"{b:?}");let exe=d.join(out).join(name);let actual=Command::new(&exe).current_dir(d).env_clear().env("HOME",d.join("home")).env("PATH","").env("CWANG","0").output().unwrap();assert!(actual.status.success(),"{actual:?}");assert_eq!(actual.stdout,native.stdout);let bytes=fs::read(exe).unwrap();assert!(bytes.windows(marker.len()).any(|w|w==marker));assert!(bytes.windows(b"Wang official Apple arm64 secure stock runtime notices".len()).any(|w|w==b"Wang official Apple arm64 secure stock runtime notices"));
    }
}
