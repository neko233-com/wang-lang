//! Compiler-owned Ed25519-only Win64 optional PE template. Never invokes a host linker.
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, RelocationFlags,
    RelocationTarget, SectionFlags, SectionIndex, SectionKind, SymbolIndex,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
const MAX: usize = 16 * 1024 * 1024;
const SLOT: usize = 4 * 1024 * 1024;
const PAGE: usize = 4096;
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-x64-windows-ed25519.exe");
const SHA: &str = include_str!("../assets/runtime-x64-windows-ed25519.sha256");
const EXPORTS: &str = include_str!("win_ed_exports.txt");
const IMPORTS: &str = include_str!("win_ed_imports.txt");
const NOTICES: &[u8] = include_bytes!("../assets/stock-windows-ed25519-NOTICES.txt");
fn bad(s: impl AsRef<str>) -> String {
    format!("stock Windows Ed25519 PE: {}", s.as_ref())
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
        if b.len() > MAX || rng(b, 0, 2)? != b"MZ" {
            return Err(bad("DOS header"));
        }
        let pe = u32at(b, 0x3c)?;
        if rng(b, pe, 4)? != b"PE\0\0" || u16at(b, add(pe, 4)?)? != 0x8664 {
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
        for i in [0, 2, 4, 6, 7, 8, 10, 11, 13, 14, 15] {
            if out.dir(i)? != (0, 0) {
                return Err(bad("unexpected PE directory"));
            }
        }
        for i in [1, 3, 5, 9, 12] {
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
}
fn effective(t: Target, a: i128) -> Result<usize, String> {
    if t.external && a != 0 {
        return Err(bad("external relocation addend must be zero"));
    }
    let v = usize::try_from(t.value as i128 + a).map_err(|_| bad("relocation target overflow"))?;
    if v < t.min || v > t.end {
        return Err(bad("relocation addend outside admitted section"));
    }
    Ok(v)
}
pub(super) fn secure_official_set(bytes: &[u8]) -> Result<BTreeSet<String>, String> {
    let f = object::File::parse(bytes).map_err(|e| bad(e.to_string()))?;
    let mut set = BTreeSet::new();
    for s in f.symbols().filter(|s| s.is_undefined()) {
        let n = s.name().map_err(|e| bad(e.to_string()))?;
        if n.starts_with("wang_tls_")
            || n.starts_with("wang_h2_")
            || n.starts_with("wang_h3_")
            || n.starts_with("wang_crypto_verify_")
        {
            if super::secure_stock_abi::expected_arity(n).is_none() {
                return Err(bad("unknown official secure dispatcher"));
            }
            set.insert(n.to_owned());
        }
    }
    Ok(set)
}
pub(super) fn colocated_runtime_import(name: &str) -> bool {
    EXPORTS.lines().any(|symbol| symbol == name)
}
pub(super) fn requested(bytes: &[u8]) -> Result<bool, String> {
    let set = secure_official_set(bytes)?;
    if set.is_empty() {
        return Ok(false);
    }
    if set.len() != 1 || !set.contains("wang_crypto_verify_ed25519") {
        return Err(bad(
            "only Ed25519 is bundled for Windows; mixed/TLS/H2/H3 not supported",
        ));
    }
    Ok(true)
}
pub(super) fn prepare(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !requested(bytes)? {
        return Err(bad("missing typed Ed25519 import"));
    }
    prepare_inner(TEMPLATE, bytes)
}
pub(super) struct Profile<'a> {
    pub template: &'a [u8],
    pub sha: &'a str,
    pub exports: &'a str,
    pub imports: &'a str,
    pub notices: &'a [u8],
    pub capacity: usize,
    pub seed: usize,
    pub scalable: bool,
}
fn prepare_inner(template: &[u8], bytes: &[u8]) -> Result<Vec<u8>, String> {
    prepare_profile(
        Profile {
            template,
            sha: SHA,
            exports: EXPORTS,
            imports: IMPORTS,
            notices: NOTICES,
            capacity: SLOT,
            seed: PAGE,
            scalable: true,
        },
        bytes,
    )
}
// Preserve verified runtime RVAs; relocate only file payload offsets. Never
// materialize the entire virtual reserve or write an unbounded output.
fn repack(
    p: &Pe<'_>,
    payloads: &[Vec<u8>; 3],
    relocs: &[u8],
    cap: usize,
) -> Result<Vec<u8>, String> {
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
            if data.len() > cap {
                return Err(bad("scalable virtual slot capacity"));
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
pub(super) fn prepare_profile(profile: Profile<'_>, bytes: &[u8]) -> Result<Vec<u8>, String> {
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
    let p = Pe::parse(template)?;
    let allowed: BTreeSet<_> = profile.imports.lines().map(str::to_owned).collect();
    if p.imports()? != allowed {
        return Err(bad("OS named import allowlist mismatch"));
    }
    let map = p.sec(".wangmap")?;
    let names: Vec<_> = profile.exports.lines().collect();
    if names.is_empty()
        || names.len() > 256
        || map.ch & 0xe0000000 != 0x40000000
        || map.virtual_len != 16 + 8 * names.len()
        || u64at(template, map.raw)? != 0x00314d50474e4157
        || u64at(template, map.raw + 8)? != names.len() as u64
    {
        return Err(bad("immutable export map"));
    }
    let text = p.sec(".text")?;
    let mut exports = BTreeMap::new();
    for (i, n) in names.iter().enumerate() {
        let rva = usize::try_from(
            u64at(template, map.raw + 16 + i * 8)?
                .checked_sub(p.base)
                .ok_or_else(|| bad("export below image"))?,
        )
        .map_err(|_| bad("export RVA width"))?;
        if rva < text.va || rva >= text.va + text.virtual_len || exports.insert(*n, rva).is_some() {
            return Err(bad("export outside CRT text/duplicate"));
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
            if payload[..2] != [0x0f, 0x0b] || payload[2..].iter().any(|x| *x != 0) {
                return Err(bad("user trampoline"));
            }
        } else if payload.iter().any(|x| *x != 0) {
            return Err(bad("nonzero user slot"));
        }
    }
    if bytes.len() > MAX {
        return Err(bad("COFF size"));
    }
    let f = object::File::parse(bytes).map_err(|e| bad(e.to_string()))?;
    if f.architecture() != Architecture::X86_64
        || f.format() != BinaryFormat::Coff
        || f.kind() != ObjectKind::Relocatable
    {
        return Err(bad("expected native AMD64 COFF"));
    }
    let mut out = template.to_vec();
    let mut payloads: [Vec<u8>; 3] = [vec![0; 16], Vec::new(), Vec::new()];
    let mut layouts = HashMap::<SectionIndex, Place>::new();
    let mut cursor = [16usize, 0, 0];
    let mut type1_offsets = HashMap::<SectionIndex, Vec<usize>>::new();
    for s in f.sections() {
        for (offset, rel) in s.relocations() {
            if let RelocationFlags::Coff { typ } = rel.flags() {
                if typ.0 == 1 {
                    type1_offsets
                        .entry(s.index())
                        .or_default()
                        .push(usize::try_from(offset).map_err(|_| bad("relocation offset"))?);
                }
            }
        }
    }
    for s in f.sections() {
        if layouts.len() >= 128 {
            return Err(bad("section count"));
        }
        let n = s.name().map_err(|e| bad(e.to_string()))?;
        let kind = match (n, s.kind()) {
            (".text", SectionKind::Text) => 0,
            (".rdata", SectionKind::ReadOnlyData) => 1,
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
        let mut start = align(cursor[kind], a)?;
        if let Some(offsets) = type1_offsets.get(&s.index()) {
            let step = a.max(1);
            let base = slots[kind].va;
            let mut placed = false;
            for _ in 0..=(PAGE / step) {
                if offsets.iter().all(|off| {
                    (base + start + *off) % PAGE + 8 <= PAGE
                }) {
                    placed = true;
                    break;
                }
                start = add(start, step)?;
            }
            if !placed {
                return Err(bad("no page-safe placement for absolute relocations"));
            }
        }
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
            }
        } else {
            continue;
        };
        if targets.insert(s.index(), target).is_some() {
            return Err(bad("duplicate symbol"));
        }
    }
    let mut fixes = p.relocs()?;
    let mut count = 0usize;
    for s in f.sections() {
        let place = *layouts
            .get(&s.index())
            .ok_or_else(|| bad("missing layout"))?;
        let data = s.data().map_err(|e| bad(e.to_string()))?;
        let mut used = BTreeSet::new();
        for (offset, rel) in s.relocations() {
            count += 1;
            if count > 131072 {
                return Err(bad("relocation limit"));
            }
            let off = usize::try_from(offset).map_err(|_| bad("relocation offset"))?;
            let typ = match rel.flags() {
                RelocationFlags::Coff { typ } => typ.0,
                _ => return Err(bad("not COFF relocation")),
            };
            let width = match typ {
                1 => 8,
                3 | 4 => 4,
                _ => return Err(bad(format!("unsupported relocation {typ}"))),
            };
            if add(off, width)? > place.len || !(off..off + width).all(|v| used.insert(v)) {
                return Err(bad("overlapping/out-of-range relocation"));
            }
            let RelocationTarget::Symbol(ix) = rel.target() else {
                return Err(bad("non-symbol relocation"));
            };
            let target = *targets
                .get(&ix)
                .ok_or_else(|| bad("unresolved relocation target"))?;
            let at = add(place.va, off)?;
            let loc = add(place.raw, off)?;
            let payload = if profile.scalable {
                &mut payloads[place.kind]
            } else {
                &mut out
            };
            match typ {
                1 => {
                    let a = i64::from_le_bytes(rng(data, off, 8)?.try_into().unwrap()) as i128;
                    let v = u64::try_from(p.base as i128 + effective(target, a)? as i128)
                        .map_err(|_| bad("absolute relocation width"))?;
                    if at % PAGE + 8 > PAGE
                        || !fixes
                            .entry(at & !(PAGE - 1))
                            .or_default()
                            .insert(at & (PAGE - 1))
                    {
                        return Err(bad(format!("base relocation crossing/duplicate at RVA 0x{at:x}")));
                    }
                    put(payload, loc, &v.to_le_bytes())?
                }
                3 => {
                    let a = i32::from_le_bytes(rng(data, off, 4)?.try_into().unwrap()) as i64;
                    let v = u32::try_from(effective(target, a as i128)?)
                        .map_err(|_| bad("image relative relocation width"))?;
                    put(payload, loc, &v.to_le_bytes())?
                }
                4 => {
                    let a = i32::from_le_bytes(rng(data, off, 4)?.try_into().unwrap()) as i64;
                    let v = i32::try_from(effective(target, a as i128)? as i64 - at as i64 - 4)
                        .map_err(|_| bad("relative relocation width"))?;
                    put(payload, loc, &v.to_le_bytes())?
                }
                _ => unreachable!(),
            }
        }
    }
    let main = main.ok_or_else(|| bad("missing generated main"))?;
    let jump =
        i32::try_from(main as i64 - slots[0].va as i64 - 5).map_err(|_| bad("trampoline range"))?;
    if profile.scalable {
        put(&mut payloads[0], 0, &[0xe9])?;
        put(&mut payloads[0], 1, &jump.to_le_bytes())?;
    } else {
        put(&mut out, slots[0].raw, &[0xe9])?;
        put(&mut out, slots[0].raw + 1, &jump.to_le_bytes())?;
    }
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
        out = repack(&p, &payloads, &table, capacity)?;
    } else {
        put(&mut out, dest.raw, &table)?;
    }
    p32(&mut out, p.opt + 112 + 8 * 5, dest.va)?;
    p32(&mut out, p.opt + 116 + 8 * 5, table.len())?;
    p32(&mut out, p.opt + 64, 0)?;
    let q = Pe::parse(&out)?;
    if q.imports()? != allowed || q.relocs()? != fixes {
        return Err(bad("final PE import/relocation mismatch"));
    }
    for i in [1, 3, 9, 12] {
        let (r, n) = p.dir(i)?;
        if q.dir(i)? != (r, n) || rng(&out, q.off(r, n)?, n)? != rng(template, p.off(r, n)?, n)? {
            return Err(bad("changed runtime import/unwind/TLS/IAT"));
        }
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
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        let b =
            crate::tests::in_memory_build(include_str!("../../../tests/Ed25519Verify.test.wang"));
        let entries = crate::select_tests(&b.program, None).unwrap();
        assert_eq!(entries.len(), 2);
        let mut c =
            crate::AotCompiler::new(&b, false, Some("x86_64-pc-windows-msvc"), entries, false)
                .unwrap();
        c.stock_no_external_ffi = true;
        c.compile().unwrap().0
    }
    #[test]
    fn win_ed_stock_actual_test_object_and_refusals() {
        assert!(
            crate::linker::WIN_ED_STOCK_VALIDATION_ERROR.is_none(),
            "{:?}",
            crate::linker::WIN_ED_STOCK_VALIDATION_ERROR
        );
        let b = fixture();
        assert!(requested(&b).unwrap());
        let image = prepare(&b).unwrap();
        assert_eq!(image, prepare(&b).unwrap());
        assert!(image.ends_with(
            std::str::from_utf8(NOTICES)
                .unwrap()
                .replace("\r\n", "\n")
                .as_bytes()
        ));
        if let Some(path) = std::env::var_os("WANG_WIN_ED_TEST_OUTPUT") {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            file.write_all(&image).unwrap();
        }
        let mut template = TEMPLATE.to_vec();
        template[0] ^= 1;
        assert!(prepare_inner(&template, &b).unwrap_err().contains("digest"));
        let mut forged = b.clone();
        let old = b"wang_crypto_verify_ed25519\0";
        let at = forged.windows(old.len()).position(|s| s == old).unwrap();
        forged[at + old.len() - 2] = b'8';
        assert!(requested(&forged).unwrap_err().contains("unknown official"));
        let mut forged = b.clone();
        let old = b"wang_result_tag\0";
        let at = forged.windows(old.len()).position(|s| s == old).unwrap();
        forged[at + old.len() - 2] = b'x';
        assert!(prepare(&forged)
            .unwrap_err()
            .contains("unsupported runtime symbol"));
        let obj = object::File::parse(b.as_slice()).unwrap();
        let mut fields = None;
        for s in obj.sections() {
            for (off, r) in s.relocations() {
                if let (RelocationFlags::Coff { typ }, RelocationTarget::Symbol(ix)) =
                    (r.flags(), r.target())
                {
                    if typ.0 == 4 && obj.symbol_by_index(ix).unwrap().is_undefined() {
                        fields = Some((s.file_range().unwrap().0 + off) as usize);
                        break;
                    }
                }
            }
            if fields.is_some() {
                break;
            }
        }
        let field = fields.unwrap();
        let mut forged = b.clone();
        forged[field..field + 4].copy_from_slice(&1u32.to_le_bytes());
        assert!(prepare(&forged)
            .unwrap_err()
            .contains("external relocation addend"));
    }
}
