//! Exact combined Apple GUI + secure release selection, not user tool discovery.
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use object::{Architecture,BinaryFormat,Object,ObjectKind,ObjectSymbol,SymbolSection};
use sha2::{Digest,Sha256};
const STEM:&str="runtime-arm64-macos-gui-secure";
const COMBINED_NOTICE:&str="stock-apple-gui-secure-NOTICES.txt";
const SEPARATOR:&[u8]=b"\n\n----- Exact Apple GUI provider notice -----\n";
const GUI_ABI:&str=include_str!("../src/gui_stock_abi.txt");
const SECURE_ABI:&str=include_str!("../src/secure_stock_abi.txt");
const IMPORTS:[&str;5]=["/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation","/System/Library/Frameworks/Metal.framework/Versions/A/Metal","/usr/lib/libSystem.B.dylib","/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation","/usr/lib/libobjc.A.dylib"];
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn read(p:&Path)->Result<Vec<u8>,String>{println!("cargo:rerun-if-changed={}",p.display());if !fs::symlink_metadata(p).map_err(|e|e.to_string())?.file_type().is_file(){return Err(format!("non-regular combined provider input {}",p.display()));}fs::read(p).map_err(|e|e.to_string())}
fn string(p:&Path)->Result<String,String>{String::from_utf8(read(p)?).map_err(|e|e.to_string())}
fn manifest(s:&str)->Result<BTreeMap<&str,&str>,String>{let mut out=BTreeMap::new();for l in s.lines(){let(h,n)=l.split_once("  ").ok_or("invalid combined source row")?;if h.len()!=64||!h.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())||n.is_empty()||n.split('/').any(|p|p.is_empty()||matches!(p,"."|"..")||!p.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)))||out.insert(n,h).is_some(){return Err("invalid/duplicate combined source member".into());}}Ok(out)}
fn field(receipt:&str,k:&str,v:&str)->Result<(),String>{let prefix=format!("  \"{k}\": ");let mut values=receipt.lines().filter_map(|line|line.strip_prefix(&prefix));let expected=values.next().ok_or("combined receipt field missing")?;if expected.strip_suffix(',').unwrap_or(expected)!=v||values.next().is_some(){return Err(format!("combined receipt mismatch {k}"));}Ok(())}
fn array(receipt:&str,k:&str,values:&[String])->Result<(),String>{let marker=format!("  \"{k}\": [\n");let(_,tail)=receipt.split_once(&marker).ok_or("combined receipt array missing")?;if tail.contains(&marker){return Err("duplicate combined receipt array".into());}let(list,_)=tail.split_once("\n  ],").ok_or("combined receipt array malformed")?;let expected=values.iter().enumerate().map(|(i,s)|format!("    \"{}\"{}",s,if i+1<values.len(){","}else{""})).collect::<Vec<_>>().join("\n");if list!=expected{return Err(format!("combined receipt list mismatch {k}"));}Ok(())}
fn abi_names(table:&str,count:usize)->Result<BTreeMap<&str,usize>,String>{let mut out=BTreeMap::new();for l in table.lines(){let r:Vec<_>=l.split_ascii_whitespace().collect();if r.len()!=4||r[2..]!=["i64","i64"]||!r[0].starts_with("wang_")||!r[0].bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'){return Err("invalid combined typed signature".into());}let n=r[1].parse::<usize>().map_err(|_|"invalid combined arity")?;if n==0||n>7||out.insert(r[0],n).is_some(){return Err("invalid/duplicate combined typed signature".into());}}if out.len()!=count{return Err("combined ABI version coverage mismatch".into());}Ok(out)}
fn globals(data:&[u8])->Result<BTreeSet<String>,String>{let file=object::File::parse(data).map_err(|e|e.to_string())?;if file.format()!=BinaryFormat::MachO||file.architecture()!=Architecture::Aarch64||file.kind()!=ObjectKind::Executable{return Err("combined asset must be Apple arm64 executable".into());}let mut out=BTreeSet::new();for s in file.symbols(){if s.is_global()&&matches!(s.section(),SymbolSection::Section(_)){let n=s.name().map_err(|e|e.to_string())?;if n.is_empty()||!out.insert(n.to_owned()){return Err("combined duplicate/invalid export".into());}}}Ok(out)}
pub fn validate(root:&Path)->Result<(),String>{
 // Each contributing profile remains an independent checked release. A source
 // or ABI change in either invalidates combined admission until regenerated.
 super::apple_gui_stock_asset::validate(root)?;
 super::secure_stock_asset::validate_apple(root)?;
 let repo=root.parent().and_then(Path::parent).ok_or("combined repository root")?;
 let assets=root.join("assets");
 let mut expected:BTreeSet<String>=manifest(&string(&assets.join("runtime-arm64-macos-secure.sources"))?)?.keys().map(|n|n.to_string()).collect();
 expected.extend(manifest(&string(&assets.join("runtime-arm64-macos-gui.sources"))?)?.keys().map(|n|format!("crates/wang-aot/src/{n}")));
 expected.extend(["scripts/build-aot-apple-gui-stock.py","scripts/build-aot-apple-stock.py","scripts/build-aot-apple-gui-secure-stock.py","crates/wang-aot/assets/stock-apple-gui-NOTICES.txt","crates/wang-aot/assets/runtime-arm64-macos.macho"].into_iter().map(str::to_owned));
 let sources=string(&assets.join(format!("{STEM}.sources")))?;let entries=manifest(&sources)?;
 if entries.len()!=expected.len()||!expected.iter().all(|n|entries.contains_key(n.as_str())){return Err("combined source manifest exact union mismatch".into());}
 for n in expected{let mut b=read(&repo.join(&n))?;if n=="LICENSE"{b=String::from_utf8(b).map_err(|_|"combined license UTF8")?.replace("\r\n","\n").into_bytes();}if hash(&b)!=entries[n.as_str()]{return Err(format!("stale combined provider source {n}; regenerate at release time"));}}
 let gui=abi_names(GUI_ABI,4)?;let secure=abi_names(SECURE_ABI,9)?;if gui.keys().any(|n|secure.contains_key(n)){return Err("combined ABI duplicate namespaces".into());}
 let shim=string(&root.join("src/GuiSurfaceRuntime.inc"))?;
 for (name,arity) in &gui{let prefix=format!("int64_t {name}(");let mut declarations=shim.lines().filter_map(|line|line.strip_prefix(&prefix));let declaration=declarations.next().ok_or("missing exact GUI C ABI declaration")?;if declarations.next().is_some(){return Err("duplicate exact GUI C ABI declaration".into());}let(args,_)=declaration.split_once(')').ok_or("malformed GUI C ABI declaration")?;let vals:Vec<_>=args.split(',').collect();if vals.len()!=*arity||!vals.iter().all(|arg|{let mut f=arg.split_ascii_whitespace();f.next()==Some("int64_t")&&f.next().is_some()&&f.next().is_none()}){return Err("GUI C ABI width/arity mismatch".into());}}
 let mut rows:Vec<_>=GUI_ABI.lines().chain(SECURE_ABI.lines()).collect();rows.sort_unstable();let combined=rows.join("\n")+"\n";
 let mut symbols:Vec<_>=gui.keys().chain(secure.keys()).map(|n|n.to_string()).collect();symbols.sort();
 let data=read(&assets.join(format!("{STEM}.macho")))?;if data.is_empty()||data.len()>16*1024*1024{return Err("combined asset extent".into());}
 let digest=hash(&data);if string(&assets.join(format!("{STEM}.sha256")))?.trim()!=digest{return Err("combined asset digest mismatch".into());}
 let mut expected_exports=globals(&read(&assets.join("runtime-arm64-macos.macho"))?)?;
 for n in &symbols{if !expected_exports.insert(format!("_{n}")){return Err("combined typed export collides with ordinary".into());}}
 let exports=globals(&data)?;if exports!=expected_exports{return Err("combined asset export set not exact ordinary+typed union".into());}
 let export_names=exports.iter().map(|n|format!("{n}\n")).collect::<String>();
 let notice=read(&assets.join(COMBINED_NOTICE))?;let mut exact_notice=read(&assets.join("stock-apple-secure-NOTICES.txt"))?;exact_notice.extend_from_slice(SEPARATOR);exact_notice.extend(read(&assets.join("stock-apple-gui-NOTICES.txt"))?);if notice!=exact_notice||notice.len()>4*1024*1024{return Err("combined notices must preserve exact contributing notices".into());}
 let receipt=string(&assets.join(format!("{STEM}.release.json")))?;
 for(k,v)in[("asset_sha256",digest),("notices_sha256",hash(&notice)),("source_manifest_sha256",hash(sources.as_bytes())),("provider_signature_sha256",hash(combined.as_bytes())),("secure_provider_signature_sha256",hash(SECURE_ABI.as_bytes())),("gui_provider_signature_sha256",hash(GUI_ABI.as_bytes())),("exact_export_names_sha256",hash(export_names.as_bytes())),("format","wang-stock-apple-gui-secure-release/1".into()),("target","aarch64-apple-darwin".into()),("kind","official-gui-secure-template".into()),("layout","sparse-virtual-user-segments/1".into()),("provider_abi","wang-gui-secure-stock-v1".into())]{field(&receipt,k,&format!("\"{v}\""))?;}
 for(k,v)in[("asset_bytes",data.len().to_string()),("exact_export_count",exports.len().to_string()),("slots_bytes_each","16384".into()),("virtual_slot_capacity_bytes_each","4194304".into()),("repeat_link_equal","true".into()),("sdk_stubs_redistributed","false".into()),("remapped_build_paths","true".into())]{field(&receipt,k,&v)?;}array(&receipt,"provider_symbols",&symbols)?;array(&receipt,"system_imports",&IMPORTS.iter().map(|s|s.to_string()).collect::<Vec<_>>())?;
 Ok(())
}
