//! Checked provenance of the opt-in compiler-owned Apple font template.
use std::{collections::BTreeMap,fs,path::Path};
use sha2::{Digest,Sha256};
use serde_json::{Value,json};
fn digest(b:impl AsRef<[u8]>)->String{format!("{:x}",Sha256::digest(b))}
fn read(p:&Path)->Result<Vec<u8>,String>{println!("cargo:rerun-if-changed={}",p.display());fs::read(p).map_err(|e|format!("{}: {e}",p.display()))}
fn manifest(bytes:&[u8])->Result<BTreeMap<String,String>,String>{let text=std::str::from_utf8(bytes).map_err(|_|"font source manifest UTF8")?;let mut m=BTreeMap::new();for line in text.lines(){let(h,n)=line.split_once("  ").ok_or("invalid font source row")?;if h.len()!=64||!h.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())||n.is_empty()||n=="."||n==".."||!n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))||m.insert(n.to_owned(),h.to_owned()).is_some(){return Err("invalid font source member".into());}}Ok(m)}
fn field(receipt:&Value,key:&str,want:Value)->Result<(),String>{if receipt.get(key)!=Some(&want){return Err(format!("font receipt mismatch: {key}"));}Ok(())}
fn hex_field(receipt:&Value,key:&str)->Result<(),String>{let s=receipt.get(key).and_then(Value::as_str).ok_or_else(||format!("font receipt missing {key}"))?;if s.len()!=64||!s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){return Err(format!("font receipt malformed {key}"));}Ok(())}
pub fn validate(root:&Path)->Result<(),String>{
    super::apple_stock_asset::validate(root)?;
    let src=root.join("src");let assets=root.join("assets");let repo=root.parent().and_then(Path::parent).ok_or("font source root")?;
    let base=read(&assets.join("runtime-arm64-macos.sources"))?;let mut expected=manifest(&base)?;
    for n in ["FontProvider.c","FontProvider.h","FontRuntime.inc","font_stock_abi.txt"]{expected.insert(n.to_owned(),digest(read(&src.join(n))?));}
    let sources=read(&assets.join("runtime-arm64-macos-font.sources"))?;if manifest(&sources)?!=expected{return Err("stale or unexpected font source closure".into());}
    let asset=read(&assets.join("runtime-arm64-macos-font.macho"))?;if asset.is_empty()||asset.len()>=8*1024*1024{return Err("font asset length".into());}
    let hash=digest(&asset);let expected_hash=read(&assets.join("runtime-arm64-macos-font.sha256"))?;if std::str::from_utf8(&expected_hash).map_err(|_|"font asset SHA UTF8")?.trim()!=hash{return Err("font asset hash mismatch".into());}
    let notices=read(&assets.join("stock-apple-font-NOTICES.txt"))?;if notices.is_empty()||notices.len()>1024*1024{return Err("font notices length".into());}
    let receipt_bytes=read(&assets.join("runtime-arm64-macos-font.release.json"))?;if receipt_bytes.len()>32768{return Err("font receipt size".into());}let receipt:Value=serde_json::from_slice(&receipt_bytes).map_err(|e|format!("font receipt JSON: {e}"))?;
    // Canonical sorted encoding rejects ambiguous duplicate keys or extra whitespace.
    let mut canonical=serde_json::to_string_pretty(&receipt).map_err(|e|e.to_string())?;canonical.push('\n');if canonical.as_bytes()!=receipt_bytes{return Err("font receipt not canonical".into());}
    for(k,v)in [("asset_sha256",hash),("notices_sha256",digest(notices)),("source_manifest_sha256",digest(sources)),("renderer_sha256",digest(read(&repo.join("scripts/build-aot-apple-font-stock.py"))?)),("base_renderer_sha256",digest(read(&repo.join("scripts/build-aot-apple-stock.py"))?)),("base_asset_sha256",digest(read(&assets.join("runtime-arm64-macos.macho"))?)),("provider_signature_sha256",expected["font_stock_abi.txt"].clone())]{field(&receipt,k,json!(v))?;}
    for(k,v)in [("format",json!("wang-stock-apple-font-release/1")),("target",json!("aarch64-apple-darwin")),("layout",json!("sparse-virtual-user-segments/1")),("provider_abi",json!("wang-font-stock-v1")),("asset_bytes",json!(asset.len())),("exact_export_count",json!(278)),("slots_bytes_each",json!(16384)),("virtual_slot_capacity_bytes_each",json!(4194304)),("repeat_link_equal",json!(true)),("remapped_build_paths",json!(true)),("sdk_stubs_redistributed",json!(false)),("system_imports",json!(["/usr/lib/libc++.1.dylib","/usr/lib/libSystem.B.dylib"]))]{field(&receipt,k,v)?;}
    field(&receipt,"source_archives",json!({"freetype-2.15.0.tar.xz":"93cd47eb719c325107f2d3cf087d06299e944c3b48a40b55537302304dea1dd5","harfbuzz-15.2.0.tar.xz":"e2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb","Unicode-LICENSE.txt":"e7a93b009565cfce55919a381437ac4db883e9da2126fa28b91d12732bc53d96"}))?;
    field(&receipt,"restricted_ft_options",json!({"ftoption.h":["2115ceb051433d1596a63649923ace29441debd9f10de43c4c61259fc7b81384","9d1a44111c66736ac3cba9ae98d5f30cca95753dfd5b605024943672e6280e24"],"ftmodule.h":["f695657e4a8b02427296414d144d9dafc5b073538718d5e0c4290ba9d318c579","f7161fc43a39175c4f2353c743cf2d6fc194220675b5090aef1b353b37edb3b9"]}))?;
    field(&receipt,"hb_compile_flags",json!("-DHB_CUSTOM_MALLOC -DHB_NO_GETENV -DHB_NO_SETLOCALE -DHB_NO_OPEN -DHB_NO_MMAP -DHB_BUFFER_MAX_LEN_FACTOR=8 -DHB_BUFFER_MAX_LEN_MIN=1024 -DHB_BUFFER_MAX_LEN_DEFAULT=8192 -DHB_BUFFER_MAX_OPS_FACTOR=8192 -DHB_BUFFER_MAX_OPS_MIN=524288 -DHB_BUFFER_MAX_OPS_DEFAULT=8388608"))?;
    let abi=read(&src.join("font_stock_abi.txt"))?;let abi=std::str::from_utf8(&abi).map_err(|_|"font ABI UTF8")?;let symbols:Vec<_>=abi.lines().map(|l|l.split_ascii_whitespace().next().unwrap_or("")).collect();if symbols.len()!=8||symbols.iter().any(|s|s.is_empty()){return Err("font ABI inventory".into());}field(&receipt,"provider_symbols",json!(symbols))?;
    field(&receipt,"library_config_hashes",json!({"ft-final/include/freetype/config/ftoption.h":"874f52a5f5de48e51083c3b8cb3df034cef0096d69ae515dde8f12eee9a5cfa1","ft-final/include/freetype/config/ftconfig.h":"2f8c64d2eaaaff98966291b17fe1ac9c4f286143989c770112d294bee8ae8bda"}))?;
    if !receipt.get("maintainer_exact_cache_reused").is_some_and(Value::is_boolean){return Err("font receipt missing exact library cache lineage".into());}
    field(&receipt,"freetype_archive_sha256",json!("7e60da25e8a3662dfc535628a9f48833c286c1ac772613ac7ecfe132bf2dc609"))?;
    field(&receipt,"harfbuzz_archive_sha256",json!("dfef7f48bedf628c397fdf83290fc0f788d5f9f908af95721c5857cfa60e0dfc"))?;
    hex_field(&receipt,"exact_export_names_sha256")?;
    Ok(())
}
