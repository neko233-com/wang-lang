//! Test-only checked-source emitted-object witness. No link, execution,
//! provider asset, public native route or old selector replacement.
use super::*;
use object::{Architecture,BinaryFormat,Object,ObjectKind,ObjectSymbol};
#[path="../../wang-core/src/native_graphics_v1.rs"]
mod authority;
use authority::{Import,Requirement};

#[derive(Debug,Default)]
struct Collected {
    graphics:BTreeSet<&'static str>,
    other:BTreeSet<&'static str>,
}
fn collect(bytes:&[u8])->Result<Collected,String>{
    let f=object::File::parse(bytes).map_err(|e|e.to_string())?;
    let macho=f.format()==BinaryFormat::MachO;
    let mut out=Collected::default();
    // First collect the distinct graphics family and reserved malformed names.
    for s in f.symbols().filter(|s|s.is_undefined()){
        let raw=s.name().map_err(|_|"invalid graphics object symbol")?;
        match authority::classify_import(raw,macho){
            Import::Graphics(op)=>{out.graphics.insert(op.symbol);},
            Import::Refused=>return Err("E_GRAPHICS_RAW_IMPORT: reserved graphics dispatcher".into()),
            Import::Unrelated=>{},
        }
    }
    if out.graphics.is_empty(){return Ok(out);}
    // Only a graphics-active object enters this new scan. Collect distinct
    // families from the actual exact tables, not the old target-specific
    // selectors (which intentionally refuse certain non-graphics mixes).
    // This covers every provider family in require_stock_official_provider:
    // old offscreen surface/D3D12, CPU window, font, MSI, secure/Ed/TLS/H2/H3.
    for s in f.symbols().filter(|s|s.is_undefined()){
        let raw=s.name().map_err(|_|"invalid graphics object symbol")?;
        let n=if macho {raw.strip_prefix('_').unwrap_or(raw)} else {raw};
        if authority::symbol(n).is_some(){continue;}
        let family=if gui_stock_abi::expected_arity(n).is_some(){Some("Surface")}
            else if win_cpu_window_stock::listed(n){Some("Window")}
            else if font_stock_abi::expected_arity(n).is_some(){Some("Font")}
            else if msi_stock_abi::expected_arity(n).is_some(){Some("Msi")}
            else if secure_stock_abi::expected_arity(n).is_some(){Some("Secure")}
            else{None};
        if let Some(family)=family{
            if macho&&!raw.starts_with('_'){return Err("E_GRAPHICS_RAW_IMPORT: object symbol spelling".into());}
            out.other.insert(family);
            continue;
        }
        let reserved=raw.trim_start_matches('_');
        if ["wang_gui_","wang_font_","wang_msi_","wang_tls_","wang_h2_","wang_h3_",
            "wang_crypto_verify_","wg_","wg3_","wmsi_","Msi","imp_Msi","objc_","OBJC_","MTL","FT_","hb_"]
            .iter().any(|prefix|reserved.starts_with(prefix)){
            return Err("E_GRAPHICS_RAW_IMPORT: unknown or raw provider symbol".into());
        }
    }
    Ok(out)
}
pub(super) fn deny_before_legacy(bytes:&[u8],stock_apple:bool)->Result<(),String>{
    let all=collect(bytes)?;
    if all.graphics.is_empty(){return Ok(());}
    let f=object::File::parse(bytes).map_err(|e|e.to_string())?;
    let apple=f.format()==BinaryFormat::MachO&&f.architecture()==Architecture::Aarch64&&f.kind()==ObjectKind::Relocatable;
    match authority::requirement(true,stock_apple,if apple{"aarch64-apple-darwin"}else{""},!all.other.is_empty()){
        Requirement::NeedsAppleArm64StockGraphicsV1=>Err("E_GRAPHICS_ASSET_UNAVAILABLE: no authenticated stock graphics asset".into()),
        Requirement::MixedProfile=>Err("E_GRAPHICS_MIXED_PROFILE: separate verified combined asset required".into()),
        _=>Err("E_GRAPHICS_UNSUPPORTED_TARGET: Apple arm64 stock0 only; no fallback".into()),
    }
}
pub(super) fn import_shape(symbol:&str,params:&[ClType],returns:&[ClType])->bool{
    let lane=|t:ClType|if t==types::I64{authority::Physical::I64}else{authority::Physical::Other};
    authority::matches_physical(symbol,&params.iter().copied().map(lane).collect::<Vec<_>>(),
        &returns.iter().copied().map(lane).collect::<Vec<_>>())
}
pub(super) use authority::{lookup,Logical};
fn build(case:wang_core::private_graphics_witness::Fixture)->Build{
    let program=wang_core::private_graphics_witness::checked_fixture(case).unwrap();
    Build::from_checked(program,PathBuf::new(),"private_graphics_witness","0.1.0")
}
fn emit(build:&Build,target:&str,stock:bool,permit:bool)->Result<Vec<u8>,String>{
    let mut compiler=AotCompiler::new(build,false,Some(target),Vec::new(),false)?;
    compiler.stock_no_external_ffi=stock;
    compiler.graphics_object_witness=permit;
    compiler.compile().map(|x|x.0)
}
fn minimal_object(names:&[&str])->Vec<u8>{
    // Inert symbol-only control for MSI, which cannot be lowered on Apple,
    // and reserved raw symbols. Real checked emitted positive/mixed objects
    // are separately produced below, never modified or executed.
    let mut out=Vec::new();let mut namestr=vec![0];let mut symbols=Vec::new();
    for n in names{
        symbols.extend((namestr.len() as u32).to_le_bytes());symbols.extend([1,0,0,0]);
        symbols.extend(0u64.to_le_bytes());namestr.extend(n.as_bytes());namestr.push(0);
    }
    for n in [0xfeedfacfu32,0x0100000c,0,1,1,24,0,0,2,24,56,names.len() as u32,56+symbols.len() as u32,namestr.len() as u32]{
        out.extend(n.to_le_bytes());
    }
    out.extend(symbols);out.extend(namestr);out
}
#[test]
#[ignore="explicit private checked-source object-only witness; no linking or execution"]
fn checked_graphics_object_witness(){
    use wang_core::private_graphics_witness::{self as core,Fixture};
    assert!(core::ordinary_refuses());
    for case in [Fixture::BadType,Fixture::BadArity,Fixture::BadReturn]{
        assert!(core::checked_fixture(case).is_err(),"{case:?}");
    }
    let target="aarch64-apple-darwin";
    let build=build(Fixture::Valid);
    let obj=emit(&build,target,true,true).unwrap();
    let f=object::File::parse(obj.as_slice()).unwrap();
    assert_eq!(f.format(),BinaryFormat::MachO);assert_eq!(f.architecture(),Architecture::Aarch64);
    assert_eq!(f.kind(),ObjectKind::Relocatable);
    let all=collect(&obj).unwrap();
    assert_eq!(all.graphics,BTreeSet::from(["wang_graphics_open","wang_graphics_upload","wang_graphics_submit",
        "wang_graphics_readback","wang_graphics_retire","wang_graphics_close"]));assert!(all.other.is_empty());
    // Real old admission entry point must refuse a graphics object before any
    // legacy early return because no authenticated graphics asset exists.
    let error=require_stock_official_provider(&obj,false,false,true,false,false).unwrap_err();
    assert!(error.to_string().contains("E_GRAPHICS_ASSET_UNAVAILABLE"),"{error}");
    assert!(emit(&build,target,true,false).unwrap_err().contains("E_GRAPHICS_WITNESS_DISABLED"));
    assert!(emit(&build,target,false,true).unwrap_err().contains("E_GRAPHICS_UNSUPPORTED_TARGET"));
    assert!(emit(&build,"x86_64-unknown-linux-gnu",true,true).unwrap_err().contains("E_GRAPHICS_UNSUPPORTED_TARGET"));
    let mixed=emit(&self::build(Fixture::Mixed),target,true,true).unwrap();
    let admission=collect(&mixed).unwrap();
    assert_eq!(admission.other,BTreeSet::from(["Surface","Window","Font","Secure"]));
    let error=require_stock_official_provider(&mixed,false,false,true,false,false).unwrap_err();
    assert!(error.to_string().contains("E_GRAPHICS_MIXED_PROFILE"),"{error}");
    let msi=minimal_object(&["_wang_graphics_open","_wang_msi_authoring_database"]);
    assert_eq!(collect(&msi).unwrap().other,BTreeSet::from(["Msi"]));
    assert!(deny_before_legacy(&msi,true).unwrap_err().contains("E_GRAPHICS_MIXED_PROFILE"));
    for raw in ["_wg_graphics_open","_wang_graphics_unknown","_MTLCreateSystemDefaultDevice",
                "_wang_gui_unknown","_wang_font_unknown","_wang_tls_unknown","_wang_msi_unknown"] {
        assert!(deny_before_legacy(&minimal_object(&["_wang_graphics_open",raw]),true).unwrap_err().contains("E_GRAPHICS_RAW_IMPORT"),"{raw}");
    }
    let raw=emit(&self::build(Fixture::RawFfi),target,true,true).unwrap_err();
    assert!(raw.contains("CWANG=1"),"{raw}");
    println!("checked graphics six imports, mixed five provider families, unsupported and raw gates; object only {} bytes",obj.len());
}
