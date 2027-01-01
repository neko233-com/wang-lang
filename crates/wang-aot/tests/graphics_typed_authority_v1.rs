//! Opt-in test-only object witness, no compiler integration or asset proof.
//! Intentionally ignored by default; no external object, linker or GPU.
#[path="../../wang-core/src/native_graphics_v1.rs"]
mod graphics;
#[path="../src/gui_stock_abi.rs"]
mod old_gui;
use graphics::{Import, Requirement};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSymbol};

fn u32le(b: &mut Vec<u8>, v: u32) { b.extend(v.to_le_bytes()); }
fn u64le(b: &mut Vec<u8>, v: u64) { b.extend(v.to_le_bytes()); }

// Minimal synthetic AArch64 Mach-O relocatable symbol table. No loadable
// code, section, relocation, dylib or execution. All nlist rows are exact
// external undefined imports; generated internally from fixed names below.
fn object(names: &[&str]) -> Vec<u8> {
    let mut out=Vec::new();
    let mut strings=vec![0];
    let mut symbols=Vec::new();
    for name in names {
        u32le(&mut symbols,strings.len() as u32);
        symbols.extend([1,0,0,0]);
        u64le(&mut symbols,0);
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
    }
    for n in [0xfeedfacf,0x0100000c,0,1,1,24,0,0] { u32le(&mut out,n); }
    for n in [2,24,56,names.len() as u32,56+symbols.len() as u32,strings.len() as u32] {
        u32le(&mut out,n);
    }
    out.extend(symbols);
    out.extend(strings);
    out
}

fn inspect(bytes: &[u8], stock0: bool, target: &str) -> Result<(Requirement,usize),String> {
    let file=object::File::parse(bytes).map_err(|e|e.to_string())?;
    if file.format()!=BinaryFormat::MachO || file.architecture()!=Architecture::Aarch64
        || file.kind()!=ObjectKind::Relocatable {
        return Err("not the expected synthetic Mach-O object".into());
    }
    let mut seen=std::collections::BTreeSet::new();
    for sym in file.symbols().filter(|s|s.is_undefined()){
        let name=sym.name().map_err(|_|"invalid symbol")?;
        match graphics::classify_import(name,true){
            Import::Graphics(op)=>{seen.insert(op.symbol);},
            Import::Refused=>return Err("reserved graphics import refused".into()),
            Import::Unrelated=>{},
        }
    }
    // Actual existing GUI import detector, not a complete inventory of every
    // old provider family. Future checked linker must obtain ALL such flags
    // before any early return, then independently authenticate its asset.
    let old=old_gui::provider_imports(bytes)?;
    Ok((graphics::requirement(!seen.is_empty(),stock0,target,old),seen.len()))
}

#[test]
#[ignore = "explicit standalone maintainer object witness; no provider activation"]
fn exact_graphics_import_object_requires_distinct_stock_asset() {
    let names=["_wang_graphics_open","_wang_graphics_upload","_wang_graphics_submit",
               "_wang_graphics_readback","_wang_graphics_retire","_wang_graphics_close"];
    let raw=object(&names);
    let target="aarch64-apple-darwin";
    assert_eq!(inspect(&raw,true,target).unwrap(),(Requirement::NeedsAppleArm64StockGraphicsV1,6));
    assert_eq!(inspect(&raw,false,target).unwrap(),(Requirement::UnsupportedTarget,6));
    assert_eq!(inspect(&raw,true,"x86_64-pc-windows-msvc").unwrap(),(Requirement::UnsupportedTarget,6));
    let mut both=names.to_vec(); both.push("_wang_gui_surface_open");
    assert_eq!(inspect(&object(&both),true,target).unwrap(),(Requirement::MixedProfile,6));
    assert_eq!(inspect(&object(&["_wang_gui_surface_open"]),true,target).unwrap(),(Requirement::Unrelated,0));
    for raw in ["_wang_graphics_unknown","wang_graphics_open","_wg_graphics_open",
                "_wg3_parse_frame","__wang_graphics_open"] {
        assert!(inspect(&object(&[raw]),true,target).is_err(),"{raw}");
    }
    assert!(inspect(&raw[..31],true,target).is_err());
}
