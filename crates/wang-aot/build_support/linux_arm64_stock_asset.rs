use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use sha2::{Digest,Sha256};
fn regular_bytes(p:&Path)->Result<Vec<u8>,String>{
    if !fs::symlink_metadata(p).map_err(|e|e.to_string())?.file_type().is_file(){
        return Err(format!("non-regular Linux ARM64 provider input {}",p.display()));
    }
    fs::read(p).map_err(|e|e.to_string())
}
fn regular_text(p:&Path)->Result<String,String>{String::from_utf8(regular_bytes(p)?).map_err(|e|e.to_string())}
pub fn validate(root:&Path)->Result<(),String>{
    let source=root.join("src");
    let manifest=root.join("assets/runtime-arm64-linux-musl.sources");
    let asset=root.join("assets/runtime-arm64-linux-musl.elf");
    let hash=root.join("assets/runtime-arm64-linux-musl.sha256");
    for p in [&manifest,&asset,&hash] {println!("cargo:rerun-if-changed={}",p.display());}
    let image=regular_bytes(&asset)?;
    if image.len()<64 || image.len()>4*1024*1024 || &image[..7]!=b"\x7fELF\x02\x01\x01"
        || u16::from_le_bytes([image[16],image[17]])!=3 || u16::from_le_bytes([image[18],image[19]])!=183 {
        return Err("stock Linux ARM64 asset must be bounded AArch64 ELF64 PIE".into());
    }
    let expected=regular_text(&hash)?;
    let actual=format!("{:x}",Sha256::digest(&image));
    if expected.trim()!=actual{return Err("runtime template hash differs".into());}
    let wanted=regular_text(&manifest)?;
    let receipt=root.join("assets/runtime-arm64-linux-musl.release.json");
    let notice=root.join("assets/stock-linux-arm64-NOTICES.txt");
    for p in [&receipt,&notice] {println!("cargo:rerun-if-changed={}",p.display());}
    let release=regular_text(&receipt)?;
    let notice_hash=format!("{:x}",Sha256::digest(regular_bytes(&notice)?));
    let manifest_hash=format!("{:x}",Sha256::digest(wanted.as_bytes()));
    let renderer=root.parent().and_then(Path::parent).ok_or("stock Linux repository root missing")?.join("scripts/build-aot-linux-arm64-stock.py");
    println!("cargo:rerun-if-changed={}",renderer.display());
    let renderer_hash=format!("{:x}",Sha256::digest(regular_bytes(&renderer)?));
    // The maintainer renderer emits one exact canonical field per line.
    // Reject ambiguous/mismatched receipt fields; no release-time tool is
    // sought on the user's machine.
    for (key,value) in [("asset_sha256",&actual),("notices_sha256",&notice_hash),("source_manifest_sha256",&manifest_hash),("renderer_sha256",&renderer_hash)] {
        let field=format!("  \"{key}\": ");
        let mut lines=release.lines().filter_map(|l|l.strip_prefix(&field));
        let want=format!("\"{value}\",");
        if lines.next()!=Some(want.as_str()) || lines.next().is_some(){return Err(format!("stock Linux release receipt mismatch: {key}"));}
    }
    for (key,value) in [("format","\"wang-stock-linux-release/1\""),("target","\"aarch64-unknown-linux-musl\""),("maximum_kernel_page","65536"),("repeat_link_equal","true")] {
        let field=format!("  \"{key}\": ");
        let mut rows=release.lines().filter_map(|l|l.strip_prefix(&field));
        let comma=format!("{value},");
        if !matches!(rows.next(),Some(row) if row==value || row==comma) || rows.next().is_some() {return Err(format!("ARM64 release receipt mismatch: {key}"));}
    }
    let bytes=format!("  \"asset_bytes\": {},",image.len());
    if release.lines().filter(|x|x.starts_with("  \"asset_bytes\": ")).collect::<Vec<_>>() != vec![bytes.as_str()] {return Err("ARM64 asset length mismatch".into());}
    let mut kind=release.lines().filter_map(|line|line.strip_prefix("  \"kind\": "));
    if kind.next()!=Some("\"static-pie-relro-qualification\",")||kind.next().is_some(){return Err("invalid Linux PIE release kind".into());}
    let mut entries=BTreeMap::new();
    for line in wanted.lines(){
        let (h,n)=line.split_once("  ").ok_or("invalid stock runtime source manifest")?;
        if h.len()!=64 || !h.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()) ||
            n.is_empty() || n=="." || n==".." || !n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)) ||
            entries.insert(n,h).is_some(){return Err("invalid or duplicate stock runtime source manifest member".into());}
    }
    let mut todo:Vec<String>=["runtime.c","runtime_types.c","log_runtime.c","linux_stock_start.c","linux_stock_slots_aarch64.S","linux_stock_seal_aarch64.c"].into_iter().map(str::to_owned).collect();
    let mut seen=BTreeSet::new();
    while let Some(n)=todo.pop(){
        if !seen.insert(n.clone()){continue;}
        if n.is_empty() || n=="." || n==".." || !n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)) {return Err("invalid included source name".into());}
        let p=source.join(&n);
        println!("cargo:rerun-if-changed={}",p.display());
        let bytes=regular_bytes(&p).map_err(|e|format!("{n}: {e}"))?;
        let actual=format!("{:x}",Sha256::digest(&bytes));
        if entries.get(n.as_str())!=Some(&actual.as_str()){return Err(format!("stale stock Linux runtime input {n}; regenerate at release time"));}
        let text=String::from_utf8(bytes).map_err(|_|format!("invalid source {n}"))?;
        for line in text.lines(){
            let Some(directive)=line.trim_start().strip_prefix('#') else{continue};
            let Some(arg)=directive.trim_start().strip_prefix("include") else{continue};
            let Some(arg)=arg.trim_start().strip_prefix('"') else{continue};
            let name=arg.split_once('"').ok_or("unterminated quoted include")?.0;
            todo.push(name.into());
        }
    }
    if seen.len()!=entries.len(){return Err("stock runtime source manifest contains unused members".into());}
    Ok(())
}
