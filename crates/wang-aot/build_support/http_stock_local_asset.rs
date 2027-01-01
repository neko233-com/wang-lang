//! Optional Linux x64 HTTP-only stock asset custody. No public runtime
//! selection, external lookup, tool execution, or signing action.
use std::{collections::{BTreeMap,BTreeSet},fs,io::Read,path::{Component,Path}};
use serde_json::Value;
use sha2::{Digest,Sha256};

const TARGET:&str="x86_64-unknown-linux-musl";
const STEM:&str="runtime-x64-linux-http-local-musl";
const ABI:&str="wang-http-local-typed-v1";
const AUTHORITY:&str="build_support/http_stock_local_admission.json";
// Only a separately reviewed source commit may pin a future exact admission
// record. An arbitrary file in a checkout cannot activate the profile.
const REVIEWED_ADMISSION_SHA256:Option<&str>=None;
const SYMBOLS:[&str;6]=["wang_http_begin_v1","wang_http_fetch_h1_checked","wang_http_provider_version_v1","wang_http_result_copy_v1","wang_http_result_drop_v1","wang_http_result_size_v1"];
const SIGNATURES:&str="wang_http_begin_v1 ptr u64 u16 ptr u64 u32 u32 -> u64\nwang_http_fetch_h1_checked i64 i64 i64 i64 i64 -> i64\nwang_http_provider_version_v1 -> u32\nwang_http_result_copy_v1 u64 u64 ptr u64 -> u32\nwang_http_result_drop_v1 u64 -> u32\nwang_http_result_size_v1 u64 -> u64\n";
const SOURCE_FILES:[&str;13]=["Cargo.lock","LICENSE","crates/wang-aot/assets/runtime-x64-linux-musl.sources","crates/wang-aot/assets/stock-linux-NOTICES.txt","crates/wang-aot/src/http_stock_local_abi.txt","scripts/build-aot-linux-http-stock-local.py","scripts/http-stock-linux-yasna-notices.json","crates/wang-aot/src/http_stock_local.inc","crates/wang-http-client-runtime/Cargo.toml","crates/wang-http-client-runtime/src/lib.rs","crates/wang-http-client-runtime/src/stock_local_http1.rs","crates/wang-http-stock-runtime/Cargo.toml","crates/wang-http-stock-runtime/src/lib.rs"];
const DERIVED_LOCK_SOURCE:&str="crates/wang-http-stock-runtime/Cargo.lock";
const LEAVES:[(&str,&str,u64);10]=[
 ("asset_sha256","runtime-x64-linux-http-local-musl.elf",16*1024*1024),
 ("source_manifest_sha256","runtime-x64-linux-http-local-musl.sources",65536),
 ("notices_sha256","stock-linux-http-local-NOTICES.txt",4*1024*1024),
 ("derived_lock_sha256","runtime-x64-linux-http-local-musl.Cargo.lock",2*1024*1024),
 ("registry_sha256","runtime-x64-linux-http-local-musl.registry.json",4*1024*1024),
 ("tool_custody_sha256","runtime-x64-linux-http-local-musl.ToolCustody.json",1024*1024),
 ("registry_acquisition_sha256","runtime-x64-linux-http-local-musl.RegistryAcquisition.json",65536),
 ("native_repeat_sha256","runtime-x64-linux-http-local-musl.NativeRepeat.json",1024*1024),
 ("provider_observation_sha256","runtime-x64-linux-http-local-musl.ProviderBuildObservation.json",1024*1024),
 ("typed_qualification_sha256","runtime-x64-linux-http-local-musl.TypedHttpFixture.json",65536),
];

fn bad(reason:&str)->String{format!("stock Linux HTTP local asset: {reason}")}
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn rel(s:&str)->bool{!s.is_empty()&&s.len()<=512&&s.split('/').all(|x|!x.is_empty()&&!matches!(x,"."|"..")&&x.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b)))}
fn read(root:&Path,name:&str,cap:u64)->Result<Vec<u8>,String>{
 if !rel(name){return Err(bad("invalid source path"))}
 let mut p=root.to_path_buf();let parts=Path::new(name).components().collect::<Vec<_>>();
 for (i,c) in parts.iter().enumerate(){
  let Component::Normal(n)=c else{return Err(bad("invalid path component"))};
  p.push(n);println!("cargo:rerun-if-changed={}",p.display());
  let m=fs::symlink_metadata(&p).map_err(|_|bad("required input absent"))?;
  if m.file_type().is_symlink()||if i+1==parts.len(){!m.is_file()}else{!m.is_dir()}{return Err(bad("nonregular input"))}
 }
 let before=fs::symlink_metadata(&p).map_err(|_|bad("required input absent"))?;
 if before.len()==0||before.len()>cap{return Err(bad("input extent"))}
 let mut bytes=Vec::new();fs::File::open(&p).map_err(|_|bad("input open"))?.take(cap+1).read_to_end(&mut bytes).map_err(|_|bad("input read"))?;
 let after=fs::symlink_metadata(&p).map_err(|_|bad("input changed"))?;
 if !after.is_file()||after.file_type().is_symlink()||bytes.len() as u64!=before.len()||after.len()!=before.len()||bytes.len() as u64>cap||after.modified().ok()!=before.modified().ok(){return Err(bad("input changed"))}
 Ok(bytes)
}
fn canonical(bytes:&[u8])->Result<Value,String>{
 let value:Value=serde_json::from_slice(bytes).map_err(|_|bad("invalid JSON"))?;
 let mut rebuilt=serde_json::to_vec(&value).map_err(|_|bad("canonical JSON"))?;rebuilt.push(b'\n');
 // Exact compact serializer output refuses duplicate keys, alternative
 // encodings and extra bytes rather than accepting last-member-wins aliases.
 if !value.is_object()||rebuilt!=bytes{return Err(bad("noncanonical JSON"))}
 Ok(value)
}
fn fields(v:&Value,keys:&[&str])->bool{v.as_object().is_some_and(|m|m.len()==keys.len()&&keys.iter().all(|k|m.contains_key(*k)))}
fn value<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{v.get(k).and_then(Value::as_str).ok_or_else(||bad("missing string field"))}
fn digest<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{let s=value(v,k)?;if !sha(s){return Err(bad("invalid digest"))}Ok(s)}
fn authority(bytes:&[u8],pin:&str)->Result<Value,String>{
 if !sha(pin)||hash(bytes)!=pin{return Err(bad("unreviewed admission record"))}
 let a=canonical(bytes)?;
 let keys=["format","target","provider_abi","release_receipt_sha256","proof_kind"];
 if !fields(&a,&keys)||value(&a,"format")?!="wang-stock-linux-http-local-admission/1"||value(&a,"target")?!=TARGET||value(&a,"provider_abi")?!=ABI||value(&a,"proof_kind")?!="reviewed-authenticated-tool-custody"{return Err(bad("admission identity"))}
 digest(&a,"release_receipt_sha256")?;Ok(a)
}
fn release(bytes:&[u8],auth:&Value)->Result<Value,String>{
 if hash(bytes)!=digest(auth,"release_receipt_sha256")?{return Err(bad("release receipt digest"))}
 let q=canonical(bytes)?;
 let mut keys=vec!["format","kind","target","provider_abi","provider_symbols","provider_signature_sha256","asset_bytes","repeat_link_equal","qualification_scope"];
 keys.extend(LEAVES.iter().map(|r|r.0));
 if !fields(&q,&keys)||value(&q,"format")?!="wang-stock-linux-http-local-release/1"||value(&q,"kind")?!="official-http-local-template"||value(&q,"target")?!=TARGET||value(&q,"provider_abi")?!=ABI||value(&q,"qualification_scope")?!="numeric-loopback-h1-explicit-der"||q["repeat_link_equal"]!=Value::Bool(true){return Err(bad("release receipt identity"))}
 if q["asset_bytes"].as_u64().is_none_or(|n|n==0||n>16*1024*1024)||digest(&q,"provider_signature_sha256")?!=hash(SIGNATURES.as_bytes())||q["provider_symbols"]!=serde_json::json!(SYMBOLS){return Err(bad("release ABI or extent"))}
 for (k,_,_) in LEAVES{digest(&q,k)?;}
 Ok(q)
}
fn manifest(bytes:&[u8])->Result<BTreeMap<&str,&str>,String>{
 let s=std::str::from_utf8(bytes).map_err(|_|bad("source manifest UTF8"))?;
 if !s.ends_with('\n')||s.contains('\r'){return Err(bad("source manifest framing"))}
 let mut out=BTreeMap::new();let mut prior="";
 for line in s.lines(){
  let (h,p)=line.split_once("  ").ok_or_else(||bad("source manifest row"))?;
  if !sha(h)||!rel(p)||p<=prior||out.insert(p,h).is_some(){return Err(bad("source manifest order or identity"))}
  prior=p;
 }
 Ok(out)
}
fn source_paths(base:&BTreeMap<&str,&str>)->Result<BTreeSet<String>,String>{
 if base.len()!=31||!base.contains_key("runtime.c")||!base.contains_key("runtime_types.c")||!base.contains_key("linux_stock_slots.S"){return Err(bad("ordinary source coverage"))}
 let mut expected=BTreeSet::new();
 for n in base.keys(){if n.contains('/'){return Err(bad("ordinary source name"))}expected.insert(format!("crates/wang-aot/src/{n}"));}
 expected.extend(SOURCE_FILES.into_iter().map(str::to_owned));expected.insert(DERIVED_LOCK_SOURCE.into());
 if expected.len()!=45{return Err(bad("HTTP source coverage"))}Ok(expected)
}

pub fn validate(package:&Path)->Result<(),String>{
 // Test-only code can exercise pure record predicates, never override this
 // production decision or pass an alternate root/pin via environment.
 let pin=REVIEWED_ADMISSION_SHA256.ok_or_else(||bad("no reviewed admission record"))?;
 let repo=package.parent().and_then(Path::parent).ok_or_else(||bad("missing repository root"))?;
 let a=authority(&read(package,AUTHORITY,65536)?,pin)?;
 let q=release(&read(package,&format!("assets/{STEM}.release.json"),65536)?,&a)?;
 let mut data=BTreeMap::new();
 for (k,name,cap) in LEAVES{
  let b=read(package,&format!("assets/{name}"),cap)?;
  if hash(&b)!=digest(&q,k)?{return Err(bad("admission leaf digest"))}
  data.insert(k,b);
 }
 let asset=&data["asset_sha256"];
 if asset.len() as u64!=q["asset_bytes"].as_u64().unwrap_or(0)||asset.len()<64||&asset[..7]!=b"\x7fELF\x02\x01\x01"||u16::from_le_bytes([asset[16],asset[17]])!=3||u16::from_le_bytes([asset[18],asset[19]])!=62{return Err(bad("expected Linux x64 PIE asset"))}
 let signatures=read(package,"src/http_stock_local_abi.txt",4096)?;
 if signatures!=SIGNATURES.as_bytes(){return Err(bad("source ABI signatures"))}
 let base_raw=read(package,"assets/runtime-x64-linux-musl.sources",65536)?;
 let base=manifest(&base_raw)?;let expected=source_paths(&base)?;
 let src=manifest(&data["source_manifest_sha256"])?;
 if src.len()!=expected.len()||!expected.iter().all(|p|src.contains_key(p.as_str())){return Err(bad("source manifest coverage"))}
 for p in expected{
  let bytes=if p==DERIVED_LOCK_SOURCE{data["derived_lock_sha256"].clone()}else{read(repo,&p,4*1024*1024)?};
  if hash(&bytes)!=src[p.as_str()]{return Err(bad("stale source binding"))}
  if let Some(n)=p.strip_prefix("crates/wang-aot/src/"){if let Some(h)=base.get(n){if *h!=src[p.as_str()]{return Err(bad("ordinary source binding drift"))}}}
 }
 // Tool custody and exact final native qualification are reviewed and bound
 // by the source-pinned record, not reinterpreted as a detached signature.
 // The later actual linker must still apply every strong ELF/owner gate.
 Ok(())
}

#[cfg(test)]
mod tests{
 use super::*;
 fn wire(v:&Value)->Vec<u8>{let mut b=serde_json::to_vec(v).unwrap();b.push(b'\n');b}
 fn synthetic_release()->Value{
  let mut q=serde_json::json!({"format":"wang-stock-linux-http-local-release/1","kind":"official-http-local-template","target":TARGET,"provider_abi":ABI,"provider_symbols":SYMBOLS,"provider_signature_sha256":hash(SIGNATURES.as_bytes()),"asset_bytes":64,"repeat_link_equal":true,"qualification_scope":"numeric-loopback-h1-explicit-der"});
  for (k,_,_) in LEAVES{q[k]=Value::String("a".repeat(64));}q
 }
 fn synthetic_authority(receipt:&[u8])->Vec<u8>{wire(&serde_json::json!({"format":"wang-stock-linux-http-local-admission/1","target":TARGET,"provider_abi":ABI,"release_receipt_sha256":hash(receipt),"proof_kind":"reviewed-authenticated-tool-custody"}))}
 #[test] fn http_local_admission_missing_is_closed(){
  assert!(validate(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap_err().contains("no reviewed admission record"));
 }
 #[test] fn http_local_admission_exact_synthetic_predicates(){
  let b=wire(&synthetic_release());let a=synthetic_authority(&b);let parsed=authority(&a,&hash(&a)).unwrap();
  assert!(release(&b,&parsed).is_ok());assert!(authority(&a,&"0".repeat(64)).is_err());
  let mut q=synthetic_release();q["kind"]=Value::String("private-http-only-template-observation".into());let w=wire(&q);let a=synthetic_authority(&w);assert!(release(&w,&authority(&a,&hash(&a)).unwrap()).is_err());
  let mut q=synthetic_release();q["extra"]=Value::Bool(true);let w=wire(&q);let a=synthetic_authority(&w);assert!(release(&w,&authority(&a,&hash(&a)).unwrap()).is_err());
  let mut q=synthetic_release();q["provider_symbols"]=serde_json::json!(["wang_http_fetch_h1_checked"]);let w=wire(&q);let a=synthetic_authority(&w);assert!(release(&w,&authority(&a,&hash(&a)).unwrap()).is_err());
  assert!(release(&b,&authority(&synthetic_authority(b"different"),&hash(&synthetic_authority(b"different"))).unwrap()).is_err());
 }
 #[test] fn http_local_admission_duplicate_and_source_manifest_refusal(){
  assert!(canonical(b"{\"a\":1,\"a\":1}\n").is_err());assert!(canonical(b"{\"a\":1} \n").is_err());
  let h="a".repeat(64);let good=format!("{h}  a\n{h}  b\n");assert_eq!(manifest(good.as_bytes()).unwrap().len(),2);
  assert!(manifest(format!("{h}  b\n{h}  a\n").as_bytes()).is_err());assert!(manifest(format!("{h}  a\n{h}  a\n").as_bytes()).is_err());
  assert!(manifest(format!("{h}  ../a\n").as_bytes()).is_err());
 }
}
