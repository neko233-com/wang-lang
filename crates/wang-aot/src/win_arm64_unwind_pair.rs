//! First independently verified saved-register cohort. One contiguous
//! integer pair, one 16B stack allocation from that pair, no other
//! frame allocation/probe/PAC. Windows ARM64 .xdata explicit epilogues.
//! Actual pinned Cranelift ABI save/restore code:
//! aarch64/abi.rs915-947 and1057-1151, inst/emit.rs1274-1330.
//! The observed genuine compiler pair p19i,p20i is the acceptance fixture.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Pair {
    pub first:u8,pub second:u8,pub first_offset:u32,pub second_offset:u32,pub at:u32,
}
fn err(msg:&str)->String{format!("Windows ARM64 saved pair unqualified: {msg}")}
const STP_FP_LR:u32=0xa9bf7bfd;
const MOV_FP_SP:u32=0x910003fd;
const LDP_FP_LR:u32=0xa8c17bfd;
const RET_LR:u32=0xd65f03c0;
fn branch(word:u32)->Option<i64>{
    let (raw,bits)=if word&0xfc000000==0x14000000 {(word&0x03ffffff,26)}
    else if word&0xff000010==0x54000000||word&0x7e000000==0x34000000{((word>>5)&0x7ffff,19)}
    else if word&0x7e000000==0x36000000{((word>>5)&0x3fff,14)}
    else{return None};
    let shift=64-bits;Some((i64::from(raw)<<shift)>>shift)
}
fn stack_write(word:u32)->bool{
    let rd=word&31;let rn=(word>>5)&31;
    let sets_flags=word&(1<<29)!=0;
    if rd==31&&!sets_flags&&(word&0x1f000000==0x11000000||word&0x1f200000==0x0b200000){return true;}
    if rn==31&&word&0x3a000000==0x28000000&&matches!((word>>23)&3,1|3){return true;}
    rn==31&&word&0x3b200000==0x38000000&&matches!((word>>10)&3,1|3)
}
pub(super) fn verify(code:&[u8],pair:Pair,raw:&[u8],literal_abs8:&[u32])->Result<Vec<u8>,String>{
    if pair.first<19 || pair.first>27 || pair.second!=pair.first+1 || pair.first_offset!=0 || pair.second_offset!=8 || pair.at!=12{
        return Err(err("sparse/nonadjacent or different offset register pair"));
    }
    if code.len()%4!=0||code.len()<24||code.len()/4>0x3ffff{return Err(err("function extent"));}
    let ins=code.chunks_exact(4).map(|s|u32::from_le_bytes(s.try_into().unwrap())).collect::<Vec<_>>();
    // Actual pinned enc_ldst_pair's 10-bit opcode + signed imm7 scaled
    // by 8 + Rt2 + Rn=SP + Rt; exact -16 pre / +16 post.
    let regs=u32::from(pair.first)|(u32::from(pair.second)<<10)|(31<<5);
    let store=0xa9bf0000|regs;let restore=0xa8c10000|regs;
    if ins[..3]!=[STP_FP_LR,MOV_FP_SP,store]||ins.last()!=Some(&RET_LR){return Err(err("actual prologue/return shape"));}
    // Windows save_regp_x: consecutive starting register X19+X,
    // preindex 16 bytes => Z=(16/8)-1=1. Independent exact comparison
    // with Cranelift's genuine encoded bytes before adding END/epilogues.
    let encoded=0xcc00u16|(u16::from(pair.first-19)<<6)|1;
    let [hi,lo]=encoded.to_be_bytes();
    if raw!=[hi,lo,0xe1,0x81]{return Err(err("upstream unwind code disagrees with actual pair"));}
    let mut literals=vec![false;ins.len()];
    // The observed Cranelift external indirect call owns an 8-byte
    // in-text address literal, skipped by a direct B +3. Only exact
    // relocation slots in this self-contained verified shape are data.
    for &offset in literal_abs8{
        if offset%4!=0{return Err(err("unaligned literal relocation"));}
        let p=offset as usize/4;
        if p<=3||p+2>=ins.len()||ins[p-1]!=0x14000003||ins[p]!=0||ins[p+1]!=0||literals[p]||literals[p+1]{
            return Err(err("unqualified literal island layout"));
        }
        literals[p]=true;literals[p+1]=true;
    }
    let mut covered=vec![false;ins.len()];let mut entry=vec![false;ins.len()];
    let mut scopes=Vec::new();
    // Prologue unwind opcodes then complete epilogue sequence.
    let mut codes=vec![hi,lo,0xe1,0x81,0xe4];
    let epi_index=codes.len();codes.extend([hi,lo,0x81,0xe4]);
    while codes.len()%4!=0{codes.push(0xe3);}
    for (i,&w) in ins.iter().enumerate().skip(3){
        if literals[i]{continue;}
        if w&0xfffffc1f==0xd65f0000{
            if w!=RET_LR||i<5||ins[i-1]!=LDP_FP_LR||ins[i-2]!=restore{return Err(err("register pair epilogue mismatch"));}
            let begin=i-2;
            if covered[begin..=i].iter().any(|x|*x)||literals[begin..=i].iter().any(|x|*x){return Err(err("overlapping epilogue/literal"));}
            covered[begin..=i].fill(true);entry[begin]=true;
            scopes.push((begin as u32)|((epi_index as u32)<<22));
        }
    }
    if scopes.is_empty()||scopes.len()>31{return Err(err("scope count"));}
    for (i,&w) in ins.iter().enumerate().skip(3){
        if literals[i]||covered[i]{continue;}
        if let Some(delta)=branch(w){
            let dst=(i as i64).checked_add(delta).and_then(|n|usize::try_from(n).ok()).ok_or_else(||err("branch arithmetic"))?;
            if dst<3||dst>=ins.len()||literals[dst]||(covered[dst]&&!entry[dst]){return Err(err("branch enters invalid frame/literal"));}
        }
        if stack_write(w)||w&0xfffffc1f==0xd61f0000||w==MOV_FP_SP{return Err(err("untracked stack/tail branch"));}
    }
    let header=(ins.len() as u32)|((scopes.len() as u32)<<22)|(((codes.len()/4)as u32)<<27);
    let mut out=header.to_le_bytes().to_vec();for row in scopes{out.extend(row.to_le_bytes());}out.extend(codes);Ok(out)
}
#[cfg(test)]
mod tests{
 use super::*;
 fn words(x:&[u32])->Vec<u8>{x.iter().flat_map(|w|w.to_le_bytes()).collect()}
 fn pair()->Pair{Pair{first:19,second:20,first_offset:0,second_offset:8,at:12}}
 #[test]fn observed_pair_and_sparse_rejections(){
  let mut code=[STP_FP_LR,MOV_FP_SP,0xa9bf53f3,0x58000046,0x14000003,0,0,0xd63f00c0,0xa8c153f3,LDP_FP_LR,RET_LR];
  let raw=[0xcc,1,0xe1,0x81];
  assert!(verify(&words(&code),pair(),&raw,&[20]).is_ok());
  for forged in [Pair{second:21,..pair()},Pair{second_offset:16,..pair()},Pair{at:16,..pair()}]{assert!(verify(&words(&code),forged,&raw,&[20]).is_err());}
  assert!(verify(&words(&code),pair(),&[0xcc,0,0xe1,0x81],&[20]).is_err());
  code[8]=0xa8c157f3;assert!(verify(&words(&code),pair(),&raw,&[20]).is_err());
  code[8]=0xa8c153f3;code[4]=0x14000002;assert!(verify(&words(&code),pair(),&raw,&[20]).is_err());
 }
}
