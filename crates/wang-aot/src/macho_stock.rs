//! Bounded compiler-owned Apple arm64 PIE scalable virtual-slot linker.
//! Exact Cranelift BR26 and paired GOT_LOAD_PAGE21/OFF12 only. No updater,
//! arbitrary external symbol/absolute pointer, host tool discovery or fallback.
use std::collections::{BTreeMap, BTreeSet};
use sha2::{Digest, Sha256};
const LIMIT: usize = 16 * 1024 * 1024;
// Exactly one 32-bit relocation per aligned user instruction, and the
// first 16 RX bytes are the entry trampoline, not object instructions.
const MAX_USER_RELOCS:usize=(MAX_SLOT-16)/4;
fn relocation_bound(kind:u32,section:&Section)->Result<(),String>{
 ensure(section.size<=LIMIT,"section size bound")?;
 if kind==1 {
  if section.nrel!=0 {
   ensure(section.seg=="__TEXT"&&section.name=="__text","non-code relocation unsupported")?;
   ensure(section.nrel<=section.size/4&&section.nrel<=MAX_USER_RELOCS,"user relocation count bound")?;
  }
 }else{ensure(section.nrel<=65536,"template relocation count bound")?;}
 Ok(())
}

const WINDOW_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-window.macho");
const WINDOW_SHA:&str=include_str!("../assets/runtime-arm64-macos-window.sha256");
const WINDOW_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-window-NOTICES.txt");
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-arm64-macos.macho");
const SHA: &str = include_str!("../assets/runtime-arm64-macos.sha256");
const NOTICES: &[u8] = include_bytes!("../assets/stock-apple-NOTICES.txt");
const GUI_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-gui.macho");
const GUI_SHA:&str=include_str!("../assets/runtime-arm64-macos-gui.sha256");
const GUI_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-gui-NOTICES.txt");
const SECURE_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-secure.macho");
const SECURE_SHA:&str=include_str!("../assets/runtime-arm64-macos-secure.sha256");
const SECURE_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-secure-NOTICES.txt");
const COMBINED_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-gui-secure.macho");
const COMBINED_SHA:&str=include_str!("../assets/runtime-arm64-macos-gui-secure.sha256");
const COMBINED_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-gui-secure-NOTICES.txt");
const GUI_FONT_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-gui-font.macho");
const GUI_FONT_SHA:&str=include_str!("../assets/runtime-arm64-macos-gui-font.sha256");
const GUI_FONT_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-gui-font-NOTICES.txt");
const FONT_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-font.macho");
const FONT_SHA:&str=include_str!("../assets/runtime-arm64-macos-font.sha256");
const FONT_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-font-NOTICES.txt");
const FONT_SECURE_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-font-secure.macho");
const FONT_SECURE_SHA:&str=include_str!("../assets/runtime-arm64-macos-font-secure.sha256");
const FONT_SECURE_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-font-secure-NOTICES.txt");
const GUI_FONT_SECURE_TEMPLATE:&[u8]=include_bytes!("../assets/runtime-arm64-macos-gui-font-secure.macho");
const GUI_FONT_SECURE_SHA:&str=include_str!("../assets/runtime-arm64-macos-gui-font-secure.sha256");
const GUI_FONT_SECURE_NOTICES:&[u8]=include_bytes!("../assets/stock-apple-gui-font-secure-NOTICES.txt");
#[derive(Clone,Copy)] enum Profile{Ordinary,Window,Gui,Secure,Combined,Font,GuiFont,FontSecure,GuiFontSecure}
impl Profile{
 fn gui(self)->bool{matches!(self,Self::Gui|Self::Combined|Self::GuiFont|Self::GuiFontSecure)}
 fn secure(self)->bool{matches!(self,Self::Secure|Self::Combined|Self::FontSecure|Self::GuiFontSecure)}
 fn font(self)->bool{matches!(self,Self::Font|Self::GuiFont|Self::FontSecure|Self::GuiFontSecure)}
 fn notices(self)->&'static[u8]{match self{Self::Window=>WINDOW_NOTICES,Self::Ordinary=>NOTICES,Self::Gui=>GUI_NOTICES,Self::Secure=>SECURE_NOTICES,Self::Combined=>COMBINED_NOTICES,Self::Font=>FONT_NOTICES,Self::GuiFont=>GUI_FONT_NOTICES,Self::FontSecure=>FONT_SECURE_NOTICES,Self::GuiFontSecure=>GUI_FONT_SECURE_NOTICES}}
 fn dylibs(self)->&'static[&'static str]{match self{Self::Window=>&[
    "/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation",
    "/System/Library/Frameworks/AppKit.framework/Versions/C/AppKit",
    "/System/Library/Frameworks/CoreGraphics.framework/Versions/A/CoreGraphics",
    "/usr/lib/libSystem.B.dylib",
    "/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation",
    "/usr/lib/libobjc.A.dylib"],
 Self::Ordinary|Self::Secure=>&["/usr/lib/libSystem.B.dylib"],Self::Font|Self::FontSecure=>&["/usr/lib/libc++.1.dylib","/usr/lib/libSystem.B.dylib"],Self::GuiFont|Self::GuiFontSecure=>&["/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation","/System/Library/Frameworks/Metal.framework/Versions/A/Metal","/usr/lib/libc++.1.dylib","/usr/lib/libSystem.B.dylib","/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation","/usr/lib/libobjc.A.dylib"],Self::Gui|Self::Combined=>&["/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation","/System/Library/Frameworks/Metal.framework/Versions/A/Metal","/usr/lib/libSystem.B.dylib","/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation","/usr/lib/libobjc.A.dylib"]}}
}

fn bad(s: impl std::fmt::Display) -> String { format!("stock Apple Mach-O: {s}") }
fn ensure(ok: bool, s: impl std::fmt::Display) -> Result<(), String> { if ok { Ok(()) } else { Err(bad(s)) } }
fn add(a: usize, b: usize) -> Result<usize,String> { a.checked_add(b).ok_or_else(||bad("offset overflow")) }
fn mul(a: usize, b: usize) -> Result<usize,String> { a.checked_mul(b).ok_or_else(||bad("size overflow")) }
fn us(n:u64)->Result<usize,String>{usize::try_from(n).map_err(|_|bad("offset too large"))}
fn sub(a:u64,b:u64)->Result<u64,String>{a.checked_sub(b).ok_or_else(||bad("address underflow"))}
fn va_add(a:u64,b:u64)->Result<u64,String>{a.checked_add(b).ok_or_else(||bad("address overflow"))}
fn slice(d:&[u8], p:usize, n:usize)->Result<&[u8],String>{d.get(p..add(p,n)?).ok_or_else(||bad("truncated range"))}
fn put(d:&mut[u8],p:usize,b:&[u8])->Result<(),String>{d.get_mut(p..add(p,b.len())?).ok_or_else(||bad("write outside image"))?.copy_from_slice(b);Ok(())}
fn u32at(d:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_le_bytes(slice(d,p,4)?.try_into().unwrap()))}
fn u64at(d:&[u8],p:usize)->Result<u64,String>{Ok(u64::from_le_bytes(slice(d,p,8)?.try_into().unwrap()))}
fn be32(d:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_be_bytes(slice(d,p,4)?.try_into().unwrap()))}
fn be64(d:&[u8],p:usize)->Result<u64,String>{Ok(u64::from_be_bytes(slice(d,p,8)?.try_into().unwrap()))}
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
    for k in 0..ns { let q=add(p+72,mul(k,80)?)?;let s=Section{name:str_fixed(raw,q)?,seg:str_fixed(raw,q+16)?,va:u64at(raw,q+32)?,size:us(u64at(raw,q+40)?)?,off:u32at(raw,q+48)? as usize,alignment:u32at(raw,q+52)?,rel:u32at(raw,q+56)? as usize,nrel:u32at(raw,q+60)? as usize,flags:u32at(raw,q+64)?,segment:ix};relocation_bound(expected,&s)?;if !matches!(s.flags&0xff,1|0x0c|0x12){slice(raw,s.off,s.size)?;}slice(raw,s.rel,mul(s.nrel,8)?)?;x.sections.push(s);}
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
const PAGE:usize=16384;
const MAX_SLOT:usize=4*1024*1024;
const SLOT_NAMES:[(&str,&str);3]=[("__WANG_RX","__wangrx"),("__WANG_RO","__wangro"),("__WANG_RW","__wangrw")];
fn slots<'a>(t:&'a Mach<'_>)->Result<[&'a Section;3],String>{Ok([t.section(SLOT_NAMES[0].0,SLOT_NAMES[0].1)?,t.section(SLOT_NAMES[1].0,SLOT_NAMES[1].1)?,t.section(SLOT_NAMES[2].0,SLOT_NAMES[2].1)?])}
fn kind(s:&Section)->Result<usize,String>{match(s.seg.as_str(),s.name.as_str()){("__TEXT","__text")=>Ok(0),("__TEXT","__const")=>Ok(1),("__DATA","__data")=>Ok(2),_=>Err(bad(format!("unsupported object section {}/{}",s.seg,s.name)))}}
// Failure-only bounded metadata. The existing allocation and admission path
// remains authoritative; later malformed section metadata cannot replace
// the original capacity failure or expose source/symbol bytes.
fn slot_capacity_diagnostic(o:&Mach<'_>,profile:Profile,failed:usize,stage:&str)->String{
 let name=match profile{Profile::Ordinary=>"ordinary",Profile::Window=>"window",Profile::Gui=>"gui",Profile::Secure=>"secure",Profile::Combined=>"gui-secure",Profile::Font=>"font",Profile::GuiFont=>"gui-font",Profile::FontSecure=>"font-secure",Profile::GuiFontSecure=>"gui-font-secure"};
 let kinds=["RX","RO","RW"];let initial=[16usize,0,0];
 let summary=format!("slot capacity exceeded; profile={name}; stage={stage}; failed_slot={}; max_slot_bytes={MAX_SLOT}; page_bytes={PAGE}; object_image_limit_bytes={LIMIT}",kinds[failed]);
 let details=(||->Result<String,String>{
  let mut present=[false;3];let mut raw=[0usize;3];let mut alignment=[0u32;3];
  let mut start=initial;let mut end=initial;
  for s in &o.sections{
   let k=kind(s)?;
   ensure(!present[k]&&s.flags==[0x80000400,0,0][k]&&s.alignment<=14,"invalid diagnostic section metadata")?;
   present[k]=true;raw[k]=s.size;alignment[k]=s.alignment;
   start[k]=align(initial[k],1usize<<s.alignment)?;end[k]=add(start[k],s.size)?;
  }
  ensure(present[0],"diagnostic missing text")?;
  let notice=[0usize,profile.notices().len(),0];let nul=[0usize,1,0];
  let mut detail=String::new();
  for k in 0..3{
   let payload=add(add(end[k],nul[k])?,notice[k])?;
   let rounded=align(payload,PAGE)?.max(PAGE);
   detail.push_str(&format!("; {}: present={}, raw_bytes={}, alignment_log2={}, start_bytes={}, aligned_end_bytes={}, trampoline_bytes={}, notice_bytes={}, notice_nul_bytes={}, rounded_bytes={}",kinds[k],present[k],raw[k],alignment[k],start[k],end[k],initial[k],notice[k],nul[k],rounded));
  }
  Ok(detail)
 })();
 match details{Ok(detail)=>bad(format!("{summary}{detail}")),Err(_)=>bad(format!("{summary}; section_details=unavailable"))}
}
fn required_sizes_profile(o:&Mach<'_>,profile:Profile)->Result<[usize;3],String>{let mut cursor=[16,0,0];let mut seen=BTreeSet::new();for s in &o.sections{let k=kind(s)?;ensure(seen.insert(k)&&s.flags==[0x80000400,0,0][k]&&s.alignment<=14,"duplicate/unsupported object section flags/alignment")?;let end=add(align(cursor[k],1usize<<s.alignment)?,s.size)?;if end>MAX_SLOT{return Err(slot_capacity_diagnostic(o,profile,k,"raw_end"));}cursor[k]=end;}ensure(seen.contains(&0),"generated text missing")?;cursor[1]=add(add(cursor[1],1)?,profile.notices().len())?;let mut sizes=[0;3];for i in 0..3{sizes[i]=align(cursor[i],PAGE)?.max(PAGE);if sizes[i]>MAX_SLOT{return Err(slot_capacity_diagnostic(o,profile,i,"page_round"));}}Ok(sizes)}
fn validate_template_profile(t:&Mach<'_>,original:bool,profile:Profile)->Result<(),String>{
 ensure(t.flags&0x200000!=0&&t.flags&0x20000==0,"PIE/NX stack required")?;let build=t.command(0x32)?;ensure(build.size>=24&&u32at(t.raw,build.off+8)?==1&&u32at(t.raw,build.off+12)?==super::targets::APPLE_STOCK_MINIMUM_BUILD_VERSION&&u32at(t.raw,build.off+16)?>=super::targets::APPLE_STOCK_MINIMUM_BUILD_VERSION&&add(24,mul(u32at(t.raw,build.off+20)? as usize,8)?)?==build.size,"unexpected Apple deployment load command")?;ensure(t.dylibs()?.iter().map(String::as_str).eq(profile.dylibs().iter().copied()),"unexpected system dylib import profile")?;ensure(!t.commands.iter().any(|c|c.cmd==0x8000001c),"unexpected rpath")?;
 let dy=t.command(0xe)?;let off=u32at(t.raw,dy.off+8)? as usize;ensure(off>=12&&off<dy.size&&cstr(t.raw,add(dy.off,off)?,add(dy.off,dy.size)?)?=="/usr/lib/dyld","unexpected system interpreter")?;
 let slots=slots(t)?;let text=t.segments.iter().find(|s|s.name=="__TEXT").ok_or_else(||bad("text segment missing"))?;let rx=&slots[0];let first=rx.segment;ensure(first>=2&&first+4==t.segments.len()&&t.segments[first+3].name=="__LINKEDIT","expected last contiguous user segments and LinkEdit")?;ensure(text.off==0&&text.prot==5&&text.max==5,"entry segment mismatch")?;
 let mut vm_ranges=Vec::new();let mut file_ranges=Vec::new();for s in &t.segments{ensure(s.prot&6!=6&&s.max&6!=6&&s.prot&!7==0&&s.max&!7==0,"W+X or invalid segment protections")?;let end=va_add(s.va,s.size)?;if s.size>0{ensure(s.va%PAGE as u64==0&&s.size%PAGE as u64==0,"VM segment page bounds")?;for(a,b)in &vm_ranges{ensure(end<=*a||s.va>=*b,"overlapping VM segments")?;}vm_ranges.push((s.va,end));}if s.files>0{let end=add(s.off,s.files)?;ensure(s.off%PAGE==0&&s.va%PAGE as u64==0,"file segment page bounds")?;for(a,b)in &file_ranges{ensure(end<=*a||s.off>=*b,"overlapping file segments")?;}file_ranges.push((s.off,end));}}
 for (i,s) in slots.iter().enumerate(){let seg=&t.segments[s.segment];let next=&t.segments[s.segment+1];ensure(s.segment==first+i&&s.va==seg.va&&s.off==seg.off&&s.size==seg.files&&s.size as u64==seg.size&&s.size>=PAGE&&s.size<=MAX_SLOT&&s.size%PAGE==0&&(!original||s.size==PAGE)&&s.va%PAGE as u64==0&&s.off%PAGE==0&&seg.prot==[5,1,3][i]&&seg.max==[5,1,3][i]&&s.nrel==0&&s.flags==[0x80000400,0,0][i]&&add(seg.off,seg.files)?==next.off&&va_add(seg.va,seg.size)?<=next.va,"slot segment/domain/protection mismatch")?;ensure(t.sections.iter().filter(|sec|sec.segment==s.segment).count()==1,"expected one user section")?;}
 let fix=t.command(0x80000034)?;ensure(fix.size==16,"chained fixup command")?;let b=slice(t.raw,u32at(t.raw,fix.off+8)? as usize,u32at(t.raw,fix.off+12)? as usize)?;ensure(u32at(b,0)?==0,"fixup version")?;let st=u32at(b,4)? as usize;let count=u32at(b,st)? as usize;ensure(count==t.segments.len(),"fixup segment count")?;for i in first..count{ensure(u32at(b,add(add(st,4)?,mul(i,4)?)?)?==0,"dyld fixup in user/linkedit segment")?;}
 let main=t.command(0x80000028)?;let off=us(u64at(t.raw,main.off+8)?)?;ensure(main.size==24&&off<rx.off&&off+4<=text.files,"runtime entry extent")?;let inst=u32at(t.raw,off)?;let delta=(((inst&0x03ffffff)as i32)<<6>>6) as i128*4;ensure(inst&0xfc000000==0x14000000&&text.va as i128+off as i128+delta==rx.va as i128,"entry stub does not branch to user RX")?;Ok(())
}
#[derive(Clone)] struct SignatureData{cmd:usize,offset:usize,size:usize,header:Vec<u8>,page:usize}
fn signature_data(t:&Mach<'_>)->Result<SignatureData,String>{
 let c=t.command(0x1d)?;ensure(c.size==16,"signature command")?;let off=u32at(t.raw,c.off+8)? as usize;let size=u32at(t.raw,c.off+12)? as usize;ensure(add(off,size)?==t.raw.len(),"signature final extent")?;let blob=slice(t.raw,off,size)?;let length=be32(blob,4)? as usize;ensure(be32(blob,0)?==0xfade0cc0&&length<=size&&be32(blob,8)?==1&&be32(blob,12)?==0&&be32(blob,16)?==20,"signature superblob")?;let cd=slice(blob,20,length.checked_sub(20).ok_or_else(||bad("signature length"))?)?;
 let clen=be32(cd,4)? as usize;let version=be32(cd,8)?;let flags=be32(cd,12)?;let hashoff=be32(cd,16)? as usize;let identoff=be32(cd,20)? as usize;let special=be32(cd,24)?;let nslots=be32(cd,28)? as usize;let limit=be32(cd,32)? as usize;let meta=slice(cd,36,4)?;let shift=meta[3];ensure(be32(cd,0)?==0xfade0c02&&clen==cd.len()&&clen>=88&&identoff>=88&&identoff<hashoff&&be32(cd,44)?==0&&be32(cd,48)?==0&&be32(cd,56)?==0&&be32(cd,60)?==0&&version==0x20400&&flags&2!=0&&special==0&&meta[0]==32&&meta[1]==2&&meta[2]==0&&(12..=16).contains(&shift),"unsupported ad-hoc CodeDirectory")?;let ident=cstr(cd,identoff,hashoff)?;ensure(!ident.is_empty(),"empty signing identifier")?;let text=t.segments.iter().find(|s|s.name=="__TEXT").ok_or_else(||bad("signed text missing"))?;ensure(be64(cd,64)?==0&&be64(cd,72)?>0&&be64(cd,72)?<=text.files as u64&&be64(cd,80)?==1,"unexpected CodeDirectory executable segment metadata")?;let page=1usize<<shift;ensure(limit==off&&nslots==align(limit,page)?/page&&add(hashoff,mul(nslots,32)?)?==clen,"CodeDirectory hash extent")?;
 for j in 0..nslots{let begin=mul(j,page)?;let end=add(begin,page)?.min(limit);let where_=add(hashoff,mul(j,32)?)?;let prior=Sha256::digest(slice(t.raw,begin,end-begin)?);ensure(slice(cd,where_,32)?==prior.as_slice(),"invalid original template CodeDirectory hash")?;}
 Ok(SignatureData{cmd:c.off,offset:off,size,header:slice(cd,0,hashoff)?.to_vec(),page})
}
fn set32(out:&mut[u8],p:usize,n:usize)->Result<(),String>{put(out,p,&u32::try_from(n).map_err(|_|bad("Mach-O 32-bit field overflow"))?.to_le_bytes())}
fn set64(out:&mut[u8],p:usize,n:usize)->Result<(),String>{put(out,p,&u64::try_from(n).map_err(|_|bad("Mach-O 64-bit field overflow"))?.to_le_bytes())}
fn setbe32(out:&mut[u8],p:usize,n:usize)->Result<(),String>{put(out,p,&u32::try_from(n).map_err(|_|bad("CodeDirectory 32-bit field overflow"))?.to_be_bytes())}
struct ExpandedSignature{off:usize,size:usize,blob_len:usize,header:Vec<u8>,page:usize}
fn expand(t:&Mach<'_>,sizes:[usize;3],profile:Profile)->Result<(Vec<u8>,ExpandedSignature),String>{
 validate_template_profile(t,true,profile)?;let old=signature_data(t)?;let slots=slots(t)?;let first=slots[0].segment;let link=&t.segments[first+3];ensure(old.offset>=link.off&&add(link.off,link.files)?==t.raw.len()&&old.offset+old.size==t.raw.len(),"LinkEdit/signature extent")?;
 let mut inserts=[(0usize,0usize);3];for i in 0..3{let s=slots[i];let next=&t.segments[s.segment+1];ensure(sizes[i]>=PAGE&&sizes[i]%PAGE==0&&sizes[i]<=MAX_SLOT&&va_add(s.va,sizes[i] as u64)?<=next.va,"slot virtual capacity exceeded")?;inserts[i]=(add(s.off,PAGE)?,sizes[i]-PAGE);}
 let shift=|pos:usize|->Result<usize,String>{if pos==0{return Ok(0);}let mut n=pos;for(at,delta)in inserts{if pos>=at{n=add(n,delta)?;}}Ok(n)};
 let off=shift(old.offset)?;let count=align(off,old.page)?/old.page;let cd_len=add(old.header.len(),mul(count,32)?)?;let blob_len=add(20,cd_len)?;let size=align(blob_len,16)?;let total=add(off,size)?;ensure(total<=LIMIT,"expanded image capacity exceeded")?;
 let mut out=Vec::with_capacity(total);let mut cursor=0;for(at,n)in inserts{ensure(cursor<=at&&at<=old.offset,"invalid template insertion")?;out.extend_from_slice(slice(t.raw,cursor,at-cursor)?);out.resize(add(out.len(),n)?,0);cursor=at;}out.extend_from_slice(slice(t.raw,cursor,old.offset-cursor)?);ensure(out.len()==off,"expanded signature start")?;out.resize(total,0);
 let link_off=shift(link.off)?;let link_files=total.checked_sub(link_off).ok_or_else(||bad("LinkEdit file bounds"))?;
 let move_link=|out:&mut[u8],p:usize|->Result<(),String>{let n=u32at(t.raw,p)? as usize;if n>0{ensure(n>=link.off&&n<=old.offset,"offset outside original LinkEdit")?;set32(out,p,shift(n)?)?;}Ok(())};
 for c in &t.commands{let p=c.off;match c.cmd{
  0x19=>{let name=str_fixed(t.raw,p+8)?;let oldoff=us(u64at(t.raw,p+40)?)?;set64(&mut out,p+40,shift(oldoff)?)?;let n=u32at(t.raw,p+64)? as usize;if let Some(i)=SLOT_NAMES.iter().position(|(seg,_)|*seg==name.as_str()){ensure(n==1,"user segment section count")?;set64(&mut out,p+32,sizes[i])?;set64(&mut out,p+48,sizes[i])?;set64(&mut out,p+72+40,sizes[i])?;}else if name=="__LINKEDIT"{ensure(n==0,"LinkEdit sections")?;set64(&mut out,p+32,align(link_files,PAGE)?)?;set64(&mut out,p+48,link_files)?;}
   for k in 0..n{let q=add(p+72,mul(k,80)?)?;set32(&mut out,q+48,shift(u32at(t.raw,q+48)? as usize)?)?;set32(&mut out,q+56,shift(u32at(t.raw,q+56)? as usize)?)?;}}
  2=>{ensure(c.size==24,"symbol table extent")?;move_link(&mut out,p+8)?;move_link(&mut out,p+16)?;},
  0xb=>{ensure(c.size==80,"dynamic symbol table extent")?;for i in [32,40,48,56,64,72]{move_link(&mut out,p+i)?;}},
  0x80000034|0x80000033|0x26|0x29=>{ensure(c.size==16,"linkedit data command extent")?;let at=u32at(t.raw,p+8)? as usize;let n=u32at(t.raw,p+12)? as usize;ensure(at>=link.off&&add(at,n)?<=old.offset,"linkedit record bounds")?;move_link(&mut out,p+8)?;},
  0x1d=>{ensure(p==old.cmd,"signature identity")?;set32(&mut out,p+8,off)?;set32(&mut out,p+12,size)?;},
  0xe|0x1b|0x32|0x2a|0x80000028|0xc=>{},_=>return Err(bad(format!("unsupported scalable Mach-O load command {:#x}",c.cmd))),}}
 let mut header=old.header;setbe32(&mut header,4,cd_len)?;setbe32(&mut header,28,count)?;setbe32(&mut header,32,off)?;Ok((out,ExpandedSignature{off,size,blob_len,header,page:old.page}))
}
fn sign_expanded(out:&mut[u8],data:ExpandedSignature,profile:Profile)->Result<(),String>{
 ensure(add(data.off,data.size)?==out.len(),"new signature extent")?;let mut blob=vec![0;data.size];for(p,n)in [(0,0xfade0cc0),(4,data.blob_len),(8,1),(12,0),(16,20)]{setbe32(&mut blob,p,n)?;}put(&mut blob,20,&data.header)?;let mut pos=add(20,data.header.len())?;for begin in (0..data.off).step_by(data.page){let end=add(begin,data.page)?.min(data.off);let hash=Sha256::digest(slice(out,begin,end-begin)?);put(&mut blob,pos,hash.as_slice())?;pos=add(pos,32)?;}ensure(pos==data.blob_len,"new signature hash extent")?;put(out,data.off,&blob)?;let parsed=Mach::parse(out,2)?;validate_template_profile(&parsed,false,profile)?;signature_data(&parsed)?;Ok(())
}

#[derive(Clone,Copy)] struct Place{va:u64,off:usize,source_va:u64,size:usize,kind:usize}
#[derive(Clone,Copy)] struct RuntimeSymbol{address:u64,executable_instruction:bool}
// Only exact compiler declarations and target-valid typed dispatchers are
// admitted to user-object relocation. Global runtime implementation helpers
// are not an ABI, even when their names begin with wang_.
fn public_runtime_imports(profile:Profile)->Result<BTreeSet<String>,String>{
 let catalog=super::Runtime::catalog(cranelift_codegen::ir::types::I64,cranelift_codegen::isa::CallConv::AppleAarch64,false,false)?;
 let mut names:BTreeSet<String>=catalog.imports.into_iter().map(|i|i.name).collect();
 names.extend(["wang_capture_args","wang_posix_fs","wang_posix_os","wang_posix_net","wang_posix_recv_into","wang_posix_tcp_ready","wang_posix_udp_window","wang_posix_private_reader","wang_posix_atomic","wang_posix_server","wang_posix_sync","wang_frame_codec","wang_darwin_exec"].into_iter().map(str::to_owned));
 names.extend(super::logging::LOG_RUNTIME_ABI.iter().map(|(name,_,_)|(*name).to_owned()));
 if profile.secure(){names.extend(super::secure_stock_abi::declarations().map(|(name,_)|name.to_owned()));}
 if matches!(profile,Profile::Window){names.extend(super::win_cpu_window_stock::declarations().map(|(name,_)|name.to_owned()));}
 if profile.gui(){names.extend(super::gui_stock_abi::declarations().map(|(name,_)|name.to_owned()));}
 if profile.font(){names.extend(super::font_stock_abi::declarations().map(|(name,_)|name.to_owned()));}
 names.retain(|n|n.starts_with("wang_")&&!n.starts_with("wang_ffi_resolve")&&n!="wang_ptr_resolve"&&!n.starts_with("wang_plugin"));
 Ok(names.into_iter().map(|name|format!("_{name}")).collect())
}
fn stock_anchor(name:&str)->bool{matches!(name,"_wang_stock_rx_slot"|"_wang_stock_ro_slot"|"_wang_stock_rw_slot")}
fn symbol_addr(o:&Mach<'_>,places:&BTreeMap<usize,Place>,runtime:&BTreeMap<&str,RuntimeSymbol>,index:usize)->Result<u64,String>{let s=o.symbols.get(index).ok_or_else(||bad("symbol index"))?;let typ=s.typ&0xe;
 ensure(s.typ&0xe0==0,"debug/STAB symbol is not a relocation target")?;
 if typ==0xe {let p=places.get(&(s.sec as usize)).ok_or_else(||bad("symbol section"))?;let delta=sub(s.val,p.source_va)?;ensure(delta<=p.size as u64,"symbol section bounds")?;return va_add(p.va,delta);}
 ensure(typ==0&&s.typ&1!=0&&s.sec==0&&s.val==0,"unsupported undefined/common symbol metadata")?;
 ensure(!stock_anchor(&s.name),"private stock anchor import")?;
 ensure(s.name.starts_with("_wang_")&&!s.name.starts_with("_wang_ffi_resolve")&&s.name!="_wang_ptr_resolve"&&!s.name.starts_with("_wang_plugin"),format!("external symbol {} requires CWANG=1",s.name))?;
 runtime.get(s.name.as_str()).map(|r|r.address).ok_or_else(||bad(format!("unsupported runtime symbol {}",s.name)))
}
fn branch_target(o:&Mach<'_>,places:&BTreeMap<usize,Place>,runtime:&BTreeMap<&str,RuntimeSymbol>,index:usize,target:u64)->Result<(),String>{
 let s=o.symbols.get(index).ok_or_else(||bad("branch symbol index"))?;
 let executable=if s.typ&0xe==0xe{let p=places.get(&(s.sec as usize)).ok_or_else(||bad("branch symbol section"))?;p.kind==0&&target.checked_sub(p.va).is_some_and(|d|d%4==0&&d.checked_add(4).is_some_and(|end|end<=p.size as u64))}else{runtime.get(s.name.as_str()).is_some_and(|r|r.address==target&&r.executable_instruction)};
 ensure(executable,"BR26 target outside an actual executable instruction extent")
}
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String>{
 if super::win_cpu_window_stock::requested(bytes).map_err(bad)? {
  if let Some(e)=super::linker::APPLE_WINDOW_STOCK_VALIDATION_ERROR{return Err(bad(e));}
  ensure(format!("{:x}",Sha256::digest(WINDOW_TEMPLATE))==WINDOW_SHA.trim(),"embedded CPU window runtime digest mismatch")?;
  return prepare_with_profile(WINDOW_TEMPLATE,bytes,Profile::Window);
 }
 let gui=super::gui_stock_abi::provider_imports(bytes).map_err(bad)?;
 let secure=super::elf_stock::official_provider_imports(bytes).map_err(bad)?;
 let font=super::font_stock_abi::provider_imports(bytes).map_err(bad)?;
 if font{
  if secure&&gui{if let Some(e)=super::linker::APPLE_GUI_FONT_SECURE_STOCK_VALIDATION_ERROR{return Err(bad(e));}ensure(format!("{:x}",Sha256::digest(GUI_FONT_SECURE_TEMPLATE))==GUI_FONT_SECURE_SHA.trim(),"embedded GUI/font/secure runtime digest mismatch")?;return prepare_with_profile(GUI_FONT_SECURE_TEMPLATE,bytes,Profile::GuiFontSecure);}
  if secure{if let Some(e)=super::linker::APPLE_FONT_SECURE_STOCK_VALIDATION_ERROR{return Err(bad(e));}ensure(format!("{:x}",Sha256::digest(FONT_SECURE_TEMPLATE))==FONT_SECURE_SHA.trim(),"embedded font/secure runtime digest mismatch")?;return prepare_with_profile(FONT_SECURE_TEMPLATE,bytes,Profile::FontSecure);}
  if gui {if let Some(e)=super::linker::APPLE_GUI_FONT_STOCK_VALIDATION_ERROR{return Err(bad(e));}ensure(format!("{:x}",Sha256::digest(GUI_FONT_TEMPLATE))==GUI_FONT_SHA.trim(),"embedded GUI font runtime digest mismatch")?;return prepare_with_profile(GUI_FONT_TEMPLATE,bytes,Profile::GuiFont);}
  if let Some(e)=super::linker::APPLE_FONT_STOCK_VALIDATION_ERROR{return Err(bad(e));}
  ensure(format!("{:x}",Sha256::digest(FONT_TEMPLATE))==FONT_SHA.trim(),"embedded font runtime digest mismatch")?;
  return prepare_with_profile(FONT_TEMPLATE,bytes,Profile::Font);
 }

 if gui&&secure{
  if let Some(e)=super::linker::APPLE_GUI_SECURE_STOCK_VALIDATION_ERROR{return Err(bad(e));}
  ensure(format!("{:x}",Sha256::digest(COMBINED_TEMPLATE))==COMBINED_SHA.trim(),"embedded combined runtime digest mismatch")?;
  return prepare_with_profile(COMBINED_TEMPLATE,bytes,Profile::Combined);
 }
 if gui{
  if let Some(e)=super::linker::APPLE_GUI_STOCK_VALIDATION_ERROR{return Err(bad(e));}
  ensure(format!("{:x}",Sha256::digest(GUI_TEMPLATE))==GUI_SHA.trim(),"embedded GPU runtime digest mismatch")?;
  return prepare_with_profile(GUI_TEMPLATE,bytes,Profile::Gui);
 }
 if secure{
  if let Some(e)=super::linker::APPLE_SECURE_STOCK_VALIDATION_ERROR{return Err(bad(e));}
  ensure(format!("{:x}",Sha256::digest(SECURE_TEMPLATE))==SECURE_SHA.trim(),"embedded secure runtime digest mismatch")?;
  return prepare_with_profile(SECURE_TEMPLATE,bytes,Profile::Secure);
 }
 if let Some(e)=super::linker::APPLE_STOCK_VALIDATION_ERROR{return Err(bad(e));}
 let digest=format!("{:x}",Sha256::digest(TEMPLATE));ensure(digest==SHA.trim(),"embedded runtime digest mismatch")?;prepare_with_profile(TEMPLATE,bytes,Profile::Ordinary)
}
#[cfg(test)] fn required_sizes(o:&Mach<'_>)->Result<[usize;3],String>{required_sizes_profile(o,Profile::Ordinary)}
#[cfg(test)] fn validate_template(t:&Mach<'_>,original:bool)->Result<(),String>{validate_template_profile(t,original,Profile::Ordinary)}
pub(super) fn prepare_with(template:&[u8],bytes:&[u8])->Result<Vec<u8>,String>{prepare_with_profile(template,bytes,Profile::Ordinary)}
fn prepare_with_profile(template:&[u8],bytes:&[u8],profile:Profile)->Result<Vec<u8>,String>{
 let window=super::win_cpu_window_stock::requested(bytes).map_err(bad)?;
 ensure(window==matches!(profile,Profile::Window),"CPU window template/profile mismatch")?;
 let imported_gui=!window&&super::gui_stock_abi::provider_imports(bytes).map_err(bad)?;ensure(imported_gui==profile.gui(),"GUI template/profile mismatch")?;
 let imported_secure=super::elf_stock::official_provider_imports(bytes).map_err(bad)?;ensure(imported_secure==profile.secure(),"secure template/profile mismatch")?;
 let imported_font=super::font_stock_abi::provider_imports(bytes).map_err(bad)?;ensure(imported_font==profile.font(),"font template/profile mismatch")?;
 let t=Mach::parse(template,2)?;let o=Mach::parse(bytes,1)?;let sizes=required_sizes_profile(&o,profile)?;let (mut out,signature)=expand(&t,sizes,profile)?;
 let expanded=Mach::parse(&out,2)?;validate_template_profile(&expanded,false,profile)?;let slots=slots(&expanded)?.map(Clone::clone);drop(expanded);
 let mut cursor=[16usize,0,0];let mut places=BTreeMap::new();let mut seen_kind=BTreeSet::new();let mut object_ranges:Vec<(usize,usize)>=Vec::new();
 for (i,s) in o.sections.iter().enumerate(){let kind=match(s.seg.as_str(),s.name.as_str()){("__TEXT","__text")=>0,("__TEXT","__const")=>1,("__DATA","__data")=>2,_=>return Err(bad(format!("unsupported object section {}/{}",s.seg,s.name)))};ensure(seen_kind.insert(kind)&&s.flags==[0x80000400,0,0][kind]&&s.alignment<=14,"duplicate/unsupported object section flags/alignment")?;let end=add(s.off,s.size)?;for (a,b) in &object_ranges{ensure(end<=*a||s.off>=*b,"overlapping object section data")?;}object_ranges.push((s.off,end));let slot=&slots[kind];let pos=align(cursor[kind],1usize<<s.alignment)?;let finish=add(pos,s.size)?;ensure(finish<=slot.size,"fixed slot capacity exceeded")?;let va=va_add(slot.va,pos as u64)?;let off=add(slot.off,pos)?;put(&mut out,off,slice(bytes,s.off,s.size)?)?;places.insert(i+1,Place{va,off,source_va:s.va,size:s.size,kind});cursor[kind]=finish;}
 ensure(seen_kind.contains(&0),"generated text missing")?;
 let ordinary=if !matches!(profile,Profile::Ordinary){Some(Mach::parse(TEMPLATE,2)?)}else{None};
 let ordinary_exports:BTreeSet<&str>=ordinary.iter().flat_map(|m|m.symbols.iter()).filter(|s|s.typ&0xe==0xe&&s.typ&1!=0).map(|s|s.name.as_str()).collect();
 if profile.font(){
  let mut expected:BTreeSet<String>=ordinary_exports.iter().map(|n|n.to_string()).collect();
  for (sym,_) in super::font_stock_abi::declarations(){ensure(expected.insert(format!("_{sym}")),"font typed export collides with ordinary")?;}
  if profile.gui(){for(sym,_)in super::gui_stock_abi::declarations(){ensure(expected.insert(format!("_{sym}")),"GUI/font typed export collision")?;}}
  if profile.secure(){for(sym,_)in super::secure_stock_abi::declarations(){ensure(expected.insert(format!("_{sym}")),"font/secure typed export collision")?;}}
  let actual:BTreeSet<_>=t.symbols.iter().filter(|s|s.typ&0xe==0xe&&s.typ&1!=0).map(|s|s.name.clone()).collect();ensure(actual==expected,"font profile global export set mismatch")?;
 }
 if matches!(profile,Profile::Combined){
  let mut expected:BTreeSet<String>=ordinary_exports.iter().map(|n|n.to_string()).collect();
  for (sym,_) in super::secure_stock_abi::declarations().chain(super::gui_stock_abi::declarations()){ensure(expected.insert(format!("_{sym}")),"typed export collides with ordinary")?;}
  let actual:BTreeSet<_>=t.symbols.iter().filter(|s|s.typ&0xe==0xe&&s.typ&1!=0).map(|s|s.name.clone()).collect();
  ensure(actual==expected,"combined profile global export set mismatch")?;
 }
 let public=public_runtime_imports(profile)?;
 let mut runtime=BTreeMap::new();for s in &t.symbols{if s.typ&0xe==0xe&&s.typ&1!=0{
  let n=s.name.strip_prefix('_').unwrap_or(&s.name);
  if !matches!(profile,Profile::Ordinary)&&!ordinary_exports.contains(s.name.as_str())&&
    !(profile.font()&&super::font_stock_abi::expected_arity(n).is_some())&&
    !(matches!(profile,Profile::Window)&&super::win_cpu_window_stock::listed(n))&&
    !(profile.gui()&&super::gui_stock_abi::expected_arity(n).is_some())&&
    !(profile.secure()&&super::secure_stock_abi::expected_arity(n).is_some()){continue;}
  // Only generated Wang ABI names can be resolved; the private segment
  // anchors and Mach-O entry/header names are linker metadata, not imports.
  if !public.contains(s.name.as_str())||stock_anchor(&s.name){continue;}
  ensure(s.typ&0xe0==0&&s.sec!=0,"runtime symbol metadata")?;
  let section=t.sections.get(s.sec as usize-1).ok_or_else(||bad("runtime symbol section"))?;
  let segment=t.segments.get(section.segment).ok_or_else(||bad("runtime symbol segment"))?;
  ensure(!segment.name.starts_with("__WANG_")&&s.val>=section.va&&s.val.checked_sub(section.va).is_some_and(|d|d<section.size as u64),"runtime symbol outside actual section")?;
  let executable_instruction=segment.prot&4!=0&&section.flags&0x80000400!=0&&s.val%4==0&&s.val-section.va+4<=section.size as u64;
  ensure(executable_instruction,"public runtime declaration does not map an actual executable instruction")?;
  ensure(runtime.insert(s.name.as_str(),RuntimeSymbol{address:s.val,executable_instruction}).is_none(),"duplicate runtime symbol")?;
 }}
 for (index,p) in &places{let s=&o.sections[*index-1];if s.nrel==0{continue;}ensure(p.kind==0,"non-code relocation unsupported")?;// A compact fallible bounded table: <=1,048,572 entries, 24 bytes
  // each on the 64-bit compiler (under 24 MiB), no per-entry tree
  // allocation. Raw relocation bytes remain bounded by LIMIT and slice.
  let mut rels:Vec<(usize,usize,u32,u32)>=Vec::new();
  rels.try_reserve_exact(s.nrel).map_err(|_|bad("relocation allocation"))?;
  for i in 0..s.nrel{let q=add(s.rel,mul(i,8)?)?;let offset=u32at(bytes,q)? as usize;let w=u32at(bytes,q+4)?;let sn=(w&0xffffff)as usize;let pc=(w>>24)&1;let length=(w>>25)&3;let ext=(w>>27)&1;let typ=w>>28;ensure(offset%4==0&&add(offset,4)?<=p.size&&length==2&&ext==1&&matches!(typ,2|5|6),"unsupported relocation shape")?;rels.push((offset,sn,pc,typ));}
  rels.sort_unstable_by_key(|r|r.0);
  ensure(rels.windows(2).all(|w|w[0].0!=w[1].0),"duplicate relocation offset")?;
  for (ri,&(offset,sn,pc,typ)) in rels.iter().enumerate(){let target=symbol_addr(&o,&places,&runtime,sn)?;let at=va_add(p.va,offset as u64)?;let where_=add(p.off,offset)?;let inst=u32at(&out,where_)?;
   match typ{
    2=>{branch_target(&o,&places,&runtime,sn,target)?;ensure(pc==1&&inst&0x7c000000==0x14000000&&inst&0x03ffffff==0,"BR26 executable target/instruction")?;let delta=target as i128-at as i128;ensure(delta%4==0&&(-(1i128<<27)..(1i128<<27)).contains(&delta),"BR26 overflow")?;let code=inst|(((delta/4)as u32)&0x03ffffff);put(&mut out,where_,&code.to_le_bytes())?;},
    5=>{ensure(pc==1&&rels.get(add(ri,1)?)==Some(&(add(offset,4)?,sn,0,6)),"GOT page pair")?;let next=add(where_,4)?;let ldr=u32at(&out,next)?;ensure(inst&0x9f000000==0x90000000&&inst&0x60ffffe0==0&&ldr&0xffc00000==0xf9400000&&(ldr>>10)&0xfff==0&&(inst&31)==((ldr>>5)&31),"GOT pair instruction")?;let delta=(target>>12)as i128-(at>>12)as i128;ensure((-(1i128<<20)..(1i128<<20)).contains(&delta),"ADRP overflow")?;let imm=(delta as u32)&0x1fffff;let adrp=inst|((imm&3)<<29)|((imm>>2)<<5);let addend=0x91000000|(((target&0xfff)as u32)<<10)|(ldr&0x3ff);put(&mut out,where_,&adrp.to_le_bytes())?;put(&mut out,next,&addend.to_le_bytes())?;},
    6=>{ensure(pc==0&&offset>=4&&ri.checked_sub(1).and_then(|i|rels.get(i))==Some(&(offset-4,sn,1,5)),"orphan GOT offset")?;},_=>return Err(bad("unsupported relocation")),
   }
  }
 }
 // Carry exact open-source runtime notice in read-only signed bytes. A
 // separately copied executable does not depend on an adjacent license file.
 let notices=profile.notices();let notice_at=add(cursor[1],1)?;let notice_end=add(notice_at,notices.len())?;ensure(!notices.is_empty()&&notice_end<=slots[1].size,"read-only notice slot overflow")?;
 put(&mut out,add(slots[1].off,cursor[1])?,&[0])?;put(&mut out,add(slots[1].off,notice_at)?,notices)?;
 let mut mains=o.symbols.iter().enumerate().filter(|(_,s)|s.name=="_main"&&s.typ&0xe==0xe);let (i,s)=mains.next().ok_or_else(||bad("generated main missing"))?;ensure(mains.next().is_none()&&places.get(&(s.sec as usize)).map(|p|p.kind)==Some(0),"ambiguous/non-code main")?;let entry=symbol_addr(&o,&places,&runtime,i)?;branch_target(&o,&places,&runtime,i,entry)?;let rx=&slots[0];let delta=sub(entry,rx.va)?;ensure(delta%4==0&&(16..rx.size as u64).contains(&delta),"entry outside RX")?;let branch=0x14000000|((delta/4)as u32);put(&mut out,rx.off,&branch.to_le_bytes())?;
 sign_expanded(&mut out,signature,profile)?;Ok(out)
}


#[cfg(test)]
mod tests {
 use super::*;
 fn object(source:&str)->Vec<u8>{let build=crate::tests::in_memory_build(source);crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap().compile().unwrap().0}
 #[test]
 fn apple_cpu_window_selects_only_typed_profile() {
    let compile = |source| {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();
        compiler.stock_no_external_ffi=true;
        compiler.compile().unwrap().0
    };
    let obj = compile(r#"fn main(){Io.Println(Result.IsOk(Sys.GuiCpuWindowOpen(480,320,"Window",0)));}"#);
    let image = prepare(&obj).unwrap();
    assert_eq!(image,prepare(&obj).unwrap());
    validate_template_profile(&Mach::parse(&image,2).unwrap(),false,Profile::Window).unwrap();
    assert!(prepare_with(TEMPLATE,&obj).is_err());
    assert!(prepare_with_profile(WINDOW_TEMPLATE,&object("fn main(){}"),Profile::Window).is_err());
    let names = public_runtime_imports(Profile::Window).unwrap();
    for (name,_) in super::super::win_cpu_window_stock::declarations() {
        assert!(names.contains(&format!("_{name}")));
    }
    assert!(!names.contains("_wg_cpu_window_open"));
    let mixed=compile("fn main(){Io.Println(Result.IsOk(Sys.GuiWindowInfo(1 as int64)));Io.Println(Result.IsOk(Sys.GuiSurfaceOpen(24,16,2,0)));}");
    assert!(prepare(&mixed).is_err());
 }
 #[test]fn apple_user_relocation_budget_tracks_instruction_extent(){
  let mut s=Section{name:"__text".into(),seg:"__TEXT".into(),va:0,size:393256,off:0,alignment:2,rel:0,nrel:65537,flags:0x80000400,segment:0};
  assert!(relocation_bound(1,&s).is_ok()); // measured Dev-boundary repro
  s.nrel=s.size/4+1;assert!(relocation_bound(1,&s).unwrap_err().contains("count"));
  s.size=MAX_SLOT-16;s.nrel=MAX_USER_RELOCS;assert!(relocation_bound(1,&s).is_ok());
  s.size=MAX_SLOT;s.nrel=MAX_USER_RELOCS+1;assert!(relocation_bound(1,&s).unwrap_err().contains("count"));
  s.nrel=1;s.name="__const".into();assert!(relocation_bound(1,&s).unwrap_err().contains("non-code"));
  s.name="__text".into();s.nrel=65537;assert!(relocation_bound(2,&s).unwrap_err().contains("template"));
  s.nrel=65536;assert!(relocation_bound(2,&s).is_ok());
 }
 #[test]fn apple_stock_actual_cranelift_relocation_and_signed_notice(){let obj=object("fn main(){Io.Println(\"stock\");}");let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(NOTICES.len()).any(|b|b==NOTICES));let final_=Mach::parse(&image,2).unwrap();validate_template(&final_,false).unwrap();signature_data(&final_).unwrap();let o=Mach::parse(&obj,1).unwrap();let text=o.section("__TEXT","__text").unwrap();assert!(text.nrel>2);let mut unsupported=obj.clone();let word=u32at(&obj,text.rel+4).unwrap();put(&mut unsupported,text.rel+4,&(word&0x0fffffff).to_le_bytes()).unwrap();assert!(prepare(&unsupported).unwrap_err().contains("unsupported relocation"));let mut overlap=obj.clone();let first=u32at(&obj,text.rel).unwrap();put(&mut overlap,text.rel+8,&first.to_le_bytes()).unwrap();assert!(prepare(&overlap).is_err());}
 #[test]fn apple_stock_forged_symbols_and_one_past_text_are_rejected(){
  let obj=object("fn Helper(x:int64)->int64{return x+1;} fn main(){const b=Bytes.New(1);b[0]=2;Io.Println(Helper(b[0] as int64));}");
  let o=Mach::parse(&obj,1).unwrap();let symcmd=o.command(2).unwrap();let symoff=u32at(&obj,symcmd.off+8).unwrap() as usize;
  let text=o.section("__TEXT","__text").unwrap();let main=o.symbols.iter().position(|s|s.name=="_main").unwrap();
  let mut one_past=obj.clone();put(&mut one_past,symoff+main*16+8,&(text.va+text.size as u64).to_le_bytes()).unwrap();assert!(prepare(&one_past).unwrap_err().contains("actual executable instruction extent"));
  // A real defined-symbol BR26 is used for the helper call if the checker
  // does not inline it. The direct bounded branch test below independently
  // covers the same rule even if compiler optimization changes this object.
  for j in 0..text.nrel{let w=u32at(&obj,text.rel+j*8+4).unwrap();let si=(w&0xffffff)as usize;if w>>28==2&&o.symbols[si].typ&0xe==0xe&&o.symbols[si].sec==o.symbols[main].sec{let mut forged=obj.clone();put(&mut forged,symoff+si*16+8,&(text.va+text.size as u64).to_le_bytes()).unwrap();assert!(prepare(&forged).unwrap_err().contains("actual executable instruction extent"));break;}}
  let mut parsed=Mach::parse(&obj,1).unwrap();let sec=parsed.symbols[main].sec as usize;let mut places=BTreeMap::new();places.insert(sec,Place{va:0x1000,off:0,source_va:text.va,size:text.size,kind:0});parsed.symbols[main].val=text.va+text.size as u64;let runtime=BTreeMap::new();let target=symbol_addr(&parsed,&places,&runtime,main).unwrap();assert!(branch_target(&parsed,&places,&runtime,main,target).is_err());
  let mut import=None;for sec in &o.sections{for j in 0..sec.nrel{let w=u32at(&obj,sec.rel+j*8+4).unwrap();let i=(w&0xffffff)as usize;if o.symbols[i].typ&0xe==0{import=Some(i);break;}}if import.is_some(){break;}}
  let import=import.expect("actual undefined symbol relocation");
  let mut stab=obj.clone();stab[symoff+import*16+4]|=0xe0;assert!(prepare(&stab).unwrap_err().contains("debug/STAB"));
  let mut common=obj.clone();put(&mut common,symoff+import*16+8,&1u64.to_le_bytes()).unwrap();assert!(prepare(&common).unwrap_err().contains("undefined/common"));
  let oldstroff=u32at(&obj,symcmd.off+16).unwrap() as usize;let oldstrsize=u32at(&obj,symcmd.off+20).unwrap() as usize;
  for name in ["_wang_stock_rx_slot","_wang_stock_ro_slot","_wang_stock_rw_slot"]{let mut forged=obj.clone();let newstroff=forged.len();forged.extend_from_slice(slice(&obj,oldstroff,oldstrsize).unwrap());forged.extend_from_slice(name.as_bytes());forged.push(0);set32(&mut forged,symcmd.off+16,newstroff).unwrap();set32(&mut forged,symcmd.off+20,oldstrsize+name.len()+1).unwrap();set32(&mut forged,symoff+import*16,oldstrsize).unwrap();assert!(prepare(&forged).unwrap_err().contains("private stock anchor"),"{name}");}
  let public=public_runtime_imports(Profile::Ordinary).unwrap();let runtime=Mach::parse(TEMPLATE,2).unwrap();
  for (name,_,_) in super::super::logging::LOG_RUNTIME_ABI{
   let qualified=format!("_{name}");
   assert!(public.contains(&qualified)&&runtime.symbols.iter().any(|s|s.name==qualified&&s.typ&0xf==0xf),"exact public logging declaration {name}");
  }
  for name in ["_wang_arena_alloc","_wang_json_set","_wang_rc_new","_wang_log_render_fields"]{
   assert!(runtime.symbols.iter().any(|s|s.name==name&&s.typ&0xf==0xf),"actual global {name}");assert!(!public.contains(name));
   let mut forged=obj.clone();let newstroff=forged.len();forged.extend_from_slice(slice(&obj,oldstroff,oldstrsize).unwrap());forged.extend_from_slice(name.as_bytes());forged.push(0);set32(&mut forged,symcmd.off+16,newstroff).unwrap();set32(&mut forged,symcmd.off+20,oldstrsize+name.len()+1).unwrap();set32(&mut forged,symoff+import*16,oldstrsize).unwrap();assert!(prepare(&forged).unwrap_err().contains("unsupported runtime symbol"),"{name}");
  }
  for name in ["_wang_tls_op","_wang_gui_surface_open","_wang_font_face_shape"]{assert!(!public.contains(name),"nonselected provider {name}");}
 }
 #[test]fn apple_stock_capacity_diagnostic_exact_cohorts_without_large_allocation(){
  // Only numeric section metadata is varied. No large object, template
  // allocation, linking, signing, target execution or asset modification.
  fn section(k:usize,size:usize,alignment:u32)->Section{
   let (seg,name)=[("__TEXT","__text"),("__TEXT","__const"),("__DATA","__data")][k];
   Section{name:name.into(),seg:seg.into(),va:0,size,off:0,alignment,rel:0,nrel:0,flags:[0x80000400,0,0][k],segment:0}
  }
  fn object(sections:Vec<Section>)->Mach<'static>{Mach{raw:&[],flags:0,segments:vec![],sections,symbols:vec![],commands:vec![]}}
  let small=object(vec![section(0,4,2)]);assert_eq!(required_sizes_profile(&small,Profile::Window).unwrap(),[PAGE,align(1+WINDOW_NOTICES.len(),PAGE).unwrap().max(PAGE),PAGE]);
  let rx=object(vec![section(0,MAX_SLOT-15,2),section(1,7,2),section(2,8,3)]);
  let err=required_sizes_profile(&rx,Profile::Window).unwrap_err();
  assert!(err.starts_with("stock Apple Mach-O: slot capacity exceeded; profile=window; stage=raw_end; failed_slot=RX; max_slot_bytes=4194304; page_bytes=16384; object_image_limit_bytes=16777216"));
  assert!(err.contains("RX: present=true, raw_bytes=4194289, alignment_log2=2, start_bytes=16, aligned_end_bytes=4194305, trampoline_bytes=16, notice_bytes=0, notice_nul_bytes=0, rounded_bytes=4210688"));
  assert!(err.contains("RO: present=true, raw_bytes=7, alignment_log2=2, start_bytes=0, aligned_end_bytes=7, trampoline_bytes=0, notice_bytes="));
  assert!(err.contains("RW: present=true, raw_bytes=8, alignment_log2=3, start_bytes=0, aligned_end_bytes=8, trampoline_bytes=0, notice_bytes=0, notice_nul_bytes=0, rounded_bytes=16384"));
  let ro=object(vec![section(0,4,2),section(1,MAX_SLOT-WINDOW_NOTICES.len(),0)]);
  let err=required_sizes_profile(&ro,Profile::Window).unwrap_err();assert!(err.contains("stage=page_round; failed_slot=RO"));
  assert!(err.contains(&format!("RO: present=true, raw_bytes={}, alignment_log2=0, start_bytes=0, aligned_end_bytes={}, trampoline_bytes=0, notice_bytes={}, notice_nul_bytes=1, rounded_bytes=4210688",MAX_SLOT-WINDOW_NOTICES.len(),MAX_SLOT-WINDOW_NOTICES.len(),WINDOW_NOTICES.len())));
  let rw=object(vec![section(0,4,2),section(2,MAX_SLOT+1,0)]);
  let err=required_sizes_profile(&rw,Profile::Ordinary).unwrap_err();assert!(err.contains("profile=ordinary; stage=raw_end; failed_slot=RW"));
  assert!(err.contains("RW: present=true, raw_bytes=4194305, alignment_log2=0, start_bytes=0, aligned_end_bytes=4194305, trampoline_bytes=0, notice_bytes=0, notice_nul_bytes=0, rounded_bytes=4210688"));
  let edge=object(vec![section(0,MAX_SLOT-16,2)]);assert_eq!(required_sizes_profile(&edge,Profile::Window).unwrap()[0],MAX_SLOT);
  let invalid=object(vec![section(0,MAX_SLOT-15,2),section(0,4,2)]);
  let err=required_sizes_profile(&invalid,Profile::Window).unwrap_err();assert!(err.contains("stage=raw_end; failed_slot=RX")&&err.ends_with("section_details=unavailable"));
  let invalid_first=object(vec![section(0,4,15)]);
  assert!(required_sizes_profile(&invalid_first,Profile::Window).unwrap_err().ends_with("duplicate/unsupported object section flags/alignment"));
 }
 #[test]fn apple_stock_capacity_and_template_hash_wx_reject(){let obj=object("fn main(){}");assert!(prepare_with(&TEMPLATE[..32],&obj).is_err());let t=Mach::parse(TEMPLATE,2).unwrap();let rx=t.section("__WANG_RX","__wangrx").unwrap();let mut tamper=TEMPLATE.to_vec();tamper[rx.off+16]^=1;assert!(prepare_with(&tamper,&obj).unwrap_err().contains("CodeDirectory"));let mut wx=TEMPLATE.to_vec();let cmd=t.commands.iter().find(|c|c.cmd==0x19&&str_fixed(TEMPLATE,c.off+8).unwrap()=="__WANG_RX").unwrap();put(&mut wx,cmd.off+56,&7u32.to_le_bytes()).unwrap();assert!(prepare_with(&wx,&obj).unwrap_err().contains("W+X"));let mut o=Mach::parse(&obj,1).unwrap();o.sections.iter_mut().find(|s|s.name=="__text").unwrap().size=MAX_SLOT+1;assert!(required_sizes(&o).unwrap_err().contains("capacity"));}
 #[test]fn apple_stock_actual_large_cranelift_ro_grows_without_padding(){let small=object("fn main(){Io.Println(\"x\");}");let large=object(&format!("fn main(){{Io.Println(\"{}\");}}","a".repeat(5*PAGE+1)));let small=prepare(&small).unwrap();let large=prepare(&large).unwrap();let a=Mach::parse(&small,2).unwrap();let b=Mach::parse(&large,2).unwrap();let ar=slots(&a).unwrap();let br=slots(&b).unwrap();assert_eq!(ar[0].va,br[0].va);assert_eq!(ar[1].va,br[1].va);assert_eq!(ar[2].va,br[2].va);assert!(br[1].size>4*PAGE);assert!(large.len()>small.len()&&large.len()<small.len()+10*PAGE);signature_data(&b).unwrap();}
 #[test]fn apple_secure_stock_exact_dispatcher_selection_and_signature(){
  let src="fn main(){const r=Crypto.VerifyEd25519(Bytes.New(32),Bytes.New(0),Bytes.New(64));Assert(Result.IsOk(r));Io.Println(Net.TlsStatus(0 as int64));}";
  let build=crate::tests::in_memory_build(src);let mut c=crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();
  let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(SECURE_NOTICES.len()).any(|w|w==SECURE_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::Secure).unwrap();signature_data(&m).unwrap();
  let base=prepare(&object("fn main(){} ")).unwrap();assert!(base.len()<SECURE_TEMPLATE.len());assert!(!base.windows(SECURE_NOTICES.len()).any(|w|w==SECURE_NOTICES));assert!(prepare_with_profile(SECURE_TEMPLATE,&object("fn main(){}"),Profile::Secure).is_err());
  let symbol=b"_wang_crypto_verify_ed25519\0";let at=obj.windows(symbol.len()).position(|w|w==symbol).unwrap();let mut unknown=obj.clone();put(&mut unknown,at,b"_wang_crypto_verify_ed25518\0").unwrap();assert!(prepare(&unknown).unwrap_err().contains("unknown official"));
  let mut raw=obj.clone();put(&mut raw,at,b"_wang_secure_verify_ed25519\0").unwrap();assert!(prepare(&raw).unwrap_err().contains("unsupported runtime symbol _wang_secure_verify_ed25519"));
  assert!(crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap().compile().is_err());
  let mixed=crate::tests::in_memory_build("fn main(){Io.Println(Net.TlsStatus(0 as int64));Assert(!Result.IsOk(Sys.GuiSurfaceOpen(24,16,2,0)));}");let mut c=crate::AotCompiler::new(&mixed,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();assert!(super::super::gui_stock_abi::provider_imports(&obj).unwrap());assert!(super::super::elf_stock::official_provider_imports(&obj).unwrap());let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(COMBINED_NOTICES.len()).any(|w|w==COMBINED_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::Combined).unwrap();signature_data(&m).unwrap();assert!(prepare_with_profile(SECURE_TEMPLATE,&obj,Profile::Secure).is_err());assert!(prepare_with_profile(GUI_TEMPLATE,&obj,Profile::Gui).is_err());
 }

 #[test]fn apple_gui_font_stock_exact_union_and_profile(){
  let build=crate::tests::in_memory_build("fn main(){Assert(!Result.IsOk(Sys.FontFaceInfo(0 as int64)));Assert(!Result.IsOk(Sys.GuiSurfaceOpen(24,16,2,0)));}");let mut c=crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();
  assert!(super::super::font_stock_abi::provider_imports(&obj).unwrap());assert!(super::super::gui_stock_abi::provider_imports(&obj).unwrap());let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(GUI_FONT_NOTICES.len()).any(|w|w==GUI_FONT_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::GuiFont).unwrap();signature_data(&m).unwrap();
  for(template,profile)in [(FONT_TEMPLATE,Profile::Font),(GUI_TEMPLATE,Profile::Gui),(COMBINED_TEMPLATE,Profile::Combined),(TEMPLATE,Profile::Ordinary)]{assert!(prepare_with_profile(template,&obj,profile).is_err());}
  let secure=crate::tests::in_memory_build("fn main(){Io.Println(Net.TlsStatus(0 as int64));Assert(!Result.IsOk(Sys.FontFaceInfo(0 as int64)));}");let mut c=crate::AotCompiler::new(&secure,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(FONT_SECURE_NOTICES.len()).any(|w|w==FONT_SECURE_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::FontSecure).unwrap();signature_data(&m).unwrap();assert!(prepare_with_profile(GUI_FONT_SECURE_TEMPLATE,&obj,Profile::GuiFontSecure).is_err());
  let all=crate::tests::in_memory_build("fn main(){Io.Println(Net.TlsStatus(0 as int64));Assert(!Result.IsOk(Sys.FontFaceInfo(0 as int64)));Assert(!Result.IsOk(Sys.GuiSurfaceOpen(24,16,2,0)));}");let mut c=crate::AotCompiler::new(&all,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(GUI_FONT_SECURE_NOTICES.len()).any(|w|w==GUI_FONT_SECURE_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::GuiFontSecure).unwrap();signature_data(&m).unwrap();assert!(prepare_with_profile(FONT_SECURE_TEMPLATE,&obj,Profile::FontSecure).is_err());
 }

 #[test]fn apple_font_stock_exact_dispatcher_and_signed_profile(){
  let build=crate::tests::in_memory_build("fn main(){Assert(!Result.IsOk(Sys.FontFaceInfo(0 as int64)));}");let mut c=crate::AotCompiler::new(&build,false,Some("aarch64-apple-darwin"),Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let(obj,_,_)=c.compile().unwrap();
  assert!(super::super::font_stock_abi::provider_imports(&obj).unwrap());let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(FONT_NOTICES.len()).any(|w|w==FONT_NOTICES));let m=Mach::parse(&image,2).unwrap();validate_template_profile(&m,false,Profile::Font).unwrap();signature_data(&m).unwrap();assert!(prepare_with_profile(TEMPLATE,&obj,Profile::Ordinary).is_err());
  let symbol=b"_wang_font_face_info\0";let at=obj.windows(symbol.len()).position(|w|w==symbol).unwrap();let mut unknown=obj.clone();put(&mut unknown,at,b"_wang_font_face_evil\0").unwrap();assert!(prepare(&unknown).unwrap_err().contains("unknown official"));
  assert!(super::super::font_stock_abi::matches_physical("wang_font_face_shape",&[cranelift_codegen::ir::types::I64;8],&[cranelift_codegen::ir::types::I64]));assert!(!super::super::font_stock_abi::matches_physical("wang_font_face_shape",&[cranelift_codegen::ir::types::I32;8],&[cranelift_codegen::ir::types::I64]));
 }

}
