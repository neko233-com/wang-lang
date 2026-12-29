//! Bounded compiler-owned Apple arm64 PIE template linker.
//! Exact Cranelift BR26 and paired GOT_LOAD_PAGE21/OFF12 only. No updater,
//! arbitrary external symbol/absolute pointer, host tool discovery or fallback.
use std::collections::{BTreeMap, BTreeSet};
use sha2::{Digest, Sha256};
const LIMIT: usize = 16 * 1024 * 1024;
const SLOT: usize = 64 * 1024;
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-arm64-macos.macho");
const SHA: &str = include_str!("../assets/runtime-arm64-macos.sha256");
const NOTICES: &[u8] = include_bytes!("../assets/stock-apple-NOTICES.txt");
fn bad(s: impl std::fmt::Display) -> String { format!("stock Apple Mach-O: {s}") }
fn ensure(ok: bool, s: impl std::fmt::Display) -> Result<(), String> { if ok { Ok(()) } else { Err(bad(s)) } }
fn add(a: usize, b: usize) -> Result<usize,String> { a.checked_add(b).ok_or_else(||bad("offset overflow")) }
fn mul(a: usize, b: usize) -> Result<usize,String> { a.checked_mul(b).ok_or_else(||bad("size overflow")) }
fn us(n:u64)->Result<usize,String>{usize::try_from(n).map_err(|_|bad("offset too large"))}
fn sub(a:u64,b:u64)->Result<u64,String>{a.checked_sub(b).ok_or_else(||bad("address underflow"))}
fn va_add(a:u64,b:u64)->Result<u64,String>{a.checked_add(b).ok_or_else(||bad("address overflow"))}
fn slice(d:&[u8], p:usize, n:usize)->Result<&[u8],String>{d.get(p..add(p,n)?).ok_or_else(||bad("truncated range"))}
fn put(d:&mut[u8],p:usize,b:&[u8])->Result<(),String>{d.get_mut(p..add(p,b.len())?).ok_or_else(||bad("write outside image"))?.copy_from_slice(b);Ok(())}
fn u16at(d:&[u8],p:usize)->Result<u16,String>{Ok(u16::from_le_bytes(slice(d,p,2)?.try_into().unwrap()))}
fn u32at(d:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_le_bytes(slice(d,p,4)?.try_into().unwrap()))}
fn u64at(d:&[u8],p:usize)->Result<u64,String>{Ok(u64::from_le_bytes(slice(d,p,8)?.try_into().unwrap()))}
fn be32(d:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_be_bytes(slice(d,p,4)?.try_into().unwrap()))}
fn str_fixed(d:&[u8],p:usize)->Result<String,String>{let bytes=slice(d,p,16)?;let n=bytes.iter().position(|b|*b==0).unwrap_or(bytes.len()); std::str::from_utf8(&bytes[..n]).map(str::to_owned).map_err(|_|bad("invalid name"))}
fn cstr(d:&[u8],p:usize,end:usize)->Result<String,String>{ensure(p<end && end<=d.len(),"string bounds")?;let bytes=&d[p..end];let n=bytes.iter().position(|b|*b==0).ok_or_else(||bad("unterminated string"))?;std::str::from_utf8(&bytes[..n]).map(str::to_owned).map_err(|_|bad("invalid symbol string"))}
fn align(n:usize,a:usize)->Result<usize,String>{ensure(a.is_power_of_two(),"alignment")?;Ok(add(n,a-1)?&!(a-1))}
#[derive(Clone,Debug)] struct Segment{name:String,va:u64,size:u64,off:usize,files:usize,max:u32,prot:u32}
#[derive(Clone,Debug)] struct Section{name:String,seg:String,va:u64,size:usize,off:usize,alignment:u32,rel:usize,nrel:usize,flags:u32,segment:usize}
#[derive(Clone,Debug)] struct Symbol{name:String,typ:u8,sec:u8,val:u64}
#[derive(Clone,Copy,Debug)] struct Command{cmd:u32,off:usize,size:usize}
struct Mach<'a>{raw:&'a[u8],flags:u32,segments:Vec<Segment>,sections:Vec<Section>,symbols:Vec<Symbol>,commands:Vec<Command>}
impl<'a> Mach<'a> {
 fn parse(raw:&'a[u8],expected:u32)->Result<Self,String>{
  ensure(raw.len()<=LIMIT && u32at(raw,0)?==0xfeedfacf && u32at(raw,4)?==0x0100000c && u32at(raw,8)?&0x00ffffff==0 && u32at(raw,12)?==expected,"expected arm64 Mach-O kind")?;
  let ncmd=u32at(raw,16)? as usize;let limit=add(32,u32at(raw,20)? as usize)?;ensure(ncmd<=128 && limit<=raw.len(),"load command bound")?;
  let mut x=Self{raw,flags:u32at(raw,24)?,segments:Vec::new(),sections:Vec::new(),symbols:Vec::new(),commands:Vec::new()};let mut p=32;let mut symtab=None;
  for _ in 0..ncmd {
   let c=u32at(raw,p)?;let n=u32at(raw,p+4)? as usize;let end=add(p,n)?;ensure(n>=8 && n%8==0 && end<=limit,"load command size")?;x.commands.push(Command{cmd:c,off:p,size:n});
   if c==0x19 {
    ensure(n>=72,"segment command length")?;let seg=Segment{name:str_fixed(raw,p+8)?,va:u64at(raw,p+24)?,size:u64at(raw,p+32)?,off:us(u64at(raw,p+40)?)?,files:us(u64at(raw,p+48)?)?,max:u32at(raw,p+56)?,prot:u32at(raw,p+60)?};let ns=u32at(raw,p+64)? as usize;ensure(ns<=64 && add(72,mul(ns,80)?)?==n,"section count")?;slice(raw,seg.off,seg.files)?;ensure(seg.files as u64<=seg.size || expected==1,"segment file extent")?;let ix=x.segments.len();x.segments.push(seg);
    for k in 0..ns { let q=add(p+72,mul(k,80)?)?;let s=Section{name:str_fixed(raw,q)?,seg:str_fixed(raw,q+16)?,va:u64at(raw,q+32)?,size:us(u64at(raw,q+40)?)?,off:u32at(raw,q+48)? as usize,alignment:u32at(raw,q+52)?,rel:u32at(raw,q+56)? as usize,nrel:u32at(raw,q+60)? as usize,flags:u32at(raw,q+64)?,segment:ix};ensure(s.nrel<=65536 && s.size<=LIMIT,"section bounds")?;if !matches!(s.flags&0xff,1|0x0c|0x12){slice(raw,s.off,s.size)?;}slice(raw,s.rel,mul(s.nrel,8)?)?;x.sections.push(s);}
   } else if c==2 { ensure(n==24 && symtab.is_none(),"symbol command")?;symtab=Some((u32at(raw,p+8)? as usize,u32at(raw,p+12)? as usize,u32at(raw,p+16)? as usize,u32at(raw,p+20)? as usize)); }
   p=end;
  }
  ensure(p==limit && x.sections.len()<=128,"load command count")?;let (symoff,count,stroff,strsize)=symtab.ok_or_else(||bad("symbol table missing"))?;ensure(count<=65536,"symbol count")?;slice(raw,symoff,mul(count,16)?)?;slice(raw,stroff,strsize)?;let strend=add(stroff,strsize)?;
  for i in 0..count {let q=add(symoff,mul(i,16)?)?;let ix=u32at(raw,q)? as usize;ensure(ix<strsize,"symbol name index")?;x.symbols.push(Symbol{name:cstr(raw,add(stroff,ix)?,strend)?,typ:raw[q+4],sec:raw[q+5],val:u64at(raw,q+8)?});} Ok(x)
 }
 fn command(&self,cmd:u32)->Result<Command,String>{let mut f=self.commands.iter().filter(|c|c.cmd==cmd);let first=*f.next().ok_or_else(||bad("required command missing"))?;ensure(f.next().is_none(),"duplicate command")?;Ok(first)}
 fn section(&self,seg:&str,sec:&str)->Result<&Section,String>{let mut f=self.sections.iter().filter(|s|s.seg==seg&&s.name==sec);let s=f.next().ok_or_else(||bad("required slot missing"))?;ensure(f.next().is_none(),"duplicate slot")?;Ok(s)}
 fn dylibs(&self)->Result<Vec<String>,String>{let mut out=Vec::new();for c in &self.commands{if matches!(c.cmd,0xc|0x80000018|0x8000001f|0x80000023|0x20){let off=u32at(self.raw,c.off+8)? as usize;ensure(24<=off&&off<c.size,"dylib offset")?;out.push(cstr(self.raw,add(c.off,off)?,add(c.off,c.size)?)?);}}Ok(out)}
}
fn slot_check(t:&Mach<'_>,slots:[&Section;3])->Result<(),String>{
 ensure(t.flags&0x200000!=0 && t.flags&0x20000==0,"PIE/NX stack required")?;
 ensure(t.dylibs()?==["/usr/lib/libSystem.B.dylib"],"non-system dylib import")?;
 let dy=t.command(0xe)?;let off=u32at(t.raw,dy.off+8)? as usize;ensure(off>=12 && off<dy.size && cstr(t.raw,add(dy.off,off)?,add(dy.off,dy.size)?)?=="/usr/lib/dyld","unexpected system interpreter")?;
 let mut vm_ranges:Vec<(u64,u64)>=Vec::new();let mut file_ranges:Vec<(usize,usize)>=Vec::new();
 for s in &t.segments {ensure(s.prot&6!=6&&s.max&6!=6,"W+X segment")?;let end=va_add(s.va,s.size)?;if s.size!=0{for (a,b) in &vm_ranges{ensure(end<=*a||s.va>=*b,"overlapping VM segments")?;}vm_ranges.push((s.va,end));}if s.files>0{let end=add(s.off,s.files)?;for (a,b) in &file_ranges{ensure(end<=*a||s.off>=*b,"overlapping file segments")?;}file_ranges.push((s.off,end));}}
 for (i,s) in slots.iter().enumerate(){let seg=&t.segments[s.segment];let want=[5,1,3][i];let flags=[0x80000400,0,0][i];ensure(s.size==SLOT && s.va%16384==0 && s.off%16384==0 && seg.prot==want && seg.max==want && s.nrel==0 && s.flags==flags,"slot domain or protection")?;let delta=sub(s.va,seg.va)?;ensure(delta==sub(s.off as u64,seg.off as u64)? && va_add(delta,s.size as u64)?<=seg.files as u64,"slot file/VM mapping")?;}
 let fix=t.command(0x80000034)?;ensure(fix.size==16,"chained fixup command")?;let b=slice(t.raw,u32at(t.raw,fix.off+8)? as usize,u32at(t.raw,fix.off+12)? as usize)?;ensure(u32at(b,0)?==0,"fixup version")?;let st=u32at(b,4)? as usize;let count=u32at(b,st)? as usize;ensure(count==t.segments.len(),"fixup segment count")?;let base=t.segments.iter().find(|s|s.name=="__TEXT").ok_or_else(||bad("image base missing"))?.va;
 for s in slots{let si=u32at(b,add(st+4,mul(s.segment,4)?)?)? as usize;if si==0{continue;}let q=add(st,si)?;let sz=u32at(b,q)? as usize;let page=u16at(b,q+4)? as usize;let segment_off=u64at(b,q+8)?;let pages=u16at(b,q+20)? as usize;ensure(matches!(page,4096|16384) && sz>=add(22,mul(pages,2)?)? && segment_off==sub(t.segments[s.segment].va,base)?,"fixup starts bounds")?;slice(b,q,sz)?;let first=us(sub(s.va,t.segments[s.segment].va)?)?/page;let last=add(us(sub(s.va,t.segments[s.segment].va)?)?,s.size-1)?/page;for i in first..=last{if i<pages{ensure(u16at(b,add(q+22,mul(i,2)?)?)?==0xffff,"dyld fixup inside reserved slot")?;}}}
 Ok(())
}
#[derive(Clone,Copy)] struct Place{va:u64,off:usize,source_va:u64,size:usize,kind:usize}
fn symbol_addr(o:&Mach<'_>,places:&BTreeMap<usize,Place>,runtime:&BTreeMap<&str,u64>,index:usize)->Result<u64,String>{let s=o.symbols.get(index).ok_or_else(||bad("symbol index"))?;let typ=s.typ&0xe;
 if typ==0xe {let p=places.get(&(s.sec as usize)).ok_or_else(||bad("symbol section"))?;let delta=sub(s.val,p.source_va)?;ensure(delta<=p.size as u64,"symbol section bounds")?;return va_add(p.va,delta);}
 ensure(typ==0&&s.name.starts_with("_wang_")&&!s.name.starts_with("_wang_ffi_resolve")&&s.name!="_wang_ptr_resolve"&&!s.name.starts_with("_wang_plugin")&&!s.name.starts_with("_wang_tls_")&&!s.name.starts_with("_wang_h2_")&&!s.name.starts_with("_wang_h3_"),format!("external symbol {} requires CWANG=1",s.name))?;
 runtime.get(s.name.as_str()).copied().ok_or_else(||bad(format!("unsupported runtime symbol {}",s.name)))
}
fn sign(t:&Mach<'_>,out:&mut[u8])->Result<(),String>{
 let c=t.command(0x1d)?;ensure(c.size==16,"signature command")?;let off=u32at(t.raw,c.off+8)? as usize;let size=u32at(t.raw,c.off+12)? as usize;ensure(add(off,size)?==out.len(),"signature final extent")?;let b=slice(t.raw,off,size)?;let length=be32(b,4)? as usize;let count=be32(b,8)? as usize;ensure(be32(b,0)?==0xfade0cc0&&length<=size&&count==1,"signature superblob")?;let mut directories=0;let mut hash_ranges=BTreeSet::new();
 for i in 0..count {let q=add(12,mul(i,8)?)?;let kind=be32(b,q)?;let co=be32(b,q+4)? as usize;ensure(kind==0&&be32(b,co)?==0xfade0c02,"only ad-hoc CodeDirectory admissible")?;let clen=be32(b,co+4)? as usize;let version=be32(b,co+8)?;let flags=be32(b,co+12)?;let hashoff=be32(b,co+16)? as usize;let identoff=be32(b,co+20)? as usize;let special=be32(b,co+24)? as usize;let slots=be32(b,co+28)? as usize;let limit=be32(b,co+32)? as usize;let meta=slice(b,co+36,4)?;let shift=meta[3];ensure(clen>=88 && identoff>=88 && identoff<hashoff && be32(b,co+44)?==0 && be32(b,co+48)?==0 && be32(b,co+56)?==0 && be32(b,co+60)?==0 && version==0x20400 && flags&2!=0 && special==0 && meta[0]==32 && meta[1]==2 && (12..=16).contains(&shift),"unsupported ad-hoc CodeDirectory")?;let ident=cstr(b,add(co,identoff)?,add(co,hashoff)?)?;ensure(!ident.is_empty(),"empty signing identifier")?;let page=1usize<<shift;ensure(limit==off && slots==add(limit,page-1)?/page && add(hashoff,mul(slots,32)?)?<=clen && add(co,clen)?<=length,"CodeDirectory hash extent")?;
  for j in 0..slots{let begin=mul(j,page)?;let end=add(begin,page)?.min(limit);let where_=add(add(add(off,co)?,hashoff)?,mul(j,32)?)?;ensure(hash_ranges.insert(where_),"duplicate signature hash location")?;
   let prior=Sha256::digest(slice(t.raw,begin,end-begin)?);ensure(slice(t.raw,where_,32)?==prior.as_slice(),"invalid original template CodeDirectory hash")?;
   let digest=Sha256::digest(slice(out,begin,end-begin)?);put(out,where_,digest.as_slice())?;
  }directories+=1;
 }ensure(directories==1,"expected one ad-hoc CodeDirectory")
}
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String>{
 if let Some(e)=super::linker::APPLE_STOCK_VALIDATION_ERROR{return Err(bad(e));}
 let digest=format!("{:x}",Sha256::digest(TEMPLATE));ensure(digest==SHA.trim(),"embedded runtime digest mismatch")?;ensure(!NOTICES.is_empty(),"runtime notices missing")?;prepare_with(TEMPLATE,bytes)
}
pub(super) fn prepare_with(template:&[u8],bytes:&[u8])->Result<Vec<u8>,String>{
 let t=Mach::parse(template,2)?;let o=Mach::parse(bytes,1)?;let slots=[t.section("__TEXT","__wangrx")?,t.section("__WANG_RO","__wangro")?,t.section("__DATA","__wangrw")?];slot_check(&t,slots)?;
 let mut out=template.to_vec();let mut cursor=[16usize,0,0];let mut places=BTreeMap::new();let mut seen_kind=BTreeSet::new();let mut object_ranges:Vec<(usize,usize)>=Vec::new();
 for (i,s) in o.sections.iter().enumerate(){let kind=match(s.seg.as_str(),s.name.as_str()){("__TEXT","__text")=>0,("__TEXT","__const")=>1,("__DATA","__data")=>2,_=>return Err(bad(format!("unsupported object section {}/{}",s.seg,s.name)))};ensure(seen_kind.insert(kind)&&s.flags==[0x80000400,0,0][kind]&&s.alignment<=14,"duplicate/unsupported object section flags/alignment")?;let end=add(s.off,s.size)?;for (a,b) in &object_ranges{ensure(end<=*a||s.off>=*b,"overlapping object section data")?;}object_ranges.push((s.off,end));let slot=slots[kind];let pos=align(cursor[kind],1usize<<s.alignment)?;let finish=add(pos,s.size)?;ensure(finish<=SLOT,"fixed slot capacity exceeded")?;let va=va_add(slot.va,pos as u64)?;let off=add(slot.off,pos)?;put(&mut out,off,slice(bytes,s.off,s.size)?)?;places.insert(i+1,Place{va,off,source_va:s.va,size:s.size,kind});cursor[kind]=finish;}
 ensure(seen_kind.contains(&0),"generated text missing")?;let mut runtime=BTreeMap::new();for s in &t.symbols{if s.typ&0xe==0xe&&s.typ&1!=0{ensure(runtime.insert(s.name.as_str(),s.val).is_none(),"duplicate runtime symbol")?;}}
 for (index,p) in &places{let s=&o.sections[*index-1];if s.nrel==0{continue;}ensure(p.kind==0,"non-code relocation unsupported")?;let mut rels=BTreeMap::new();
  for i in 0..s.nrel{let q=add(s.rel,mul(i,8)?)?;let offset=u32at(bytes,q)? as usize;let w=u32at(bytes,q+4)?;let sn=(w&0xffffff)as usize;let pc=(w>>24)&1;let length=(w>>25)&3;let ext=(w>>27)&1;let typ=w>>28;ensure(offset%4==0&&add(offset,4)?<=p.size&&length==2&&ext==1&&matches!(typ,2|5|6),"unsupported relocation shape")?;ensure(rels.insert(offset,(sn,pc,typ)).is_none(),"duplicate relocation offset")?;}
  for (&offset,&(sn,pc,typ)) in &rels{let target=symbol_addr(&o,&places,&runtime,sn)?;let at=va_add(p.va,offset as u64)?;let where_=add(p.off,offset)?;let inst=u32at(&out,where_)?;
   match typ{
    2=>{ensure(pc==1&&inst&0x7c000000==0x14000000&&inst&0x03ffffff==0,"BR26 instruction")?;let delta=target as i128-at as i128;ensure(delta%4==0&&(-(1i128<<27)..(1i128<<27)).contains(&delta),"BR26 overflow")?;let code=inst|(((delta/4)as u32)&0x03ffffff);put(&mut out,where_,&code.to_le_bytes())?;},
    5=>{ensure(pc==1&&rels.get(&add(offset,4)?)==Some(&(sn,0,6)),"GOT page pair")?;let next=add(where_,4)?;let ldr=u32at(&out,next)?;ensure(inst&0x9f000000==0x90000000&&inst&0x60ffffe0==0&&ldr&0xffc00000==0xf9400000&&(ldr>>10)&0xfff==0&&(inst&31)==((ldr>>5)&31),"GOT pair instruction")?;let delta=(target>>12)as i128-(at>>12)as i128;ensure((-(1i128<<20)..(1i128<<20)).contains(&delta),"ADRP overflow")?;let imm=(delta as u32)&0x1fffff;let adrp=inst|((imm&3)<<29)|((imm>>2)<<5);let addend=0x91000000|(((target&0xfff)as u32)<<10)|(ldr&0x3ff);put(&mut out,where_,&adrp.to_le_bytes())?;put(&mut out,next,&addend.to_le_bytes())?;},
    6=>{ensure(pc==0&&offset>=4&&rels.get(&(offset-4))==Some(&(sn,1,5)),"orphan GOT offset")?;},_=>return Err(bad("unsupported relocation")),
   }
  }
 }
 // Carry exact open-source runtime notice in read-only signed bytes. A
 // separately copied executable does not depend on an adjacent license file.
 let notice_at=add(cursor[1],1)?;let notice_end=add(notice_at,NOTICES.len())?;ensure(!NOTICES.is_empty()&&notice_end<=SLOT,"read-only notice slot overflow")?;
 put(&mut out,add(slots[1].off,cursor[1])?,&[0])?;put(&mut out,add(slots[1].off,notice_at)?,NOTICES)?;
 let mut mains=o.symbols.iter().enumerate().filter(|(_,s)|s.name=="_main"&&s.typ&0xe==0xe);let (i,s)=mains.next().ok_or_else(||bad("generated main missing"))?;ensure(mains.next().is_none()&&places.get(&(s.sec as usize)).map(|p|p.kind)==Some(0),"ambiguous/non-code main")?;let entry=symbol_addr(&o,&places,&runtime,i)?;let rx=slots[0];let delta=sub(entry,rx.va)?;ensure(delta%4==0&&(16..SLOT as u64).contains(&delta),"entry outside RX")?;let branch=0x14000000|((delta/4)as u32);put(&mut out,rx.off,&branch.to_le_bytes())?;
 let c=t.command(0x80000028)?;ensure(c.size==24&&u64at(template,c.off+8)?==rx.off as u64,"LC_MAIN entry mismatch")?;sign(&t,&mut out)?;Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(source:&str)->Vec<u8>{
        let build=crate::tests::in_memory_build(source);
        crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap().compile().unwrap().0
    }
    #[test]
    fn apple_stock_actual_cranelift_relocation_and_signed_notice(){
        let obj=object("fn main(){Io.Println(\"stock\");}");let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(NOTICES.len()).any(|b|b==NOTICES));
        let o=Mach::parse(&obj,1).unwrap();let text=o.section("__TEXT","__text").unwrap();assert!(text.nrel>2);
        let mut unsupported=obj.clone();let word=u32at(&obj,text.rel+4).unwrap();put(&mut unsupported,text.rel+4,&(word&0x0fffffff).to_le_bytes()).unwrap();assert!(prepare(&unsupported).unwrap_err().contains("unsupported"));
        let mut invalid=obj.clone();let off=(0..text.nrel).find_map(|i|{let q=text.rel+i*8;let w=u32at(&obj,q+4).ok()?;if w>>28==6{Some(u32at(&obj,q).ok()? as usize)}else{None}}).unwrap();let inst=u32at(&obj,text.off+off).unwrap();put(&mut invalid,text.off+off,&(inst|(1<<10)).to_le_bytes()).unwrap();assert!(prepare(&invalid).unwrap_err().contains("GOT pair"));
        let mut overlapping=obj.clone();let first=u32at(&obj,text.rel).unwrap();put(&mut overlapping,text.rel+8,&first.to_le_bytes()).unwrap();assert!(prepare(&overlapping).is_err());
    }
    #[test]
    fn apple_stock_capacity_and_template_hash_wx_reject(){
        let obj=object("fn main(){}");assert!(prepare_with(&TEMPLATE[..32],&obj).is_err());
        let t=Mach::parse(TEMPLATE,2).unwrap();let rx=t.section("__TEXT","__wangrx").unwrap();let mut tamper=TEMPLATE.to_vec();tamper[rx.off+16]^=1;assert!(prepare_with(&tamper,&obj).unwrap_err().contains("CodeDirectory"));
        let mut wx=TEMPLATE.to_vec();let cmd=t.commands.iter().find(|c|c.cmd==0x19&&str_fixed(TEMPLATE,c.off+8).unwrap()=="__TEXT").unwrap();put(&mut wx,cmd.off+56,&7u32.to_le_bytes()).unwrap();assert!(prepare_with(&wx,&obj).is_err());
        let large=object(&format!("fn main(){{Io.Println(\"{}\");}}","a".repeat(SLOT+1)));assert!(prepare(&large).unwrap_err().contains("capacity"));
    }
}
