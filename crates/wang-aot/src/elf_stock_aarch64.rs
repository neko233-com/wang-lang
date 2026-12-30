//! AArch64 Linux static PIE writer for the validated ordinary and secure profiles.
//! Static PIE (ET_DYN) with bounded musl RELATIVE-only relocation and pre-libc RO sealing.
//! Physical ASLR diversity remains a separate qualification gate.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol,
    RelocationFlags, RelocationTarget, SectionFlags, SectionIndex, SymbolIndex};
#[path="aarch64_elf_reloc.rs"] mod aarch64_elf_reloc;

const MAX: usize = 16 * 1024 * 1024;
const VA: [u64; 3] = [0x02000000, 0x04000000, 0x06000000];
const PF: [u32; 3] = [5, 4, 6];
const PAGE: usize = aarch64_elf_reloc::KERNEL_MAX_PAGE as usize;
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
    if d.len()>MAX || d.get(..7)!=Some(b"\x7fELF\x02\x01\x01") || u16at(d,16)?!=typ || u16at(d,18)?!=183
        || u16at(d,52)?!=64 || u16at(d,58)?!=64 || u16at(d,60)?>128 { return Err(bad("invalid ELF64 AArch64 input")); }
    let f=object::File::parse(d).map_err(|e|bad(&e.to_string()))?;
    if f.format()!=BinaryFormat::Elf || f.architecture()!=Architecture::Aarch64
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
const DT_INIT_ARRAY: u64 = 25;
const DT_INIT_ARRAYSZ: u64 = 27;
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
// The secure musl template carries two compiler-rt CPU feature constructors.
// Resolve their actual entries before stripping the template symbol table.
// The generated object never contributes startup routines.
fn secure_initializers(template: &object::File<'_>, ph: &[Ph]) -> Result<[u64; 2], String> {
    let mut entries = [0; 2];
    for (slot, name) in entries.iter_mut().zip(["init_have_lse_atomics", "__init_cpu_features"]) {
        let mut symbols = template.symbols().filter(|s| s.name().ok() == Some(name));
        let symbol = symbols.next().ok_or_else(|| bad("missing secure CPU initializer"))?;
        if symbols.next().is_some() || !symbol.is_definition() || symbol.kind() != object::SymbolKind::Text
            || symbol.address() % 4 != 0 || symbol.size() == 0
        {
            return Err(bad("invalid secure CPU initializer symbol"));
        }
        let owner = uniquely_mapped(ph, symbol.address(), symbol.size(), Some(5), true)?;
        if VA.contains(&owner.addr) {
            return Err(bad("secure CPU initializer outside runtime text"));
        }
        *slot = symbol.address();
    }
    if entries[0] == entries[1] {
        return Err(bad("aliased secure CPU initializers"));
    }
    Ok(entries)
}

fn dynamic_map(image:&[u8],ph:&[Ph],final_image:bool,init:Option<[u64; 2]>)->Result<Dynamic,String>{
    let dp=one_kind(ph,PT_DYNAMIC)?;
    let rp=one_kind(ph,PT_GNU_RELRO)?;
    let entries: usize = if init.is_some() { 18 } else { 16 };
    if dp.flags!=6||dp.files!=dp.mem||dp.files!=16*entries as u64||rp.flags!=4||rp.files==0||rp.mem==0||
        dp.addr<rp.addr||end(dp.addr,dp.mem)?>end(rp.addr,rp.mem)?||
        rp.addr%PAGE as u64!=0||rp.mem%PAGE as u64!=0{return Err(bad("invalid static PIE dynamic/RELRO layout"));}
    let rp_owner=uniquely_mapped(ph,rp.addr,rp.mem,Some(6),false)?;
    if file_offset(rp_owner,rp.addr)?!=as_usize(rp.off)?{return Err(bad("RELRO file owner mismatch"));}
    let owner=uniquely_mapped(ph,dp.addr,dp.files,Some(6),true)?;
    if file_offset(owner,dp.addr)?!=as_usize(dp.off)?{return Err(bad("dynamic file owner mismatch"));}
    let mut tags=BTreeMap::new();
    for i in 0..entries{
        let at=as_usize(dp.off)?+i*16;
        let tag=u64at(image,at)?;
        let v=u64at(image,at+8)?;
        if (tag==0)!=(i+1==entries)||tags.insert(tag,(at+8,v)).is_some(){return Err(bad("invalid/duplicate dynamic tag"));}
    }
    let mut expected:BTreeSet<u64>=[0,4,5,6,7,8,9,10,11,12,13,21,30,0x6ffffef5,0x6ffffff9,0x6ffffffb].into_iter().collect();
    if init.is_some() { expected.extend([DT_INIT_ARRAY, DT_INIT_ARRAYSZ]); }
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
        if info!=u64::from(aarch64_elf_reloc::ELF_RELATIVE)||target%8!=0||addend>i64::MAX as u64||relative.insert(target,addend).is_some(){
            return Err(bad("invalid/duplicate RELATIVE fixup"));
        }
        let p=uniquely_mapped(ph,target,8,Some(6),false)?;
        if (!final_image&&p.addr==GOT)||(!final_image&&VA.contains(&p.addr))||target>=dp.addr&&target<end(dp.addr,dp.mem)?{
            return Err(bad("unexpected RELATIVE target"));
        }
        if addend!=0{uniquely_mapped(ph,addend,1,None,false)?;}
    }
    if let Some(constructors) = init {
        let start = value(DT_INIT_ARRAY);
        let size = value(DT_INIT_ARRAYSZ);
        if size != 16 || start % 8 != 0 || start < rp.addr || end(start, size)? != dp.addr
            || end(start, size)? > end(rp.addr, rp.files)?
        {
            return Err(bad("invalid secure initializer table in RELRO"));
        }
        let data = uniquely_mapped(ph, start, size, Some(6), true)?;
        let offset = file_offset(data, start)?;
        for (index, entry) in constructors.into_iter().enumerate() {
            let cell = end(start, index as u64 * 8)?;
            if u64at(image, offset + index * 8)? != 0 || relative.get(&cell) != Some(&entry) {
                return Err(bad("unexpected secure initializer relocation"));
            }
        }
    }
    Ok(Dynamic{tags,relative})
}

pub(super) fn stock_external_symbol(name:&str)->bool {
    name.starts_with("wang_ffi_resolve") || name=="wang_ptr_resolve" ||
        name.starts_with("wang_plugin") || name=="dlopen" || name=="dlsym" || name=="dlclose"
}
#[derive(Clone,Copy)]
struct RuntimeSymbol {address:u64,size:u64,executable:bool}
pub fn prepare_arm64_with(template:&[u8], bytes:&[u8], notices:&[u8],allowed:Option<&BTreeSet<String>>,public:&BTreeSet<String>)->Result<Vec<u8>,String> {
    let tf=bounded_file(template,3)?;
    let ph=headers(template)?;
    // Only the independently verified secure profile supplies an export allowlist.
    let init = if allowed.is_some() { Some(secure_initializers(&tf, &ph)?) } else { None };
    let mut dm=dynamic_map(template,&ph,false,init)?;
    let old_relative=dm.relative.len();
    let f=bounded_file(bytes,1)?;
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
        if let RelocationFlags::Elf{r_type}=r.flags(){if r_type.0==311{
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
    fn sym_data(f:&object::File<'_>,places:&HashMap<SectionIndex,(usize,usize,usize,u64)>,
        runtime:&BTreeMap<&str,RuntimeSymbol>,public:&BTreeSet<String>,index:SymbolIndex)->Result<aarch64_elf_reloc::Resolved,String>{
        let s=f.symbol_by_index(index).map_err(|e|bad(&e.to_string()))?;
        if s.is_undefined(){
            let name=s.name().map_err(|_|bad("invalid imported symbol"))?;
            if stock_external_symbol(name){return Err(bad("third-party C FFI requires CWANG=1"));}
            let v=runtime.get(name).filter(|r|public.contains(name)&&r.executable&&r.size!=0)
                .ok_or_else(||bad(&format!("unsupported runtime symbol {name}")))?;
            return Ok(aarch64_elf_reloc::Resolved{address:v.address,extent:v.size,executable:true,got:None});
        }
        let section=s.section_index().ok_or_else(||bad("unsupported absolute symbol"))?;
        let &(kind,pos,size,base)=places.get(&section).ok_or_else(||bad("symbol outside allocated sections"))?;
        let rel=s.address().checked_sub(base).ok_or_else(||bad("symbol address underflow"))?;
        let extent=if s.kind()==object::SymbolKind::Section&&rel==0&&s.size()==0{
            size as u64
        }else{s.size()};
        if extent==0||end(rel,extent)?>size as u64{return Err(bad("symbol extent outside allocated section"));}
        let executable=kind==0&&s.kind()==object::SymbolKind::Text;
        Ok(aarch64_elf_reloc::Resolved{address:end(VA[kind],end(pos as u64,rel)?)?,extent,executable,got:None})
    }
    let mut got:HashMap<SymbolIndex,u64>=HashMap::new();
    let mut committed_sites=0usize;
    for sec in f.sections(){
        let Some(&(kind,pos,size,_))=places.get(&sec.index()) else {
            if sec.relocations().next().is_some(){return Err(bad("unallocated relocation section"))}
            continue;
        };
        let mut relocs=Vec::new();
        let mut symbols=BTreeMap::new();
        for (off,r) in sec.relocations(){
            committed_sites=committed_sites.checked_add(1).ok_or_else(||bad("relocation count overflow"))?;
            if committed_sites>MAX_RELATIVE||kind!=0||off%4!=0||end(off,4)?>size as u64||r.has_implicit_addend(){return Err(bad("invalid AArch64 relocation site or addend"));}
            let RelocationFlags::Elf{r_type}=r.flags() else{return Err(bad("non-ELF relocation"));};
            let ty=r_type.0;
            if !matches!(ty,275|277|282|283|311|312){return Err(bad(&format!("unsupported AArch64 relocation {ty}")))}
            let RelocationTarget::Symbol(si)=r.target() else{return Err(bad("unsupported relocation target"))};
            let symbol=u32::try_from(si.0).map_err(|_|bad("symbol index overflow"))?;
            // A reviewed undefined runtime symbol authorizes only its
            // exact entry. Local address/addend rules remain unchanged.
            if f.symbol_by_index(si).map_err(|e|bad(&e.to_string()))?.is_undefined()
                && r.addend()!=0 {
                return Err(bad("nonzero external runtime relocation addend"));
            }
            let mut data=sym_data(&f,&places,&runtime,public,si)?;
            if matches!(ty,311|312){
                let addr=if let Some(addr)=got.get(&si){*addr}else{
                    let offset=got.len().checked_mul(8).ok_or_else(||bad("GOT offset overflow"))?;
                    if offset.checked_add(8).is_none_or(|n|n>MAX){return Err(bad("GOT exceeds lane bound"))}
                    let addr=end(GOT,offset as u64)?;
                    if dm.relative.insert(addr,data.address).is_some(){return Err(bad("GOT relative collision"))}
                    got.insert(si,addr);addr
                };data.got=Some(addr);
            }
            // Same symbol may appear in a direct and GOT pair; retain its GOT
            // owner without relaxing exact address/extent/type consistency.
            if let Some(prev)=symbols.get_mut(&symbol){
                let prev:&mut aarch64_elf_reloc::Resolved=prev;
                if prev.address!=data.address||prev.extent!=data.extent||prev.executable!=data.executable{return Err(bad("symbol identity drift"))}
                if data.got.is_some(){prev.got=data.got;}
            }else{symbols.insert(symbol,data);}
            relocs.push(aarch64_elf_reloc::Reloc{offset:off,kind:ty,symbol,addend:r.addend()});
        }
        if !relocs.is_empty(){
            relocs.sort_by_key(|r|r.offset);
            let stop=pos.checked_add(size).ok_or_else(||bad("text section extent"))?;
            let text=g[0].get_mut(pos..stop).ok_or_else(||bad("text outside user lane"))?;
            aarch64_elf_reloc::apply(text,end(VA[0],pos as u64)?,&relocs,GOT,MAX as u64,|id|symbols.get(&id).copied().ok_or_else(||bad("missing symbol identity")))?;
        }
    }
    // Every distributed executable carries the exact third-party notices
    // in its immutable readable segment, even if copied without sidecars.
    if g[1].len().checked_add(notices.len()+1).is_none_or(|n|n>MAX) {return Err(bad("notice segment exceeds lane bound"));}
    g[1].push(0); g[1].extend_from_slice(notices);
    let mut entry=None;
    for s in f.symbols().filter(|s|s.is_definition() && s.name().ok()==Some("main")) {
        let idx=s.section_index().ok_or_else(||bad("main section missing"))?;
        if s.kind()!=object::SymbolKind::Text||places.get(&idx).map(|x|x.0)!=Some(0) || entry.replace(sym_data(&f,&places,&runtime,public,s.index())?.address).is_some() {return Err(bad("invalid/duplicate main"));}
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
        put(&mut g[1],at+8,&u64::from(aarch64_elf_reloc::ELF_RELATIVE).to_le_bytes())?;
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
    let final_dm=dynamic_map(&out,&final_ph,true,init)?;
    if final_dm.relative!=dm.relative{return Err(bad("final relative table differs"));}
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arm64_secure_constructor_table_is_profile_bound() {
        let template = include_bytes!("../assets/runtime-arm64-linux-secure-musl.elf");
        let ph = headers(template).unwrap();
        let init = secure_initializers(&bounded_file(template, 3).unwrap(), &ph).unwrap();
        assert!(dynamic_map(template, &ph, false, None).is_err());
        let dm = dynamic_map(template, &ph, false, Some(init)).unwrap();
        let (offset, address) = dm.tags[&DT_INIT_ARRAY];
        for (at, value) in [
            (offset, address - 8),
            (offset, u64::MAX - 7),
            (dm.tags[&DT_INIT_ARRAYSZ].0, 8),
            (offset - 8, DT_RELA),
        ] {
            let mut changed = template.to_vec();
            put(&mut changed, at, &value.to_le_bytes()).unwrap();
            assert!(dynamic_map(&changed, &ph, false, Some(init)).is_err());
        }
        let table = dm.tags[&DT_RELA].1;
        let owner = uniquely_mapped(&ph, table, dm.tags[&DT_RELASZ].1, Some(4), true).unwrap();
        let start = file_offset(owner, table).unwrap();
        let limit = start + as_usize(dm.tags[&DT_RELASZ].1).unwrap();
        let entry = (start..limit).step_by(24).find(|&at| u64at(template, at).unwrap() == address).unwrap();
        for target in [0, init[0] + 4, init[1]] {
            let mut changed = template.to_vec();
            put(&mut changed, entry + 16, &target.to_le_bytes()).unwrap();
            assert!(dynamic_map(&changed, &ph, false, Some(init)).is_err());
        }

        let build = crate::tests::in_memory_build("fn main(){Io.Println(Net.TlsStatus(0 as int64));}");
        let mut compiler = crate::AotCompiler::new(&build, false, Some("aarch64-unknown-linux-musl"), Vec::new(), false).unwrap();
        compiler.stock_no_external_ffi = true;
        let (obj, _, _) = compiler.compile().unwrap();
        let linked = super::super::elf_stock_aarch64_profile::prepare(&obj).unwrap();
        let final_dm = dynamic_map(&linked, &headers(&linked).unwrap(), true, Some(init)).unwrap();
        assert_eq!(final_dm.tags[&DT_INIT_ARRAY].1, address);
    }

    #[test]
    fn arm64_external_runtime_addend_exact_entry() {
        let build=crate::tests::in_memory_build("fn Helper()->int64{return 7;} fn main(){Io.Println(Helper());}");
        let (obj,_,_)=crate::AotCompiler::new(&build,false,Some("aarch64-unknown-linux-musl"),Vec::new(),false).unwrap().compile().unwrap();
        let f=object::File::parse(&*obj).unwrap();
        let (off,len)=f.section_by_name(".rela.text").unwrap().file_range().unwrap();
        assert!(super::super::elf_stock_aarch64_profile::prepare(&obj).is_ok());
        let mut count=0;
        for row in (off as usize..(off+len) as usize).step_by(24) {
            let info=u64at(&obj,row+8).unwrap();
            let symbol=f.symbol_by_index(SymbolIndex((info>>32) as usize)).unwrap();
            if !symbol.is_undefined(){continue;}
            assert!(matches!(info as u32,275|277|282|283|311|312));
            assert_eq!(u64at(&obj,row+16).unwrap(),0);
            count+=1;
            let mut forged=obj.clone();
            put(&mut forged,row+16,&4u64.to_le_bytes()).unwrap();
            assert!(super::super::elf_stock_aarch64_profile::prepare(&forged).unwrap_err().contains("external runtime relocation addend"));
        }
        assert!(count>0);
    }
}
