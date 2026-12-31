use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSymbol, SymbolSection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const STEM:&str="runtime-arm64-macos-audio-capability";
const NOTICE_NAME:&str="stock-apple-audio-capability-NOTICES.txt";
const EXTRA:&[&str]=&["AudioOutputCapabilityProvider.h","AppleAudioOutputCapabilityProvider.c","AudioOutputCapabilityRuntime.inc","audio_output_capability_abi.txt"];
const ORDINARY_IMPORTS:&[&str]=&["/usr/lib/libSystem.B.dylib"];
const CORE_AUDIO_SYMBOLS:&[&str]=&["_AudioObjectHasProperty","_AudioObjectGetPropertyData"];
const ABI:&[u8]=b"wang_audio_output_default_availability 1 i64 i64\n";
const IMPORTS:&[&str]=&["/System/Library/Frameworks/CoreAudio.framework/Versions/A/CoreAudio","/usr/lib/libSystem.B.dylib"];
const NOTICE_PREFIX:&[u8]=b"Wang compiler-owned macOS ARM64 default audio output route capability (MIT).\nOnly Wang runtime code and compiler-generated linking metadata are embedded.\nApple CoreAudio and libSystem are OS ABI dynamic imports, not redistributed SDK stubs.\nRead-only default-route metadata only; no playback, capture, device identity or permission.\nMaintainer SDK and toolchain prepare this release asset only; users do not invoke them.\n\n";
fn digest(data:impl AsRef<[u8]>)->String{format!("{:x}",Sha256::digest(data))}
fn read(path:&Path)->Result<Vec<u8>,String>{
    println!("cargo:rerun-if-changed={}",path.display());
    fs::read(path).map_err(|e|format!("{}: {e}",path.display()))
}
fn manifest(data:&[u8])->Result<BTreeMap<String,String>,String>{
    let text=std::str::from_utf8(data).map_err(|_|"source manifest UTF8")?;
    let mut map=BTreeMap::new();
    for line in text.lines(){
        let (hash,name)=line.split_once("  ").ok_or("bad manifest row")?;
        if hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())
            ||name.is_empty()||name=="."||name==".."||!name.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))
            ||map.insert(name.to_owned(),hash.to_owned()).is_some(){return Err("invalid or duplicate manifest member".into());}
    }
    Ok(map)
}
fn exports(data:&[u8])->Result<BTreeSet<String>,String>{
    let file=object::File::parse(data).map_err(|e|e.to_string())?;
    if file.format()!=BinaryFormat::MachO||file.architecture()!=Architecture::Aarch64||file.kind()!=ObjectKind::Executable{
        return Err("audio capability asset architecture".into());
    }
    let mut names=BTreeSet::new();
    for symbol in file.symbols(){
        if symbol.is_global()&&matches!(symbol.section(),SymbolSection::Section(_)){
            let name=symbol.name().map_err(|e|e.to_string())?;
            if name.is_empty()||!names.insert(name.to_owned()){return Err("duplicate global export".into());}
        }
    }
    Ok(names)
}
// Narrow parser for the existing frozen little-endian ARM64 Mach-O format.
// Independently reconcile the actual nlist import ordinal and the dynamic
// chained-fixup import table. No developer tools are run on the user machine.
fn take(data:&[u8],offset:usize,len:usize)->Result<&[u8],String>{
    let end=offset.checked_add(len).ok_or("Mach-O range overflow")?;
    data.get(offset..end).ok_or_else(||"Mach-O range".into())
}
fn u32le(data:&[u8],offset:usize)->Result<u32,String>{Ok(u32::from_le_bytes(take(data,offset,4)?.try_into().unwrap()))}
fn u64le(data:&[u8],offset:usize)->Result<u64,String>{Ok(u64::from_le_bytes(take(data,offset,8)?.try_into().unwrap()))}
fn u16le(data:&[u8],offset:usize)->Result<u16,String>{Ok(u16::from_le_bytes(take(data,offset,2)?.try_into().unwrap()))}
fn cstr(data:&[u8],offset:usize)->Result<&str,String>{
    let tail=data.get(offset..).ok_or("Mach-O string offset")?;
    let end=tail.iter().position(|b|*b==0).ok_or("Mach-O unterminated string")?;
    let name=std::str::from_utf8(&tail[..end]).map_err(|_|"Mach-O string UTF8")?;
    if name.is_empty()||!name.is_ascii()||name.bytes().any(|b|b.is_ascii_whitespace()||b.is_ascii_control()){
        return Err("Mach-O invalid name".into());
    }
    Ok(name)
}
fn checked_ordinal(ordinal:usize,libs:&[String])->Result<usize,String>{
    if ordinal==0||ordinal>libs.len(){return Err("self/flat/reserved/outside library ordinal".into());}
    Ok(ordinal)
}
type Bindings=BTreeMap<String,usize>;
fn actual_bindings(data:&[u8],expected_libraries:&[&str])->Result<Bindings,String>{
    // MH_MAGIC_64, CPU_TYPE_ARM64, MH_EXECUTE, two-level namespace (no force-flat).
    if u32le(data,0)?!=0xfeedfacf||u32le(data,4)?!=0x0100000c||u32le(data,12)?!=2
        ||u32le(data,24)?&0x180!=0x80{return Err("audio capability Mach-O namespace/target".into());}
    let count=u32le(data,16)? as usize;
    if count==0||count>1024{return Err("audio capability load command count".into());}
    let commands=take(data,32,u32le(data,20)? as usize)?;
    let mut offset=0usize;
    let mut libs=Vec::new();
    let mut symtab=None;
    let mut fixups=None;
    for _ in 0..count{
        let kind=u32le(commands,offset)?;
        let size=u32le(commands,offset+4)? as usize;
        if size<8||size%4!=0{return Err("bad Mach-O load command size".into());}
        let c=take(commands,offset,size)?;
        match kind {
            0xc=>{ // LC_LOAD_DYLIB only; no weak, reexport, upward or lazy load.
                if size<24{return Err("bad dylib command".into());}
                let name_offset=u32le(c,8)? as usize;
                if name_offset<24{return Err("bad dylib name offset".into());}
                libs.push(cstr(c,name_offset)?.to_owned());
            }
            0x80000018|0x8000001f|0x80000023|0x20|0x22|0x80000022=>
                return Err("unexpected weak/reexport/upward/lazy library or legacy bind command".into()),
            2=>{if size!=24||symtab.replace((u32le(c,8)? as usize,u32le(c,12)? as usize,u32le(c,16)? as usize,u32le(c,20)? as usize)).is_some(){return Err("bad or duplicate LC_SYMTAB".into());}}
            0x80000034=>{if size!=16||fixups.replace((u32le(c,8)? as usize,u32le(c,12)? as usize)).is_some(){return Err("bad or duplicate chained fixups".into());}}
            _=>{}
        }
        offset=offset.checked_add(size).ok_or("load command offset overflow")?;
    }
    if offset!=commands.len()||!libs.iter().map(String::as_str).eq(expected_libraries.iter().copied()){
        return Err("unexpected ordered audio capability dylib set".into());
    }
    let (symoff,nsyms,stroff,strsize)=symtab.ok_or("missing nlist")?;
    if nsyms==0||nsyms>65536{return Err("nlist count".into());}
    let symbols=take(data,symoff,nsyms.checked_mul(16).ok_or("nlist extent")?)?;
    let strings=take(data,stroff,strsize)?;
    let mut nlist=Bindings::new();
    for row in symbols.chunks_exact(16){
        let ty=row[4];
        if ty&0xe0!=0||ty&0xe!=0||ty&1==0{continue;}
        let desc=u16le(row,6)?;
        if ty!=1||row[5]!=0||u64le(row,8)?!=0||desc&0xff!=0{return Err("non-exact/weak/common undefined nlist".into());}
        let name=cstr(strings,u32le(row,0)? as usize)?;
        let ordinal=checked_ordinal((desc>>8) as usize,&libs)?;
        if !name.starts_with('_')||nlist.insert(name.to_owned(),ordinal).is_some(){return Err("duplicate/invalid undefined nlist".into());}
    }
    let (off,size)=fixups.ok_or("missing chained fixups")?;
    let chain=take(data,off,size)?;
    if u32le(chain,0)?!=0||u32le(chain,20)?!=1||u32le(chain,24)?!=0{return Err("unsupported chained import format".into());}
    let starts=u32le(chain,4)? as usize;
    let imports=u32le(chain,8)? as usize;
    let names=u32le(chain,12)? as usize;
    let n=u32le(chain,16)? as usize;
    if n==0||n>1024||starts<28||starts>=imports||names>chain.len(){return Err("bad chained import count/offset".into());}
    let len=n.checked_mul(4).ok_or("chained import extent")?;
    if imports.checked_add(len).ok_or("chained import overflow")? > names{return Err("chained import/symbol pool overlap".into());}
    let table=take(chain,imports,len)?;
    let pool=take(chain,names,chain.len()-names)?;
    let mut actual=Bindings::new();
    for entry in table.chunks_exact(4){
        let value=u32le(entry,0)?;
        if value&0x100!=0{return Err("weak chained import refused".into());}
        let ordinal=checked_ordinal((value&0xff) as usize,&libs)?;
        let name=cstr(pool,(value>>9) as usize)?;
        if !name.starts_with('_')||actual.insert(name.to_owned(),ordinal).is_some(){return Err("duplicate/invalid chained import".into());}
    }
    if nlist!=actual{return Err("actual nlist and chained import bindings differ".into());}
    Ok(actual)
}
fn binding_digest(rows:&Bindings,libraries:&[&str])->String{
    let text=rows.iter().map(|(name,ordinal)|format!("{name}\t{ordinal}\t{}\n",libraries[*ordinal-1])).collect::<String>();
    digest(text)
}
fn field(receipt:&Value,text:&str,key:&str,expected:Value)->Result<(),String>{
    if receipt.get(key)!=Some(&expected)||text.lines().filter(|line|line.starts_with(&format!("  \"{key}\": "))).count()!=1{
        return Err(format!("audio capability receipt field mismatch: {key}"));
    }
    Ok(())
}
pub fn validate(root:&Path)->Result<(),String>{
    super::apple_stock_asset::validate(root)?;
    let src=root.join("src");
    let assets=root.join("assets");
    let repo=root.parent().and_then(Path::parent).ok_or("audio capability source root")?;
    let mut expected=manifest(&read(&assets.join("runtime-arm64-macos.sources"))?)?;
    for name in EXTRA{
        if expected.insert((*name).to_owned(),digest(read(&src.join(name))?)).is_some(){return Err("audio capability source closure collision".into());}
    }
    if read(&src.join("audio_output_capability_abi.txt"))?!=ABI{return Err("audio capability exact ABI".into());}
    let sources=read(&assets.join(format!("{STEM}.sources")))?;
    let exact_sources=expected.iter().map(|(name,hash)|format!("{hash}  {name}\n")).collect::<String>();
    if sources!=exact_sources.as_bytes(){return Err("audio capability source closure mismatch".into());}
    let data=read(&assets.join(format!("{STEM}.macho")))?;
    if data.is_empty()||data.len()>=2*1024*1024{return Err("audio capability asset length".into());}
    let hash=digest(&data);
    if read(&assets.join(format!("{STEM}.sha256")))?!=format!("{hash}\n").as_bytes(){return Err("audio capability asset digest".into());}
    let ordinary=read(&assets.join("runtime-arm64-macos.macho"))?;
    let mut required=exports(&ordinary)?;
    if required.len()!=273||!required.insert("_wang_audio_output_default_availability".into())||exports(&data)?!=required{
        return Err("audio capability global export set".into());
    }
    let export_bytes=required.iter().map(|n|format!("{n}\n")).collect::<String>();
    let ordinary_bindings=actual_bindings(&ordinary,ORDINARY_IMPORTS)?;
    if ordinary_bindings.len()!=155||ordinary_bindings.values().any(|n|*n!=1){
        return Err("ordinary undefined import inventory".into());
    }
    let mut expected_bindings:Bindings=ordinary_bindings.keys().map(|name|(name.clone(),2)).collect();
    for name in CORE_AUDIO_SYMBOLS{if expected_bindings.insert((*name).to_owned(),1).is_some(){return Err("audio symbol collides with ordinary imports".into());}}
    let new_bindings=actual_bindings(&data,IMPORTS)?;
    if new_bindings!=expected_bindings||new_bindings.len()!=157{return Err("audio output capability exact undefined import union".into());}
    let ordinary_binding_sha=binding_digest(&ordinary_bindings,ORDINARY_IMPORTS);
    let binding_sha=binding_digest(&new_bindings,IMPORTS);
    if ordinary_binding_sha!="7416a79ad55fa92c55a996a194747091a9a4d555a1682cd7ec78acda360c10ab"||binding_sha!="3cfa99f443f6248dd868ae1b68b62620cf5ebc71c81612c7e4e808c6ad696761"{return Err("audio capability import binding digest".into());}
    let notices=read(&assets.join(NOTICE_NAME))?;
    let mut expected_notice=NOTICE_PREFIX.to_vec();expected_notice.extend(read(&repo.join("LICENSE"))?);
    if notices!=expected_notice{return Err("audio capability notice bytes".into());}
    let receipt_bytes=read(&assets.join(format!("{STEM}.release.json")))?;
    let text=std::str::from_utf8(&receipt_bytes).map_err(|_|"audio capability receipt UTF8")?;
    let receipt:Value=serde_json::from_slice(&receipt_bytes).map_err(|_|"audio capability receipt JSON")?;
    if receipt.as_object().map(|r|r.len())!=Some(33){return Err("audio capability receipt field count".into());}
    // Canonical JSON round-trip rejects duplicate/unknown layout tricks rather
    // than allowing serde's last-wins parsing to become authority.
    let canonical:BTreeMap<String,Value>=receipt.as_object().ok_or("audio capability receipt object")?
        .iter().map(|(k,v)|(k.clone(),v.clone())).collect();
    let exact=format!("{}\n",serde_json::to_string_pretty(&canonical).map_err(|_|"audio capability receipt canonical JSON")?);
    if receipt_bytes!=exact.as_bytes(){return Err("audio capability receipt is not canonical".into());}
    for (key,value) in [
        ("asset_sha256",json!(hash)),("notices_sha256",json!(digest(notices))),("source_manifest_sha256",json!(digest(sources))),
        ("renderer_sha256",json!(digest(read(&repo.join("scripts/build-aot-apple-audio-output-capability-stock.py"))?))),
        ("base_renderer_sha256",json!(digest(read(&repo.join("scripts/build-aot-apple-stock.py"))?))),
        ("base_asset_sha256",json!(digest(ordinary))),("provider_abi_sha256",json!(digest(ABI))),
        ("layout",json!("sparse-virtual-user-segments/1")),("provider",json!("default-audio-output-route/1")),
        ("slots_bytes_each",json!(16384)),("virtual_slot_capacity_bytes_each",json!(4194304)),
        ("repeat_link_equal",json!(true)),("sdk_stubs_redistributed",json!(false)),("link_driver_verified",json!(true)),
        ("exact_export_count",json!(274)),("exact_export_names_sha256",json!(digest(export_bytes))),
        ("system_imports",json!(IMPORTS)),
        ("ordinary_import_count",json!(155)),("ordinary_import_bindings_sha256",json!(ordinary_binding_sha)),
        ("exact_import_count",json!(157)),("exact_import_bindings_sha256",json!(binding_sha)),
        ("nm_bindings_sha256",json!(binding_sha)),("dyld_bindings_sha256",json!(binding_sha)),
        ("sdk_version",json!("macosx27.3")),
        ("sdk_settings_sha256",json!("b57cfc491bdb4fd38c1c044fa558b2578fb560d630219a82f76b9b181f45789c")),
        ("sdk_coreaudio_tbd_sha256",json!("78cbfd0cdef38c7b0c60f5b4c807fd34388cf964737e49a4cc0af85f3dc89a31")),
        ("clang_sha256",json!("47329d4bda4a5d8b231eafd906eb54d319e430157cd435bd89b7809cdbba70af")),
        ("ld_sha256",json!("3db20114ada65fb60ef3be5e40ed53d76c8bd6d3cf58a9ac00abfcdaccdb0e10")),
        ("nm_sha256",json!("97df128aaf43541db656d2babbb15ba683d3053d33c723bca12c536feab56bb1")),
        ("otool_sha256",json!("21760abed8cbe593017696caf6d903b5840f8286a7f5b7e4fca5bf80dba764e7")),
        ("dyld_info_sha256",json!("0b984f63fabcef075db2cb8b5198ebf79f5546c5dee19e5416cf996b1498d30c")),
        ("scope",json!("Read-only route metadata; not audio playback, capture, permission, devices or user-side toolchain.")),
    ]{field(&receipt,text,key,value)?;}
    field(&receipt,text,"toolchain",json!("Apple clang version 21.0.0 (clang-2100.5.3.3)"))?;
    Ok(())
}

// Tiny parser-only controls; no hardware or loader action.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_capability_bind_parser_refuses_forged_ordinal_and_weak_reference(){
        let base=include_bytes!("../assets/runtime-arm64-macos.macho");
        let bindings=actual_bindings(base,ORDINARY_IMPORTS).unwrap();
        assert_eq!(bindings.len(),155);
        assert_eq!(binding_digest(&bindings,ORDINARY_IMPORTS),"7416a79ad55fa92c55a996a194747091a9a4d555a1682cd7ec78acda360c10ab");
        let mut cmd=32;
        let mut at=None;
        for _ in 0..u32le(base,16).unwrap(){
            if u32le(base,cmd).unwrap()==0x80000034{
                let offset=u32le(base,cmd+8).unwrap() as usize;
                at=Some(offset+u32le(base,offset+8).unwrap() as usize);
                break;
            }
            cmd+=u32le(base,cmd+4).unwrap() as usize;
        }
        let at=at.expect("ordinary frozen chained import table");
        let mut bad=base.to_vec();bad[at]=2;
        assert!(actual_bindings(&bad,ORDINARY_IMPORTS).is_err());
        let mut weak=base.to_vec();weak[at+1]|=1;
        assert!(actual_bindings(&weak,ORDINARY_IMPORTS).is_err());
    }
}
