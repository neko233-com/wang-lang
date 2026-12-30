//! Private source prototype; no runtime admission. Uses actual pinned
//! Cranelift CompiledCode metadata, never invents a .pdata row.
use cranelift_codegen::{CompiledCode, binemit::Reloc, isa::{TargetIsa,unwind::{UnwindInfo,UnwindInst}}};
use cranelift_module::FuncId;
use cranelift_object::{ObjectProduct, object::{write::{Relocation,Symbol,SymbolSection},pe,RelocationFlags,SectionKind,SymbolKind,SymbolScope,SymbolFlags}};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
use super::win_arm64_unwind_simple::{Meta,verify_simple_frame};

pub(super) struct VerifiedFrame {
    code_hash:[u8;32],
    code_len:usize,
    xdata:Vec<u8>,
}
impl VerifiedFrame {
    pub(super) fn from_compiled(code:&CompiledCode,isa:&dyn TargetIsa)->Result<Self,String>{
        if !matches!(isa.triple().architecture,target_lexicon::Architecture::Aarch64(_))
            || isa.triple().operating_system!=target_lexicon::OperatingSystem::Windows {
            return Err("ARM64 Windows unwind requires exact Windows AArch64 ISA".into());
        }
        let code_bytes=code.buffer.data();
        let mut meta=Vec::new();let mut saved=Vec::new();let mut literals=Vec::new();
        for &(at,ref inst) in code.buffer.unwind_info(){
            match *inst {
                UnwindInst::PushFrameRegs{offset_upward_to_caller_sp:upward}=>meta.push(Meta::Push{at,upward}),
                UnwindInst::DefineNewFrame{offset_upward_to_caller_sp:upward,offset_downward_to_clobbers:downward}=>meta.push(Meta::Define{at,upward,downward}),
                UnwindInst::StackAlloc{size:bytes}=>meta.push(Meta::Alloc{at,bytes}),
                UnwindInst::SaveReg{clobber_offset,reg} if reg.class()==cranelift_codegen::RegClass::Int=>{
                    saved.push((at,clobber_offset,reg.hw_enc()));
                },
                _=>return Err("unsupported Windows ARM64 unwind metadata (FP regs/probe/PAC/complex frame)".into())
            }
            if meta.len()>3||saved.len()>2{return Err("complex Windows ARM64 frame metadata".into());}
        }
        for r in code.buffer.relocs(){
            if r.kind==Reloc::Arm64Call{
                let w=code_bytes.get(r.offset as usize..).and_then(|x|x.first_chunk::<4>()).ok_or("call offset")?;
                if u32::from_le_bytes(*w)&0xfc000000!=0x94000000{return Err("unqualified external ARM64 tail branch".into());}
            }
            if r.kind==Reloc::Abs8 {if r.addend!=0{return Err("unqualified literal relocation addend".into());}literals.push(r.offset);}
        }
        let pair=if saved.is_empty(){
            if !matches!(meta.as_slice(),
                [Meta::Push{at:4,upward:16},Meta::Define{at:8,upward:16,downward:0}]
                |[Meta::Push{at:4,upward:16},Meta::Define{at:8,upward:16,downward:0},Meta::Alloc{at:12,bytes:16..=496}])
                || meta.iter().any(|m|matches!(m,Meta::Alloc{bytes,..} if bytes%16!=0)){
                return Err("unqualified actual Windows ARM64 frame metadata shape".into());
            }None
        }else{
            if !matches!(meta.as_slice(),[Meta::Push{at:4,upward:16},Meta::Define{at:8,upward:16,downward:16}]){
                return Err("unqualified saved pair frame metadata".into());
            }
            if let [(12,0,a),(12,8,b)]=saved.as_slice(){
                if *a<19||*a>27||*b!=*a+1{return Err("sparse/nonadjacent physical saved pair".into());}
                Some(super::win_arm64_unwind_pair::Pair{first:*a,second:*b,first_offset:0,second_offset:8,at:12})
            }else{return Err("unqualified saved pair metadata shape".into());}
        };
        let Some(UnwindInfo::WindowsArm64(raw))=code.create_unwind_info(isa).map_err(|e|e.to_string())? else{
            return Err("missing genuine Windows ARM64 unwind information".into());
        };
        let words=usize::from(raw.code_words());
        if words!=1{return Err("unexpected narrow Windows ARM64 unwind code-word count".into());}
        let mut bytes=vec![0xff;words*4];raw.emit(&mut bytes);
        let xdata=if let Some(pair)=pair{
            super::win_arm64_unwind_pair::verify(code_bytes,pair,&bytes,&literals)?
        }else{verify_simple_frame(code_bytes,&meta,&bytes)?};
        Ok(Self{code_hash:Sha256::digest(code_bytes).into(),code_len:code_bytes.len(),xdata})
    }
}

/// Candidate assembler boundary. Re-read function bytes from the genuine
/// product and require a unique verified frame for every defined text symbol.
/// The caller must not mutate product after this operation and must couple
/// exact emitted bytes hash to covered function names before PE admission.
pub(super) fn append_verified_records(product:&mut ObjectProduct,frames:BTreeMap<FuncId,VerifiedFrame>)->Result<BTreeSet<String>,String>{
    if frames.is_empty(){return Err("no verified ARM64 functions".into());}
    let mut names=BTreeSet::new();
    let mut rows=Vec::new();
    for (id,frame) in frames{
        let symbol=product.functions.get(id).and_then(|x|*x).ok_or("frame function not declared")?.0;
        let s=product.object.symbol(symbol);
        let section=s.section.id().ok_or("frame function undefined")?;
        let offset=usize::try_from(s.value).map_err(|_|"frame symbol offset")?;
        let end=offset.checked_add(frame.code_len).ok_or("frame extent overflow")?;
        let code=product.object.section(section).data().get(offset..end).ok_or("frame product bytes bounds")?;
        if s.kind!=SymbolKind::Text || s.size!=frame.code_len as u64 || <[u8;32]>::from(Sha256::digest(code))!=frame.code_hash{
            return Err("frame bytes differ from actual compiled function".into());
        }
        let name=s.name().ok_or("frame symbol UTF8")?.to_owned();
        if name.is_empty()||!names.insert(name){return Err("duplicate function frame identity".into());}
        rows.push((symbol,frame.xdata));
    }
    // Reject any function not participating, including a true leaf until
    // zero-frame/leaf proof is implemented rather than invented unwind.
    for (_,entry) in product.functions.iter(){
        if let Some((symbol,_))=entry{
            let s=product.object.symbol(*symbol);
            if s.kind==SymbolKind::Text && s.section.id().is_some()&&!names.contains(s.name().ok_or("function UTF8")?){
                return Err("defined ARM64 function lacks unwind proof".into());
            }
        }
    }
    let pdata=product.object.add_section(Vec::new(),b".pdata".to_vec(),SectionKind::ReadOnlyData);
    let xdata=product.object.add_section(Vec::new(),b".xdata".to_vec(),SectionKind::ReadOnlyData);
    for (index,(function,bytes)) in rows.into_iter().enumerate(){
        let record=product.object.add_symbol(Symbol{name:format!(".Lwang_xdata_{index}").into_bytes(),value:0,size:0,kind:SymbolKind::Data,scope:SymbolScope::Compilation,weak:false,section:SymbolSection::Section(xdata),flags:SymbolFlags::None});
        product.object.add_symbol_data(record,xdata,&bytes,4);
        let offset=product.object.append_section_data(pdata,&[0;8],4);
        for (at,symbol) in [(offset,function),(offset+4,record)]{
            product.object.add_relocation(pdata,Relocation{offset:at,symbol,addend:0,flags:RelocationFlags::Coff{typ:pe::IMAGE_REL_ARM64_ADDR32NB}}).map_err(|e|e.to_string())?;
        }
    }
    Ok(names)
}

/// Non-serializable proof paired with the exact actual emitted object bytes.
/// Only this module, after complete actual frame coverage, can mint it.
pub(super) struct QualifiedUnwind{object_sha:[u8;32],function_names:BTreeSet<String>}
impl QualifiedUnwind{
    pub(super) fn matches(&self,bytes:&[u8])->bool{self.object_sha==<[u8;32]>::from(Sha256::digest(bytes))}
    pub(super) fn names(&self)->&BTreeSet<String>{&self.function_names}
}
pub(super) fn emit_verified_product(mut product:ObjectProduct,frames:BTreeMap<FuncId,VerifiedFrame>)->Result<(Vec<u8>,QualifiedUnwind),String>{
    let function_names=append_verified_records(&mut product,frames)?;
    let bytes=product.emit().map_err(|e|e.to_string())?;
    let proof=QualifiedUnwind{object_sha:Sha256::digest(&bytes).into(),function_names};Ok((bytes,proof))
}
