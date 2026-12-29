//! Bounded compiler-owned x86-64 static musl template linker.
//! Initial fixed-address ET_EXEC feasibility lane; not a PIE production claim.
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
        || f.kind()!=if typ==1 {ObjectKind::Relocatable} else {ObjectKind::Executable}
        || f.symbols().take(65537).count()>65536 { return Err(bad("unexpected ELF input kind or symbol count")); }
    Ok(f)
}
#[derive(Clone,Copy)]
struct Ph { at:usize, kind:u32, flags:u32, off:u64, addr:u64, files:u64, mem:u64, align:u64 }
fn headers(d:&[u8])->Result<Vec<Ph>,String> {
    let off=as_usize(u64at(d,32)?)?;
    let n=usize::from(u16at(d,56)?);
    if n==0 || n>32 || u16at(d,54)?!=56 || off!=64 || off+n*56>d.len() {return Err(bad("invalid program-header table"));}
    let mut out=Vec::new();
    for i in 0..n {
        let at=off+i*56;
        let p=Ph {at,kind:u32at(d,at)?,flags:u32at(d,at+4)?,off:u64at(d,at+8)?,addr:u64at(d,at+16)?,files:u64at(d,at+32)?,mem:u64at(d,at+40)?,align:u64at(d,at+48)?};
        if end(p.off,p.files)?>d.len() as u64 || p.files>p.mem || p.kind==2 || p.kind==3
            || p.flags&!7!=0 || p.flags&3==3 {return Err(bad("unsafe program-header flags or range"));}
        if p.kind==1 && (p.align!=PAGE as u64 || p.off%p.align!=p.addr%p.align || !matches!(p.flags,4|5|6)
            || u64at(d,at+24)?!=p.addr || end(p.addr,p.mem)?>0x10000000) {return Err(bad("invalid PT_LOAD"));}
        out.push(p);
    }
    let loads:Vec<_>=out.iter().filter(|p|p.kind==1).collect();
    for w in loads.windows(2) {
        let previous=end(w[0].addr,w[0].mem)?;
        // Writable/text permissions must not overlap on a mapped page.
        if previous>w[1].addr || (w[0].flags!=w[1].flags && align(as_usize(previous)?,PAGE)? as u64 > w[1].addr/PAGE as u64*PAGE as u64) {
            return Err(bad("overlapping PT_LOAD"));
        }
    }
    let entry=u64at(d,24)?;
    if !loads.iter().any(|p|p.flags==5 && entry>=p.addr && entry< p.addr+p.files)
        || out.iter().filter(|p|p.kind==7).count()!=1
        || out.iter().filter(|p|p.kind==0x6474e551 && p.flags==6).count()!=1
        || out.iter().filter(|p|p.kind==6).count()!=1 {return Err(bad("missing startup/TLS/NX-stack/PHDR"));}
    Ok(out)
}

pub(super) fn stock_external_symbol(name:&str)->bool {
    name.starts_with("wang_ffi_resolve") || name=="wang_ptr_resolve" ||
        name.starts_with("wang_plugin") || name=="dlopen" || name=="dlsym" || name=="dlclose"
}
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String> {
    if let Some(e)=super::linker::LINUX_STOCK_VALIDATION_ERROR {return Err(bad(e));}
    let digest=format!("{:x}",Sha256::digest(TEMPLATE));
    if digest!=SHA.trim() {return Err(bad("embedded runtime digest mismatch"));}
    if official_provider_imports(bytes)? {
        if let Some(e)=super::linker::SECURE_STOCK_VALIDATION_ERROR {return Err(bad(&format!("CWANG=0 official secure provider asset invalid: {e}")));}
        if format!("{:x}",Sha256::digest(SECURE_TEMPLATE))!=SECURE_SHA.trim(){return Err(bad("official secure provider asset digest mismatch"));}
        let base=bounded_file(TEMPLATE,2)?;let mut allowed=BTreeSet::new();
        for sym in base.symbols().filter(|s|s.is_definition()&&s.is_global()) {allowed.insert(sym.name().map_err(|_|bad("invalid base runtime symbol"))?.to_owned());}
        allowed.extend(super::secure_stock_abi::declarations().map(|(s,_)|s.to_owned()));
        prepare_with_notices(SECURE_TEMPLATE,bytes,SECURE_NOTICES,Some(&allowed))
    } else {prepare_with(TEMPLATE,bytes)}
}
fn prepare_with(template:&[u8], bytes:&[u8])->Result<Vec<u8>,String> {prepare_with_notices(template,bytes,NOTICES,None)}
fn prepare_with_notices(template:&[u8], bytes:&[u8], notices:&[u8],allowed:Option<&BTreeSet<String>>)->Result<Vec<u8>,String> {
    let tf=bounded_file(template,2)?;
    let ph=headers(template)?;
    let f=bounded_file(bytes,1)?;
    let mut runtime=BTreeMap::new();
    for s in tf.symbols().filter(|s|s.is_definition() && s.is_global()) {
        let name=s.name().map_err(|_|bad("invalid runtime symbol name"))?;
        if name.is_empty()||allowed.is_some_and(|a|!a.contains(name)) {continue;}
        let address=s.address();
        if !ph.iter().any(|p|p.kind==1 && address>=p.addr && address<p.addr+p.mem) {continue;}
        if runtime.insert(name,(address,s.size())).is_some() {return Err(bad("duplicate runtime symbol"));}
    }
    let mut g:[Vec<u8>;3]=std::array::from_fn(|_|Vec::new());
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
        runtime:&BTreeMap<&str,(u64,u64)>, index:SymbolIndex)->Result<u64,String> {
        let s=f.symbol_by_index(index).map_err(|e|bad(&e.to_string()))?;
        if s.is_undefined() {
            let name=s.name().map_err(|_|bad("invalid imported symbol"))?;
            if stock_external_symbol(name) {return Err(bad("third-party C FFI requires CWANG=1"));}
            return runtime.get(name).map(|p|p.0).ok_or_else(||bad(&format!("unsupported runtime symbol {name} (external adapters require CWANG=1)")));
        }
        let section=s.section_index().ok_or_else(||bad("unsupported absolute symbol"))?;
        let &(kind,pos,size,base)=places.get(&section).ok_or_else(||bad("symbol outside allocated sections"))?;
        let rel=s.address().checked_sub(base).ok_or_else(||bad("symbol address underflow"))?;
        if end(rel,s.size())?>size as u64 {return Err(bad("symbol range outside section"));}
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
            let mut target=sym_addr(&f,&places,&runtime,si)?;
            if r_type==9 {
                target=if let Some(x)=got.get(&si) {*x} else {
                    let at=align(g[1].len(),8)?;
                    if at+8>MAX {return Err(bad("GOT exceeds lane bound"));}
                    g[1].resize(at,0); g[1].extend_from_slice(&target.to_le_bytes());
                    let address=VA[1]+at as u64; got.insert(si,address); address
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
        if places.get(&idx).map(|x|x.0)!=Some(0) || entry.replace(sym_addr(&f,&places,&runtime,s.index())?).is_some() {return Err(bad("invalid/duplicate main"));}
    }
    let entry=entry.ok_or_else(||bad("main not found"))?;
    if entry<VA[0] || entry>=VA[0]+g[0].len() as u64 {return Err(bad("main outside user text"));}
    let retained=ph.iter().map(|p|p.off+p.files).max().ok_or_else(||bad("empty program-header table"))?;
    let mut out=template[..as_usize(retained)?].to_vec();
    let &(slot,slot_size)=runtime.get("wang_user_entry").ok_or_else(||bad("runtime entry cell missing"))?;
    if slot_size!=8 {return Err(bad("runtime entry cell has wrong size"));}
    let cell=ph.iter().find(|p|p.kind==1 && p.flags==6 && slot>=p.addr && slot+8<=p.addr+p.files).ok_or_else(||bad("entry cell outside writable file range"))?;
    let cell=as_usize(cell.off+slot-cell.addr)?;
    if u64at(&out,cell)?!=1 {return Err(bad("entry cell sentinel mismatch"));}
    put(&mut out,cell,&entry.to_le_bytes())?;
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
    headers(&out)?;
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
