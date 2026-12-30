//! Private AArch64 ELF64 instruction relocation lane, source draft.
//! Cranelift 0.138.1 LoadExtNameNear/GOT emit.rs:3737–3784.
//! No symbol admission here: caller must resolve exact reviewed owner/extent.

const ADRP_DIRECT:u32=275;
const ADD_LO12:u32=277;
const JUMP26:u32=282;
const CALL26:u32=283;
const ADRP_GOT:u32=311;
const LOAD_GOT_LO12:u32=312;
pub const ELF_RELATIVE:u32=1027;
pub const KERNEL_MAX_PAGE:u64=65536;
const INSN_PAGE:u64=4096;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Reloc { pub offset:u64,pub kind:u32,pub symbol:u32,pub addend:i64 }
#[derive(Clone,Copy,Debug)]
pub struct Resolved {
    /// Exact admitted symbol start and checked enclosing target extent.
    pub address:u64,pub extent:u64,pub executable:bool,
    /// For a GOT pair only, exact entry in verified sealed GOT allocation.
    pub got:Option<u64>,
}
fn fail(s:&str)->String{format!("stock AArch64 ELF: {s}")}
fn within(start:u64,size:u64,address:u64,width:u64)->Result<bool,String>{
    let end=start.checked_add(size).ok_or_else(||fail("target extent overflow"))?;
    let stop=address.checked_add(width).ok_or_else(||fail("address overflow"))?;
    Ok(width!=0&&address>=start&&stop<=end)
}
fn word(text:&[u8],off:u64)->Result<u32,String>{
    if off%4!=0{return Err(fail("unaligned instruction"))}
    let at=usize::try_from(off).map_err(|_|fail("instruction offset"))?;
    let end=at.checked_add(4).ok_or_else(||fail("instruction offset overflow"))?;
    let bytes=text.get(at..end).ok_or_else(||fail("instruction out of section"))?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}
fn addend(base:u64,off:i64)->Result<u64,String>{
    base.checked_add_signed(off).ok_or_else(||fail("symbol addend overflow"))
}
fn address(res:Resolved,offset:i64,width:u64)->Result<u64,String>{
    let v=addend(res.address,offset)?;
    if !within(res.address,res.extent,v,width)?{return Err(fail("symbol addend outside admitted extent"))}
    Ok(v)
}
fn branch(inst:u32,kind:u32,pc:u64,dst:u64)->Result<u32,String>{
    let opcode=match kind{CALL26=>0x94000000,JUMP26=>0x14000000,_=>return Err(fail("branch kind"))};
    if inst!=opcode||pc%4!=0||dst%4!=0{return Err(fail("branch opcode/immediate/alignment"))}
    let delta=i128::from(dst)-i128::from(pc);
    if !(-(1i128<<27)..(1i128<<27)).contains(&delta){return Err(fail("branch target outside signed imm26 range"))}
    Ok(opcode|(((delta/4) as i32 as u32)&0x03ff_ffff))
}
fn pair(high:u32,low:u32,got:bool,pc:u64,dst:u64)->Result<(u32,u32),String>{
    // ADRP immlo [30:29], immhi [23:5]; the exact original immediate is zero.
    if high&0xffff_ffe0!=0x9000_0000{return Err(fail("ADRP opcode/nonzero immediate"))}
    let rd=high&31;
    if rd==31{return Err(fail("ADRP destination register"))}
    let expected=(if got{0xf9400000}else{0x91000000})|(rd<<5)|rd;
    if low!=expected{return Err(fail("paired ADD/LDR opcode/register/nonzero immediate"))}
    let delta=i128::from(dst/INSN_PAGE)-i128::from(pc/INSN_PAGE);
    if !(-(1i128<<20)..(1i128<<20)).contains(&delta){return Err(fail("ADRP signed imm21 page range"))}
    let page=(delta as i32 as u32)&0x001f_ffff;
    let high=high|((page&3)<<29)|((page>>2)<<5);
    let mut lo=(dst%INSN_PAGE) as u32;
    if got {if dst%8!=0{return Err(fail("unaligned GOT entry"))}lo/=8;}
    Ok((high,low|(lo<<10)))
}

/// Validate the entire relocation set before mutating any instruction.
/// rows are increasing offsets of one actual executable input section.
pub fn apply<F>(text:&mut[u8],section_va:u64,rows:&[Reloc],got_start:u64,got_len:u64,mut resolve:F)->Result<(),String>
where F:FnMut(u32)->Result<Resolved,String>{
    if section_va%4!=0||text.len()%4!=0||section_va.checked_add(text.len() as u64).is_none()
        ||rows.len()>text.len()/4{return Err(fail("executable section/relocation bound"))}
    let mut writes:Vec<(usize,u32)>=Vec::with_capacity(rows.len());
    let mut i=0;
    while i<rows.len(){
        let row=rows[i];
        if i>0&&rows[i-1].offset>=row.offset{return Err(fail("overlapping/out-of-order relocation"))}
        let pc=section_va.checked_add(row.offset).ok_or_else(||fail("PC overflow"))?;
        let inst=word(text,row.offset)?;
        let symbol=resolve(row.symbol)?;
        match row.kind{
            CALL26|JUMP26=>{
                if !symbol.executable{return Err(fail("branch target not executable"))}
                let dst=address(symbol,row.addend,4)?;
                writes.push((row.offset as usize,branch(inst,row.kind,pc,dst)?));
            }
            ADRP_DIRECT|ADRP_GOT=>{
                let next=*rows.get(i+1).ok_or_else(||fail("missing low relocation"))?;
                let got=row.kind==ADRP_GOT;
                if next.offset!=row.offset.checked_add(4).ok_or_else(||fail("pair offset overflow"))?
                    ||next.symbol!=row.symbol||next.addend!=row.addend||next.kind!=if got{LOAD_GOT_LO12}else{ADD_LO12}{
                    return Err(fail("mismatched paired relocation"))
                }
                let dst=if got{
                    // Cranelift 0.138.1 GOT pairs use zero symbol addend.
                    if row.addend!=0{return Err(fail("nonzero GOT addend"))}
                    address(symbol,0,1)?;
                    let g=symbol.got.ok_or_else(||fail("missing GOT owner"))?;
                    if !within(got_start,got_len,g,8)?{return Err(fail("GOT entry outside reserved owner"))}g
                }else{address(symbol,row.addend,1)?};
                let (hi,lo)=pair(inst,word(text,next.offset)?,got,pc,dst)?;
                writes.push((row.offset as usize,hi));writes.push((next.offset as usize,lo));i+=1;
            }
            _=>return Err(fail("unsupported AArch64 relocation"))
        }
        i+=1;
    }
    for (at,value) in writes{text[at..at+4].copy_from_slice(&value.to_le_bytes());}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    fn row(offset:u64,kind:u32,symbol:u32,addend:i64)->Reloc{Reloc{offset,kind,symbol,addend}}
    fn words(x:&[u32])->Vec<u8>{x.iter().flat_map(|v|v.to_le_bytes()).collect()}
    fn read(x:&[u8],i:usize)->u32{u32::from_le_bytes(x[i..i+4].try_into().unwrap())}
    fn sym(address:u64,exec:bool,got:Option<u64>)->Resolved{Resolved{address,extent:16,executable:exec,got}}
    #[test] fn exact_direct_and_got(){
        let mut text=words(&[0x90000003,0x91000063,0x90000005,0xf94000a5]);
        let rows=[row(0,275,0,0),row(4,277,0,0),row(8,311,1,0),row(12,312,1,0)];
        apply(&mut text,0x12000,&rows,0x20000,65536,|id|Ok(if id==0{sym(0x11abc,false,None)}else{sym(0x50000,false,Some(0x20018))})).unwrap();
        assert_eq!(read(&text,0),0xf0ff_ffe3); // ADRP -1 page to 0x11000
        assert_eq!(read(&text,4),0x912a_f063); // ADD x3,x3,#0xabc
        assert_eq!(read(&text,8),0xd000_0065); // ADRP +14 pages to 0x20000
        assert_eq!(read(&text,12),0xf940_0ca5); // LDR x5,[x5,#24]
    }
    #[test] fn signed_branch_bound(){
        assert_eq!(branch(0x94000000,CALL26,0x10000000,0x17ff_fffc).unwrap(),0x95ff_ffff);
        assert_eq!(branch(0x14000000,JUMP26,0x10000000,0x08000000).unwrap(),0x16000000);
        assert!(branch(0x94000000,CALL26,0x10000000,0x18000000).is_err());
        assert!(branch(0x14000000,JUMP26,0x10000000,0x07ff_fffc).is_err());
        assert!(branch(0x94000000,CALL26,0x1000,0x1002).is_err());
    }
    #[test] fn failures_are_transactional(){
        let original=words(&[0x94000000,0x90000003,0x91000063]);
        for bad in [
            vec![row(0,283,0,0),row(4,275,1,0),row(8,277,2,0)],
            vec![row(0,283,0,0),row(4,275,1,0),row(8,277,1,1)],
            vec![row(0,283,0,0),row(4,275,1,16),row(8,277,1,16)],
            vec![row(0,283,0,0),row(4,275,1,0),row(9,277,1,0)],
        ]{let mut bytes=original.clone();assert!(apply(&mut bytes,0x10000,&bad,0,0,|id|Ok(sym(0x20000,id==0,None))).is_err());assert_eq!(bytes,original);}
        let mut bytes=words(&[0x94000000]);assert!(apply(&mut bytes,0x10000,&[row(0,283,1,0)],0,0,|_|Ok(sym(0x20000,false,None))).is_err());
        let mut bytes=words(&[0x90000003,0xf9400083]);assert!(apply(&mut bytes,0x10000,&[row(0,311,0,0),row(4,312,0,0)],0x20000,65536,|_|Ok(sym(1,false,Some(0x20000)))).is_err());
        let mut bytes=words(&[0x90000003,0xf9400063]);assert!(apply(&mut bytes,0x10000,&[row(0,311,0,0),row(4,312,0,0)],0x20000,65536,|_|Ok(sym(1,false,Some(0x30000)))).is_err());
        assert!(pair(0x90000003,0x91000063,false,0,1<<32).is_err());
    }
}
