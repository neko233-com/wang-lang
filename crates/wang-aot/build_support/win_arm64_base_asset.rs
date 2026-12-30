//! Release-only Windows ARM64 base profile. No asset means no admission.
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
fn read(p:&Path,max:usize)->Result<Vec<u8>,String>{
    println!("cargo:rerun-if-changed={}",p.display());
    let m=fs::symlink_metadata(p).map_err(|e|format!("{}: {e}",p.display()))?;
    if !m.file_type().is_file()||m.len()==0||m.len()>max as u64{return Err(format!("invalid ARM64 provider input {}",p.display()));}
    let b=fs::read(p).map_err(|e|e.to_string())?;if b.len()!=m.len() as usize{return Err("ARM64 input changed during validation".into());}Ok(b)
}
fn text(p:&Path,max:usize)->Result<String,String>{String::from_utf8(read(p,max)?).map_err(|e|e.to_string())}
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn safe(n:&str)->bool{!n.is_empty()&&n!="."&&n!=".."&&n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))}
fn field(receipt:&str,key:&str,want:&str)->Result<(),String>{let prefix=format!("  \"{key}\": ");let mut rows=receipt.lines().filter_map(|l|l.strip_prefix(&prefix));
 if rows.next().is_none_or(|v|v.trim_end_matches(',')!=want)||rows.next().is_some(){return Err(format!("ARM64 release receipt mismatch: {key}"));}Ok(())}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())}
fn u16at(b:&[u8],at:usize)->Option<u16>{Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))}
fn u32at(b:&[u8],at:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))}
pub fn validate(root:&Path)->Result<(),String>{
 let repo=root.parent().and_then(Path::parent).ok_or("missing repository root")?;let src=root.join("src");let assets=root.join("assets");let stem="runtime-arm64-windows-base";
 let asset=read(&assets.join(format!("{stem}.exe")),16*1024*1024)?;let digest=hash(&asset);
 let pe=u32at(&asset,0x3c).ok_or("ARM64 PE header")? as usize;if pe>asset.len().saturating_sub(26){return Err("ARM64 PE header range".into());}
 if asset.get(..2)!=Some(b"MZ")||asset.get(pe..pe.checked_add(4).ok_or("PE range")?)!=Some(b"PE\0\0")||u16at(&asset,pe+4)!=Some(0xaa64)||u16at(&asset,pe+24)!=Some(0x20b){return Err("ARM64 base asset is not AA64 PE32+".into());}
 if text(&assets.join(format!("{stem}.sha256")),1024)?.trim()!=digest{return Err("ARM64 base digest mismatch".into());}
 let source=text(&assets.join(format!("{stem}.sources")),1024*1024)?;
 let notices=read(&assets.join("stock-windows-arm64-NOTICES.txt"),4*1024*1024)?;
 let exports=read(&src.join("win_arm64_base_exports.txt"),128*1024)?;let imports=read(&src.join("win_arm64_base_imports.txt"),128*1024)?;
 let receipt=text(&assets.join(format!("{stem}.release.json")),1024*1024)?;
 let parsed:serde_json::Value=serde_json::from_str(&receipt).map_err(|e|e.to_string())?;if !parsed.is_object(){return Err("ARM64 release receipt object".into());}
 for(k,v)in [("asset_sha256",digest),("source_manifest_sha256",hash(source.as_bytes())),("notices_sha256",hash(&notices)),("exports_sha256",hash(&exports)),("imports_sha256",hash(&imports)),("kind","official-win-arm64-base-template".into()),("target","aarch64-pc-windows-msvc".into()),("format","PE32+/ARM64".into()),("provider_abi","wang-win-arm64-base-v1".into())]{field(&receipt,k,&format!("\"{v}\""))?;}
 for(k,v)in [("slots_bytes_each","4194304"),("raw_seed_bytes_each","4096"),("repeat_link_equal","true"),("remapped_build_paths","true"),("sdk_stubs_redistributed","false")]{field(&receipt,k,v)?;}
 field(&receipt,"asset_bytes",&asset.len().to_string())?;
 let mut rows=BTreeMap::new();for line in source.lines(){let(h,n)=line.split_once("  ").ok_or("source row")?;if !hex(h)||!n.split('/').all(safe)||rows.insert(n,h).is_some(){return Err("invalid/duplicate ARM64 base source row".into());}}
 let mut todo:Vec<String>=["win_arm64_base_runtime.c","win_arm64_base_slots.S","runtime_types.c","sync_runtime.c","log_runtime.c"].into_iter().map(str::to_owned).collect();let mut seen=BTreeSet::new();
 while let Some(n)=todo.pop(){if !safe(&n){return Err("ARM64 source include name".into());}if !seen.insert(n.clone()){continue;}
   let b=read(&src.join(&n),16*1024*1024)?;let name=format!("crates/wang-aot/src/{n}");if rows.get(name.as_str()).copied()!=Some(hash(&b).as_str()){return Err(format!("stale ARM64 base source {name}"));}
   let input=String::from_utf8(b).map_err(|e|e.to_string())?;for line in input.lines(){let Some(d)=line.trim_start().strip_prefix('#')else{continue;};let Some(i)=d.trim_start().strip_prefix("include")else{continue;};let Some(q)=i.trim_start().strip_prefix('"')else{continue;};todo.push(q.split_once('"').ok_or("unterminated include")?.0.to_owned());}
 }
 let extras=["crates/wang-aot/src/win_arm64_base_exports.txt","crates/wang-aot/src/win_arm64_base_imports.txt","scripts/build-aot-windows-arm64-base-stock.py","LICENSE"];
 for name in extras{let b=read(&repo.join(name),16*1024*1024)?;if rows.get(name).copied()!=Some(hash(&b).as_str()){return Err(format!("stale ARM64 provider input {name}"));}}
 if rows.len()!=seen.len()+extras.len(){return Err("ARM64 base exact source closure mismatch".into());}Ok(())
}
