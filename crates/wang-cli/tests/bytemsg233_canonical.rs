//! Exact generated canonical import and small pinned-wire regression on stock0.
#[allow(dead_code)]
mod support;
use std::{fs, path::{Path, PathBuf}, process::Command};
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); } }
fn cli(root:&Path,args:&[&str])->std::process::Output {
    let out=Command::new(env!("CARGO_BIN_EXE_wang")).current_dir(root).env("CWANG","0")
        .env("WANG_SANDBOX",root).env("TMPDIR",root).env("TEMP",root).env("TMP",root)
        .args(args).output().expect("Wang CLI");
    assert!(out.status.success(),"{:?}: {}{}",args,String::from_utf8_lossy(&out.stdout),String::from_utf8_lossy(&out.stderr));out
}
#[test]
fn canonical_bytemsg_generated_wire() {
    let s=Scratch(support::exclusive_temp_dir("bytemsg-canonical"));
    fs::write(s.0.join("stamp.bmsg.json"),r#"{"schema":"bymsg/v1","Stamp":{"packetId":12,"Tick":"uint32"}}"#).unwrap();
    let generated=cli(&s.0,&["bytemsg233","stamp.bmsg.json"]);
    assert!(generated.stderr.is_empty());let code=String::from_utf8(generated.stdout).unwrap();
    assert!(code.contains("import Binary;")&&code.contains("Binary.put_uvarint(")&&code.contains("Binary.read_uvarint_window("));
    assert!(!code.contains("binary.")&&!code.contains("import binary;"));
    fs::write(s.0.join("Codec.wang"),code).unwrap();
    fs::write(s.0.join("Wire.test.wang"),r#"import "Codec.wang" as Codec;
@Test fn StampWire(){
    AssertEq(Codec.PacketId(),12);
    const stamp=new Codec.ByteMsg_Stamp{v_Tick:300};
    const out=Bytes.New(3);
    AssertEq(Codec.Append(out,0,stamp),3);
    AssertEq(Crypto.HexEncode(out),"08ac02");
    const read=Codec.Decode(out,0,3);
    Assert(read.ok);AssertEq(read.value.v_Tick,300);
    const bad=Codec.Decode(Crypto.HexDecodeBytes("08"),0,1);Assert(!bad.ok);
}"#).unwrap();
    cli(&s.0,&["check","Wire.test.wang","--ownership"]);
    cli(&s.0,&["test","Wire.test.wang","--strict","-j1"]);
    cli(&s.0,&["test","Wire.test.wang","--strict","--wbc","-j1"]);
    #[cfg(all(target_os="macos",target_arch="aarch64"))]
    cli(&s.0,&["test","Wire.test.wang","--strict","--native","-j1"]);
}
