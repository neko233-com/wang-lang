//! Windows ARM64 prelinked PE writer; only validated embedded profiles admit output.
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, RelocationFlags,
    RelocationTarget, SectionFlags, SectionIndex, SectionKind, SymbolIndex,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
#[path = "win_arm64_signed_metadata.rs"]
pub(super) mod signed_metadata;
use signed_metadata::MetadataSelection;
const MAX: usize = 16 * 1024 * 1024;
// One bounded section vector, no per-relocated-byte tree. Charge both
// records in a page pair before processing the section. At most 16 MiB
// of relocation scratch is admitted, independent of section count.
const RELOC_BUDGET: usize = MAX / std::mem::size_of::<(u64, object::Relocation)>();
fn relocated_end(start:usize, width:usize, previous_end:usize, limit:usize)->Result<usize,String>{
    let end=add(start,width)?;
    if start<previous_end || end>limit{return Err(bad("overlapping/out-of-range relocation"));}
    Ok(end)
}
#[cfg(test)]
#[test]
fn sorted_arm64_relocation_ranges_are_disjoint_and_bounded() {
    assert!(RELOC_BUDGET>131072);
    assert!(RELOC_BUDGET*std::mem::size_of::<(u64,object::Relocation)>()<=MAX);
    assert_eq!(relocated_end(0,8,0,16).unwrap(),8);
    assert_eq!(relocated_end(8,4,8,16).unwrap(),12);
    assert_eq!(relocated_end(12,4,12,16).unwrap(),16);
    assert!(relocated_end(12,4,16,16).is_err());
    assert!(relocated_end(13,4,12,16).is_err());
    assert!(relocated_end(usize::MAX,4,0,usize::MAX).is_err());
}
const SLOT: usize = 4 * 1024 * 1024;
const PAGE: usize = 4096;
fn bad(s: impl AsRef<str>) -> String {
    format!("stock Windows ARM64 PE: {}", s.as_ref())
}
fn rng(b: &[u8], p: usize, n: usize) -> Result<&[u8], String> {
    b.get(p..p.checked_add(n).ok_or_else(|| bad("range overflow"))?)
        .ok_or_else(|| bad("truncated range"))
}
fn u16at(b: &[u8], p: usize) -> Result<usize, String> {
    Ok(u16::from_le_bytes(rng(b, p, 2)?.try_into().unwrap()) as usize)
}
fn u32at(b: &[u8], p: usize) -> Result<usize, String> {
    Ok(u32::from_le_bytes(rng(b, p, 4)?.try_into().unwrap()) as usize)
}
fn u64at(b: &[u8], p: usize) -> Result<u64, String> {
    Ok(u64::from_le_bytes(rng(b, p, 8)?.try_into().unwrap()))
}
fn put(b: &mut [u8], p: usize, v: &[u8]) -> Result<(), String> {
    b.get_mut(
        p..p.checked_add(v.len())
            .ok_or_else(|| bad("write overflow"))?,
    )
    .ok_or_else(|| bad("write range"))?
    .copy_from_slice(v);
    Ok(())
}
fn p32(b: &mut [u8], p: usize, v: usize) -> Result<(), String> {
    put(
        b,
        p,
        &u32::try_from(v)
            .map_err(|_| bad("RVA width"))?
            .to_le_bytes(),
    )
}
fn add(a: usize, b: usize) -> Result<usize, String> {
    a.checked_add(b).ok_or_else(|| bad("offset overflow"))
}
fn align(v: usize, a: usize) -> Result<usize, String> {
    if a == 0 || !a.is_power_of_two() {
        return Err(bad("alignment"));
    }
    Ok(add(v, a - 1)? & !(a - 1))
}
fn ascii(b: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(b).map_err(|_| bad("non-UTF8 name"))
}
fn short_name(b: &[u8]) -> Result<&str, String> {
    ascii(&b[..b.iter().position(|x| *x == 0).unwrap_or(b.len())])
}
fn zname(b: &[u8]) -> Result<&str, String> {
    let e = b
        .iter()
        .position(|x| *x == 0)
        .ok_or_else(|| bad("unterminated import"))?;
    if e == 0 || e > 255 {
        return Err(bad("import name bounds"));
    }
    ascii(&b[..e])
}
#[derive(Clone, Debug)]
struct Sec {
    name: String,
    va: usize,
    virtual_len: usize,
    raw: usize,
    len: usize,
    ch: usize,
}
struct Pe<'a> {
    b: &'a [u8],
    opt: usize,
    base: u64,
    sections: Vec<Sec>,
}
impl<'a> Pe<'a> {
    fn parse(b: &'a [u8]) -> Result<Self, String> {
        Self::parse_selected(b, MetadataSelection::HistoricalV1)
    }
    fn parse_selected(b: &'a [u8], selection: MetadataSelection) -> Result<Self, String> {
        if b.len() > MAX || rng(b, 0, 2)? != b"MZ" {
            return Err(bad("DOS header"));
        }
        let pe = u32at(b, 0x3c)?;
        if rng(b, pe, 4)? != b"PE\0\0" || u16at(b, add(pe, 4)?)? != 0xaa64 {
            return Err(bad("PE architecture"));
        }
        let n = u16at(b, add(pe, 6)?)?;
        if n == 0 || n > 32 {
            return Err(bad("section count"));
        }
        let opt = add(pe, 24)?;
        let opt_len = u16at(b, add(pe, 20)?)?;
        if opt_len != 240
            || u16at(b, opt)? != 0x20b
            || u16at(b, opt + 68)? != 3
            || u16at(b, opt + 70)? & 0x160 != 0x160
            || u32at(b, opt + 108)? != 16
            || u32at(b, opt + 32)? != PAGE
            || u32at(b, opt + 36)? != 512
        {
            return Err(bad("PE32+ console ASLR/NX/alignment contract"));
        }
        let base = u64at(b, opt + 24)?;
        let table = add(opt, opt_len)?;
        let header = u32at(b, opt + 60)?;
        if header < add(table, n * 40)? || header % 512 != 0 || header > b.len() {
            return Err(bad("section table range"));
        }
        let image = u32at(b, opt + 56)?;
        let mut sections = Vec::new();
        let mut names = BTreeSet::new();
        for i in 0..n {
            let p = table + 40 * i;
            let s = Sec {
                name: short_name(rng(b, p, 8)?)?.to_owned(),
                virtual_len: u32at(b, p + 8)?,
                va: u32at(b, p + 12)?,
                len: u32at(b, p + 16)?,
                raw: u32at(b, p + 20)?,
                ch: u32at(b, p + 36)?,
            };
            if !names.insert(s.name.clone())
                || s.va % PAGE != 0
                || s.va < header
                || s.ch & 0xa0000000 == 0xa0000000
                || s.virtual_len == 0
                || add(s.va, align(s.virtual_len.max(s.len), PAGE)?)? > image
                || s.len > 0
                    && (s.raw < header
                        || s.raw % 512 != 0
                        || s.len % 512 != 0
                        || add(s.raw, s.len)? > b.len())
            {
                return Err(bad("section alignment, W^X or range"));
            }
            sections.push(s);
        }
        for i in 0..sections.len() {
            let a = &sections[i];
            for z in &sections[i + 1..] {
                if add(a.va, align(a.virtual_len.max(a.len), PAGE)?)? > z.va
                    && add(z.va, align(z.virtual_len.max(z.len), PAGE)?)? > a.va
                {
                    return Err(bad("overlapping virtual pages"));
                }
                if a.len > 0
                    && z.len > 0
                    && add(a.raw, a.len)? > z.raw
                    && add(z.raw, z.len)? > a.raw
                {
                    return Err(bad("overlapping file sections"));
                }
            }
        }
        if sections
            .iter()
            .filter(|s| s.len > 0)
            .map(|s| s.raw + s.len)
            .max()
            != Some(b.len())
        {
            return Err(bad("unexpected PE overlay"));
        }
        let out = Self {
            b,
            opt,
            base,
            sections,
        };
        // Selection is compiler-owned; only signed BASE214 is now sealed.
        // Historical directory policy remains unchanged.
        let (required, forbidden) = selection.historical_directory_sets();
        for &i in forbidden {
            if out.dir(i)? != (0, 0) {
                return Err(bad("unexpected PE directory"));
            }
        }
        for &i in required {
            let (r, n) = out.dir(i)?;
            if r == 0 || n == 0 {
                return Err(bad("missing required PE directory"));
            }
            out.off(r, n)?;
        }
        let entry = u32at(b, opt + 16)?;
        let text = out.sec(".text")?;
        if entry < text.va || entry >= text.va + text.virtual_len {
            return Err(bad("entry not in CRT text"));
        }
        Ok(out)
    }
    fn sec(&self, name: &str) -> Result<&Sec, String> {
        self.sections
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| bad(format!("missing {name}")))
    }
    fn off(&self, rva: usize, n: usize) -> Result<usize, String> {
        let end = add(rva, n)?;
        let s = self
            .sections
            .iter()
            .find(|s| rva >= s.va && end <= s.va + s.len)
            .ok_or_else(|| bad("RVA not in file-backed section"))?;
        add(s.raw, rva - s.va)
    }
    fn name(&self, rva: usize) -> Result<&str, String> {
        let s = self
            .sections
            .iter()
            .find(|s| rva >= s.va && rva < s.va + s.len)
            .ok_or_else(|| bad("name RVA range"))?;
        zname(rng(self.b, s.raw + (rva - s.va), s.va + s.len - rva)?)
    }
    fn dir(&self, i: usize) -> Result<(usize, usize), String> {
        Ok((
            u32at(self.b, self.opt + 112 + 8 * i)?,
            u32at(self.b, self.opt + 116 + 8 * i)?,
        ))
    }
    fn signed_regions(&self)->Vec<signed_metadata::Region<'_>>{
        self.sections.iter().map(|s|signed_metadata::Region{name:&s.name,rva:s.va,virtual_bytes:s.virtual_len,
            raw_offset:s.raw,raw_bytes:s.len,characteristics:s.ch}).collect()
    }
    fn signed_dirs(&self)->Result<[(usize,usize);6],String>{
        Ok([self.dir(1)?,self.dir(3)?,self.dir(5)?,self.dir(9)?,self.dir(10)?,self.dir(12)?])
    }
    fn imports(&self) -> Result<BTreeSet<String>, String> {
        let (r, n) = self.dir(1)?;
        let q0 = self.off(r, n)?;
        let mut q = q0;
        let mut rows = BTreeSet::new();
        let mut count = 0;
        loop {
            if add(q, 20)? > q0 + n || count > 64 {
                return Err(bad("unterminated import descriptors"));
            }
            let a = u32at(self.b, q)?;
            let ts = u32at(self.b, q + 4)?;
            let fw = u32at(self.b, q + 8)?;
            let d = u32at(self.b, q + 12)?;
            let iat = u32at(self.b, q + 16)?;
            if a | ts | fw | d | iat == 0 {
                if add(q,20)?!=add(q0,n)?{return Err(bad("nonterminal import terminator"));}
                break;
            }
            if ts | fw != 0 || a == 0 || iat == 0 {
                return Err(bad("bound/invalid imports"));
            }
            let dll = self.name(d)?;
            let mut k = a;
            let mut j = iat;
            loop {
                let v = u64at(self.b, self.off(k, 8)?)?;
                if u64at(self.b, self.off(j, 8)?)? != v {
                    return Err(bad("IAT differs from import names"));
                }
                if v == 0 {
                    break;
                }
                if v >> 63 != 0 || rows.len() >= 512 {
                    return Err(bad("ordinal/import count"));
                }
                let name = self.name(add(
                    usize::try_from(v).map_err(|_| bad("name RVA width"))?,
                    2,
                )?)?;
                if !rows.insert(format!("{dll}!{name}")) {
                    return Err(bad("duplicate import"));
                }
                k = add(k, 8)?;
                j = add(j, 8)?;
            }
            q += 20;
            count += 1;
        }
        Ok(rows)
    }
    fn relocs(&self) -> Result<BTreeMap<usize, BTreeSet<usize>>, String> {
        let (r, n) = self.dir(5)?;
        let start = self.off(r, n)?;
        let end = add(start, n)?;
        let mut p = start;
        let mut rows = BTreeMap::<usize, BTreeSet<usize>>::new();
        while p < end {
            let page = u32at(self.b, p)?;
            let len = u32at(self.b, add(p, 4)?)?;
            if page % PAGE != 0 || len < 8 || len % 4 != 0 || add(p, len)? > end {
                return Err(bad("base relocation block"));
            }
            for q in (p + 8..p + len).step_by(2) {
                let v = u16at(self.b, q)?;
                if v == 0 {
                    continue;
                }
                let off = v & 4095;
                if v >> 12 != 10 || off + 8 > PAGE {
                    return Err(bad("unsupported base relocation"));
                }
                self.off(add(page, off)?, 8)?;
                if !rows.entry(page).or_default().insert(off) {
                    return Err(bad("duplicate base relocation"));
                }
            }
            p += len;
        }
        Ok(rows)
    }
}
#[derive(Clone, Copy)]
struct Place {
    va: usize,
    raw: usize,
    len: usize,
    kind: usize,
}
#[derive(Clone, Copy)]
struct Target {
    value: usize,
    min: usize,
    end: usize,
    external: bool,
    executable:bool,
}
fn effective(t: Target, a: i128) -> Result<usize, String> {
    if t.external && a != 0 {
        return Err(bad("external relocation addend must be zero"));
    }
    let v = usize::try_from(t.value as i128 + a).map_err(|_| bad("relocation target overflow"))?;
    if v < t.min || (!t.external&&v>=t.end) || (t.external&&v!=t.value) {
        return Err(bad("relocation addend outside admitted section"));
    }
    Ok(v)
}
pub struct Profile<'a> {
    pub template: &'a [u8],
    pub sha: &'a str,
    pub exports: &'a str,
    pub imports: &'a str,
    pub notices: &'a [u8],
    pub capacity: usize,
    pub seed: usize,
    pub scalable: bool,
}
// Windows PE section RVAs must be ascending and adjacent at SectionAlignment.
// Signed producer reserves four full virtual slots; raw data may be shorter
// and is zero-filled by the image loader. Fixed runtime RVAs/SizeOfImage mean
// these slots cannot shrink their VirtualSize without creating virtual gaps.
fn validate_adjacent_virtual_layout(p:&Pe<'_>)->Result<(),String>{
    let header=u32at(p.b,p.opt+60)?;
    let image=u32at(p.b,p.opt+56)?;
    let mut next=align(header,PAGE)?;
    for s in &p.sections{
        if s.va!=next{return Err(bad("nonadjacent virtual PE sections"));}
        next=add(s.va,align(s.virtual_len.max(s.len),PAGE)?)?;
    }
    if next!=image{return Err(bad("exact adjacent PE image extent"));}
    Ok(())
}
// Preserve verified runtime RVAs; relocate only file payload offsets. Never
// materialize the entire virtual reserve or write an unbounded output.
fn repack(
    p: &Pe<'_>,
    payloads: &[Vec<u8>; 3],
    relocs: &[u8],
    cap: usize,
    selection: MetadataSelection,
) -> Result<Vec<u8>, String> {
    let signed=matches!(selection,MetadataSelection::SignedBaseV2(_)|MetadataSelection::SignedSecureV2(_));
    if signed{validate_adjacent_virtual_layout(p)?;}
    let header = u32at(p.b, p.opt + 60)?;
    let mut out = rng(p.b, 0, header)?.to_vec();
    let mut code = 0usize;
    let mut initialized = 0usize;
    for (i, s) in p.sections.iter().enumerate() {
        let at = p.opt + 240 + i * 40;
        let replaced = match s.name.as_str() {
            ".wangrx" => Some(payloads[0].as_slice()),
            ".wangro" => Some(payloads[1].as_slice()),
            ".wangrw" => Some(payloads[2].as_slice()),
            ".wangrel" => Some(relocs),
            _ => None,
        };
        let data = if let Some(data) = replaced {
            let virtual_len = align(data.len().max(1), PAGE)?;
            if virtual_len > cap {
                return Err(bad("scalable virtual slot capacity"));
            }
            if signed{
                if s.virtual_len!=cap||virtual_len>s.virtual_len{return Err(bad("signed virtual slot reserve"));}
                // Keep the exact original VirtualSize, RVA and protection.
                // Only SizeOfRawData and file offset change; unwritten reserve
                // is zero-filled by the loader, not materialized on disk.
            }else{
                p32(&mut out, at + 8, virtual_len)?;
            }
            data
        } else {
            rng(p.b, s.raw, s.len)?
        };
        let len = if replaced.is_some() {
            align(data.len().max(1), 512)?
        } else {
            s.len
        };
        if len == 0 {
            p32(&mut out, at + 20, 0)?;
            continue;
        }
        let off = align(out.len(), 512)?;
        let end = add(off, len)?;
        if end > MAX {
            return Err(bad("scalable PE size"));
        }
        out.resize(end, 0);
        put(&mut out, off, data)?;
        p32(&mut out, at + 16, len)?;
        p32(&mut out, at + 20, off)?;
        if s.ch & 0x20 != 0 {
            code = add(code, len)?;
        }
        if s.ch & 0x40 != 0 {
            initialized = add(initialized, len)?;
        }
    }
    p32(&mut out, p.opt + 4, code)?;
    p32(&mut out, p.opt + 8, initialized)?;
    Ok(out)
}
fn arm64_branch(inst:u32,pc:usize,dst:usize)->Result<u32,String>{
    if !matches!(inst,0x14000000|0x94000000)||pc%4!=0||dst%4!=0{return Err(bad("ARM64 B/BL opcode or alignment"))}
    let d=dst as i128-pc as i128;
    if !(-(1i128<<27)..(1i128<<27)).contains(&d){return Err(bad("ARM64 branch signed range"))}
    Ok(inst|(((d/4) as i32 as u32)&0x03ffffff))
}
fn arm64_page_pair(hi:u32,lo:u32,pc:usize,dst:usize)->Result<(u32,u32),String>{
    let r=hi&31;
    if r==31||hi!=(0x90000000|r)||lo!=(0x91000000|(r<<5)|r){return Err(bad("ARM64 exact page pair opcode/register"))}
    let d=(dst/4096) as i128-(pc/4096) as i128;
    if !(-(1i128<<20)..(1i128<<20)).contains(&d){return Err(bad("ARM64 ADRP signed range"))}
    let bits=(d as i32 as u32)&0x1fffff;
    Ok((hi|((bits&3)<<29)|((bits>>2)<<5),lo|(((dst%4096) as u32)<<10)))
}
fn validate_arm64_pdata(p:&Pe<'_>,user:&BTreeSet<usize>)->Result<(),String>{
    let(r,n)=p.dir(3)?;if n==0||n%8!=0{return Err(bad("ARM64 pdata directory"))}
    let data=rng(p.b,p.off(r,n)?,n)?;
    let mut previous_end=0usize;let mut observed=BTreeSet::new();
    for row in data.chunks_exact(8){
        let begin=u32at(row,0)?;let unwind=u32at(row,4)?;
        if begin%4!=0||begin<previous_end{return Err(bad("ARM64 unsorted/overlapping function ranges"))}
        let kind=unwind&3;
        let length=match kind{
            0=>{
                let at=p.off(unwind,4)?;
                let h=u32at(p.b,at)?;
                if (h>>18)&3!=0{return Err(bad("ARM64 xdata version"))}
                let count=(h>>22)&31;let words=(h>>27)&31;
                let mut header=4usize;let(mut count,mut words)=(count,words);
                if count==0&&words==0{
                    let ext=u32at(p.b,p.off(add(unwind,4)?,4)?)?;
                    if ext>>24!=0{return Err(bad("ARM64 xdata extended counts"))}
                    count=ext&0xffff;words=(ext>>16)&255;header=8;
                }
                if words==0{return Err(bad("ARM64 xdata empty unwind codes"))}
                let extra=if h&(1<<21)==0{count.checked_mul(4).ok_or_else(||bad("epilogue scopes"))?}else{0};
                let total=add(add(header,extra)?,words.checked_mul(4).ok_or_else(||bad("xdata words"))?)?;
                let owner=p.sections.iter().find(|s|unwind>=s.va&&add(unwind,total).ok().is_some_and(|end|end<=s.va+s.len)&&s.ch&0xe0000000==0x40000000).ok_or_else(||bad("ARM64 xdata not owned read-only"))?;
                let _=owner;
                if user.contains(&begin){
                    // User-generated metadata must be explicit and end-coded;
                    // a separate exact emitter proves prologue/epilogue shape.
                    if h&(1<<20)!=0 || (h&(1<<21)==0&&count==0){return Err(bad("unqualified user exception/epilogue metadata"))}
                    let codes=rng(p.b,p.off(add(unwind,add(header,extra)?)?,words*4)?,words*4)?;
                    validate_user_unwind_codes(codes)?;
                }
                (h&0x3ffff).checked_mul(4).ok_or_else(||bad("xdata function length"))?
            }
            1|2=>{
                if user.contains(&begin){return Err(bad("user packed unwind not yet independently qualified"))}
                ((unwind>>2)&0x7ff)*4
            }
            _=>return Err(bad("reserved ARM64 unwind data format"))
        };
        let end=add(begin,length)?;
        if length==0||!p.sections.iter().any(|s|s.ch&0xe0000000==0x60000000&&begin>=s.va&&end<=s.va+s.virtual_len){return Err(bad("ARM64 function outside executable range"))}
        if user.contains(&begin){observed.insert(begin);}
        previous_end=end;
    }
    if &observed!=user{return Err(bad("ARM64 final user unwind coverage"))}
    Ok(())
}
fn validate_user_unwind_codes(codes:&[u8])->Result<(),String>{
    let mut i=0usize;let mut ended=false;
    while i<codes.len(){
        let c=codes[i];
        if c==0xe4{ended=true;i+=1;continue;}
        let width=match c{
            0x00..=0x1f|0x40..=0xbf|0xe1|0xe3|0xfc=>1,
            0xc0..=0xc7|0xcc..=0xcf|0xd4..=0xd5|0xda..=0xdb|0xde..=0xdf|0xe2=>2,
            0xe0=>4,
            _=>return Err(bad("unsupported/unverified ARM64 unwind opcode"))
        };
        i=add(i,width)?;if i>codes.len(){return Err(bad("truncated ARM64 unwind opcode"))}
    }
    if !ended{return Err(bad("missing ARM64 unwind END code"))}Ok(())
}

use super::win_arm64_unwind_adapter::QualifiedUnwind;
fn validate_profile<'a>(profile:&Profile<'a>,public_imports:&BTreeSet<String>)->Result<(Pe<'a>,BTreeMap<&'a str,usize>),String>{
    validate_profile_selected(profile,public_imports,MetadataSelection::HistoricalV1)
}
fn validate_profile_selected<'a>(profile:&Profile<'a>,public_imports:&BTreeSet<String>,selection:MetadataSelection)->Result<(Pe<'a>,BTreeMap<&'a str,usize>),String>{
    let template = profile.template;
    let capacity = profile.capacity;
    if capacity > 4 * 1024 * 1024
        || profile.seed < PAGE
        || profile.seed > capacity
        || capacity % PAGE != 0
        || profile.seed % PAGE != 0
    {
        return Err(bad("invalid profile slot bound"));
    }
    if format!("{:x}", Sha256::digest(template)) != profile.sha.trim() {
        return Err(bad("template digest mismatch"));
    }
    let p = Pe::parse_selected(template,selection)?;
    let allowed: BTreeSet<_> = profile.imports.lines().map(str::to_owned).collect();
    if allowed.len()!=profile.imports.lines().count()||allowed.contains("")||p.imports()? != allowed {
        return Err(bad("OS named import allowlist mismatch"));
    }
    let map = p.sec(".wangmap")?;
    let names: Vec<_> = profile.exports.lines().collect();
    if names.is_empty()
        || names.len() > 1024
        || names.iter().any(|n|!public_imports.contains(*n))
        || map.ch & 0xe0000000 != 0x40000000
        || map.virtual_len != 16 + 8 * names.len()
        || map.len<map.virtual_len
        || u64at(template, map.raw)? != 0x00314d50474e4157
        || u64at(template, map.raw + 8)? != names.len() as u64
    {
        return Err(bad("immutable export map"));
    }
    let text = p.sec(".text")?;
    if text.ch&0xe0000000!=0x60000000{return Err(bad("runtime text must be RX"));}
    let fixes=p.relocs()?;
    if let MetadataSelection::SignedBaseV2(permit)=selection {
        let (r,n)=p.dir(5)?;
        permit.validate_template(template,&p.signed_regions(),p.base,u32at(template,p.opt+56)?,
            u16at(template,p.opt+70)?,p.signed_dirs()?,&fixes,rng(template,p.off(r,n)?,n)?)?;
    } else if let MetadataSelection::SignedSecureV2(permit)=selection {
        let (r,n)=p.dir(5)?;
        permit.validate_template(template,&p.signed_regions(),p.base,u32at(template,p.opt+56)?,
            u16at(template,p.opt+70)?,p.signed_dirs()?,&fixes,rng(template,p.off(r,n)?,n)?)?;
    }
    let mut exports = BTreeMap::new();let mut addresses=BTreeSet::new();
    for (i, n) in names.iter().enumerate() {
        let row=add(map.va,16+8*i)?;
        if !fixes.get(&(row/PAGE*PAGE)).is_some_and(|offsets|offsets.contains(&(row%PAGE))){return Err(bad("missing exact export map DIR64"));}
        let rva = usize::try_from(
            u64at(template, map.raw + 16 + i * 8)?
                .checked_sub(p.base)
                .ok_or_else(|| bad("export below image"))?,
        )
        .map_err(|_| bad("export RVA width"))?;
        if rva%4!=0||rva < text.va || rva >= text.va + text.virtual_len || !addresses.insert(rva)||exports.insert(*n, rva).is_some() {
            return Err(bad("export outside aligned CRT text/duplicate"));
        }
    }
    let slots = [p.sec(".wangrx")?, p.sec(".wangro")?, p.sec(".wangrw")?];
    for (i, s) in slots.iter().enumerate() {
        if s.ch & 0xe0000000 != [0x60000000, 0x40000000, 0xc0000000][i]
            || s.virtual_len != capacity
            || s.len != profile.seed
        {
            return Err(bad("slot authority/capacity"));
        }
        let payload = rng(template, s.raw, s.len)?;
        if i == 0 {
            if payload[..4] != 0xd4200000u32.to_le_bytes() || payload[4..].iter().any(|x| *x != 0) {
                return Err(bad("user trampoline"));
            }
        } else if payload.iter().any(|x| *x != 0) {
            return Err(bad("nonzero user slot"));
        }
    }
    let relocation=p.sec(".wangrel")?;
    if relocation.ch&0xe0000000!=0x40000000||relocation.len!=profile.seed||relocation.virtual_len!=capacity||rng(template,relocation.raw,relocation.len)?.iter().any(|x|*x!=0){return Err(bad("invalid reserved relocation slot"));}
    validate_arm64_pdata(&p,&BTreeSet::new())?;
    Ok((p,exports))
}
#[cfg(test)]
fn checked_historical_base()->Result<(Profile<'static>,super::win_arm64_runtime_authority::StockArm64RuntimeAuthority),String>{
    use super::linker;
    if let Some(error)=linker::WIN_ARM64_BASE_VALIDATION_ERROR{return Err(bad(format!("base runtime release asset invalid: {error}")));}
    let profile=Profile{
        template:linker::WIN_ARM64_BASE_TEMPLATE.ok_or_else(||bad("missing validated ARM64 base template"))?,
        sha:linker::WIN_ARM64_BASE_SHA.ok_or_else(||bad("missing ARM64 base digest"))?,
        exports:linker::WIN_ARM64_BASE_EXPORTS.ok_or_else(||bad("missing reviewed ARM64 export map"))?,
        imports:linker::WIN_ARM64_BASE_IMPORTS.ok_or_else(||bad("missing reviewed ARM64 OS import map"))?,
        notices:linker::WIN_ARM64_BASE_NOTICES.ok_or_else(||bad("missing ARM64 base notices"))?,
        capacity:SLOT,seed:PAGE,scalable:true,
    };
    let names=profile.exports.lines().map(str::to_owned).collect();
    let authority=super::win_arm64_runtime_authority::StockArm64RuntimeAuthority::from_checked_profile(&names)?;
    validate_profile(&profile,&authority.linked_names())?;
    Ok((profile,authority))
}
fn checked_base()->Result<(Profile<'static>,super::win_arm64_runtime_authority::StockArm64RuntimeAuthority,MetadataSelection),String>{
    use super::linker;
    if let Some(error)=linker::WIN_ARM64_SIGNED_BASE214_VALIDATION_ERROR{
        return Err(bad(format!("signed BASE214 runtime release asset invalid: {error}")));
    }
    // Current signed cohort is explicit. Never fall back to historical
    // bytes or choose metadata mode by inspecting a user PE directory.
    let profile=Profile {
        template:linker::WIN_ARM64_SIGNED_BASE214_TEMPLATE.ok_or_else(||bad("missing signed BASE214 template"))?,
        sha:"0bce8cc78119a35052af4f23be7917e581b2fa96e2b4ef8e3ad4a59b8ca7fab6",
        exports:linker::WIN_ARM64_SIGNED_BASE214_EXPORTS.ok_or_else(||bad("missing signed BASE214 exports"))?,
        imports:linker::WIN_ARM64_SIGNED_BASE214_IMPORTS.ok_or_else(||bad("missing signed BASE214 imports"))?,
        notices:linker::WIN_ARM64_SIGNED_BASE214_NOTICES.ok_or_else(||bad("missing signed BASE214 notices"))?,
        capacity:SLOT,seed:PAGE,scalable:true,
    };
    let permit=signed_metadata::ReviewedSignedBasePermit::from_exact_embedded(profile.template,profile.exports,profile.imports,profile.notices)?;
    let names=profile.exports.lines().map(str::to_owned).collect();
    let authority=super::win_arm64_runtime_authority::StockArm64RuntimeAuthority::from_checked_signed_base_profile(&names)?;
    let selection=MetadataSelection::SignedBaseV2(permit);
    validate_profile_selected(&profile,&authority.linked_names(),selection)?;
    Ok((profile,authority,selection))
}
#[cfg(test)]
fn checked_historical_secure()->Result<(Profile<'static>,super::win_arm64_runtime_authority::StockArm64RuntimeAuthority),String>{
    use super::linker;
    if let Some(error)=linker::WIN_ARM64_SECURE_VALIDATION_ERROR{return Err(bad(format!("secure runtime release asset invalid: {error}")));}
    let profile=Profile{
        template:linker::WIN_ARM64_SECURE_TEMPLATE.ok_or_else(||bad("missing validated ARM64 secure template"))?,
        sha:linker::WIN_ARM64_SECURE_SHA.ok_or_else(||bad("missing ARM64 secure digest"))?,
        exports:linker::WIN_ARM64_SECURE_EXPORTS.ok_or_else(||bad("missing reviewed ARM64 secure export map"))?,
        imports:linker::WIN_ARM64_SECURE_IMPORTS.ok_or_else(||bad("missing reviewed ARM64 secure OS import map"))?,
        notices:linker::WIN_ARM64_SECURE_NOTICES.ok_or_else(||bad("missing ARM64 secure notices"))?,
        capacity:SLOT,seed:PAGE,scalable:true,
    };
    let names:BTreeSet<String>=profile.exports.lines().map(str::to_owned).collect();
    let base:BTreeSet<String>=linker::WIN_ARM64_BASE_EXPORTS.ok_or_else(||bad("missing validated ARM64 base authority"))?.lines().map(str::to_owned).collect();
    let delta:BTreeSet<String>=super::secure_stock_abi::declarations().map(|(n,_)|n.to_owned()).collect();
    if !base.is_disjoint(&delta)||names!=base.union(&delta).cloned().collect(){return Err(bad("secure ARM64 map must be exact validated base plus nine dispatchers"));}
    let authority=super::win_arm64_runtime_authority::StockArm64RuntimeAuthority::from_checked_secure_profile(&names)?;
    validate_profile(&profile,&authority.linked_names())?;Ok((profile,authority))
}
// Explicit additive signed SECURE223; historical assets never used as fallback.
fn checked_secure()->Result<(Profile<'static>,super::win_arm64_runtime_authority::StockArm64RuntimeAuthority,MetadataSelection),String>{
    use super::linker;
    if let Some(error)=linker::WIN_ARM64_SIGNED_SECURE223_VALIDATION_ERROR{
        return Err(bad(format!("signed SECURE223 runtime release asset invalid: {error}")));
    }
    let profile=Profile{
        template:linker::WIN_ARM64_SIGNED_SECURE223_TEMPLATE.ok_or_else(||bad("missing signed SECURE223 template"))?,
        sha:"7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a",
        exports:linker::WIN_ARM64_SIGNED_SECURE223_EXPORTS.ok_or_else(||bad("missing signed SECURE223 exports"))?,
        imports:linker::WIN_ARM64_SIGNED_SECURE223_IMPORTS.ok_or_else(||bad("missing signed SECURE223 imports"))?,
        notices:linker::WIN_ARM64_SIGNED_SECURE223_NOTICES.ok_or_else(||bad("missing signed SECURE223 notices"))?,
        capacity:SLOT,seed:PAGE,scalable:true,
    };
    let permit=signed_metadata::ReviewedSignedSecurePermit::from_exact_embedded(profile.template,profile.exports,profile.imports,profile.notices)?;
    let names:BTreeSet<String>=profile.exports.lines().map(str::to_owned).collect();
    let base:BTreeSet<String>=linker::WIN_ARM64_SIGNED_BASE214_EXPORTS.ok_or_else(||bad("missing validated signed BASE214 authority"))?.lines().map(str::to_owned).collect();
    let delta:BTreeSet<String>=super::secure_stock_abi::declarations().map(|(n,_)|n.to_owned()).collect();
    if !base.is_disjoint(&delta)||names!=base.union(&delta).cloned().collect(){return Err(bad("signed secure ARM64 map must be exact validated BASE214 plus nine dispatchers"));}
    let authority=super::win_arm64_runtime_authority::StockArm64RuntimeAuthority::from_checked_signed_secure_profile(&names,permit)?;
    let selection=MetadataSelection::SignedSecureV2(permit);
    validate_profile_selected(&profile,&authority.linked_names(),selection)?;
    Ok((profile,authority,selection))
}
pub(super) fn secure_ready()->Result<(),String>{checked_secure().map(|_|())}
pub(super) fn selected_authority(secure:bool)->Result<super::win_arm64_runtime_authority::StockArm64RuntimeAuthority,String>{if secure{checked_secure().map(|(_,a,_)|a)}else{base_authority()}}
pub(super) fn secure_requested(bytes:&[u8])->Result<bool,String>{
    let file=object::File::parse(bytes).map_err(|e|bad(e.to_string()))?;
    if file.architecture()!=Architecture::Aarch64 || file.format()!=BinaryFormat::Coff || file.kind()!=ObjectKind::Relocatable{return Err(bad("secure selection requires native ARM64 COFF"));}
    let set=super::win_ed_stock::secure_official_set(bytes)?;
    if set.is_empty(){return Ok(false);}
    if super::gui_stock_abi::provider_imports(bytes)?||super::msi_stock_abi::provider_imports(bytes)?||super::font_stock_abi::provider_imports(bytes)?{return Err(bad("combined ARM64 secure and GUI/MSI/font profiles not bundled; no fallback"));}
    Ok(true)
}
pub(super) fn prepare_selected(bytes:&[u8],proof:&QualifiedUnwind,secure:bool)->Result<Vec<u8>,String>{
    if secure_requested(bytes)?!=secure{return Err(bad("checked ARM64 source/provider selection differs from actual COFF imports"));}
    if secure{let(profile,authority,selection)=checked_secure()?;prepare_profile_selected(profile,bytes,proof,&authority.linked_names(),selection)}else{prepare_base(bytes,proof)}
}
pub(super) fn base_ready()->Result<(),String>{checked_base().map(|_|())}
pub(super) fn base_authority()->Result<super::win_arm64_runtime_authority::StockArm64RuntimeAuthority,String>{checked_base().map(|(_,a,_)|a)}
pub(super) fn prepare_base(bytes:&[u8],proof:&QualifiedUnwind)->Result<Vec<u8>,String>{let(profile,authority,selection)=checked_base()?;prepare_profile_selected(profile,bytes,proof,&authority.linked_names(),selection)}
fn prepare_profile(profile: Profile<'_>, bytes: &[u8], qualification:&QualifiedUnwind,public_imports:&BTreeSet<String>) -> Result<Vec<u8>, String> {
    prepare_profile_selected(profile,bytes,qualification,public_imports,MetadataSelection::HistoricalV1)
}
fn prepare_profile_selected(profile: Profile<'_>, bytes: &[u8], qualification:&QualifiedUnwind,public_imports:&BTreeSet<String>,selection:MetadataSelection) -> Result<Vec<u8>, String> {
    if !qualification.matches(bytes){return Err(bad("unqualified ARM64 object unwind proof"));}
    let (p,exports)=validate_profile_selected(&profile,public_imports,selection)?;
    let template=profile.template;let capacity=profile.capacity;
    let allowed:BTreeSet<_>=profile.imports.lines().map(str::to_owned).collect();
    let slots=[p.sec(".wangrx")?,p.sec(".wangro")?,p.sec(".wangrw")?];
    if bytes.len() > MAX {
        return Err(bad("COFF size"));
    }
    let f = object::File::parse(bytes).map_err(|e| bad(e.to_string()))?;
    if f.architecture() != Architecture::Aarch64
        || f.format() != BinaryFormat::Coff
        || f.kind() != ObjectKind::Relocatable
    {
        return Err(bad("expected native ARM64 COFF"));
    }
    let mut out = template.to_vec();
    let mut payloads: [Vec<u8>; 3] = [vec![0; 16], Vec::new(), Vec::new()];
    let mut layouts = HashMap::<SectionIndex, Place>::new();
    let mut cursor = [16usize, 0, 0];
    for s in f.sections() {
        if layouts.len() >= 128 {
            return Err(bad("section count"));
        }
        let n = s.name().map_err(|e| bad(e.to_string()))?;
        let kind = match (n, s.kind()) {
            (".text", SectionKind::Text) => 0,
            (".rdata", SectionKind::ReadOnlyData) | (".pdata", SectionKind::ReadOnlyData) | (".xdata", SectionKind::ReadOnlyData) => 1,
            (".data", SectionKind::Data) => 2,
            _ => return Err(bad(format!("unsupported COFF section {n}"))),
        };
        if !matches!(s.flags(),SectionFlags::Coff{characteristics} if characteristics.0&0xe0000000==[0x60000000,0x40000000,0xc0000000][kind])
        {
            return Err(bad("COFF section authority"));
        }
        let a = usize::try_from(s.align()).map_err(|_| bad("section alignment"))?;
        if a > PAGE {
            return Err(bad("section alignment exceeds page"));
        }
        let start = align(cursor[kind], a)?;
        let size = usize::try_from(s.size()).map_err(|_| bad("section size"))?;
        let data = s.data().map_err(|e| bad(e.to_string()))?;
        if size != data.len() || add(start, size)? > capacity {
            return Err(bad("fixed user slot capacity exceeded"));
        }
        let place = Place {
            va: slots[kind].va + start,
            raw: if profile.scalable {
                start
            } else {
                slots[kind].raw + start
            },
            len: size,
            kind,
        };
        if profile.scalable {
            payloads[kind].resize(start + size, 0);
            put(&mut payloads[kind], place.raw, data)?;
        } else {
            put(&mut out, place.raw, data)?;
        }
        cursor[kind] = start + size;
        if layouts.insert(s.index(), place).is_some() {
            return Err(bad("duplicate section"));
        }
    }
    let mut targets = HashMap::<SymbolIndex, Target>::new();
    let mut main = None;
    let mut function_starts=BTreeSet::new();let mut function_names=BTreeSet::new();
    for s in f.symbols() {
        if targets.len() >= 65536 {
            return Err(bad("symbol count"));
        }
        let name = s.name().map_err(|e| bad(e.to_string()))?;
        let target = if let Some(ix) = s.section_index() {
            let place = *layouts.get(&ix).ok_or_else(|| bad("symbol section"))?;
            let offset = usize::try_from(s.address()).map_err(|_| bad("symbol offset width"))?;
            if offset > place.len {
                return Err(bad("symbol outside section"));
            }
            let t = add(place.va, offset)?;
            if place.kind==0&&s.kind()==object::SymbolKind::Text{if offset>=place.len||t%4!=0{return Err(bad("invalid ARM64 function start"));}if !function_starts.insert(t)||!function_names.insert(name.to_owned()){return Err(bad("duplicate ARM64 function identity"));}}
            if name == "main" {
                if main.is_some() || place.kind != 0 || offset >= place.len {
                    return Err(bad("invalid generated main"));
                }
                main = Some(t);
            }
            Target {
                value: t,
                min: place.va,
                end: add(place.va, place.len)?,
                external: false,
                executable:place.kind==0 && s.kind()==object::SymbolKind::Text,
            }
        } else if s.is_undefined() {
            let t = *exports
                .get(name)
                .ok_or_else(|| bad(format!("unsupported runtime symbol {name}")))?;
            Target {
                value: t,
                min: t,
                end: t,
                external: true,
                executable:true,
            }
        } else {
            continue;
        };
        if targets.insert(s.index(), target).is_some() {
            return Err(bad("duplicate symbol"));
        }
    }
    if &function_names!=qualification.names(){return Err(bad("unwind proof function identity mismatch"))}
    let mut fixes=p.relocs()?;
    let original_fixes=if matches!(selection,MetadataSelection::SignedBaseV2(_)|MetadataSelection::SignedSecureV2(_)){Some(fixes.clone())}else{None};
    let mut count=0usize;
    for sec in f.sections(){
        let place=*layouts.get(&sec.index()).ok_or_else(||bad("missing layout"))?;
        let data=sec.data().map_err(|e|bad(e.to_string()))?;
        let mut rows=Vec::new();
        for row in sec.relocations() {
            if count>=RELOC_BUDGET{return Err(bad("relocation budget"));}
            if rows.len()==rows.capacity(){
                let grow=(RELOC_BUDGET-rows.len()).min(4096);
                rows.try_reserve_exact(grow).map_err(|_|bad("relocation scratch"))?;
            }
            rows.push(row);
            count+=1;
        }
        rows.sort_unstable_by_key(|(off,_)|*off);
        let mut previous_end=0usize;let mut i=0usize;
        while i<rows.len(){
            let (offset,rel)=&rows[i];let off=usize::try_from(*offset).map_err(|_|bad("relocation offset"))?;
            let typ=match rel.flags(){RelocationFlags::Coff{typ}=>typ.0,_=>return Err(bad("not COFF relocation"))};
            let width=match typ{14=>8,2|3|4|6|17=>4,_=>return Err(bad(format!("unsupported ARM64 relocation {typ}")))};
            previous_end=relocated_end(off,width,previous_end,place.len)?;
            let RelocationTarget::Symbol(ix)=rel.target() else{return Err(bad("non-symbol relocation"))};
            let target=*targets.get(&ix).ok_or_else(||bad("unresolved relocation target"))?;
            let at=add(place.va,off)?;let loc=add(place.raw,off)?;
            let payload=if profile.scalable{&mut payloads[place.kind]}else{&mut out};
            match typ{
                14=>{
                    let a=i64::from_le_bytes(rng(data,off,8)?.try_into().unwrap()) as i128;
                    let v=u64::try_from(p.base as i128+effective(target,a)? as i128).map_err(|_|bad("absolute relocation width"))?;
                    if at%8!=0||at%PAGE+8>PAGE||!fixes.entry(at&!(PAGE-1)).or_default().insert(at&(PAGE-1)){return Err(bad("base relocation crossing/duplicate"))}
                    put(payload,loc,&v.to_le_bytes())?;
                }
                2|17=>{
                    let a=i32::from_le_bytes(rng(data,off,4)?.try_into().unwrap()) as i128;
                    let dest=effective(target,a)?;
                    if typ==2{let v=u32::try_from(dest).map_err(|_|bad("image RVA width"))?;put(payload,loc,&v.to_le_bytes())?;}
                    else{let v=i32::try_from(dest as i128-at as i128-4).map_err(|_|bad("REL32 width"))?;put(payload,loc,&v.to_le_bytes())?;}
                }
                3=>{
                    if place.kind!=0||!target.executable{return Err(bad("ARM64 branch target/site not executable"))}
                    let inst=u32::from_le_bytes(rng(data,off,4)?.try_into().unwrap());
                    put(payload,loc,&arm64_branch(inst,at,effective(target,0)?)?.to_le_bytes())?;
                }
                4=>{
                    if place.kind!=0||at%4!=0{return Err(bad("ARM64 page pair outside executable text"))}
                    let (next_offset,next)=rows.get(i+1).ok_or_else(||bad("missing low page relocation"))?;
                    let next_off=add(off,4)?;
                    if *next_offset!=next_off as u64||next.target()!=RelocationTarget::Symbol(ix)
                        ||!matches!(next.flags(),RelocationFlags::Coff{typ} if typ.0==6)
                        ||next_off!=previous_end {
                        return Err(bad("ARM64 page pair symbol/adjacency/overlap"))
                    }
                    previous_end=relocated_end(next_off,4,previous_end,place.len)?;
                    let hi=u32::from_le_bytes(rng(data,off,4)?.try_into().unwrap());
                    let lo=u32::from_le_bytes(rng(data,next_off,4)?.try_into().unwrap());
                    let (hi,lo)=arm64_page_pair(hi,lo,at,effective(target,0)?)?;
                    put(payload,loc,&hi.to_le_bytes())?;put(payload,add(loc,4)?,&lo.to_le_bytes())?;
                    i+=1;
                }
                _=>return Err(bad("orphan ARM64 low page relocation"))
            }
            i+=1;
        }
    }
    let main=main.ok_or_else(||bad("missing generated main"))?;
    let jump=arm64_branch(0x14000000,slots[0].va,main)?;
    if profile.scalable{put(&mut payloads[0],0,&jump.to_le_bytes())?;}else{put(&mut out,slots[0].raw,&jump.to_le_bytes())?;}

    // AArch64 pdata is 8-byte BeginAddress/UnwindData, unlike AMD64.
    // Preserve old runtime RVAs and merge all user records, sorted by exact
    // function start. Initial admission requires a record for every emitted
    // function (no fabricated leaf/unwind metadata); proper proven leaf
    // classification can be added only after actual codegen proof.
    if !profile.scalable{return Err(bad("ARM64 requires scalable provider profile"))}
    let (old_rva,old_size)=p.dir(3)?;
    if old_size==0||old_size%8!=0{return Err(bad("runtime pdata dimensions"))}
    let mut exceptions=rng(template,p.off(old_rva,old_size)?,old_size)?.to_vec();
    let mut user_records:Vec<(u32,u32)>=Vec::new();
    for sec in f.sections(){
        if sec.name().ok()!=Some(".pdata"){continue;}
        let place=*layouts.get(&sec.index()).ok_or_else(||bad("missing pdata layout"))?;
        if place.len%8!=0||place.kind!=1||place.va%4!=0{return Err(bad("user pdata layout"))}
        for row in rng(&payloads[1],place.raw,place.len)?.chunks_exact(8){
            user_records.push((u32::from_le_bytes(row[..4].try_into().unwrap()),u32::from_le_bytes(row[4..].try_into().unwrap())));
        }
    }
    user_records.sort_unstable_by_key(|r|r.0);
    let actual:BTreeSet<_>=user_records.iter().map(|r|r.0 as usize).collect();
    if actual!=function_starts||actual.len()!=user_records.len()||actual.is_empty(){return Err(bad("missing or duplicate verified ARM64 function unwind records"))}
    if u32at(&exceptions,exceptions.len()-8)? >= user_records[0].0 as usize{return Err(bad("runtime/user pdata order"))}
    for(row,unwind)in user_records{exceptions.extend_from_slice(&row.to_le_bytes());exceptions.extend_from_slice(&unwind.to_le_bytes());}
    let exception_offset=align(payloads[1].len(),4)?;
    if add(exception_offset,exceptions.len())?>capacity{return Err(bad("exception table slot capacity"))}
    payloads[1].resize(exception_offset,0);payloads[1].extend_from_slice(&exceptions);
    let exception_rva=add(slots[1].va,exception_offset)?;
    let mut table = Vec::new();
    for (page, entries) in &fixes {
        let padded = (entries.len() + 1) & !1;
        table.extend_from_slice(&(*page as u32).to_le_bytes());
        table.extend_from_slice(&((8 + 2 * padded) as u32).to_le_bytes());
        for v in entries {
            table.extend_from_slice(&((10 << 12) | *v as u16).to_le_bytes())
        }
        if table.len() % 4 != 0 {
            table.extend_from_slice(&[0, 0]);
        }
    }
    let dest = p.sec(".wangrel")?;
    if dest.ch & 0xe0000000 != 0x40000000
        || dest.len != profile.seed
        || dest.virtual_len != capacity
        || table.len() > capacity
        || rng(template, dest.raw, profile.seed)?
            .iter()
            .any(|x| *x != 0)
    {
        return Err(bad("relocation slot capacity/authority"));
    }
    if profile.scalable {
        out = repack(&p, &payloads, &table, capacity, selection)?;
    } else {
        put(&mut out, dest.raw, &table)?;
    }
    p32(&mut out,p.opt+112+8*3,exception_rva)?;
    p32(&mut out,p.opt+116+8*3,exceptions.len())?;
    p32(&mut out, p.opt + 112 + 8 * 5, dest.va)?;
    p32(&mut out, p.opt + 116 + 8 * 5, table.len())?;
    p32(&mut out, p.opt + 64, 0)?;
    let q = Pe::parse_selected(&out,selection)?;
    if matches!(selection,MetadataSelection::SignedBaseV2(_)|MetadataSelection::SignedSecureV2(_)){
        validate_adjacent_virtual_layout(&q)?;
        for name in [".wangrx",".wangro",".wangrw",".wangrel"]{
            let before=p.sec(name)?;let after=q.sec(name)?;
            if after.va!=before.va||after.virtual_len!=before.virtual_len||after.ch!=before.ch{
                return Err(bad("signed virtual slot reserve changed"));
            }
        }
    }
    validate_arm64_pdata(&q,&function_starts)?;
    if q.imports()? != allowed || q.relocs()? != fixes {
        return Err(bad("final PE import/relocation mismatch"));
    }
    if let MetadataSelection::SignedBaseV2(permit)=selection {
        permit.validate_final(template,&p.signed_regions(),&out,&q.signed_regions(),q.base,
            u32at(&out,q.opt+56)?,u16at(&out,q.opt+70)?,q.signed_dirs()?,original_fixes.as_ref().ok_or_else(||bad("missing signed original DIR64 custody"))?,&fixes,
            &[(slots[0].va,payloads[0].len()),(slots[1].va,payloads[1].len()),(slots[2].va,payloads[2].len())])?;
    } else if let MetadataSelection::SignedSecureV2(permit)=selection {
        permit.validate_final(template,&p.signed_regions(),&out,&q.signed_regions(),q.base,
            u32at(&out,q.opt+56)?,u16at(&out,q.opt+70)?,q.signed_dirs()?,original_fixes.as_ref().ok_or_else(||bad("missing signed SECURE original DIR64 custody"))?,&fixes,
            &[(slots[0].va,payloads[0].len()),(slots[1].va,payloads[1].len()),(slots[2].va,payloads[2].len())])?;
    }
    for i in [1, 9, 12] {
        let (r, n) = p.dir(i)?;
        if q.dir(i)? != (r, n) || rng(&out, q.off(r, n)?, n)? != rng(template, p.off(r, n)?, n)? {
            return Err(bad("changed runtime import/unwind/TLS/IAT"));
        }
    }
    if q.dir(3)?!=(exception_rva,exceptions.len())
        ||rng(&out,q.off(exception_rva,exceptions.len())?,exceptions.len())?!=exceptions
        ||rng(&out,q.off(old_rva,old_size)?,old_size)?!=rng(template,p.off(old_rva,old_size)?,old_size)?{
        return Err(bad("runtime/user exception table custody"))
    }
    if profile.notices.is_empty() || profile.notices.len() > 4 * 1024 * 1024 {
        return Err(bad("notice bounds"));
    }
    let notice = std::str::from_utf8(profile.notices)
        .map_err(|_| bad("notice UTF8"))?
        .replace("\r\n", "\n");
    out.extend_from_slice(notice.as_bytes());
    Ok(out)
}


#[cfg(test)]
mod real_stock_tests{
    use super::*;
    #[test]
    fn arm64_profile_requires_unique_aligned_relocated_exports_and_exact_import_end(){
        let (profile,authority)=checked_historical_base().expect("actual validated historical ARM64 source profile required");
        let names=authority.linked_names();let (p,_)=validate_profile(&profile,&names).unwrap();
        let map=p.sec(".wangmap").unwrap();assert!(map.virtual_len>=32);
        let first=u64at(profile.template,map.raw+16).unwrap();
        let mut misaligned=profile.template.to_vec();put(&mut misaligned,map.raw+16,&(first+1).to_le_bytes()).unwrap();
        let mut duplicate=profile.template.to_vec();put(&mut duplicate,map.raw+24,&first.to_le_bytes()).unwrap();
        let (r,n)=p.dir(5).unwrap();let start=p.off(r,n).unwrap();let mut at=start;let pointer=map.va+16;let mut missing=profile.template.to_vec();let mut found=false;
        while at<start+n{
            let page=u32at(profile.template,at).unwrap();let size=u32at(profile.template,at+4).unwrap();
            for pos in (at+8..at+size).step_by(2){let v=u16at(profile.template,pos).unwrap();if v>>12==10&&page+(v&4095)==pointer{assert!(!found);put(&mut missing,pos,&[0,0]).unwrap();found=true;}}
            at+=size;
        }
        assert!(found);let mut trailing=profile.template.to_vec();let (_,bytes)=p.dir(1).unwrap();p32(&mut trailing,p.opt+116+8,bytes+20).unwrap();
        for (candidate,expected) in [(misaligned,"aligned CRT text"),(duplicate,"aligned CRT text"),(missing,"missing exact export map DIR64"),(trailing,"nonterminal import terminator")]{
            let hash=format!("{:x}",Sha256::digest(&candidate));let forged=Profile{template:&candidate,sha:&hash,exports:profile.exports,imports:profile.imports,notices:profile.notices,capacity:profile.capacity,seed:profile.seed,scalable:profile.scalable};
            let result=validate_profile(&forged,&names);assert!(matches!(result,Err(ref e) if e.contains(expected)),"malformed profile was not refused at {expected}");
        }
    }
    #[test]
    fn signed_base214_exact_cohort_keeps_historical_dir10_refusal(){
        let (profile,authority,selection)=checked_base().expect("actual signed BASE214 custody");
        assert!(matches!(selection,MetadataSelection::SignedBaseV2(_)));
        let (p,exports)=validate_profile_selected(&profile,&authority.linked_names(),selection).unwrap();
        assert_eq!(exports.len(),214);assert_eq!(p.imports().unwrap().len(),149);
        assert_eq!(p.dir(10).unwrap(),(231080,312));
        assert!(Pe::parse(profile.template).is_err());
        let mut altered=profile.template.to_vec();altered[p.off(231080,312).unwrap()+144]^=1;
        assert!(signed_metadata::ReviewedSignedBasePermit::from_exact_embedded(&altered,profile.exports,profile.imports,profile.notices).is_err());
        assert!(signed_metadata::ReviewedSignedBasePermit::from_exact_embedded(profile.template,profile.exports,profile.imports,b"wrong notice").is_err());
        let names=profile.exports.lines().map(str::to_owned).collect();
        assert!(super::super::win_arm64_runtime_authority::StockArm64RuntimeAuthority::from_checked_profile(&names).is_err());
    }
    #[test]
    fn signed_secure223_exact_custody_and_single_eh_relocation(){
        let (profile,authority,selection)=checked_secure().expect("actual signed SECURE223 custody");
        let MetadataSelection::SignedSecureV2(permit)=selection else{panic!("exact signed SECURE223 selection")};
        let (p,exports)=validate_profile_selected(&profile,&authority.linked_names(),selection).unwrap();
        assert_eq!(exports.len(),223);assert_eq!(p.imports().unwrap().len(),209);
        assert_eq!(p.dir(10).unwrap(),(2970616,312));assert!(Pe::parse(profile.template).is_err());
        let fixes=p.relocs().unwrap();assert_eq!(fixes.values().map(|s|s.len()).sum::<usize>(),9251);
        let odd:Vec<_>=fixes.iter().flat_map(|(&page,rows)|rows.iter().map(move |&off|page+off)).filter(|r|r%8!=0).collect();
        assert_eq!(odd,vec![3252252]);
        let mut forged=fixes.clone();let r=3252252usize;
        assert!(forged.get_mut(&(r/PAGE*PAGE)).unwrap().remove(&(r%PAGE)));
        assert!(forged.get_mut(&(r/PAGE*PAGE)).unwrap().insert((r+4)%PAGE));
        let (rr,n)=p.dir(5).unwrap();
        assert!(permit.validate_template(profile.template,&p.signed_regions(),p.base,u32at(profile.template,p.opt+56).unwrap(),
            u16at(profile.template,p.opt+70).unwrap(),p.signed_dirs().unwrap(),&forged,rng(profile.template,p.off(rr,n).unwrap(),n).unwrap()).is_err());
        let mut altered=profile.template.to_vec();altered[p.off(r,8).unwrap()]^=1;
        assert!(signed_metadata::ReviewedSignedSecurePermit::from_exact_embedded(&altered,profile.exports,profile.imports,profile.notices).is_err());
        assert!(signed_metadata::ReviewedSignedSecurePermit::from_exact_embedded(profile.template,profile.exports,profile.imports,b"wrong notice").is_err());
    }
    #[test]
    fn signed_repack_preserves_adjacent_virtual_reserves_with_small_raw_payloads(){
        let (base,base_authority,base_selection)=checked_base().expect("signed BASE214 custody");
        let (secure,secure_authority,secure_selection)=checked_secure().expect("signed SECURE223 custody");
        for (profile,authority,selection) in [(base,base_authority,base_selection),(secure,secure_authority,secure_selection)]{
            let (before,_)=validate_profile_selected(&profile,&authority.linked_names(),selection).unwrap();
            let payloads=[vec![0u8;16],vec![0u8;33],vec![0u8;1]];
            let data=repack(&before,&payloads,&[0u8;8],profile.capacity,selection).unwrap();
            let after=Pe::parse_selected(&data,selection).unwrap();
            assert!(validate_adjacent_virtual_layout(&after).is_ok());
            assert_eq!(u32at(&data,after.opt+56).unwrap(),u32at(profile.template,before.opt+56).unwrap());
            for name in [".wangrx",".wangro",".wangrw",".wangrel"]{
                let a=before.sec(name).unwrap();let b=after.sec(name).unwrap();
                assert_eq!((b.va,b.virtual_len,b.ch),(a.va,a.virtual_len,a.ch));
                assert_eq!(b.len,512);assert_eq!(b.virtual_len,profile.capacity);
            }
            // The prior emitter's exact shrink created a gap with the
            // original following RVA; ordinary structural parse alone did not reject it.
            let mut forged=data.clone();
            let slot=after.sections.iter().position(|s|s.name==".wangrel").unwrap();
            p32(&mut forged,after.opt+240+slot*40+8,PAGE).unwrap();
            let gap=Pe::parse_selected(&forged,selection).unwrap();
            assert!(validate_adjacent_virtual_layout(&gap).is_err());
        }
    }
    #[test]
    fn arm64_base_provider_genuine_wang_object_and_pe(){
        base_ready().expect("actual validated AA64 base asset is mandatory for this target qualification");
        let build=crate::tests::in_memory_build("fn Helper()->int64{return 7;}fn main(){Io.Println(Helper());}");
        let compiler=crate::AotCompiler::with_source_symbols_mode(&build,false,Some("aarch64-pc-windows-msvc"),Vec::new(),false,&BTreeSet::new(),None,crate::private_symbols::Policy::Preserve,true).unwrap();
        let (bytes,_,_,proof)=compiler.compile_with_leaf_cache(None).unwrap();let proof=proof.unwrap();
        let image=prepare_base(&bytes,&proof).unwrap();let (profile,_,selection)=checked_base().unwrap();let notice=std::str::from_utf8(profile.notices).unwrap().replace("\r\n","\n");let executable=image.strip_suffix(notice.as_bytes()).expect("exact notice suffix");let parsed=Pe::parse_selected(executable,selection).unwrap();assert!(parsed.imports().is_ok());
        let mut forged=bytes.clone();forged[0]^=1;assert!(prepare_base(&forged,&proof).is_err());
    }
    #[test]
    fn arm64_scalar_task_local_channel_produces_genuine_owned_coff_and_pe(){
        use object::{Object,ObjectSymbol};
        fn compile(source:&str)->Result<(Vec<u8>,QualifiedUnwind),String>{
            let build=crate::tests::in_memory_build(source);
            let compiler=crate::AotCompiler::with_source_symbols_mode(&build,false,Some("aarch64-pc-windows-msvc"),Vec::new(),false,&BTreeSet::new(),None,crate::private_symbols::Policy::Preserve,true)?;
            let (bytes,_,_,proof)=compiler.compile_with_leaf_cache(None)?;Ok((bytes,proof.ok_or("missing exact ARM64 proof")?))
        }
        let authority=base_authority().expect("actual validated ARM64 resource profile mandatory");assert!(authority.ordinary_task()&&authority.local_i64_channel());
        let (bytes,proof)=compile(include_str!("../tests/fixtures/WinArm64OwnedTaskChannel.wang")).unwrap();
        let coff=object::File::parse(bytes.as_slice()).unwrap();let names:BTreeSet<_>=coff.symbols().filter(|s|s.is_undefined()).filter_map(|s|s.name().ok()).collect();
        for needed in ["wang_task_ctx_new","wang_task_spawn_owned_ctx","wang_task_join","wang_task_drain","wang_task_local_drop","wang_task_domain_drop","wang_channel_create","wang_channel_try_send","wang_channel_receive_or","wang_channel_local_drop","wang_channel_domain_drop"]{assert!(names.contains(needed),"missing {needed}");}
        for forbidden in ["wang_task_spawn","wang_task_spawn_resumable","wang_task_after_ms","wang_channel_select_pair"]{assert!(!names.contains(forbidden),"unexpected {forbidden}");}
        assert!(prepare_base(&bytes,&proof).is_ok());
        for source in [
            "fn give()->Channel<int64>{const q:Channel<int64> = Channel.Create(2);return q;}fn main(){const a=give();a.Close();}",
            "fn main(){const q:Channel<int64> = Channel.Create(2);const alias=q;alias.Close();}",
            "fn main(){const q:Channel<string> = Channel.Create(2);q.Close();}",
            "fn main(){if(true){const q:Channel<int64> = Channel.Create(2);q.Close();}}",
            "fn main(){const cap:int32=2;const q:Channel<int64> = Channel.Create(cap);q.Close();}",
            "fn work(owner:Arc<int64>){Io.Println(owner.Get());} fn main(){const owner:Arc<int64> = Arc.New(7); const t=Task.Launch(work,owner); t.Join();}",
        ]{assert!(compile(source).is_err(),"unqualified source admitted: {source}");}
    }


    #[test]
    fn arm64_base_ordinary_dispatches_are_genuine_typed_imports(){
        let cases=[
            ("fn main(){const r=Crypto.Sha256Begin(0 as int64);Io.Println(Result.IsOk(r));}","wang_win_fs"),
            ("fn main(){const r=Sys.FsReadByteRange(\"ignored\",0 as int64,1 as int64);Io.Println(Result.IsOk(r));}","wang_win_fs"),
            ("fn main(){const r=Sys.FsOpenByteReader(\"ignored\");Io.Println(Result.IsOk(r));}","wang_win_fs"),
            ("fn main(){const r=Sys.FsWriteTextNewAtomic(\"ignored\",\"text\");Io.Println(Json.AsBool(Json.Get(r,\"ok\")));}","wang_win_fs"),
            ("fn main(){const r=Net.TryTcpListen(\"127.0.0.1:0\");Io.Println(Result.IsOk(r));}","wang_win_net"),
        ];
        for (source,expected) in cases {
            let build=crate::tests::in_memory_build(source);
            let compiler=crate::AotCompiler::with_source_symbols_mode(&build,false,Some("aarch64-pc-windows-msvc"),Vec::new(),false,&BTreeSet::new(),None,crate::private_symbols::Policy::Preserve,true).unwrap();
            let (bytes,_,_,proof)=compiler.compile_with_leaf_cache(None).unwrap();
            let object=object::File::parse(&*bytes).unwrap();
            assert!(object.symbols().any(|s|s.is_undefined()&&s.name().ok()==Some(expected)));
            assert!(prepare_base(&bytes,&proof.unwrap()).is_ok());
        }
    }
}

#[cfg(test)] mod secure_profile_tests {
    use super::*;
    #[test] fn actual_arm64_secure_nine_dispatcher_frames_and_profile_guards(){
        assert!(secure_ready().is_ok(),"{:?}",secure_ready());
        // One checked call per small frame; never waive the independent
        // ARM64 prologue/epilogue and unwind qualification for a large fixture.
        let cases=[
            ("fn main(){Io.Println(Net.TlsStatus(0 as int64));}","wang_tls_op"),
            ("fn main(){Io.Println(Net.TlsRawClientConfig(Bytes.New(1)));}","wang_tls_raw_config"),
            ("fn main(){Io.Println(Net.TlsH2ClientConfig(Bytes.New(1)));}","wang_tls_h2_config"),
            ("fn main(){Io.Println(Net.H2Status(0 as int64));}","wang_h2_op"),
            ("fn main(){Io.Println(Net.H2OpenForHttps(false));}","wang_h2_op_https"),
            ("fn main(){Io.Println(Net.H2NextEventWithEnd(0 as int64,Bytes.New(1),0,1));}","wang_h2_event_v2"),
            ("fn main(){Io.Println(Net.H3Status(0 as int64));}","wang_h3_op"),
            ("fn main(){Io.Println(Net.H3BeginDrain(0 as int64));}","wang_h3_drain_op"),
            ("fn main(){const r=Crypto.VerifyEd25519(Bytes.New(32),Bytes.New(0),Bytes.New(64));Assert(Result.IsOk(r));}","wang_crypto_verify_ed25519"),
        ];
        let mut all=BTreeSet::new();
        for (source,symbol) in cases {
            let b=crate::tests::in_memory_build(source);
            let compiler=crate::AotCompiler::with_source_symbols_mode(&b,false,Some("aarch64-pc-windows-msvc"),Vec::new(),false,&BTreeSet::new(),None,crate::private_symbols::Policy::Preserve,true).unwrap();
            assert!(compiler.reachable_prelinked_secure);let(object,_,_,proof)=compiler.compile_with_leaf_cache(None).unwrap();let proof=proof.expect("actual ARM64 generated frame qualification");
            let names=crate::win_ed_stock::secure_official_set(&object).unwrap();assert_eq!(names,BTreeSet::from([symbol.to_owned()]));all.extend(names);assert!(secure_requested(&object).unwrap());
            let image=prepare_selected(&object,&proof,true).unwrap();assert_eq!(image,prepare_selected(&object,&proof,true).unwrap());assert!(prepare_selected(&object,&proof,false).is_err());
            if symbol=="wang_tls_op"{let mut forged=object.clone();let name=b"wang_tls_op\0";let at=forged.windows(name.len()).position(|w|w==name).unwrap();forged[at..at+name.len()].copy_from_slice(b"wang_tls_no\0");assert!(secure_requested(&forged).is_err());assert!(prepare_selected(&forged,&proof,true).is_err());}
        }
        assert_eq!(all,crate::secure_stock_abi::declarations().map(|(n,_)|n.to_owned()).collect::<BTreeSet<_>>());
        // The nine private secure symbols cannot widen base authority or an
        // arbitrary raw Rust proof import; absence of a secure receipt fails closed.
        use crate::win_arm64_runtime_authority::StockArm64RuntimeAuthority as Authority;
        assert!(Authority::from_checked_profile(&all).is_err());let mut forged=all.clone();forged.insert("proof_feed".into());assert!(Authority::from_checked_secure_profile(&forged).is_err());
    }
}
