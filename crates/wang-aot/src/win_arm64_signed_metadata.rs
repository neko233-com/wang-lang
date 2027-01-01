//! Signed Windows ARM64 metadata and exact BASE214 structural authority.
//! Historical parser remains distinct; signed SECURE223 has its own exact independent permit.
//! No Windows execution, CFG enforcement or generic LoadConfig acceptance.
use std::collections::{BTreeMap,BTreeSet};

const PAGE:usize=4096;
const TLS_TEMPLATE_MAX:usize=1024*1024;
const RIGHTS:usize=0xe0000000;

fn bad(msg:&str)->String{format!("signed ARM64 metadata: {msg}")}
fn add(a:usize,b:usize)->Result<usize,String>{a.checked_add(b).ok_or_else(||bad("range overflow"))}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Rights{ReadOnly,ReadExecute,ReadWrite}
impl Rights{
    fn mask(self)->usize{match self{Self::ReadOnly=>0x40000000,Self::ReadExecute=>0x60000000,Self::ReadWrite=>0xc0000000}}
}

#[derive(Clone,Copy,Debug)]
pub(super) struct Region<'a>{
    pub name:&'a str,
    pub rva:usize,
    pub virtual_bytes:usize,
    pub raw_offset:usize,
    pub raw_bytes:usize,
    pub characteristics:usize,
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) struct CheckedRange{
    pub section:usize,
    pub rva:usize,
    pub bytes:usize,
    pub raw_offset:Option<usize>,
    pub rights:Rights,
}
impl CheckedRange{
    pub(super) fn file_bytes<'a>(&self,file:&'a [u8])->Result<&'a [u8],String>{
        let off=self.raw_offset.ok_or_else(||bad("not file-backed"))?;
        file.get(off..add(off,self.bytes)?).ok_or_else(||bad("file extent"))
    }
}

// Validate all ownership before projecting any requested range. Raw
// padding still occupies mapped section space; a different virtual section
// must not overlap it or alias the same file bytes.
fn validate_region_ownership(
    regions:&[Region<'_>],image_bytes:usize,file_bytes:usize,
)->Result<(),String>{
    if regions.is_empty()||regions.len()>32{return Err(bad("region count"));}
    for (i,a) in regions.iter().enumerate(){
        let ae=add(a.rva,a.virtual_bytes.max(a.raw_bytes))?;
        let ar=add(a.raw_offset,a.raw_bytes)?;
        if a.virtual_bytes==0||ae>image_bytes||(a.raw_bytes!=0&&ar>file_bytes){
            return Err(bad("section extent"));
        }
        for b in &regions[i+1..]{
            let be=add(b.rva,b.virtual_bytes.max(b.raw_bytes))?;
            let br=add(b.raw_offset,b.raw_bytes)?;
            if a.rva<be&&b.rva<ae{return Err(bad("overlapping virtual ownership"));}
            if a.raw_bytes!=0&&b.raw_bytes!=0&&a.raw_offset<br&&b.raw_offset<ar{
                return Err(bad("overlapping raw ownership"));
            }
        }
    }
    Ok(())
}

fn project(
    regions:&[Region<'_>],image_bytes:usize,file_bytes:usize,rva:usize,bytes:usize,
    rights:Rights,require_file:bool,
)->Result<CheckedRange,String>{
    validate_region_ownership(regions,image_bytes,file_bytes)?;
    if bytes==0{return Err(bad("empty range"));}
    let end=add(rva,bytes)?;
    if end>image_bytes{return Err(bad("image bounds"));}
    let mut found=None;
    for (i,s) in regions.iter().enumerate(){
        let vend=add(s.rva,s.virtual_bytes)?;
        let rend=add(s.rva,s.raw_bytes)?;
        // Select unique virtual ownership before considering rights or raw
        // backing, so an overlapping wrong-role section cannot be hidden.
        if rva<s.rva||end>vend{continue;}
        if found.is_some(){return Err(bad("ambiguous virtual ownership"));}
        let raw_offset=if s.raw_bytes!=0&&end<=rend{
            let at=add(s.raw_offset,rva-s.rva)?;
            if add(at,bytes)?>file_bytes{return Err(bad("raw range"));}
            Some(at)
        }else{None};
        found=Some((i,s,raw_offset));
    }
    let (section,s,raw_offset)=found.ok_or_else(||bad("not in a virtual section"))?;
    if s.name.starts_with(".wang")||s.characteristics&RIGHTS!=rights.mask(){
        return Err(bad("wrong immutable/runtime region rights"));
    }
    if require_file&&raw_offset.is_none(){return Err(bad("not file-backed"));}
    Ok(CheckedRange{section,rva,bytes,raw_offset,rights})
}

pub(super) fn checked_file_range(
    regions:&[Region<'_>],image_bytes:usize,file_bytes:usize,rva:usize,bytes:usize,rights:Rights,
)->Result<CheckedRange,String>{project(regions,image_bytes,file_bytes,rva,bytes,rights,true)}

pub(super) fn checked_tls_index(
    regions:&[Region<'_>],image_bytes:usize,file_bytes:usize,rva:usize,
)->Result<CheckedRange,String>{
    if rva%4!=0{return Err(bad("TLS index alignment"));}
    project(regions,image_bytes,file_bytes,rva,4,Rights::ReadWrite,false)
}

fn rva_from_va(base:u64,image_bytes:usize,va:u64)->Result<usize,String>{
    let delta=va.checked_sub(base).ok_or_else(||bad("VA below image"))?;
    let rva=usize::try_from(delta).map_err(|_|bad("VA width"))?;
    if rva>=image_bytes{return Err(bad("VA outside image"));}
    Ok(rva)
}
pub(super) fn checked_file_va(
    regions:&[Region<'_>],base:u64,image_bytes:usize,file_bytes:usize,va:u64,bytes:usize,rights:Rights,
)->Result<CheckedRange,String>{
    checked_file_range(regions,image_bytes,file_bytes,rva_from_va(base,image_bytes,va)?,bytes,rights)
}

pub(super) fn checked_tls_template(
    regions:&[Region<'_>],base:u64,image_bytes:usize,file_bytes:usize,
    start_va:u64,end_va:u64,reviewed_rights:Rights,
)->Result<CheckedRange,String>{
    let start=rva_from_va(base,image_bytes,start_va)?;
    // The exclusive end is the only accepted one-past VA. It is not
    // independently dereferenced and the entire half-open range must fit
    // one unique virtual AND file-backed region.
    let end=usize::try_from(end_va.checked_sub(base).ok_or_else(||bad("TLS end below image"))?)
        .map_err(|_|bad("TLS end width"))?;
    let bytes=end.checked_sub(start).ok_or_else(||bad("TLS reversed template"))?;
    if end>image_bytes||bytes==0||bytes>TLS_TEMPLATE_MAX{return Err(bad("TLS template bounds"));}
    checked_file_range(regions,image_bytes,file_bytes,start,bytes,reviewed_rights)
}

type Fixups=BTreeMap<usize,BTreeSet<usize>>;
fn fixup_at(fixes:&Fixups,rva:usize)->bool{
    fixes.get(&(rva/PAGE*PAGE)).is_some_and(|rows|rows.contains(&(rva%PAGE)))
}

// Compare the complete intersection, not just whether required pointers
// have a DIR64: an unexpected scalar/padding or partial overlapping fixup
// must fail. Receipts select exact expected fields later; no values here.
pub(super) fn exact_dir64_in_range(
    fixes:&Fixups,range:CheckedRange,expected:&[usize],
)->Result<(),String>{
    if range.bytes==0||expected.len()>range.bytes/8{return Err(bad("relocation expectation bounds"));}
    let end=add(range.rva,range.bytes)?;
    let mut expected_set=BTreeSet::new();
    for &r in expected{
        if r%8!=0||r<range.rva||add(r,8)?>end||!expected_set.insert(r){
            return Err(bad("invalid expected DIR64 field"));
        }
    }
    // A fixup can start just before the range and still overlap its first
    // bytes. Visit only relevant pages; no flattening a potentially large
    // final user relocation map into a second allocation.
    let first_page=range.rva.saturating_sub(7)/PAGE*PAGE;
    let last_page=(end-1)/PAGE*PAGE;
    let mut observed=BTreeSet::new();
    for (&page,offsets) in fixes.range(first_page..=last_page){
        if page%PAGE!=0{return Err(bad("invalid DIR64 page"));}
        for &off in offsets{
            if off>PAGE-8{return Err(bad("DIR64 crosses page"));}
            let r=add(page,off)?;
            if r<end&&add(r,8)?>range.rva{
                if !expected_set.contains(&r)||!observed.insert(r){
                    return Err(bad("unexpected/overlapping metadata DIR64"));
                }
            }
        }
    }
    if observed!=expected_set{return Err(bad("missing exact metadata DIR64"));}
    Ok(())
}

// Final emission must keep every original runtime relocation. Additional
// rows may target only the three generated user payload regions (not the
// relocation table itself). This does not impose the R9 compact diagnostic
// 1024-row observation cap on a large final user program.
pub(super) fn preserved_runtime_dir64(
    original:&Fixups,final_fixes:&Fixups,user_regions:&[(usize,usize);3],
)->Result<(),String>{
    let mut ranges=[(0usize,0usize);3];
    for (i,&(start,bytes)) in user_regions.iter().enumerate(){
        ranges[i]=(start,add(start,bytes)?);
    }
    for (i,&(a,z)) in ranges.iter().enumerate(){
        if a<z&&ranges[i+1..].iter().any(|&(b,e)|b<e&&a<e&&b<z){
            return Err(bad("overlapping generated payload ranges"));
        }
    }
    for (&page,rows) in original{
        if page%PAGE!=0{return Err(bad("invalid original DIR64 page"));}
        for &off in rows{
            if off>PAGE-8{return Err(bad("invalid original DIR64 offset"));}
            let r=add(page,off)?;let end=add(r,8)?;
            if ranges.iter().any(|&(a,z)|a<z&&r<z&&a<end)||!fixup_at(final_fixes,r){
                return Err(bad("lost or generated-overlapping original runtime DIR64"));
            }
        }
    }
    for (&page,rows) in final_fixes{
        if page%PAGE!=0{return Err(bad("invalid final DIR64 page"));}
        for &off in rows{
            if off>PAGE-8{return Err(bad("final DIR64 crosses page"));}
            let r=add(page,off)?;
            if fixup_at(original,r){continue;}
            let end=add(r,8)?;
            if r%8!=0||ranges.iter().filter(|(a,z)|*a<=r&&end<=*z).count()!=1{
                return Err(bad("new DIR64 outside generated payload"));
            }
        }
    }
    Ok(())
}

// The following field policy is derived ONLY from observed R9 base214.
// It is not a sealed provider permit: actual root attribution/reproducible
// producer receipt and separate secure evidence remain mandatory.
const TLS_BYTES:usize=40;
const LOAD_CONFIG_BYTES:usize=312;
const TLS_ALIGNMENT_8:u32=0x00400000;
const OBSERVED_GUARD_FLAGS:u32=0x00000100;
const OBSERVED_DLL_FLAGS:usize=0x8160;

#[derive(Clone,Copy,Debug)]
pub(super) struct ReviewedBaseMetadata<'a>{
    pub image_base:u64,pub image_bytes:usize,
    pub tls_rva:usize,pub load_rva:usize,
    pub template_rva:usize,pub index_rva:usize,pub callback_anchor_rva:usize,pub callback_rva:usize,
    pub guard_storage_rva:usize,pub guard_target_rva:usize,
    pub tls_sha256:&'a str,pub load_sha256:&'a str,pub template_sha256:&'a str,
    pub original_reloc_sha256:&'a str,pub original_dir64:&'a [usize],
}
fn hash_is(b:&[u8],expected:&str)->bool{
    use sha2::{Digest,Sha256};
    format!("{:x}",Sha256::digest(b))==expected
}
fn u32_at(b:&[u8],at:usize)->Result<u32,String>{
    let x=b.get(at..add(at,4)?).ok_or_else(||bad("u32 field extent"))?;
    Ok(u32::from_le_bytes(x.try_into().map_err(|_|bad("u32 field width"))?))
}
fn u64_at(b:&[u8],at:usize)->Result<u64,String>{
    let x=b.get(at..add(at,8)?).ok_or_else(||bad("u64 field extent"))?;
    Ok(u64::from_le_bytes(x.try_into().map_err(|_|bad("u64 field width"))?))
}
fn exact_va(base:u64,rva:usize)->Result<u64,String>{
    base.checked_add(u64::try_from(rva).map_err(|_|bad("RVA width"))?)
        .ok_or_else(||bad("absolute VA overflow"))
}
fn pairwise_disjoint(ranges:&[CheckedRange])->Result<(),String>{
    for (i,a) in ranges.iter().enumerate(){
        let end=add(a.rva,a.bytes)?;
        for b in &ranges[i+1..]{
            if a.rva<add(b.rva,b.bytes)?&&b.rva<end{return Err(bad("overlapping security ranges"));}
        }
    }
    Ok(())
}

// Same exact base data validation on template and emitted PE. Raw offsets
// can change under compaction; all logical RVAs, roles and bytes must match.
// Current stock repack clones the header and only changes slot lengths/raw
// offsets, SizeOfCode and SizeOfInitializedData; it never changes SizeOfImage.
// Keep the reviewed exact compact template SizeOfImage for final emission.
// A differently sized future template requires its own reviewed receipt.
// No general CFG/TLS table acceptance, and no secure layout assumed.
pub(super) fn validate_observed_base_metadata(
    file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
    tls_dir:(usize,usize),load_dir:(usize,usize),fixes:&Fixups,layout:&ReviewedBaseMetadata<'_>,
)->Result<(),String>{
    if base!=layout.image_base||image_bytes!=layout.image_bytes||dll_flags!=OBSERVED_DLL_FLAGS||
        tls_dir!=(layout.tls_rva,TLS_BYTES)||load_dir!=(layout.load_rva,LOAD_CONFIG_BYTES)||
        tls_dir.0%8!=0||load_dir.0%8!=0{
        return Err(bad("exact observed base security header/directory"));
    }
    let tls=checked_file_range(regions,image_bytes,file.len(),tls_dir.0,TLS_BYTES,Rights::ReadOnly)?;
    let load=checked_file_range(regions,image_bytes,file.len(),load_dir.0,LOAD_CONFIG_BYTES,Rights::ReadOnly)?;
    if regions[tls.section].name!=".rdata"||regions[load.section].name!=".rdata"{
        return Err(bad("exact observed security directory section"));
    }
    let tb=tls.file_bytes(file)?;let lb=load.file_bytes(file)?;
    if !hash_is(tb,layout.tls_sha256)||!hash_is(lb,layout.load_sha256){
        return Err(bad("observed directory byte hash"));
    }
    let start=u64_at(tb,0)?;let end=u64_at(tb,8)?;let index=u64_at(tb,16)?;let callbacks=u64_at(tb,24)?;
    if start!=exact_va(base,layout.template_rva)?||end!=exact_va(base,add(layout.template_rva,8)?)?||
        index!=exact_va(base,layout.index_rva)?||callbacks!=exact_va(base,layout.callback_rva)?||
        u32_at(tb,32)?!=0||u32_at(tb,36)?!=TLS_ALIGNMENT_8||
        layout.template_rva%8!=0||layout.callback_rva%8!=0{
        return Err(bad("exact observed TLS fields/alignment"));
    }
    // Actual R9 signed CRT .tls template is exactly eight raw zero bytes
    // in RW non-executable storage, not a fabricated TLS stub.
    let template=checked_tls_template(regions,base,image_bytes,file.len(),start,end,Rights::ReadWrite)?;
    let ix=checked_tls_index(regions,image_bytes,file.len(),layout.index_rva)?;
    let cb=checked_file_va(regions,base,image_bytes,file.len(),callbacks,8,Rights::ReadOnly)?;
    if regions[template.section].name!=".tls"||regions[ix.section].name!=".data"||
        regions[cb.section].name!=".rdata"||template.bytes!=8||!hash_is(template.file_bytes(file)?,layout.template_sha256)||
        template.file_bytes(file)?.iter().any(|b|*b!=0)||u32_at(ix.file_bytes(file)?,0)?!=u32::MAX||
        u64_at(cb.file_bytes(file)?,0)?!=0{
        return Err(bad("exact observed TLS template/index/empty callback"));
    }
    // The actual 312-byte LoadConfig has only Size, GuardCFCheckFunctionPointer
    // and GuardFlags nonzero; all other bytes (including tables/counts) zero.
    // GuardFlags 0x100 is preserved metadata, NOT enabled CFG enforcement.
    let guard=u64_at(lb,112)?;
    if u32_at(lb,0)?!=312||guard!=exact_va(base,layout.guard_storage_rva)?||
        u32_at(lb,144)?!=OBSERVED_GUARD_FLAGS||
        lb.iter().enumerate().any(|(i,b)|!(i<4||(112..120).contains(&i)||(144..148).contains(&i))&&*b!=0)||
        layout.guard_storage_rva%8!=0||layout.guard_target_rva%4!=0{
        return Err(bad("exact observed LoadConfig fields"));
    }
    let storage=checked_file_va(regions,base,image_bytes,file.len(),guard,8,Rights::ReadOnly)?;
    let target_va=u64_at(storage.file_bytes(file)?,0)?;
    if target_va!=exact_va(base,layout.guard_target_rva)?{return Err(bad("exact observed guard storage target"));}
    let target=checked_file_va(regions,base,image_bytes,file.len(),target_va,4,Rights::ReadExecute)?;
    if regions[storage.section].name!=".rdata"||regions[target.section].name!=".text"{
        return Err(bad("exact observed guard section ownership"));
    }
    pairwise_disjoint(&[tls,load,template,ix,cb,storage,target])?;
    exact_dir64_in_range(fixes,tls,&[tls.rva,add(tls.rva,8)?,add(tls.rva,16)?,add(tls.rva,24)?])?;
    exact_dir64_in_range(fixes,load,&[add(load.rva,112)?])?;
    exact_dir64_in_range(fixes,storage,&[storage.rva])?;
    for r in [template,ix,cb,target]{exact_dir64_in_range(fixes,r,&[])?;}
    Ok(())
}

// R6.1 and materialization custody now prove the exact __xl_a raw
// sentinel; callers must supply its reviewed hash, never infer it from
// source or the adjacent callback zero.
pub(super) fn validate_future_observed_callback_anchor(
    file:&[u8],regions:&[Region<'_>],image_bytes:usize,fixes:&Fixups,
    layout:&ReviewedBaseMetadata<'_>,actual_anchor_sha256:&str,
)->Result<(),String>{
    if layout.callback_anchor_rva%8!=0||
        add(layout.callback_anchor_rva,8)?!=layout.callback_rva{
        return Err(bad("exact callback anchor adjacency"));
    }
    let anchor=checked_file_range(regions,image_bytes,file.len(),layout.callback_anchor_rva,8,Rights::ReadOnly)?;
    if regions[anchor.section].name!=".rdata"||!hash_is(anchor.file_bytes(file)?,actual_anchor_sha256){
        return Err(bad("callback anchor actual bytes/section"));
    }
    exact_dir64_in_range(fixes,anchor,&[])
}

// Compact template validates original raw relocation directory hash and
// exact sorted target set. Final emission instead preserves all original
// rows plus checked user rows, because directory 5 is rebuilt.
pub(super) fn validate_observed_original_dir64(
    fixes:&Fixups,raw_reloc_directory:&[u8],layout:&ReviewedBaseMetadata<'_>,
)->Result<(),String>{
    if !hash_is(raw_reloc_directory,layout.original_reloc_sha256)||
        layout.original_dir64.is_empty()||layout.original_dir64.len()>1024{
        return Err(bad("exact observed original relocation identity"));
    }
    let mut expected=layout.original_dir64.iter().copied();
    let mut previous_end=0usize;
    for (&page,rows) in fixes{
        if page%PAGE!=0{return Err(bad("original relocation page"));}
        for &off in rows{
            let r=add(page,off)?;
            if off>PAGE-8||r%8!=0||r<previous_end||expected.next()!=Some(r){
                return Err(bad("original exact nonoverlapping DIR64 inventory"));
            }
            previous_end=add(r,8)?;
        }
    }
    if expected.next().is_some(){return Err(bad("missing original exact DIR64 inventory"));}
    Ok(())
}

// Compare every non-slot raw section, not only direct directory bytes.
// Generated section raw/virtual lengths may change under existing slot
// policy; only these exact four names are exempt from payload equality.
pub(super) fn preserve_non_slot_sections(
    before:&[Region<'_>],after:&[Region<'_>],input:&[u8],output:&[u8],
)->Result<(),String>{
    if before.len()!=after.len(){return Err(bad("section custody count"));}
    // Exact image extent is checked separately on both parsed images.
    validate_region_ownership(before,usize::MAX,input.len())?;
    validate_region_ownership(after,usize::MAX,output.len())?;
    for (a,b) in before.iter().zip(after){
        if a.name!=b.name||a.rva!=b.rva||a.characteristics!=b.characteristics{
            return Err(bad("runtime section identity/rights"));
        }
        if matches!(a.name,".wangrx"|".wangro"|".wangrw"|".wangrel"){continue;}
        if a.virtual_bytes!=b.virtual_bytes||a.raw_bytes!=b.raw_bytes{
            return Err(bad("runtime section extent changed"));
        }
        if a.raw_bytes!=0{
            let x=input.get(a.raw_offset..add(a.raw_offset,a.raw_bytes)?).ok_or_else(||bad("old section raw extent"))?;
            let y=output.get(b.raw_offset..add(b.raw_offset,b.raw_bytes)?).ok_or_else(||bad("new section raw extent"))?;
            if x!=y{return Err(bad("runtime section raw bytes changed"));}
        }
    }
    Ok(())
}

// Actual R6.1 repeated and R2 materialized compact BASE214 has sealed
// technical provenance. SECURE223 uses separate independently observed metadata.
const SIGNED_BASE214_DIR64:[usize;254]=[
    221856,221864,221872,221880,221888,221896,221904,224264,224272,224280,224288,224296,
    224304,224312,224320,224328,224336,224344,224352,224360,224368,224376,224384,224392,
    224400,224408,224416,224424,224432,231192,231392,231448,231456,231464,231472,245832,
    245848,245856,245864,245872,397328,397336,397344,397352,397360,397368,397376,397384,
    397392,397400,397408,397416,397424,397432,397440,397448,397456,397464,397472,397480,
    397488,397496,397504,397512,397520,397528,397536,397544,397552,397560,397568,397576,
    397584,397592,397600,397608,397616,397624,397632,397640,397648,397656,397664,397672,
    397680,397688,397696,397704,397712,397720,397728,397736,397744,397752,397760,397768,
    397776,397784,397792,397800,397808,397816,397824,397832,397840,397848,397856,397864,
    397872,397880,397888,397896,397904,397912,397920,397928,397936,397944,397952,397960,
    397968,397976,397984,397992,398000,398008,398016,398024,398032,398040,398048,398056,
    398064,398072,398080,398088,398096,398104,398112,398120,398128,398136,398144,398152,
    398160,398168,398176,398184,398192,398200,398208,398216,398224,398232,398240,398248,
    398256,398264,398272,398280,398288,398296,398304,398312,398320,398328,398336,398344,
    398352,398360,398368,398376,398384,398392,398400,398408,398416,398424,398432,398440,
    398448,398456,398464,398472,398480,398488,398496,398504,398512,398520,398528,398536,
    398544,398552,398560,398568,398576,398584,398592,398600,398608,398616,398624,398632,
    398640,398648,398656,398664,398672,398680,398688,398696,398704,398712,398720,398728,
    398736,398744,398752,398760,398768,398776,398784,398792,398800,398808,398816,398824,
    398832,398840,398848,398856,398864,398872,398880,398888,398896,398904,398912,398920,
    398928,398936,398944,398952,398960,398968,398976,398984,398992,399000,399008,399016,
    399024,399032,
];
const SIGNED_BASE214:ReviewedBaseMetadata<'static>=ReviewedBaseMetadata{
    image_base:5368709120,image_bytes:17182720,tls_rva:231448,load_rva:231080,
    template_rva:393216,index_rva:245840,callback_anchor_rva:231432,callback_rva:231440,
    guard_storage_rva:231392,guard_target_rva:213788,
    tls_sha256:"53dd1ed65274e1409486db76e3de059269beb103afb3ac5afc80971614182b28",
    load_sha256:"5feb6f4dc22cf06f7528e634dbf61707244d343c121e1c77d6ee5b1077fad239",
    template_sha256:"af5570f5a1810b7af78caf4bc70a660f0df51e42baf91d4de5b2328de0e83dfc",
    original_reloc_sha256:"e1e7ffc7fe81e30f7022dd96cf7a0850d7c92060f11d02c68b31719c236dbde0",
    original_dir64:&SIGNED_BASE214_DIR64,
};

const SIGNED_BASE214_COMPACT_SHA:&str="0bce8cc78119a35052af4f23be7917e581b2fa96e2b4ef8e3ad4a59b8ca7fab6";
const SIGNED_BASE214_NOTICE_SHA:&str="dd0b54fb23dd74be83d47f0505ae1d1969eb8fa73ae3c43baa4f63762eeeb33e";
const SIGNED_BASE214_IMPORT_SHA:&str="fd2984ecfcc64e8345012a4057174617f08c4fd95bb0f86c765071df0be14218";
const SIGNED_BASE214_EXPORT_SHA:&str="a100dc7a71ea975aa3d226e931f9a006a73ab4b348dc08a83f0059c0277ef8e7";
const BASE_DIRS:[(usize,usize);6]=[(231536,240),(389120,2704),(17178624,544),(231448,40),(231080,312),(233056,1280)];
#[derive(Clone,Copy,Debug)]
pub(super) struct ReviewedSignedBasePermit { _sealed: () }
impl ReviewedSignedBasePermit {
    // Construction requires the exact compiled/producer-bound bytes;
    // production caller first checks dedicated build_support validator.
    pub(super) fn from_exact_embedded(template:&[u8],exports:&str,imports:&str,notice:&[u8])->Result<Self,String>{
        if template.len()!=262144||!hash_is(template,SIGNED_BASE214_COMPACT_SHA)||
           exports.lines().count()!=214||!hash_is(exports.as_bytes(),SIGNED_BASE214_EXPORT_SHA)||
           imports.lines().count()!=149||!hash_is(imports.as_bytes(),SIGNED_BASE214_IMPORT_SHA)||
           notice.len()!=96389||!hash_is(notice,SIGNED_BASE214_NOTICE_SHA){
            return Err(bad("unreviewed signed BASE214 embedded cohort"));
        }
        Ok(Self{_sealed:()})
    }
    pub(super) fn validate_template(self,file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
        dirs:[(usize,usize);6],fixes:&Fixups,reloc_bytes:&[u8])->Result<(),String>{
        if file.len()!=262144||!hash_is(file,SIGNED_BASE214_COMPACT_SHA)||dirs!=BASE_DIRS{return Err(bad("exact signed BASE214 template identity"));}
        let expected=[
        (".text",4096,211808,1024,211968,0x60000020),
        (".rdata",217088,25240,212992,25600,0x40000040),
        (".data",245760,139624,238592,512,0xc0000040),
        (".pdata",389120,2704,239104,3072,0x40000040),
        (".tls",393216,16,242176,512,0xc0000040),
        (".wangmap",397312,1728,242688,2048,0x40000040),
        (".wangrel",401408,4194304,244736,4096,0x40000040),
        (".wangro",4595712,4194304,248832,4096,0x40000040),
        (".wangrw",8790016,4194304,252928,4096,0xc0000040),
        (".wangrx",12984320,4194304,257024,4096,0x60000020),
        (".reloc",17178624,544,261120,1024,0x42000040),
        ];
        if regions.len()!=expected.len()||regions.iter().zip(expected).any(|(r,x)|
            (r.name,r.rva,r.virtual_bytes,r.raw_offset,r.raw_bytes,r.characteristics)!=x){
            return Err(bad("signed BASE214 compact layout"));
        }
        self.validate_security(file,regions,base,image_bytes,dll_flags,dirs,fixes)?;
        for (i,name) in [(1,".pdata"),(2,".reloc")] {
            let (r,n)=dirs[i];let x=checked_file_range(regions,image_bytes,file.len(),r,n,Rights::ReadOnly)?;
            if regions[x.section].name!=name{return Err(bad("signed original exception/relocation ownership"));}
            exact_dir64_in_range(fixes,x,&[])?;
        }
        validate_observed_original_dir64(fixes,reloc_bytes,&SIGNED_BASE214)
    }
    fn validate_security(self,file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
        dirs:[(usize,usize);6],fixes:&Fixups)->Result<(),String>{
        validate_observed_base_metadata(file,regions,base,image_bytes,dll_flags,dirs[3],dirs[4],fixes,&SIGNED_BASE214)?;
        validate_future_observed_callback_anchor(file,regions,image_bytes,fixes,&SIGNED_BASE214,SIGNED_BASE214.template_sha256)?;
        // Twelve immutable ranges: six directory/metadata intervals,
        // plus template/index/anchor/terminator/guard storage/target.
        // Final exception and relocation directories point into generated
        // slots; their extent/rights are guarded by the existing PE writer.
        let extras=[(SIGNED_BASE214.template_rva,8),(SIGNED_BASE214.index_rva,4),(SIGNED_BASE214.callback_anchor_rva,8),
            (SIGNED_BASE214.callback_rva,8),(SIGNED_BASE214.guard_storage_rva,8),(SIGNED_BASE214.guard_target_rva,4)];
        for i in [0,3,4,5] {if dirs[i]!=BASE_DIRS[i]{return Err(bad("signed immutable directory range"));}}
        let mut ranges=[(0usize,0usize);12];
        for (i,&(r,n)) in dirs.iter().chain(extras.iter()).enumerate(){
            if n==0||add(r,n)?>image_bytes{return Err(bad("signed directory/metadata range bounds"));}
            ranges[i]=(r,add(r,n)?);
        }
        for (i,&(a,z)) in ranges.iter().enumerate(){
            if ranges[i+1..].iter().any(|&(b,e)|a<e&&b<z){return Err(bad("signed directory/metadata overlap"));}
        }
        for (i,rights) in [(0,Rights::ReadOnly),(5,Rights::ReadOnly)]{
            let (r,n)=dirs[i];let x=checked_file_range(regions,image_bytes,file.len(),r,n,rights)?;
            if regions[x.section].name!=".rdata"{return Err(bad("signed import/IAT section"));}
            exact_dir64_in_range(fixes,x,&[])?;
        }
        Ok(())
    }
    pub(super) fn validate_final(self,template:&[u8],before:&[Region<'_>],file:&[u8],after:&[Region<'_>],
        base:u64,image_bytes:usize,dll_flags:usize,dirs:[(usize,usize);6],original:&Fixups,fixes:&Fixups,
        user_regions:&[(usize,usize);3])->Result<(),String>{
        self.validate_security(file,after,base,image_bytes,dll_flags,dirs,fixes)?;
        preserve_non_slot_sections(before,after,template,file)?;
        for (i,name) in [(1,".wangro"),(2,".wangrel")] {
            let (r,n)=dirs[i];
            let end=add(r,n)?;
            let (section,s)=after.iter().enumerate().find(|(_,s)|s.name==name).ok_or_else(||bad("signed generated directory slot"))?;
            if s.characteristics&RIGHTS!=Rights::ReadOnly.mask()||r<s.rva||
               end>add(s.rva,s.virtual_bytes)?||end>add(s.rva,s.raw_bytes)?{return Err(bad("signed generated directory bounds"));}
            let raw_offset=add(s.raw_offset,r-s.rva)?;
            let range=CheckedRange{section,rva:r,bytes:n,raw_offset:Some(raw_offset),rights:Rights::ReadOnly};
            range.file_bytes(file)?;
            exact_dir64_in_range(fixes,range,&[])?;
        }
        preserved_runtime_dir64(original,fixes,user_regions)
    }
}
// Exact R6 observed SECURE223 shape; no permit until separate compact custody.
// No general EH unaligned admission: this one field is the actual signed
// Ring FDE initial_location proven from selected original AA64 ADDR64.
const SECURE_DIRS:[(usize,usize);6]=[(2971096,380),(3215360,32928),(20045824,19528),(2970992,40),(2970616,312),(2973296,1816)];
const SECURE_IMAGE_BASE:u64=5368709120;
const SECURE_IMAGE_BYTES:usize=20066304;
const SECURE_EH_RVA:usize=3252224;
const SECURE_EH_UNALIGNED:usize=3252252;
const SECURE_EH_FIELDS:[usize;3]=[3252252,3252280,3252368];
const SECURE_EH_TARGETS:[usize;3]=[1804096,1804416,1808896];
const SECURE_COMPACT_SHA:&str="7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a";
const SECURE_ORIGINAL_RELOC_SHA:&str="5ef1d52d23297c34bcf4f99d30dfd36bc2676b87f7af1b70ea258eb08c5e8591";
const SECURE_NOTICE_SHA:&str="d6b8e65cb4292ceb8d7c1e94553ea1295e9c7b48d33b2bfa905bf12c3fb7c665";

fn validate_observed_secure_eh(file:&[u8],regions:&[Region<'_>],fixes:&Fixups)->Result<(),String>{
    let range=checked_file_range(regions,SECURE_IMAGE_BYTES,file.len(),SECURE_EH_RVA,224,Rights::ReadOnly)?;
    let bytes=range.file_bytes(file)?;
    if regions[range.section].name!=".eh_fram"||
       !hash_is(bytes,"ae53698cf0f86263679485e2d5f871c60d840c39268f137230d5906fc62a4046")||
       !hash_is(&bytes[0..20],"223078dc2fea3ea3996e95b355812abbb9459e3082be6b01a11c7a27b398de44")||
       !hash_is(&bytes[20..48],"95415be1e5ac97ea2146ecae3616580d1392d178f7727380583c3534e1eb06ea")||
       !hash_is(&bytes[48..136],"df1bef6b0663c6088a0208e4c788244d96dcec5d730364bcf6b9bb717e00835f")||
       !hash_is(&bytes[136..224],"6d159fdc093b086653317f64e17b32e3037dd0493919515989ca0fa8f2780d2e"){
        return Err(bad("exact signed SECURE223 EH CIE/FDE bytes"));
    }
    // Whole observed CIE/FDE section and each record are immutable above.
    // Three exact original address fields; only the first is 4-byte aligned.
    let mut observed=Vec::new();
    for (&page,rows) in fixes.range((range.rva-7)/PAGE*PAGE..=(add(range.rva,range.bytes)?-1)/PAGE*PAGE){
        if page%PAGE!=0{return Err(bad("secure EH relocation page"));}
        for &off in rows{
            let r=add(page,off)?;
            if off>PAGE-8{return Err(bad("secure EH relocation page crossing"));}
            if r<add(range.rva,range.bytes)?&&range.rva<add(r,8)?{observed.push(r);}
        }
    }
    if observed.as_slice()!=SECURE_EH_FIELDS.as_slice(){return Err(bad("exact signed SECURE223 EH relocation fields"));}
    for (i,(&r,&target)) in SECURE_EH_FIELDS.iter().zip(SECURE_EH_TARGETS.iter()).enumerate(){
        let field=r-SECURE_EH_RVA;
        if u64_at(bytes,field)?!=exact_va(SECURE_IMAGE_BASE,target)?{return Err(bad("secure EH absolute target"));}
        let span=[304,4468,5136][i];
        if u64_at(bytes,field+8)?!=span as u64{return Err(bad("secure EH FDE range"));}
        let code=checked_file_range(regions,SECURE_IMAGE_BYTES,file.len(),target,span,Rights::ReadExecute)?;
        if regions[code.section].name!=".text"{return Err(bad("secure EH signed RX span"));}
    }
    Ok(())
}
fn validate_observed_secure_original(file:&[u8],regions:&[Region<'_>],fixes:&Fixups,reloc_bytes:&[u8])->Result<(),String>{
    if reloc_bytes.len()!=19528||!hash_is(reloc_bytes,SECURE_ORIGINAL_RELOC_SHA){
        return Err(bad("exact signed SECURE223 original relocation directory"));
    }
    // Bind the parsed relocation map to the exact raw directory, even if
    // a private caller supplies a mismatched map. No alternate representation.
    let mut at=0usize;let mut raw_count=0usize;let mut last_page=None;
    while at<reloc_bytes.len(){
        let page=u32_at(reloc_bytes,at)? as usize;
        let bytes=u32_at(reloc_bytes,add(at,4)?)? as usize;
        let end=add(at,bytes)?;
        if page%PAGE!=0||last_page.is_some_and(|v|v>=page)||bytes<8||bytes%4!=0||end>reloc_bytes.len(){
            return Err(bad("signed SECURE223 raw DIR64 block"));
        }
        let mut prev=None;
        for q in (at+8..end).step_by(2){
            let v=u16::from_le_bytes(reloc_bytes[q..q+2].try_into().map_err(|_|bad("secure DIR64 width"))?) as usize;
            if v==0{if q+2!=end{return Err(bad("secure DIR64 nonterminal padding"));}continue;}
            let off=v&4095;
            if v>>12!=10||off>PAGE-8||prev.is_some_and(|v|v>=off)||
               !fixes.get(&page).is_some_and(|rows|rows.contains(&off)){
                return Err(bad("secure raw/parsed DIR64 parity"));
            }
            raw_count+=1;prev=Some(off);
        }
        last_page=Some(page);at=end;
    }
    if raw_count!=9251{return Err(bad("exact secure raw relocation census"));}
    validate_region_ownership(regions,SECURE_IMAGE_BYTES,file.len())?;
    let mut count=0usize;let mut previous_end=0usize;let mut exceptional=0usize;
    for (&page,rows) in fixes{
        if page%PAGE!=0{return Err(bad("secure original relocation page"));}
        for &off in rows{
            let r=add(page,off)?;let end=add(r,8)?;
            if off>PAGE-8||r<previous_end||end>SECURE_IMAGE_BYTES{
                return Err(bad("secure original relocation bounds/overlap"));
            }
            if r%8!=0{
                if r!=SECURE_EH_UNALIGNED{return Err(bad("unreviewed unaligned original SECURE223 relocation"));}
                exceptional+=1;
            }
            let mut owners=regions.iter().filter(|s|r>=s.rva&&
                s.virtual_bytes>=8&&s.raw_bytes>=8&&
                r-s.rva<=s.virtual_bytes-8&&r-s.rva<=s.raw_bytes-8);
            let owner=owners.next().ok_or_else(||bad("secure original relocation backing"))?;
            if owners.next().is_some()||matches!(owner.name,".wangrx"|".wangro"|".wangrw"|".wangrel"|".reloc"){
                return Err(bad("secure original relocation section ownership"));
            }
            let raw=add(owner.raw_offset,r-owner.rva)?;
            if add(raw,8)?>file.len(){return Err(bad("secure original relocation file extent"));}
            previous_end=end;count+=1;
        }
    }
    if count!=9251||exceptional!=1{return Err(bad("exact SECURE223 original relocation census"));}
    validate_observed_secure_eh(file,regions,fixes)
}

fn validate_observed_secure_security(file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
    dirs:[(usize,usize);6],fixes:&Fixups)->Result<(),String>{
    if base!=SECURE_IMAGE_BASE||image_bytes!=SECURE_IMAGE_BYTES||dll_flags!=0x8160{
        return Err(bad("exact signed SECURE223 image header"));
    }
    for i in [0,3,4,5] {if dirs[i]!=SECURE_DIRS[i]{return Err(bad("signed SECURE223 immutable directory range"));}}
    let tls=checked_file_range(regions,image_bytes,file.len(),2970992,40,Rights::ReadOnly)?;
    let load=checked_file_range(regions,image_bytes,file.len(),2970616,312,Rights::ReadOnly)?;
    let template=checked_file_range(regions,image_bytes,file.len(),3260416,280,Rights::ReadWrite)?;
    let index=checked_file_range(regions,image_bytes,file.len(),3055928,4,Rights::ReadWrite)?;
    let anchor=checked_file_range(regions,image_bytes,file.len(),2970968,8,Rights::ReadOnly)?;
    let callbacks=checked_file_range(regions,image_bytes,file.len(),2970976,16,Rights::ReadOnly)?;
    let callback_code=checked_file_range(regions,image_bytes,file.len(),658188,4,Rights::ReadExecute)?;
    let guard=checked_file_range(regions,image_bytes,file.len(),2970928,8,Rights::ReadOnly)?;
    let guard_code=checked_file_range(regions,image_bytes,file.len(),313992,4,Rights::ReadExecute)?;
    let imports=checked_file_range(regions,image_bytes,file.len(),2971096,380,Rights::ReadOnly)?;
    let iat=checked_file_range(regions,image_bytes,file.len(),2973296,1816,Rights::ReadOnly)?;
    for (r,name) in [(tls,".rdata"),(load,".rdata"),(template,".tls"),(index,".data"),(anchor,".rdata"),
        (callbacks,".rdata"),(callback_code,".text"),(guard,".rdata"),(guard_code,".text"),(imports,".rdata"),(iat,".rdata")]{
        if regions[r.section].name!=name{return Err(bad("exact signed SECURE223 metadata section role"));}
    }
    pairwise_disjoint(&[tls,load,template,index,anchor,callbacks,callback_code,guard,guard_code,imports,iat])?;
    let tb=tls.file_bytes(file)?;let lb=load.file_bytes(file)?;
    if !hash_is(tb,"323a2a63fa8a20c9caa0cfec35148f09335a508fc201f7749e5ec526dbce2c0a")||
       !hash_is(lb,"fff688036997e4972ce403e23f50b62558d979fe520c8d203fadbbaadf99b549")||
       !hash_is(template.file_bytes(file)?,"4583ce6ea3c77ca014dff485611e28a365f7234bffc44829ee638d90c68d7821")||
       !hash_is(anchor.file_bytes(file)?,"af5570f5a1810b7af78caf4bc70a660f0df51e42baf91d4de5b2328de0e83dfc")||
       !hash_is(imports.file_bytes(file)?,"64e0b5a8cc8bc939835e4d7b429372afc5b364e4f3adffbb81e309558592e31e")||
       !hash_is(iat.file_bytes(file)?,"67d12e80ffcb9db071b8b43b58674fbdb188f9ca640726df3ad7dd3ac4aa2fcc"){
        return Err(bad("signed SECURE223 observed metadata bytes"));
    }
    if u64_at(tb,0)?!=exact_va(base,3260416)?||u64_at(tb,8)?!=exact_va(base,3260696)?||
       u64_at(tb,16)?!=exact_va(base,3055928)?||u64_at(tb,24)?!=exact_va(base,2970976)?||
       u32_at(tb,32)?!=0||u32_at(tb,36)?!=0x00400000||u32_at(index.file_bytes(file)?,0)?!=u32::MAX||
       u64_at(callbacks.file_bytes(file)?,0)?!=exact_va(base,658188)?||u64_at(callbacks.file_bytes(file)?,8)?!=0{
        return Err(bad("exact SECURE223 TLS template/index/one callback"));
    }
    if u32_at(lb,0)?!=312||u64_at(lb,112)?!=exact_va(base,2970928)?||u32_at(lb,144)?!=0x100||
       lb.iter().enumerate().any(|(i,b)|!(i<4||(112..120).contains(&i)||(144..148).contains(&i))&&*b!=0)||
       u64_at(guard.file_bytes(file)?,0)?!=exact_va(base,313992)?{
        return Err(bad("exact SECURE223 LoadConfig without CFG enforcement"));
    }
    exact_dir64_in_range(fixes,tls,&[2970992,2971000,2971008,2971016])?;
    exact_dir64_in_range(fixes,load,&[2970728])?;
    exact_dir64_in_range(fixes,guard,&[2970928])?;
    exact_dir64_in_range(fixes,callbacks,&[2970976])?;
    for r in [template,index,anchor,guard_code,imports,iat]{exact_dir64_in_range(fixes,r,&[])?;}
    // The original callback code remains byte-identical and RX. Its first four
    // bytes are not assumed relocation-free beyond the observed original map.
    // Generated exception and relocation dirs are disjoint from all metadata.
    let mut ranges=Vec::new();
    for (r,n) in dirs.into_iter().chain([(3260416,280),(3055928,4),(2970968,8),(2970976,16),(658188,4),(2970928,8),(313992,4),(SECURE_EH_RVA,224)]){
        if n==0||add(r,n)?>image_bytes{return Err(bad("secure directory/metadata extent"));}
        ranges.push((r,add(r,n)?));
    }
    for (i,&(a,z)) in ranges.iter().enumerate(){
        if ranges[i+1..].iter().any(|&(b,e)|a<e&&b<z){return Err(bad("secure directory/metadata overlap"));}
    }
    validate_observed_secure_eh(file,regions,fixes)
}

fn validate_observed_secure_template(file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
    dirs:[(usize,usize);6],fixes:&Fixups,reloc_bytes:&[u8])->Result<(),String>{
    if file.len()!=3140096||!hash_is(file,SECURE_COMPACT_SHA)||dirs!=SECURE_DIRS{
        return Err(bad("exact observed SECURE223 compact input"));
    }
    let expected=[
        (".text",4096,2332388,1024,2332672,0x60000020),
        (".rdata",2338816,715552,2333696,715776,0x40000040),
        (".data",3055616,157048,3049472,15360,0xc0000040),
        (".pdata",3215360,32928,3064832,33280,0x40000040),
        (".eh_fram",3252224,224,3098112,512,0x40000040),
        (".rodata",3256320,2444,3098624,2560,0xc0000040),
        (".tls",3260416,288,3101184,512,0xc0000040),
        (".wangmap",3264512,1800,3101696,2048,0x40000040),
        (".wangrel",3268608,4194304,3103744,4096,0x40000040),
        (".wangro",7462912,4194304,3107840,4096,0x40000040),
        (".wangrw",11657216,4194304,3111936,4096,0xc0000040),
        (".wangrx",15851520,4194304,3116032,4096,0x60000020),
        (".reloc",20045824,19528,3120128,19968,0x42000040),
    ];
    if regions.len()!=expected.len()||regions.iter().zip(expected).any(|(r,x)|
        (r.name,r.rva,r.virtual_bytes,r.raw_offset,r.raw_bytes,r.characteristics)!=x){
        return Err(bad("exact observed SECURE223 compact layout"));
    }
    validate_observed_secure_security(file,regions,base,image_bytes,dll_flags,dirs,fixes)?;
    for (i,name,sha) in [(1,".pdata","e0d7f7738d0a795c40c8c83d65bd2e00f09a280d10201a6ec469e121279ff323"),
        (2,".reloc",SECURE_ORIGINAL_RELOC_SHA)]{
        let (r,n)=dirs[i];let x=checked_file_range(regions,image_bytes,file.len(),r,n,Rights::ReadOnly)?;
        if regions[x.section].name!=name||!hash_is(x.file_bytes(file)?,sha){
            return Err(bad("exact signed SECURE223 exception/reloc role"));
        }
        exact_dir64_in_range(fixes,x,&[])?;
    }
    validate_observed_secure_original(file,regions,fixes,reloc_bytes)
}
fn validate_observed_secure_final(template:&[u8],before:&[Region<'_>],file:&[u8],after:&[Region<'_>],
    base:u64,image_bytes:usize,dll_flags:usize,dirs:[(usize,usize);6],original:&Fixups,fixes:&Fixups,
    user_regions:&[(usize,usize);3])->Result<(),String>{
    validate_observed_secure_security(file,after,base,image_bytes,dll_flags,dirs,fixes)?;
    preserve_non_slot_sections(before,after,template,file)?;
    for (i,name) in [(1,".wangro"),(2,".wangrel")]{
        let (r,n)=dirs[i];let end=add(r,n)?;
        let (section,s)=after.iter().enumerate().find(|(_,s)|s.name==name).ok_or_else(||bad("secure generated directory slot"))?;
        if s.characteristics&RIGHTS!=Rights::ReadOnly.mask()||r<s.rva||end>add(s.rva,s.virtual_bytes)?||end>add(s.rva,s.raw_bytes)?{
            return Err(bad("secure generated directory bounds"));
        }
        let raw_offset=add(s.raw_offset,r-s.rva)?;
        let range=CheckedRange{section,rva:r,bytes:n,raw_offset:Some(raw_offset),rights:Rights::ReadOnly};
        range.file_bytes(file)?;
        exact_dir64_in_range(fixes,range,&[])?;
    }
    // The existing common function preserves all original runtime fixups
    // including the exact SECURE FDE field; only new generated rows must be
    // aligned8, and cannot overlap immutable original runtime sections.
    preserved_runtime_dir64(original,fixes,user_regions)
}

#[derive(Clone,Copy,Debug)]
pub(crate) struct ReviewedSignedSecurePermit { _sealed: () }
impl ReviewedSignedSecurePermit{
    // This constructor may be activated only after the exact final build
    // validator pins the separately approved compact-custody receipt.
    pub(super) fn from_exact_embedded(template:&[u8],exports:&str,imports:&str,notice:&[u8])->Result<Self,String>{
        if template.len()!=3140096||!hash_is(template,SECURE_COMPACT_SHA)||
           exports.lines().count()!=223||!hash_is(exports.as_bytes(),"b3ac910757d3d9ac097e3719b71774c38590b33bacc889f5d073c6744c6636d0")||
           imports.lines().count()!=209||!hash_is(imports.as_bytes(),"762816aad24def573089ad95831b4f9ec2452517a837da511fa992e1132dbdf1")||
           notice.len()!=924327||!hash_is(notice,SECURE_NOTICE_SHA){
            return Err(bad("unreviewed signed SECURE223 embedded cohort"));
        }
        Ok(Self{_sealed:()})
    }
    pub(super) fn validate_template(self,file:&[u8],regions:&[Region<'_>],base:u64,image_bytes:usize,dll_flags:usize,
        dirs:[(usize,usize);6],fixes:&Fixups,reloc_bytes:&[u8])->Result<(),String>{
        validate_observed_secure_template(file,regions,base,image_bytes,dll_flags,dirs,fixes,reloc_bytes)
    }
    pub(super) fn validate_final(self,template:&[u8],before:&[Region<'_>],file:&[u8],after:&[Region<'_>],
        base:u64,image_bytes:usize,dll_flags:usize,dirs:[(usize,usize);6],original:&Fixups,fixes:&Fixups,
        user_regions:&[(usize,usize);3])->Result<(),String>{
        validate_observed_secure_final(template,before,file,after,base,image_bytes,dll_flags,dirs,original,fixes,user_regions)
    }
}
#[derive(Clone,Copy,Debug)]
pub(super) enum MetadataSelection{
    HistoricalV1,
    SignedBaseV2(ReviewedSignedBasePermit),
    SignedSecureV2(ReviewedSignedSecurePermit),
}
impl MetadataSelection{
    pub(super) fn historical_directory_sets(self)->(&'static [usize],&'static [usize]){
        match self{
            Self::HistoricalV1=>(&[1,3,5,9,12],&[0,2,4,6,7,8,10,11,13,14,15]),
            Self::SignedBaseV2(_)=>(&[1,3,5,9,10,12],&[0,2,4,6,7,8,11,13,14,15]),
            Self::SignedSecureV2(_)=>(&[1,3,5,9,10,12],&[0,2,4,6,7,8,11,13,14,15]),
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn regions()->[Region<'static>;5]{[
        Region{name:".text",rva:4096,virtual_bytes:256,raw_offset:512,raw_bytes:256,characteristics:0x60000000},
        Region{name:".rdata",rva:8192,virtual_bytes:768,raw_offset:1024,raw_bytes:1024,characteristics:0x40000000},
        Region{name:".data",rva:12288,virtual_bytes:256,raw_offset:0,raw_bytes:0,characteristics:0xc0000000},
        Region{name:".tls",rva:16384,virtual_bytes:8,raw_offset:2048,raw_bytes:8,characteristics:0x40000000},
        Region{name:".wangrx",rva:20480,virtual_bytes:4096,raw_offset:3072,raw_bytes:64,characteristics:0x60000000},
    ]}
    fn fix(rows:&[usize])->Fixups{
        let mut f=Fixups::new();
        for &r in rows{f.entry(r/PAGE*PAGE).or_default().insert(r%PAGE);}
        f
    }
    // Inert byte/region model derived from the actual R9 receipt. These
    // are metadata arrays only, never a PE/executable; the abstract RX
    // range deliberately contains no actual instruction bytes.
    const R9_DIR64:[usize;254]=[
        221856,221864,221872,221880,221888,221896,221904,224264,224272,224280,224288,224296,
        224304,224312,224320,224328,224336,224344,224352,224360,224368,224376,224384,224392,
        224400,224408,224416,224424,224432,231192,231392,231448,231456,231464,231472,245832,
        245848,245856,245864,245872,397328,397336,397344,397352,397360,397368,397376,397384,
        397392,397400,397408,397416,397424,397432,397440,397448,397456,397464,397472,397480,
        397488,397496,397504,397512,397520,397528,397536,397544,397552,397560,397568,397576,
        397584,397592,397600,397608,397616,397624,397632,397640,397648,397656,397664,397672,
        397680,397688,397696,397704,397712,397720,397728,397736,397744,397752,397760,397768,
        397776,397784,397792,397800,397808,397816,397824,397832,397840,397848,397856,397864,
        397872,397880,397888,397896,397904,397912,397920,397928,397936,397944,397952,397960,
        397968,397976,397984,397992,398000,398008,398016,398024,398032,398040,398048,398056,
        398064,398072,398080,398088,398096,398104,398112,398120,398128,398136,398144,398152,
        398160,398168,398176,398184,398192,398200,398208,398216,398224,398232,398240,398248,
        398256,398264,398272,398280,398288,398296,398304,398312,398320,398328,398336,398344,
        398352,398360,398368,398376,398384,398392,398400,398408,398416,398424,398432,398440,
        398448,398456,398464,398472,398480,398488,398496,398504,398512,398520,398528,398536,
        398544,398552,398560,398568,398576,398584,398592,398600,398608,398616,398624,398632,
        398640,398648,398656,398664,398672,398680,398688,398696,398704,398712,398720,398728,
        398736,398744,398752,398760,398768,398776,398784,398792,398800,398808,398816,398824,
        398832,398840,398848,398856,398864,398872,398880,398888,398896,398904,398912,398920,
        398928,398936,398944,398952,398960,398968,398976,398984,398992,399000,399008,399016,
        399024,399032,
    ];
    const R9:ReviewedBaseMetadata<'static>=ReviewedBaseMetadata{
        image_base:5368709120,image_bytes:17182720,tls_rva:231448,load_rva:231080,
        template_rva:393216,index_rva:245840,callback_anchor_rva:231432,callback_rva:231440,
        guard_storage_rva:231392,guard_target_rva:213788,
        tls_sha256:"53dd1ed65274e1409486db76e3de059269beb103afb3ac5afc80971614182b28",
        load_sha256:"5feb6f4dc22cf06f7528e634dbf61707244d343c121e1c77d6ee5b1077fad239",
        template_sha256:"af5570f5a1810b7af78caf4bc70a660f0df51e42baf91d4de5b2328de0e83dfc",
        original_reloc_sha256:"e1e7ffc7fe81e30f7022dd96cf7a0850d7c92060f11d02c68b31719c236dbde0",
        original_dir64:&R9_DIR64,
    };
    fn r9_metadata_fixture()->([Region<'static>;4],Vec<u8>,Fixups,Vec<u8>){
        let regions=[
            Region{name:".rdata",rva:231080,virtual_bytes:408,raw_offset:0,raw_bytes:408,characteristics:0x40000000},
            Region{name:".data",rva:245840,virtual_bytes:4,raw_offset:408,raw_bytes:4,characteristics:0xc0000000},
            Region{name:".tls",rva:393216,virtual_bytes:8,raw_offset:412,raw_bytes:8,characteristics:0xc0000000},
            Region{name:".text",rva:213788,virtual_bytes:4,raw_offset:420,raw_bytes:4,characteristics:0x60000000},
        ];
        let mut b=vec![0u8;424];
        b[0..4].copy_from_slice(&312u32.to_le_bytes());
        b[112..120].copy_from_slice(&5368940512u64.to_le_bytes());
        b[144..148].copy_from_slice(&0x100u32.to_le_bytes());
        b[312..320].copy_from_slice(&5368922908u64.to_le_bytes());
        for (i,v) in [5369102336u64,5369102344,5368954960,5368940560].into_iter().enumerate(){
            b[368+i*8..376+i*8].copy_from_slice(&v.to_le_bytes());
        }
        b[404..408].copy_from_slice(&0x00400000u32.to_le_bytes());
        b[408..412].copy_from_slice(&u32::MAX.to_le_bytes());
        let fixes=fix(&R9_DIR64);
        // Independent canonical reconstruction of the actual observation's
        // four page blocks: 29/6/5/214 nonzero DIR64 rows plus zero padding.
        let mut raw_reloc=Vec::new();
        for (&page,rows) in &fixes{
            let n=8+(rows.len()+rows.len()%2)*2;
            raw_reloc.extend_from_slice(&(page as u32).to_le_bytes());
            raw_reloc.extend_from_slice(&(n as u32).to_le_bytes());
            for &off in rows{raw_reloc.extend_from_slice(&(0xa000u16|off as u16).to_le_bytes());}
            if rows.len()%2!=0{raw_reloc.extend_from_slice(&[0,0]);}
        }
        (regions,b,fixes,raw_reloc)
    }
    fn r9_validate(regions:&[Region<'_>],b:&[u8],f:&Fixups,layout:&ReviewedBaseMetadata<'_>)->Result<(),String>{
        validate_observed_base_metadata(b,regions,layout.image_base,layout.image_bytes,0x8160,
            (layout.tls_rva,40),(layout.load_rva,312),f,layout)
    }
    #[test]
    fn signed_r9_observed_metadata_arrays_and_original_reloc_oracle(){
        let (regions,b,fixes,raw)=r9_metadata_fixture();
        assert_eq!(raw.len(),544);r9_validate(&regions,&b,&fixes,&R9).unwrap();
        // R9 did not observe __xl_a raw bytes. Exercise the helper using
        // a separately labeled synthetic non-executable byte pattern only.
        let mut inert=b.clone();inert[352..360].copy_from_slice(b"ANCHOR!!");
        use sha2::{Digest,Sha256};
        let synthetic_hash=format!("{:x}",Sha256::digest(b"ANCHOR!!"));
        validate_future_observed_callback_anchor(&inert,&regions,R9.image_bytes,&fixes,&R9,&synthetic_hash).unwrap();
        assert!(validate_future_observed_callback_anchor(&b,&regions,R9.image_bytes,&fixes,&R9,&synthetic_hash).is_err());
        validate_observed_original_dir64(&fixes,&raw,&R9).unwrap();
        let mut wrong=raw.clone();wrong[8]^=1;
        assert!(validate_observed_original_dir64(&fixes,&wrong,&R9).is_err());
        let mut extra=fixes.clone();extra.entry(0x38000).or_default().insert(0x40);
        assert!(validate_observed_original_dir64(&extra,&raw,&R9).is_err());
    }
    #[test]
    fn signed_r9_actual_fields_ownership_and_relocation_refusals(){
        use sha2::{Digest,Sha256};
        let (regions,b,fixes,_)=r9_metadata_fixture();
        // Forged hash matches mutated direct bytes; explicit field policy
        // still refuses reserved/scalar drift, not merely the old digest.
        let mut wrong=b.clone();wrong[4]=1;
        let hash=format!("{:x}",Sha256::digest(&wrong[..312]));
        let forged=ReviewedBaseMetadata{load_sha256:&hash,..R9};
        assert!(r9_validate(&regions,&wrong,&fixes,&forged).unwrap_err().contains("LoadConfig fields"));
        let mut wrong=b.clone();wrong[404]^=1;
        let hash=format!("{:x}",Sha256::digest(&wrong[368..408]));
        let forged=ReviewedBaseMetadata{tls_sha256:&hash,..R9};
        assert!(r9_validate(&regions,&wrong,&fixes,&forged).unwrap_err().contains("TLS fields"));
        for at in [312usize,360,408,412]{
            let mut wrong=b.clone();wrong[at]^=1;
            assert!(r9_validate(&regions,&wrong,&fixes,&R9).is_err());
        }
        let mut wrong=regions;wrong[0].virtual_bytes=400;
        assert!(r9_validate(&wrong,&b,&fixes,&R9).is_err());
        let mut wrong=regions;wrong[3].characteristics=0x40000000;
        assert!(r9_validate(&wrong,&b,&fixes,&R9).is_err());
        let mut wrong=regions;wrong[3].name=".other";
        assert!(r9_validate(&wrong,&b,&fixes,&R9).unwrap_err().contains("guard section ownership"));
        let mut missing=fixes.clone();missing.get_mut(&(231448/PAGE*PAGE)).unwrap().remove(&(231448%PAGE));
        assert!(r9_validate(&regions,&b,&missing,&R9).unwrap_err().contains("missing exact metadata DIR64"));
        let mut extra=fixes.clone();let r=231080+120;
        extra.entry(r/PAGE*PAGE).or_default().insert(r%PAGE);
        assert!(r9_validate(&regions,&b,&extra,&R9).unwrap_err().contains("unexpected/overlapping metadata DIR64"));
        assert!(validate_observed_base_metadata(&b,&regions,R9.image_base,R9.image_bytes,0xc160,
            (R9.tls_rva,40),(R9.load_rva,312),&fixes,&R9).is_err());
    }
    #[test]
    fn signed_non_slot_custody_allows_moved_raw_offset_not_changed_bytes(){
        let old=[
            Region{name:".rdata",rva:8192,virtual_bytes:4,raw_offset:0,raw_bytes:4,characteristics:0x40000000},
            Region{name:".wangrx",rva:12288,virtual_bytes:2,raw_offset:4,raw_bytes:2,characteristics:0x60000000},
        ];
        let mut new=old;new[0].raw_offset=2;new[1].raw_offset=0;
        assert!(preserve_non_slot_sections(&old,&new,&[1,2,3,4,5,6],&[9,9,1,2,3,4]).is_ok());
        assert!(preserve_non_slot_sections(&old,&new,&[1,2,3,4,5,6],&[9,9,1,2,3,5]).is_err());
        new[0].characteristics=0xc0000000;
        assert!(preserve_non_slot_sections(&old,&new,&[1,2,3,4,5,6],&[9,9,1,2,3,4]).is_err());
    }
    #[test]
    fn signed_checked_virtual_raw_roles_and_tls_exclusive_end(){
        let (required,zero)=MetadataSelection::HistoricalV1.historical_directory_sets();
        assert!(!required.contains(&10)&&zero.contains(&10));
        let r=regions();let image=32768;let file=4096;let base=0x140000000u64;
        let p=checked_file_range(&r,image,file,8192,40,Rights::ReadOnly).unwrap();
        assert_eq!(p.raw_offset,Some(1024));assert_eq!(p.file_bytes(&[0u8;4096]).unwrap().len(),40);
        assert!(checked_file_range(&r,image,file,8960,8,Rights::ReadOnly).is_err());
        assert_eq!(checked_tls_index(&r,image,file,12288).unwrap().raw_offset,None);
        assert!(checked_tls_index(&r,image,file,12289).is_err());
        assert!(checked_file_range(&r,image,file,12288,4,Rights::ReadWrite).is_err());
        assert_eq!(checked_tls_template(&r,base,image,file,base+16384,base+16392,Rights::ReadOnly).unwrap().bytes,8);
        assert!(checked_tls_template(&r,base,image,file,base+16384,base+16393,Rights::ReadOnly).is_err());
        assert!(checked_tls_template(&r,base,image,file,base+16384,base+16384,Rights::ReadOnly).is_err());
        assert!(checked_file_range(&r,image,file,20480,4,Rights::ReadExecute).is_err());
        assert!(checked_file_va(&r,base,image,file,base-1,8,Rights::ReadOnly).is_err());
        assert!(checked_file_range(&r,image,file,usize::MAX,8,Rights::ReadOnly).is_err());
    }
    #[test]
    fn signed_partial_virtual_and_disjoint_rva_raw_alias_refused(){
        let mut r=regions();
        // The second region only overlaps the trailing part of this
        // request, and cannot contain it; full-container selection alone
        // would miss this alias.
        r[2].rva=8208;
        assert!(checked_file_range(&r,32768,4096,8192,40,Rights::ReadOnly)
            .unwrap_err().contains("overlapping virtual ownership"));
        let mut r=regions();
        r[2].raw_offset=1032;r[2].raw_bytes=4;
        assert!(checked_file_range(&r,32768,4096,8192,40,Rights::ReadOnly)
            .unwrap_err().contains("overlapping raw ownership"));
    }
    #[test]
    fn signed_metadata_dir64_checks_intersection_not_only_required_slots(){
        let r=regions();
        let region=checked_file_range(&r,32768,4096,8200,40,Rights::ReadOnly).unwrap();
        assert!(exact_dir64_in_range(&fix(&[8192,8200,8216,8240]),region,&[8200,8216]).is_ok());
        assert!(exact_dir64_in_range(&fix(&[8200]),region,&[8200,8216]).is_err());
        assert!(exact_dir64_in_range(&fix(&[8200,8208,8216]),region,&[8200,8216]).is_err());
        assert!(exact_dir64_in_range(&fix(&[8196,8200,8216]),region,&[8200,8216]).is_err());
        assert!(exact_dir64_in_range(&fix(&[8200,8216]),region,&[8200,8200]).is_err());
        assert!(exact_dir64_in_range(&fix(&[8200,8216]),region,&[8201,8216]).is_err());
    }
    #[test]
    fn signed_runtime_dir64_retained_and_new_only_user_payload(){
        let old=fix(&[8192,8216]);
        let user=[(20480,32),(24576,32),(28672,32)];
        assert!(preserved_runtime_dir64(&old,&fix(&[8192,8216,20480,24584,28696]),&user).is_ok());
        assert!(preserved_runtime_dir64(&old,&fix(&[8192,20480]),&user).is_err());
        assert!(preserved_runtime_dir64(&old,&fix(&[8192,8216,8208]),&user).is_err());
        assert!(preserved_runtime_dir64(&old,&fix(&[8192,8216,20480+32]),&user).is_err());
        assert!(preserved_runtime_dir64(&old,&fix(&[8192,8216,20481]),&user).is_err());
        assert!(preserved_runtime_dir64(&fix(&[20480]),&fix(&[20480]),&user).is_err());
        assert!(preserved_runtime_dir64(&old,&old,&[(20480,32),(20496,16),(28672,32)]).is_err());
    }
}
