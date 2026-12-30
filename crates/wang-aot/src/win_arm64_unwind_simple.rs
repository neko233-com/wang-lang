//! Private first qualified Windows ARM64 unwind encoder lane.
//! Only actual Cranelift-owned simple fp/lr frames; generic saved-register,
//! stack-probe, PAC, tail-call, leaf and fragmented frames are explicit gaps.
//! Reference: Microsoft Learn, Arm64 exception handling, .pdata/.xdata records.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Meta {
    Push { at:u32, upward:u32 },
    Define { at:u32, upward:u32, downward:u32 },
    Alloc { at:u32, bytes:u32 },
}
fn bad(s:&str)->String{format!("Windows ARM64 unwind not qualified: {s}")}
const STP_FP_LR:u32=0xa9bf7bfd;
const MOV_FP_SP:u32=0x910003fd;
const LDP_FP_LR:u32=0xa8c17bfd;
const RET_LR:u32=0xd65f03c0;
fn stack_adjust(word:u32,sub:bool)->Option<u32>{
    let opcode=if sub{0xd10003ff}else{0x910003ff};
    if word&0xffc003ff!=opcode{return None;}
    let n=(word>>10)&0xfff;
    (n>0&&n%16==0&&n<=496).then_some(n)
}
fn body_stack_write(word:u32)->bool{
    let rd=word&31;let rn=(word>>5)&31;
    let sets_flags=word&(1<<29)!=0;
    let add_sub_imm=word&0x1f000000==0x11000000;
    let add_sub_ext=word&0x1f200000==0x0b200000;
    if rd==31&&!sets_flags&&(add_sub_imm||add_sub_ext){return true;}
    let pair=word&0x3a000000==0x28000000;
    let mode=(word>>23)&3;
    if rn==31&&pair&&matches!(mode,1|3){return true;}
    let scalar=word&0x3b200000==0x38000000;
    rn==31&&scalar&&matches!((word>>10)&3,1|3)
}

// Internal branch destinations must keep the certified SP/FP state. Only
// the first instruction of a complete epilogue may be entered.
fn local_branch(word:u32)->Option<i64>{
    let (raw,bits)=if word&0xfc000000==0x14000000 { (word&0x03ffffff,26) }
    else if word&0xff000010==0x54000000 || word&0x7e000000==0x34000000 { ((word>>5)&0x7ffff,19) }
    else if word&0x7e000000==0x36000000 { ((word>>5)&0x3fff,14) }
    else { return None };
    let shift=64-bits;
    Some(((i64::from(raw)<<shift)>>shift))
}

/// meta is exact projection of compiled.buffer.unwind_info; cranelift is
/// WindowsArm64 UnwindInfo::emit into 0xff-filled code_words()*4 bytes.
/// No metadata is invented; actual integration must bind proof to object hash.
pub fn verify_simple_frame(code:&[u8],meta:&[Meta],cranelift:&[u8])->Result<Vec<u8>,String>{
    if code.len()%4!=0||code.len()<20||code.len()/4>0x3ffff{return Err(bad("function extent"))}
    let ins:Vec<_>=code.chunks_exact(4).map(|w|u32::from_le_bytes(w.try_into().unwrap())).collect();
    if ins[0]!=STP_FP_LR||ins[1]!=MOV_FP_SP||meta.len()<2
        ||meta[0]!= (Meta::Push{at:4,upward:16})
        ||meta[1]!= (Meta::Define{at:8,upward:16,downward:0}){
        return Err(bad("unrecognized simple fp/lr prologue/metadata"))
    }
    let (stack,body_begin)=if meta.len()==2{(0,2)}else if meta.len()==3{
        let n=stack_adjust(ins[2],true).ok_or_else(||bad("unsupported stack allocation instruction"))?;
        if meta[2]!= (Meta::Alloc{at:12,bytes:n}){return Err(bad("stack allocation metadata mismatch"))}
        (n,3)
    }else{return Err(bad("saved-register/complex frame metadata"))};
    let mut prologue=Vec::new();
    if stack!=0{prologue.push((stack/16) as u8);}
    prologue.extend_from_slice(&[0xe1,0x81]);
    let expected_words=(prologue.len()+3)/4;
    if cranelift.len()!=expected_words*4||cranelift.get(..prologue.len())!=Some(prologue.as_slice())
        ||cranelift[prologue.len()..].iter().any(|b|*b!=0xff){
        return Err(bad("Cranelift encoded unwind opcodes differ"))
    }
    prologue.push(0xe4);
    let epilog_index=prologue.len();
    if stack!=0{prologue.push((stack/16) as u8);}
    prologue.extend_from_slice(&[0x81,0xe4]);
    while prologue.len()%4!=0{prologue.push(0xe3);}
    let words=prologue.len()/4;
    let mut scopes=Vec::new();
    let mut covered=vec![false;ins.len()];
    let mut entries=vec![false;ins.len()];
    for (idx,w) in ins.iter().copied().enumerate().skip(body_begin){
        if w&0xfffffc1f==0xd65f0000{
            if w!=RET_LR||idx==0||ins[idx-1]!=LDP_FP_LR{return Err(bad("unrecognized return/epilogue"))}
            let start=if stack==0{idx-1}else{
                if idx<2||stack_adjust(ins[idx-2],false)!=Some(stack){return Err(bad("epilogue stack restoration mismatch"))}
                idx-2
            };
            if start<body_begin||covered[start..=idx].iter().any(|v|*v){return Err(bad("overlapping epilogue scope"))}
            covered[start..=idx].fill(true);
            entries[start]=true;
            scopes.push((start as u32)|((epilog_index as u32)<<22));
        }
    }
    if ins.last()!=Some(&RET_LR) { return Err(bad("unqualified code after final return")); }
    if scopes.is_empty()||scopes.len()>31||words>31{return Err(bad("epilogue count or code-word bound"))}
    for(idx,w)in ins.iter().copied().enumerate().skip(body_begin){
        if covered[idx]{continue;}
        if let Some(delta)=local_branch(w){
            let dst=(idx as i64).checked_add(delta).and_then(|n|usize::try_from(n).ok()).ok_or_else(||bad("internal branch arithmetic"))?;
            if dst<body_begin||dst>=ins.len()||(covered[dst]&&!entries[dst]){
                return Err(bad("internal branch enters unqualified frame state"));
            }
        }
        if body_stack_write(w)||w&0xfffffc1f==0xd61f0000||w==STP_FP_LR||w==MOV_FP_SP||w==LDP_FP_LR{
            return Err(bad("untracked stack or tail branch in simple frame"))
        }
    }
    let header=(ins.len() as u32)|((scopes.len() as u32)<<22)|((words as u32)<<27);
    let mut xdata=header.to_le_bytes().to_vec();
    for s in scopes{xdata.extend_from_slice(&s.to_le_bytes());}
    xdata.extend_from_slice(&prologue);
    Ok(xdata)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn bytes(xs:&[u32])->Vec<u8>{xs.iter().flat_map(|x|x.to_le_bytes()).collect()}
    fn meta()->[Meta;3]{[Meta::Push{at:4,upward:16},Meta::Define{at:8,upward:16,downward:0},Meta::Alloc{at:12,bytes:32}]}
    #[test] fn explicit_nonleaf_shape_and_scope(){
        let code=bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x94000000,0x910083ff,LDP_FP_LR,RET_LR]);
        let x=verify_simple_frame(&code,&meta(),&[2,0xe1,0x81,0xff]).unwrap();
        assert_eq!(u32::from_le_bytes(x[..4].try_into().unwrap()),7|(1<<22)|(2<<27));
        assert_eq!(u32::from_le_bytes(x[4..8].try_into().unwrap()),4|(4<<22));
        assert_eq!(&x[8..],&[2,0xe1,0x81,0xe4,2,0x81,0xe4,0xe3]);
    }
    #[test] fn refuses_forged_or_uncovered_shapes(){
        let meta=meta();let compiler=[2,0xe1,0x81,0xff];
        for code in [
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x94000000,0x910043ff,LDP_FP_LR,RET_LR]),
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,RET_LR,0x910083ff,LDP_FP_LR,RET_LR]),
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0xd10043ff,0x910083ff,LDP_FP_LR,RET_LR]),
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x17fffffd,0x910083ff,LDP_FP_LR,RET_LR]), // prologue
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x14000002,0x910083ff,LDP_FP_LR,RET_LR]), // skips SP restore
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x14000004,0x910083ff,LDP_FP_LR,RET_LR]), // outside
            bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x94000000,0x910083ff,LDP_FP_LR,RET_LR,0xd503201f]), // trailing data

        ]{assert!(verify_simple_frame(&code,&meta,&compiler).is_err());}
        let code=bytes(&[STP_FP_LR,MOV_FP_SP,0xd10083ff,0x94000000,0x910083ff,LDP_FP_LR,RET_LR]);
        assert!(verify_simple_frame(&code,&meta,&[1,0xe1,0x81,0xff]).is_err());
    }
}
