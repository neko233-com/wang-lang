use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use sha2::{Digest,Sha256};
use object::{Architecture,BinaryFormat,Object,ObjectKind,ObjectSymbol,SymbolSection};
// Exact reviewed prior 270 names plus the three typed portable exports.
const ORDINARY_EXPORT_COUNT:usize=273;
const ORDINARY_EXPORT_SHA256:&str="ecc5cdf57b9bca06be279f1568ceb331249d25c603761b433f38006f44775ae9";
fn validate_ordinary_exports(data:&[u8])->Result<(),String>{
    let file=object::File::parse(data).map_err(|e|e.to_string())?;
    if file.format()!=BinaryFormat::MachO||file.architecture()!=Architecture::Aarch64||file.kind()!=ObjectKind::Executable{return Err("stock Apple export architecture".into());}
    let mut names=BTreeSet::new();for symbol in file.symbols(){if symbol.is_global()&&matches!(symbol.section(),SymbolSection::Section(_)){let name=symbol.name().map_err(|e|e.to_string())?;if name.is_empty()||!names.insert(name){return Err("duplicate stock Apple global export".into());}}}
    let exact=names.iter().map(|n|format!("{n}\n")).collect::<String>();
    if names.len()!=ORDINARY_EXPORT_COUNT||format!("{:x}",Sha256::digest(exact.as_bytes()))!=ORDINARY_EXPORT_SHA256{return Err("unreviewed stock Apple ordinary global export set".into());}
    Ok(())
}
pub fn validate(root:&Path)->Result<(),String>{
    let source=root.join("src");
    let manifest=root.join("assets/runtime-arm64-macos.sources");
    let asset=root.join("assets/runtime-arm64-macos.macho");
    let hash=root.join("assets/runtime-arm64-macos.sha256");
    for p in [&manifest,&asset,&hash] {println!("cargo:rerun-if-changed={}",p.display());}
    let expected=fs::read_to_string(&hash).map_err(|e|e.to_string())?;
    let data=fs::read(&asset).map_err(|e|e.to_string())?;let actual=format!("{:x}",Sha256::digest(&data));validate_ordinary_exports(&data)?;
    if expected.trim()!=actual{return Err("runtime template hash differs".into());}
    let wanted=fs::read_to_string(&manifest).map_err(|e|e.to_string())?;
    let receipt=root.join("assets/runtime-arm64-macos.release.json");
    let notice=root.join("assets/stock-apple-NOTICES.txt");
    for p in [&receipt,&notice] {println!("cargo:rerun-if-changed={}",p.display());}
    let release=fs::read_to_string(receipt).map_err(|e|e.to_string())?;
    let notice_hash=format!("{:x}",Sha256::digest(fs::read(notice).map_err(|e|e.to_string())?));
    let manifest_hash=format!("{:x}",Sha256::digest(wanted.as_bytes()));
    let renderer=root.parent().and_then(Path::parent).ok_or("stock Apple source root")?.join("scripts/build-aot-apple-stock.py");println!("cargo:rerun-if-changed={}",renderer.display());let renderer_hash=format!("{:x}",Sha256::digest(fs::read(&renderer).map_err(|e|e.to_string())?));
    let export_hash=ORDINARY_EXPORT_SHA256.to_owned();
    // The maintainer renderer emits one exact canonical field per line.
    // Reject ambiguous/mismatched receipt fields; no release-time tool is
    // sought on the user's machine.
    for (key,value) in [("asset_sha256",&actual),("notices_sha256",&notice_hash),("source_manifest_sha256",&manifest_hash),("renderer_sha256",&renderer_hash),("exact_export_names_sha256",&export_hash)] {
        let field=format!("  \"{key}\": ");
        let mut lines=release.lines().filter_map(|l|l.strip_prefix(&field));
        let want=format!("\"{value}\",");
        if lines.next()!=Some(want.as_str()) || lines.next().is_some(){return Err(format!("stock Apple release receipt mismatch: {key}"));}
    }
    for (key,value) in [("layout","\"sparse-virtual-user-segments/1\","),("repeat_link_equal","true,"),("sdk_stubs_redistributed","false,"),("slots_bytes_each","16384,"),("virtual_slot_capacity_bytes_each","4194304,"),("exact_export_count","273,")] {
        let prefix=format!("  \"{key}\": ");let mut fields=release.lines().filter_map(|line|line.strip_prefix(&prefix));if fields.next()!=Some(value)||fields.next().is_some(){return Err(format!("stock Apple scalable receipt mismatch: {key}"));}
    }
    let mut entries=BTreeMap::new();
    for line in wanted.lines(){
        let (h,n)=line.split_once("  ").ok_or("invalid stock runtime source manifest")?;
        if h.len()!=64 || !h.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()) ||
            n.is_empty() || n=="." || n==".." || !n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)) ||
            entries.insert(n,h).is_some(){return Err("invalid or duplicate stock runtime source manifest member".into());}
    }
    let mut todo:Vec<String>=["runtime.c","runtime_types.c","log_runtime.c","apple_stock_slots.S"].into_iter().map(str::to_owned).collect();
    let mut seen=BTreeSet::new();
    while let Some(n)=todo.pop(){
        if !seen.insert(n.clone()){continue;}
        if n.is_empty() || n=="." || n==".." || !n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)) {return Err("invalid included source name".into());}
        let p=source.join(&n);
        println!("cargo:rerun-if-changed={}",p.display());
        let bytes=fs::read(&p).map_err(|e|format!("{n}: {e}"))?;
        let actual=format!("{:x}",Sha256::digest(&bytes));
        if entries.get(n.as_str())!=Some(&actual.as_str()){return Err(format!("stale stock Apple runtime input {n}; regenerate at release time"));}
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
