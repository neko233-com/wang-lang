//! Bounded compiler-owned x86-64 static musl template linker.
//! Static PIE (ET_DYN) with bounded musl RELATIVE-only relocation and pre-libc RO sealing.
//! Physical ASLR diversity remains a separate qualification gate.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol,
    RelocationFlags, RelocationTarget, SectionFlags, SectionIndex, SymbolIndex};
use sha2::{Digest, Sha256};

const MAX: usize = 16 * 1024 * 1024;
const VA: [u64; 3] = [0x02000000, 0x04000000, 0x06000000];
const PF: [u32; 3] = [5, 4, 6];
const PAGE: usize = 4096;
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-x64-linux-musl.elf");
const SHA: &str = include_str!("../assets/runtime-x64-linux-musl.sha256");
const NOTICES: &[u8] = include_bytes!("../assets/stock-linux-NOTICES.txt");
const SECURE_TEMPLATE: &[u8] = include_bytes!("../assets/runtime-x64-linux-secure-musl.elf");
const SECURE_SHA: &str = include_str!("../assets/runtime-x64-linux-secure-musl.sha256");
const SECURE_NOTICES: &[u8] = include_bytes!("../assets/stock-linux-secure-NOTICES.txt");
fn official_symbol(name:&str)->bool { super::secure_stock_abi::expected_arity(name).is_some() }
/// Only exact compiler-emitted typed dispatcher imports can select the
/// compiler-owned official provider. Arbitrary raw ABI symbols cannot.
pub(super) fn official_provider_imports(bytes:&[u8])->Result<bool,String>{
    let file=object::File::parse(bytes).map_err(|e|bad(&e.to_string()))?;let mut required=false;
    for sym in file.symbols().filter(|s|s.is_undefined()) {
        let n=sym.name().map_err(|_|bad("invalid imported symbol"))?;let n=n.strip_prefix('_').unwrap_or(n);
        if n.starts_with("wang_tls_")||n.starts_with("wang_h2_")||n.starts_with("wang_h3_")||n.starts_with("wang_crypto_verify_") {
            if !official_symbol(n){return Err(bad("unknown official secure provider dispatcher"));}required=true;
        }
    }Ok(required)
}


fn bad(s: &str) -> String { format!("stock Linux ELF: {s}") }
fn u16at(d: &[u8], i: usize) -> Result<u16,String> {
    Ok(u16::from_le_bytes(d.get(i..i.checked_add(2).ok_or_else(||bad("header overflow"))?).ok_or_else(||bad("truncated header"))?.try_into().unwrap()))
}
fn u32at(d: &[u8], i: usize) -> Result<u32,String> {
    Ok(u32::from_le_bytes(d.get(i..i.checked_add(4).ok_or_else(||bad("header overflow"))?).ok_or_else(||bad("truncated header"))?.try_into().unwrap()))
}
fn u64at(d: &[u8], i: usize) -> Result<u64,String> {
    Ok(u64::from_le_bytes(d.get(i..i.checked_add(8).ok_or_else(||bad("header overflow"))?).ok_or_else(||bad("truncated header"))?.try_into().unwrap()))
}
fn put(d: &mut [u8], i: usize, b: &[u8]) -> Result<(),String> {
    d.get_mut(i..i.checked_add(b.len()).ok_or_else(||bad("write overflow"))?).ok_or_else(||bad("write outside image"))?.copy_from_slice(b); Ok(())
}
fn as_usize(v: u64) -> Result<usize,String> { usize::try_from(v).map_err(|_|bad("offset overflow")) }
fn align(n: usize, a: usize) -> Result<usize,String> {
    if !a.is_power_of_two() || a > PAGE { return Err(bad("unsupported alignment")); }
    Ok(n.checked_add(a-1).ok_or_else(||bad("alignment overflow"))? & !(a-1))
}
fn end(a: u64,b: u64) -> Result<u64,String> { a.checked_add(b).ok_or_else(||bad("range overflow")) }
fn bounded_file(d: &[u8], typ: u16) -> Result<object::File<'_>,String> {
    if d.len()>MAX || d.get(..7)!=Some(b"\x7fELF\x02\x01\x01") || u16at(d,16)?!=typ || u16at(d,18)?!=62
        || u16at(d,52)?!=64 || u16at(d,58)?!=64 || u16at(d,60)?>128 { return Err(bad("invalid ELF64 x86-64 input")); }
    let f=object::File::parse(d).map_err(|e|bad(&e.to_string()))?;
    if f.format()!=BinaryFormat::Elf || f.architecture()!=Architecture::X86_64
        || f.kind()!=if typ==1 {ObjectKind::Relocatable} else {ObjectKind::Dynamic}
        || f.symbols().take(65537).count()>65536 { return Err(bad("unexpected ELF input kind or symbol count")); }
    Ok(f)
}
#[derive(Clone,Copy)]
struct Ph { at:usize, kind:u32, flags:u32, off:u64, addr:u64, files:u64, mem:u64, align:u64 }
fn headers(d:&[u8])->Result<Vec<Ph>,String> {
    let off=as_usize(u64at(d,32)?)?;
    let n=usize::from(u16at(d,56)?);
    if u16at(d,16)?!=3 || n==0 || n>32 || u16at(d,54)?!=56 || off!=64 || off+n*56>d.len() {return Err(bad("invalid program-header table"));}
    let mut out=Vec::new();
    for i in 0..n {
        let at=off+i*56;
        let p=Ph {at,kind:u32at(d,at)?,flags:u32at(d,at+4)?,off:u64at(d,at+8)?,addr:u64at(d,at+16)?,files:u64at(d,at+32)?,mem:u64at(d,at+40)?,align:u64at(d,at+48)?};
        if end(p.off,p.files)?>d.len() as u64 || p.files>p.mem || !matches!(p.kind,1|2|6|7|0x6474e551|0x6474e552)
            || p.flags&!7!=0 || p.flags&3==3 {return Err(bad("unsafe program-header flags or range"));}
        if p.kind==1 && (p.mem==0 || p.align!=PAGE as u64 || p.off%p.align!=p.addr%p.align || !matches!(p.flags,4|5|6)
            || u64at(d,at+24)?!=p.addr || end(p.addr,p.mem)?>0x10000000) {return Err(bad("invalid PT_LOAD"));}
        out.push(p);
    }
    let loads:Vec<_>=out.iter().filter(|p|p.kind==1).collect();
    for w in loads.windows(2) {
        let previous=end(w[0].addr,w[0].mem)?;
        // Writable/text permissions must not overlap on a mapped page.
        if previous>w[1].addr || align(as_usize(previous)?,PAGE)? as u64 > w[1].addr/PAGE as u64*PAGE as u64 {
            return Err(bad("overlapping PT_LOAD"));
        }
    }
    // Nonempty file page ranges must not alias through two PT_LOADs, even
    // when virtual mappings differ. NOBITS loads own no file pages.
    for (i,a) in loads.iter().enumerate(){
        if a.files==0 {continue;}
        let lo=a.off/PAGE as u64*PAGE as u64;
        let hi=align(as_usize(end(a.off,a.files)?)?,PAGE)? as u64;
        for b in &loads[..i]{
            if b.files==0 {continue;}
            let blo=b.off/PAGE as u64*PAGE as u64;
            let bhi=align(as_usize(end(b.off,b.files)?)?,PAGE)? as u64;
            if lo<bhi&&blo<hi{return Err(bad("overlapping PT_LOAD file pages"));}
        }
    }
    let tls=one_kind(&out,7)?;
    if tls.flags!=4||tls.mem==0||tls.files==0||!tls.align.is_power_of_two()||tls.align>PAGE as u64
        || tls.addr%tls.align!=tls.off%tls.align{return Err(bad("invalid PT_TLS"));}
    let tls_owner=uniquely_mapped(&out,tls.addr,tls.mem,Some(6),false)?;
    if end(tls.addr,tls.files)?>end(tls_owner.addr,tls_owner.files)?||file_offset(tls_owner,tls.addr)?!=as_usize(tls.off)?{return Err(bad("TLS file owner mismatch"));}
    let stack=one_kind(&out,0x6474e551)?;
    if stack.flags!=6||stack.files!=0||stack.mem!=0{return Err(bad("invalid NX stack"));}
    let entry=u64at(d,24)?;
    if !loads.iter().any(|p|p.flags==5 && entry>=p.addr && entry< p.addr+p.files)
        || out.iter().filter(|p|p.kind==7).count()!=1
        || out.iter().filter(|p|p.kind==0x6474e551 && p.flags==6).count()!=1
        || out.iter().filter(|p|p.kind==6).count()!=1
        || out.iter().filter(|p|p.kind==PT_DYNAMIC).count()!=1||out.iter().filter(|p|p.kind==PT_GNU_RELRO).count()!=1 {return Err(bad("missing startup/TLS/NX-stack/PHDR"));}
    let gp=uniquely_mapped(&out,GOT,1,Some(6),false)?;
    if gp.addr!=GOT||gp.files!=0||gp.mem%PAGE as u64!=0||gp.mem>MAX as u64{return Err(bad("invalid reserved GOT load"));}
    let table=one_kind(&out,6)?;
    let table_owner=uniquely_mapped(&out,table.addr,(n*56) as u64,Some(4),true)?;
    if table.off!=off as u64||table.files!=(n*56) as u64||table.mem!=table.files||file_offset(table_owner,table.addr)?!=off{return Err(bad("program header owner mismatch"));}
    Ok(out)
}
const GOT: u64=0x01000000;
const PT_LOAD:u32=1;
const PT_DYNAMIC:u32=2;
const PT_GNU_RELRO:u32=0x6474e552;
const DT_RELA:u64=7;
const DT_RELASZ:u64=8;
const DT_RELACOUNT:u64=0x6ffffff9;
const MAX_RELATIVE:usize=262144;
fn uniquely_mapped(ph:&[Ph],addr:u64,len:u64,flags:Option<u32>,file:bool)->Result<Ph,String>{
    if len==0{return Err(bad("empty mapped range"));}
    let stop=end(addr,len)?;
    let mut found=None;
    for p in ph.iter().filter(|p|p.kind==PT_LOAD){
        if addr>=p.addr&&stop<=end(p.addr,if file{p.files}else{p.mem})?&&flags.is_none_or(|x|x==p.flags){
            if found.replace(*p).is_some(){return Err(bad("ambiguous mapped range"));}
        }
    }
    found.ok_or_else(||bad("range outside mapped owner"))
}
fn file_offset(p:Ph,addr:u64)->Result<usize,String>{
    as_usize(end(p.off,addr.checked_sub(p.addr).ok_or_else(||bad("mapping underflow"))?)?)
}
fn one_kind(ph:&[Ph],kind:u32)->Result<Ph,String>{
    let mut a=ph.iter().filter(|p|p.kind==kind);
    let p=*a.next().ok_or_else(||bad("required program header missing"))?;
    if a.next().is_some(){return Err(bad("duplicate program header"));}
    Ok(p)
}
struct Dynamic{
    tags:BTreeMap<u64,(usize,u64)>,
    relative:BTreeMap<u64,u64>,
}
fn dynamic_map(image:&[u8],ph:&[Ph],final_image:bool)->Result<Dynamic,String>{
    let dp=one_kind(ph,PT_DYNAMIC)?;
    let rp=one_kind(ph,PT_GNU_RELRO)?;
    if dp.flags!=6||dp.files!=dp.mem||dp.files!=16*16||rp.flags!=4||rp.files==0||rp.mem==0||
        dp.addr<rp.addr||end(dp.addr,dp.mem)?>end(rp.addr,rp.mem)?||
        rp.addr%PAGE as u64!=0||rp.mem%PAGE as u64!=0{return Err(bad("invalid static PIE dynamic/RELRO layout"));}
    let rp_owner=uniquely_mapped(ph,rp.addr,rp.mem,Some(6),false)?;
    if file_offset(rp_owner,rp.addr)?!=as_usize(rp.off)?{return Err(bad("RELRO file owner mismatch"));}
    let owner=uniquely_mapped(ph,dp.addr,dp.files,Some(6),true)?;
    if file_offset(owner,dp.addr)?!=as_usize(dp.off)?{return Err(bad("dynamic file owner mismatch"));}
    let mut tags=BTreeMap::new();
    for i in 0..16{
        let at=as_usize(dp.off)?+i*16;
        let tag=u64at(image,at)?;
        let v=u64at(image,at+8)?;
        if (tag==0)!=(i==15)||tags.insert(tag,(at+8,v)).is_some(){return Err(bad("invalid/duplicate dynamic tag"));}
    }
    let expected:BTreeSet<u64>=[0,4,5,6,7,8,9,10,11,12,13,21,30,0x6ffffef5,0x6ffffff9,0x6ffffffb].into_iter().collect();
    if tags.keys().copied().collect::<BTreeSet<_>>()!=expected{return Err(bad("unsupported dynamic tags (no external loader or symbols)"));}
    let value=|tag|tags[&tag].1;
    if value(0)!=0||value(30)!=8||value(0x6ffffffb)!=0x08000001||value(21)!=0||
        value(9)!=24||value(11)!=24||value(10)!=1||value(8)%24!=0||value(DT_RELACOUNT)!=value(8)/24||
        value(DT_RELACOUNT)==0||value(DT_RELACOUNT)>MAX_RELATIVE as u64{return Err(bad("invalid static PIE flags/table dimensions"));}
    for (tag,len) in [(4,16),(0x6ffffef5,28),(5,1),(6,24)]{uniquely_mapped(ph,value(tag),len,Some(4),true)?;}
    for tag in [12,13]{uniquely_mapped(ph,value(tag),1,Some(5),true)?;}
    let rela=uniquely_mapped(ph,value(DT_RELA),value(DT_RELASZ),Some(4),true)?;
    if final_image!=(rela.addr==VA[1]){return Err(bad("relative table ownership mismatch"));}
    let at=file_offset(rela,value(DT_RELA))?;
    let mut relative=BTreeMap::new();
    for i in 0..as_usize(value(DT_RELACOUNT))?{
        let pos=at.checked_add(i*24).ok_or_else(||bad("relative table overflow"))?;
        let target=u64at(image,pos)?;let info=u64at(image,pos+8)?;let addend=u64at(image,pos+16)?;
        if info!=8||target%8!=0||addend>i64::MAX as u64||relative.insert(target,addend).is_some(){
            return Err(bad("invalid/duplicate RELATIVE fixup"));
        }
        let p=uniquely_mapped(ph,target,8,Some(6),false)?;
        if (!final_image&&p.addr==GOT)||(!final_image&&VA.contains(&p.addr))||target>=dp.addr&&target<end(dp.addr,dp.mem)?{
            return Err(bad("unexpected RELATIVE target"));
        }
        if addend!=0{uniquely_mapped(ph,addend,1,None,false)?;}
    }
    Ok(Dynamic{tags,relative})
}

pub(super) fn stock_external_symbol(name:&str)->bool {
    name.starts_with("wang_ffi_resolve") || name=="wang_ptr_resolve" ||
        name.starts_with("wang_plugin") || name=="dlopen" || name=="dlsym" || name=="dlclose"
}
pub(super) fn prepare_for_target(bytes:&[u8],target:&target_lexicon::Triple)->Result<Vec<u8>,String>{
    if super::targets::is_stock_linux_arm64(target){super::elf_stock_aarch64_profile::prepare(bytes)}
    else if super::targets::is_stock_linux(target){prepare(bytes)}
    else{Err(bad("unsupported Linux stock target"))}
}
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String> {
    if let Some(e)=super::linker::LINUX_STOCK_VALIDATION_ERROR {return Err(bad(e));}
    let digest=format!("{:x}",Sha256::digest(TEMPLATE));
    if digest!=SHA.trim() {return Err(bad("embedded runtime digest mismatch"));}
    if official_provider_imports(bytes)? {
        if let Some(e)=super::linker::SECURE_STOCK_VALIDATION_ERROR {return Err(bad(&format!("CWANG=0 official secure provider asset invalid: {e}")));}
        if format!("{:x}",Sha256::digest(SECURE_TEMPLATE))!=SECURE_SHA.trim(){return Err(bad("official secure provider asset digest mismatch"));}
        let base=bounded_file(TEMPLATE,3)?;let mut allowed=BTreeSet::new();
        for sym in base.symbols().filter(|s|s.is_definition()&&s.is_global()) {allowed.insert(sym.name().map_err(|_|bad("invalid base runtime symbol"))?.to_owned());}
        allowed.extend(super::secure_stock_abi::declarations().map(|(s,_)|s.to_owned()));
        prepare_with_notices(SECURE_TEMPLATE,bytes,SECURE_NOTICES,Some(&allowed))
    } else {prepare_with(TEMPLATE,bytes)}
}
// Exact typed compiler declarations, not the runtime's global ELF namespace.
// The dynamic dispatchers are the audited Linux branches of hosted_import;
// four memory names are Cranelift's documented default lowering libcalls.
pub(super) fn public_runtime_imports()->Result<BTreeSet<String>,String>{
    let catalog=super::Runtime::catalog(cranelift_codegen::ir::types::I64,
        cranelift_codegen::isa::CallConv::SystemV,false,false)?;
    let mut names:BTreeSet<_>=catalog.imports.into_iter().map(|i|i.name).collect();
    names.extend(["wang_capture_args","wang_eprintln_str","wang_posix_fs","wang_posix_os",
        "wang_posix_net","wang_posix_recv_into","wang_posix_tcp_ready","wang_posix_udp_window",
        "wang_posix_private_reader","wang_posix_atomic","wang_posix_server","wang_posix_sync",
        "wang_frame_codec","wang_linux_exec","memcpy","memset","memmove","memcmp"]
        .into_iter().map(str::to_owned));
    names.extend(super::logging::LOG_RUNTIME_ABI.iter().map(|(name,_,_)|(*name).to_owned()));
    names.extend(super::secure_stock_abi::declarations().map(|(name,_)|name.to_owned()));
    names.retain(|name|!stock_external_symbol(name));
    Ok(names)
}
#[derive(Clone,Copy)]
struct RuntimeSymbol {address:u64,size:u64,executable:bool}
fn prepare_with(template:&[u8], bytes:&[u8])->Result<Vec<u8>,String> {prepare_with_notices(template,bytes,NOTICES,None)}
fn prepare_with_notices(template:&[u8], bytes:&[u8], notices:&[u8],allowed:Option<&BTreeSet<String>>)->Result<Vec<u8>,String> {
    prepare_with_notices_profile(template,bytes,notices,allowed,false)
}
#[cfg(all(test,target_os="linux",target_arch="x86_64"))]
pub(super) fn prepare_http_fixture(template:&[u8],bytes:&[u8],notices:&[u8])->Result<Vec<u8>,String>{
    use super::http_stock_fixture::IMPORT;
    if official_provider_imports(bytes)? {return Err(bad("mixed secure and private HTTP profile"));}
    if super::font_stock_abi::provider_imports(bytes)?||super::gui_stock_abi::provider_imports(bytes)?||super::msi_stock_abi::provider_imports(bytes)? {
        return Err(bad("mixed stock and private HTTP profiles"));
    }
    let f=bounded_file(bytes,1)?;let mut requested=false;
    for sym in f.symbols().filter(|s|s.is_undefined()){
        let name=sym.name().map_err(|_|bad("invalid private HTTP symbol"))?;
        if name==IMPORT {if requested{return Err(bad("duplicate private HTTP dispatcher"));}requested=true;}
        else if name.starts_with("wang_http_")&&name!="wang_http_response"{return Err(bad("unknown private HTTP dispatcher"));}
    }
    if !requested{return Err(bad("missing private HTTP dispatcher"));}
    let base=bounded_file(TEMPLATE,3)?;let mut allowed=BTreeSet::new();
    if format!("{:x}",Sha256::digest(TEMPLATE))!=SHA.trim() || super::linker::LINUX_STOCK_VALIDATION_ERROR.is_some(){return Err(bad("ordinary signed base invalid"));}
    for sym in base.symbols().filter(|s|s.is_definition()&&s.is_global()){allowed.insert(sym.name().map_err(|_|bad("invalid base runtime symbol"))?.to_owned());}
    allowed.insert(IMPORT.to_owned());
    prepare_with_notices_profile(template,bytes,notices,Some(&allowed),true)
}
fn prepare_with_notices_profile(template:&[u8], bytes:&[u8], notices:&[u8],allowed:Option<&BTreeSet<String>>,private_http:bool)->Result<Vec<u8>,String> {
    let tf=bounded_file(template,3)?;
    let ph=headers(template)?;
    let mut dm=dynamic_map(template,&ph,false)?;
    let old_relative=dm.relative.len();
    let f=bounded_file(bytes,1)?;
    let mut public=public_runtime_imports()?;
    if private_http {
        if !cfg!(all(test,target_os="linux",target_arch="x86_64")){return Err(bad("private HTTP profile is test-only"));}
        public.insert("wang_http_fetch_h1_checked".to_owned());
    }
    let mut runtime=BTreeMap::new();
    for s in tf.symbols().filter(|s|s.is_definition() && s.is_global()) {
        let name=s.name().map_err(|_|bad("invalid runtime symbol name"))?;
        if name.is_empty()||allowed.is_some_and(|a|!a.contains(name)) {continue;}
        let address=s.address();
        if !ph.iter().any(|p|p.kind==1 && address>=p.addr && address<p.addr+p.mem) {continue;}
        let executable=s.kind()==object::SymbolKind::Text && s.section_index().and_then(|idx|tf.section_by_index(idx).ok()).is_some_and(|sec| {
            let lim=sec.address().checked_add(sec.size());
            matches!(sec.flags(),SectionFlags::Elf{sh_flags,..} if sh_flags.0&7==6) &&
                address>=sec.address() && lim.is_some_and(|e|address<e && address.checked_add(s.size()).is_some_and(|n|n<=e)) &&
                ph.iter().any(|p|p.kind==1 && p.flags==5 && address>=p.addr &&
                    p.addr.checked_add(p.files).is_some_and(|e|address<e && address.checked_add(s.size()).is_some_and(|n|n<=e)))
        });
        if runtime.insert(name,RuntimeSymbol{address,size:s.size(),executable}).is_some() {return Err(bad("duplicate runtime symbol"));}
    }
    // Reserve canonical read-only RELA prefix before assigning section RVAs.
    // Validate actual relocation sites below before emitting any output.
    let mut prospective=BTreeSet::new();let mut count=0usize;
    for sec in f.sections(){for (_,r) in sec.relocations(){
        count=count.checked_add(1).ok_or_else(||bad("relocation count"))?;
        if count>MAX_RELATIVE{return Err(bad("relocation count exceeds bound"));}
        if let RelocationFlags::Elf{r_type}=r.flags(){if r_type.0==9{
            let RelocationTarget::Symbol(si)=r.target() else{return Err(bad("invalid GOT relocation target"));};
            prospective.insert(si.0);
        }}
    }}
    let rows=old_relative.checked_add(prospective.len()).and_then(|n|n.checked_add(1)).ok_or_else(||bad("relative row count overflow"))?;
    if rows>MAX_RELATIVE{return Err(bad("combined relative count exceeds bound"));}
    let prefix=align(rows.checked_mul(24).ok_or_else(||bad("relative table length"))?,16)?;
    if prefix>MAX{return Err(bad("relative table exceeds bound"));}
    let mut g:[Vec<u8>;3]=std::array::from_fn(|_|Vec::new());
    g[1].resize(prefix,0);
    let mut places:HashMap<SectionIndex,(usize,usize,usize,u64)>=HashMap::new();
    for s in f.sections() {
        let SectionFlags::Elf{sh_flags,sh_type}=s.flags() else {return Err(bad("non-ELF section"));};
        let sh_flags=sh_flags.0;
        if sh_flags&2==0 {continue;}
        if sh_flags&!7!=0 || sh_flags&5==5 {return Err(bad("unsupported allocated section flags"));}
        let name=s.name().map_err(|_|bad("invalid section name"))?;
        // Cranelift's actual ELF input contains these ordinary allocated sections.
        let kind=match (name,sh_flags) {
            (".text",6)=>0, (".rodata",2)=>1, (".data",3)|(".bss",3)=>2,
            _=>return Err(bad(&format!("unsupported allocated section {name}"))),
        };
        if (name==".bss" && sh_type.0!=8) || (name!=".bss" && sh_type.0!=1) {return Err(bad("unexpected allocated section type"));}
        let size=as_usize(s.size())?;
        let pos=align(g[kind].len(),as_usize(s.align().max(1))?)?;
        let finish=pos.checked_add(size).ok_or_else(||bad("section overflow"))?;
        if finish>MAX {return Err(bad("section exceeds lane bound"));}
        g[kind].resize(finish,0);
        if name==".bss" {
            if s.file_range().is_some() {return Err(bad("file-backed bss"));}
        } else {
            let data=s.data().map_err(|e|bad(&e.to_string()))?;
            if data.len()!=size {return Err(bad("section length mismatch"));}
            g[kind][pos..finish].copy_from_slice(data);
        }
        if places.insert(s.index(),(kind,pos,size,s.address())).is_some() {return Err(bad("duplicate section"));}
    }
    fn sym_addr(f:&object::File<'_>, places:&HashMap<SectionIndex,(usize,usize,usize,u64)>,
        runtime:&BTreeMap<&str,RuntimeSymbol>, public:&BTreeSet<String>,index:SymbolIndex,branch:bool)->Result<u64,String> {
        let s=f.symbol_by_index(index).map_err(|e|bad(&e.to_string()))?;
        if s.is_undefined() {
            let name=s.name().map_err(|_|bad("invalid imported symbol"))?;
            if stock_external_symbol(name) {return Err(bad("third-party C FFI requires CWANG=1"));}
            return runtime.get(name).filter(|s|public.contains(name)&&s.executable).map(|s|s.address)
                .ok_or_else(||bad(&format!("unsupported runtime symbol {name} (external adapters require CWANG=1)")));
        }
        let section=s.section_index().ok_or_else(||bad("unsupported absolute symbol"))?;
        let &(kind,pos,size,base)=places.get(&section).ok_or_else(||bad("symbol outside allocated sections"))?;
        let rel=s.address().checked_sub(base).ok_or_else(||bad("symbol address underflow"))?;
        if end(rel,s.size())?>size as u64 {return Err(bad("symbol range outside section"));}
        if branch && (kind!=0 || s.kind()!=object::SymbolKind::Text || rel>=size as u64) {
            return Err(bad("branch target outside executable symbol"));
        }
        end(VA[kind],end(pos as u64,rel)?)
    }
    let mut got:HashMap<SymbolIndex,u64>=HashMap::new();
    let mut sites=BTreeSet::new();
    for s in f.sections() {
        let Some(&(kind,pos,size,_))=places.get(&s.index()) else {
            if s.relocations().next().is_some() {return Err(bad("unallocated relocation section"));}
            continue;
        };
        for (off,r) in s.relocations() {
            if sites.len()>=262144 || !sites.insert((s.index().0,off)) || end(off,4)?>size as u64
                || (1..4).any(|n|off.checked_sub(n).is_some_and(|x|sites.contains(&(s.index().0,x))) ||
                    off.checked_add(n).is_some_and(|x|sites.contains(&(s.index().0,x)))) {return Err(bad("invalid/overlapping relocation site"));}
            let RelocationFlags::Elf{r_type}=r.flags() else {return Err(bad("non-ELF relocation"));};
            let r_type=r_type.0;
            let RelocationTarget::Symbol(si)=r.target() else {return Err(bad("unsupported relocation target"));};
            if !matches!(r_type,2|4|9) || r.has_implicit_addend() || r.size()!=32 {
                return Err(bad(&format!("unsupported x86-64 relocation {r_type}")));
            }
            if matches!(r_type,4|9) && (kind!=0 || r.addend()!=-4) {
                return Err(bad("invalid PLT/GOT relocation site or addend"));
            }
            // External function authority is the exact reviewed entry, not
            // any neighboring executable byte. Genuine x64 Cranelift stock
            // imports use GOTPCREL(-4); PLT32(-4) is already admitted.
            // No genuine undefined PC32 import is in the pinned cohort.
            if f.symbol_by_index(si).map_err(|e|bad(&e.to_string()))?.is_undefined()
                && (!matches!(r_type,4|9) || r.addend()!=-4) {
                return Err(bad("unsupported external runtime relocation type or addend"));
            }
            let mut target=sym_addr(&f,&places,&runtime,&public,si,r_type==4)?;
            if r_type==9 {
                target=if let Some(x)=got.get(&si) {*x} else {
                    let off=got.len().checked_mul(8).ok_or_else(||bad("GOT offset overflow"))?;
                    if off+8>MAX{return Err(bad("GOT exceeds lane bound"));}
                    let address=end(GOT,off as u64)?;
                    if dm.relative.insert(address,target).is_some(){return Err(bad("GOT relative collision"));}
                    got.insert(si,address); address
                };
            }
            let offset=pos+as_usize(off)?;
            let p=VA[kind]+offset as u64;
            let disp=i32::try_from(i128::from(target)+i128::from(r.addend())-i128::from(p)).map_err(|_|bad("relative relocation overflow"))?;
            put(&mut g[kind],offset,&disp.to_le_bytes())?;
        }
    }
    // Every distributed executable carries the exact third-party notices
    // in its immutable readable segment, even if copied without sidecars.
    if g[1].len().checked_add(notices.len()+1).is_none_or(|n|n>MAX) {return Err(bad("notice segment exceeds lane bound"));}
    g[1].push(0); g[1].extend_from_slice(notices);
    let mut entry=None;
    for s in f.symbols().filter(|s|s.is_definition() && s.name().ok()==Some("main")) {
        let idx=s.section_index().ok_or_else(||bad("main section missing"))?;
        if places.get(&idx).map(|x|x.0)!=Some(0) || entry.replace(sym_addr(&f,&places,&runtime,&public,s.index(),true)?).is_some() {return Err(bad("invalid/duplicate main"));}
    }
    let entry=entry.ok_or_else(||bad("main not found"))?;
    if entry<VA[0] || entry>=VA[0]+g[0].len() as u64 {return Err(bad("main outside user text"));}
    let retained=ph.iter().map(|p|p.off+p.files).max().ok_or_else(||bad("empty program-header table"))?;
    let mut out=template[..as_usize(retained)?].to_vec();
    let RuntimeSymbol{address:slot,size:slot_size,executable:false}=*runtime.get("wang_user_entry").ok_or_else(||bad("runtime entry cell missing"))? else{return Err(bad("runtime entry cell executable"));};
    if slot_size!=8 {return Err(bad("runtime entry cell has wrong size"));}
    let cell=ph.iter().find(|p|p.kind==1 && p.flags==6 && slot>=p.addr && slot+8<=p.addr+p.files).ok_or_else(||bad("entry cell outside writable file range"))?;
    let cell=as_usize(cell.off+slot-cell.addr)?;
    if u64at(&out,cell)?!=1 {return Err(bad("entry cell sentinel mismatch"));}
    if dm.relative.insert(slot,entry).is_some(){return Err(bad("entry relative collision"));}
    if dm.relative.len()!=rows||got.len()!=prospective.len(){return Err(bad("relative count changed"));}
    put(&mut out,cell,&0u64.to_le_bytes())?;
    for (i,(target,addend)) in dm.relative.iter().enumerate(){
        let at=i*24;put(&mut g[1],at,&target.to_le_bytes())?;
        put(&mut g[1],at+8,&8u64.to_le_bytes())?;
        put(&mut g[1],at+16,&addend.to_le_bytes())?;
    }
    for (tag,val) in [(DT_RELA,VA[1]),(DT_RELASZ,(rows*24) as u64),(DT_RELACOUNT,rows as u64)]{
        put(&mut out,dm.tags[&tag].0,&val.to_le_bytes())?;
    }
    let get=uniquely_mapped(&ph,GOT,1,Some(6),false)?;
    let got_size=align(got.len().checked_mul(8).ok_or_else(||bad("GOT size overflow"))?.max(1),PAGE)?;
    if got_size>MAX||end(GOT,got_size as u64)?>VA[0]{return Err(bad("GOT slot capacity"));}
    put(&mut out,get.at+40,&(got_size as u64).to_le_bytes())?;
    for (i,b) in g.iter_mut().enumerate() {
        if b.is_empty() {b.push(0);}
        let mut slots=ph.iter().filter(|p|p.kind==1 && p.addr==VA[i]);
        let p=slots.next().ok_or_else(||bad("reserved load missing"))?;
        let next=ph.iter().filter(|p|p.kind==1 && p.addr>VA[i]).map(|p|p.addr).min().ok_or_else(||bad("reserved load bound missing"))?;
        if slots.next().is_some() || p.flags!=PF[i] || align(as_usize(VA[i]+b.len() as u64)?,PAGE)? as u64>next {return Err(bad("reserved slot overflow"));}
        let off=align(out.len(),PAGE)?;
        if off.checked_add(b.len()).is_none_or(|end|end>MAX) {return Err(bad("final image exceeds lane bound"));}
        out.resize(off,0); out.extend_from_slice(b);
        put(&mut out,p.at+8,&(off as u64).to_le_bytes())?;
        put(&mut out,p.at+32,&(b.len() as u64).to_le_bytes())?;
        put(&mut out,p.at+40,&(b.len() as u64).to_le_bytes())?;
    }
    // The prelinked template symbol table describes runtime only. Do not emit
    // misleading old section headers for this relocated executable.
    put(&mut out,40,&0u64.to_le_bytes())?;
    put(&mut out,58,&[0;6])?;
    let final_ph=headers(&out)?;
    let final_dm=dynamic_map(&out,&final_ph,true)?;
    if final_dm.relative!=dm.relative{return Err(bad("final relative table differs"));}
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_real_cranelift_and_forged_relocations() {
        let build=crate::tests::in_memory_build("fn main(){Io.Println(\"stock\");}");
        let (obj,_,_)=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap().compile().unwrap();
        let image=prepare(&obj).unwrap();
        assert_eq!(image,prepare(&obj).unwrap());
        assert!(image.windows(NOTICES.len()).any(|window|window==NOTICES));
        assert_eq!(u64at(&image,40).unwrap(),0);
        assert!(headers(&image).is_ok());
        // Actual relocation table from the compiler, not a fabricated object.
        let f=object::File::parse(&*obj).unwrap();
        let (off,len)=f.section_by_name(".rela.text").unwrap().file_range().unwrap();
        assert!(len>=24);
        let mut unsupported=obj.clone();
        put(&mut unsupported,off as usize+8,&99u32.to_le_bytes()).unwrap();
        assert!(prepare(&unsupported).unwrap_err().contains("unsupported"));
        let mut malformed=obj.clone();
        put(&mut malformed,off as usize,&u64::MAX.to_le_bytes()).unwrap();
        assert!(prepare(&malformed).is_err());
        let mut overlapping=obj.clone();
        if len>=48 {
            let first=u64at(&obj,off as usize).unwrap();
            put(&mut overlapping,off as usize+24,&first.to_le_bytes()).unwrap();
            assert!(prepare(&overlapping).is_err());
        }
    }
    #[test]
    fn stock_private_imports_and_forged_branch_rejected(){
        let public=public_runtime_imports().unwrap();
        for name in ["wang_user_entry","_start","__libc_start_main","malloc","free","proof_feed"] {assert!(!public.contains(name));}
        let build=crate::tests::in_memory_build("fn Helper()->int64{return 7;} fn main(){Io.Println(Helper());}");
        let (obj,_,_)=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap().compile().unwrap();
        assert!(prepare(&obj).is_ok());
        let f=object::File::parse(&*obj).unwrap();
        let (off,len)=f.section_by_name(".rela.text").unwrap().file_range().unwrap();
        let (symtab,_)=f.section_by_name(".symtab").unwrap().file_range().unwrap();
        let (strtab,_)=f.section_by_name(".strtab").unwrap().file_range().unwrap();
        let mut local=None;let mut imported=None;let mut external_rows=Vec::new();
        for row in (off as usize..(off+len) as usize).step_by(24){
            let info=u64at(&obj,row+8).unwrap();
            let index=SymbolIndex((info>>32) as usize);let symbol=f.symbol_by_index(index).unwrap();
            let at=symtab as usize+24*index.0;
            if symbol.is_undefined() {
                assert!(matches!(info as u32,4|9));
                assert_eq!(u64at(&obj,row+16).unwrap() as i64,-4);
                external_rows.push(row);
                if symbol.name().unwrap().len()>=15 {imported=Some((symbol.name().unwrap().len(),at));}
            }
            if info as u32==4 && symbol.kind()==object::SymbolKind::Text && symbol.section_index().is_some(){local=Some((row,at,f.section_by_index(symbol.section_index().unwrap()).unwrap().size()));}
        }
        assert!(!external_rows.is_empty());
        for row in external_rows {
            let mut forged=obj.clone();
            let info=u64at(&forged,row+8).unwrap();
            // Explicit undefined PC32 refusal, even with the ordinary -4.
            put(&mut forged,row+8,&((info & !0xffff_ffff)|2).to_le_bytes()).unwrap();
            assert!(prepare(&forged).unwrap_err().contains("external runtime relocation"));
            let mut forged=obj.clone();
            put(&mut forged,row+16,&0u64.to_le_bytes()).unwrap();
            assert!(prepare(&forged).unwrap_err().contains("addend"));
        }
        let (n,at)=imported.expect("genuine long typed runtime import");
        let name_at=strtab as usize+u32at(&obj,at).unwrap() as usize;
        for private in ["wang_user_entry","malloc","_start"]{
            let mut forged=obj.clone();let mut replacement=vec![0;n+1];replacement[..private.len()].copy_from_slice(private.as_bytes());
            put(&mut forged,name_at,&replacement).unwrap();
            assert!(prepare(&forged).unwrap_err().contains("unsupported runtime symbol"));
        }
        let (row,at,text_size)=local.expect("genuine local PLT32 call");
        let mut forged=obj.clone();put(&mut forged,at+8,&text_size.to_le_bytes()).unwrap();put(&mut forged,at+16,&0u64.to_le_bytes()).unwrap();
        assert!(prepare(&forged).unwrap_err().contains("branch target"));
        let mut forged=obj.clone();put(&mut forged,row+16,&0u64.to_le_bytes()).unwrap();
        assert!(prepare(&forged).unwrap_err().contains("addend"));
    }
    #[test]
    fn official_secure_stock_exact_dispatchers_and_no_raw_abi(){
        let build=crate::tests::in_memory_build("fn main(){Io.Println(Net.TlsStatus(0 as int64));Io.Println(Net.H2Status(0 as int64));Io.Println(Net.H3Status(0 as int64));}");
        let (obj,_,_)=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap().compile().unwrap();
        assert!(official_provider_imports(&obj).unwrap());let image=prepare(&obj).unwrap();assert!(image.windows(SECURE_NOTICES.len()).any(|w|w==SECURE_NOTICES));assert!(headers(&image).is_ok());assert_eq!(image,prepare(&obj).unwrap());
        let mut unknown=obj.clone();let at=unknown.windows(b"wang_tls_op\0".len()).position(|w|w==b"wang_tls_op\0").unwrap();put(&mut unknown,at,b"wang_tls_no\0").unwrap();assert!(official_provider_imports(&unknown).unwrap_err().contains("unknown official"));
        let mut raw=obj.clone();let at=raw.windows(b"wang_h2_op\0".len()).position(|w|w==b"wang_h2_op\0").unwrap();put(&mut raw,at,b"proof_feed\0").unwrap();assert!(official_provider_imports(&raw).unwrap());assert!(prepare(&raw).unwrap_err().contains("unsupported runtime symbol proof_feed"));
    }
    #[test]
    fn ed25519_stock_exact_dispatcher_only() {
        let build=crate::tests::in_memory_build("fn main(){const r=Crypto.VerifyEd25519(Bytes.New(32),Bytes.New(0),Bytes.New(64));Assert(Result.IsOk(r));Io.Println(Net.TlsStatus(0 as int64));}");
        let mut compiler=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap();
        compiler.stock_no_external_ffi=true;
        let (obj,_,_)=compiler.compile().unwrap();
        assert!(official_provider_imports(&obj).unwrap());
        let image=prepare(&obj).unwrap();
        assert!(image.windows(SECURE_NOTICES.len()).any(|w|w==SECURE_NOTICES));
        assert!(headers(&image).is_ok());
        assert_eq!(image,prepare(&obj).unwrap());
        let symbol=b"wang_crypto_verify_ed25519\0";
        let at=obj.windows(symbol.len()).position(|w|w==symbol).unwrap();
        let mut unknown=obj.clone();put(&mut unknown,at,b"wang_crypto_verify_ed25518\0").unwrap();
        assert!(official_provider_imports(&unknown).unwrap_err().contains("unknown official"));
        let mut raw=obj.clone();put(&mut raw,at,b"wang_secure_verify_ed25519\0").unwrap();
        assert!(official_provider_imports(&raw).unwrap());
        assert!(prepare(&raw).unwrap_err().contains("unsupported runtime symbol wang_secure_verify_ed25519"));
        let hosted=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap();
        assert!(hosted.compile().is_err());
    }
    #[test]
    fn static_pie_dynamic_rows_and_file_ownership_fail_before_output() {
        for template in [TEMPLATE,SECURE_TEMPLATE] {
            let ph=headers(template).unwrap();let dm=dynamic_map(template,&ph,false).unwrap();
            let rela=uniquely_mapped(&ph,dm.tags[&DT_RELA].1,dm.tags[&DT_RELASZ].1,Some(4),true).unwrap();
            let at=file_offset(rela,dm.tags[&DT_RELA].1).unwrap();
            let check=|b:&[u8]|headers(b).and_then(|p|dynamic_map(b,&p,false)).is_err();
            let mut duplicate=template.to_vec(); let first=u64at(template,at).unwrap();put(&mut duplicate,at+24,&first.to_le_bytes()).unwrap();assert!(check(&duplicate));
            let mut ifunc=template.to_vec();put(&mut ifunc,at+8,&37u64.to_le_bytes()).unwrap();assert!(check(&ifunc));
            let mut rx=template.to_vec();let text=ph.iter().find(|p|p.kind==1&&p.flags==5&&p.files>=8&&p.addr%8==0).unwrap();put(&mut rx,at,&text.addr.to_le_bytes()).unwrap();assert!(check(&rx));
            let mut needed=template.to_vec();let tag=dm.tags[&21].0-8;put(&mut needed,tag,&1u64.to_le_bytes()).unwrap();assert!(check(&needed));
            let mut count=template.to_vec();put(&mut count,dm.tags[&DT_RELACOUNT].0,&0u64.to_le_bytes()).unwrap();assert!(check(&count));
            let mut file_alias=template.to_vec();let r=ph.iter().find(|p|p.kind==1&&p.addr==VA[1]).unwrap();let x=ph.iter().find(|p|p.kind==1&&p.addr==VA[0]).unwrap();put(&mut file_alias,r.at+8,&x.off.to_le_bytes()).unwrap();assert!(check(&file_alias));
            let mut tls=template.to_vec();let t=one_kind(&ph,7).unwrap();put(&mut tls,t.at+16,&VA[1].to_le_bytes()).unwrap();assert!(check(&tls));
        }
    }
    #[test]
    fn stock_template_page_wx_and_truncation_rejected() {
        let build=crate::tests::in_memory_build("fn main(){}");
        let (obj,_,_)=crate::AotCompiler::new(&build,false,Some("x86_64-unknown-linux-musl"),Vec::new(),false).unwrap().compile().unwrap();
        assert!(prepare_with(&TEMPLATE[..64],&obj).is_err());
        let mut writable_executable=TEMPLATE.to_vec();
        let ph=headers(TEMPLATE).unwrap();
        let rx=ph.iter().find(|p|p.addr==VA[0]).unwrap();
        put(&mut writable_executable,rx.at+4,&7u32.to_le_bytes()).unwrap();
        assert!(prepare_with(&writable_executable,&obj).is_err());
        let mut page_overlap=TEMPLATE.to_vec();
        let ro=ph.iter().find(|p|p.addr==VA[1]).unwrap();
        put(&mut page_overlap,ro.at+16,&VA[0].to_le_bytes()).unwrap();
        put(&mut page_overlap,ro.at+24,&VA[0].to_le_bytes()).unwrap();
        assert!(prepare_with(&page_overlap,&obj).is_err());
        assert!(prepare(&obj[..64]).is_err());
    }
}
