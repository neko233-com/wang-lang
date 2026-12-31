//! Cranelift's object writer supports ARM64 calls on COFF but only translates
//! ADRP/ADD page references on ELF and Mach-O. Keep the Windows ISA and let
//! the same object writer place symbols before attaching these two fixups.
use cranelift_codegen::{binemit::Reloc, Context};
use cranelift_module::{DataId, FuncId, Module, ModuleReloc, ModuleRelocTarget};
use cranelift_object::{
    object::{pe, write::Relocation, RelocationFlags},
    ObjectBuilder, ObjectModule,
};
use std::{ops::{Deref, DerefMut},collections::BTreeMap};
use super::{win_arm64_preflight,win_arm64_runtime_authority::StockArm64RuntimeAuthority,win_arm64_unwind_adapter::{self,VerifiedFrame,QualifiedUnwind}};
use target_lexicon::{Architecture, BinaryFormat};

pub(crate) struct NativeObject {
    module: ObjectModule,
    pages: Vec<(FuncId, ModuleReloc, pe::RelocationType)>,
    stock_arm64: Option<(StockArm64RuntimeAuthority,BTreeMap<FuncId,VerifiedFrame>)>,
}

impl Deref for NativeObject {
    type Target = ObjectModule;
    fn deref(&self) -> &ObjectModule {
        &self.module
    }
}

impl DerefMut for NativeObject {
    fn deref_mut(&mut self) -> &mut ObjectModule {
        &mut self.module
    }
}

impl NativeObject {
    pub(crate) fn new(builder: ObjectBuilder) -> Self {
        Self {
            module: ObjectModule::new(builder),
            pages: Vec::new(),
            stock_arm64:None,
        }
    }

    pub(super) fn enable_stock_arm64(&mut self,authority:StockArm64RuntimeAuthority)->Result<(),String>{
        let isa=self.module.isa();let flags=isa.flags();
        if !crate::targets::is_stock_win_arm64(isa.triple())||isa.default_call_conv()!=cranelift_codegen::isa::CallConv::WindowsFastcall
            ||!flags.preserve_frame_pointers()||!flags.unwind_info()||flags.max_final_frame_log2()!=11
            ||self.stock_arm64.is_some()||!self.pages.is_empty(){return Err("Windows ARM64 stock frame/profile mode mismatch".into());}
        self.stock_arm64=Some((authority,BTreeMap::new()));Ok(())
    }
    pub(super) fn stock_arm64(&self)->bool{self.stock_arm64.is_some()}
    pub(super) fn stock_arm64_ordinary_task(&self)->bool{self.stock_arm64.as_ref().is_some_and(|(a,_)|a.ordinary_task())}
    pub(super) fn stock_arm64_local_i64_channel(&self)->bool{self.stock_arm64.as_ref().is_some_and(|(a,_)|a.local_i64_channel())}
    pub(super) fn stock_arm64_dispatch4(&self,name:&str)->bool{
        self.stock_arm64.as_ref().is_some_and(|(authority,_)|authority.permits_dispatch4(name))
    }
    pub(super) fn declare_runtime_in_func(&mut self,id:FuncId,func:&mut cranelift_codegen::ir::Function)->cranelift_codegen::ir::FuncRef{
        let reference=self.module.declare_func_in_func(id,func);
        if self.stock_arm64.as_ref().is_some_and(|(authority,_)|authority.permits_colocation(self.module.declarations().get_function_decl(id))){
            func.dfg.ext_funcs[reference].colocated=true;
        }
        reference
    }
    pub(crate) fn define_function_bytes(&mut self,id:FuncId,alignment:u64,bytes:&[u8],relocs:&[ModuleReloc])->Result<(),String>{
        if self.stock_arm64(){return Err("Windows ARM64 stock rejects reused/unproved function bytes".into());}
        self.module.define_function_bytes(id,alignment,bytes,relocs).map_err(|e|e.to_string())
    }
    pub(crate) fn define_function(&mut self, id: FuncId, ctx: &mut Context) -> Result<(), String> {
        #[cfg(test)]
        crate::arm64_fallible_import_inventory::observe_generated(self, id, &ctx.func)?;
        let triple = self.module.isa().triple();
        if triple.binary_format != BinaryFormat::Coff
            || !matches!(triple.architecture, Architecture::Aarch64(_))
        {
            return self
                .module
                .define_function(id, ctx)
                .map_err(|e| e.to_string());
        }
        if self.stock_arm64(){win_arm64_preflight::explicit_small_frame(&ctx.func)?;}
        ctx.compile(self.module.isa(), &mut Default::default())
            .map_err(|e| format!("Windows ARM64 code generation: {e:?}"))?;
        let buffer = &ctx
            .compiled_code()
            .ok_or("missing ARM64 function bytes")?
            .buffer;
        let mut ordinary = Vec::new();
        let mut pages=Vec::new();
        for machine in buffer.relocs() {
            let reloc = ModuleReloc::from_mach_reloc(machine, &ctx.func, id);
            match reloc.kind {
                Reloc::Aarch64AdrPrelPgHi21 | Reloc::Aarch64AddAbsLo12Nc => {
                    let typ = page_type(&reloc, buffer.data())?;
                    pages.push((reloc,typ));
                }
                Reloc::Arm64Call => {
                    if self.stock_arm64(){let at=reloc.offset as usize;let inst=buffer.data().get(at..).and_then(|tail|tail.first_chunk::<4>()).ok_or("ARM64 branch bounds")?;
                        if at%4!=0||reloc.addend!=0||u32::from_le_bytes(*inst)!=0x94000000{return Err("Windows ARM64 stock requires exact BL26 entry".into());}}
                    ordinary.push(reloc);
                },
                Reloc::Abs8 | Reloc::Abs4 if !self.stock_arm64()=>ordinary.push(reloc),
                other => {
                    return Err(format!(
                        "unsupported Windows ARM64 COFF relocation {other:?}"
                    ))
                }
            }
        }
        let proof=if self.stock_arm64(){
            validate_page_pairs(&mut pages,&ordinary,buffer.data())?;
            Some(VerifiedFrame::from_compiled(ctx.compiled_code().ok_or("missing ARM64 frame proof")?,self.module.isa())?)
        }else{None};
        self.module.define_function_bytes(id,u64::from(buffer.min_alignment),buffer.data(),&ordinary).map_err(|e| e.to_string())?;
        self.pages.extend(pages.into_iter().map(|(fixup,typ)|(id,fixup,typ)));
        if let Some(proof)=proof{if self.stock_arm64.as_mut().ok_or("lost ARM64 frame authority")?.1.insert(id,proof).is_some(){return Err("duplicate ARM64 frame proof".into());}}
        Ok(())
    }

    pub(crate) fn emit(self) -> Result<Vec<u8>, String> {
        if self.stock_arm64(){return Err("Windows ARM64 stock object requires its private unwind proof".into());}
        self.emit_with_qualification().map(|(bytes,_)|bytes)
    }
    pub(super) fn emit_with_qualification(self)->Result<(Vec<u8>,Option<QualifiedUnwind>),String>{
        let mut product = self.module.finish();
        for (id, fixup, typ) in self.pages {
            let target = match fixup.name {
                ModuleRelocTarget::User {
                    namespace: 0,
                    index,
                } => product.functions[FuncId::from_u32(index)],
                ModuleRelocTarget::User {
                    namespace: 1,
                    index,
                } => product.data_objects[DataId::from_u32(index)],
                other => return Err(format!("unsupported Windows ARM64 page target {other:?}")),
            };
            let (symbol, _) = target.ok_or("undeclared Windows ARM64 page target")?;
            let function = product.object.symbol(product.function_symbol(id));
            let section = function.section.id().ok_or("missing ARM64 code section")?;
            let offset = function
                .value
                .checked_add(u64::from(fixup.offset))
                .ok_or("Windows ARM64 relocation offset overflow")?;
            product
                .object
                .add_relocation(
                    section,
                    Relocation {
                        offset,
                        symbol,
                        addend: 0,
                        flags: RelocationFlags::Coff { typ },
                    },
                )
                .map_err(|e| format!("Windows ARM64 COFF relocation: {e}"))?;
        }
        if let Some((_,frames))=self.stock_arm64{
            let (bytes,proof)=win_arm64_unwind_adapter::emit_verified_product(product,frames)?;
            Ok((bytes,Some(proof)))
        }else{Ok((product.emit().map_err(|e|e.to_string())?,None))}
    }
}

fn validate_page_pairs(
    pages: &mut [(ModuleReloc, pe::RelocationType)],
    ordinary: &[ModuleReloc],
    code: &[u8],
) -> Result<(), String> {
    pages.sort_by_key(|(r, _)| r.offset);
    let mut occupied = std::collections::BTreeSet::new();
    for r in ordinary {
        let width = match r.kind { Reloc::Abs8 => 8u32, _ => 4u32 };
        let end = r.offset.checked_add(width).ok_or("ordinary relocation overflow")?;
        if end as usize > code.len() || !(r.offset..end).all(|i| occupied.insert(i)) {
            return Err("overlapping/out-of-range ARM64 ordinary relocation".into());
        }
    }
    if pages.len() % 2 != 0 { return Err("unpaired ARM64 page relocation".into()); }
    for pair in pages.chunks_exact(2) {
        let (high, ht) = &pair[0];
        let (low, lt) = &pair[1];
        if *ht != pe::IMAGE_REL_ARM64_PAGEBASE_REL21
            || *lt != pe::IMAGE_REL_ARM64_PAGEOFFSET_12A
            || high.offset.checked_add(4) != Some(low.offset)
            || high.addend != 0 || low.addend != 0
        { return Err("nonadjacent or wrong ARM64 page relocation pair".into()); }
        match (&high.name, &low.name) {
            (ModuleRelocTarget::User { namespace:a, index:b },
             ModuleRelocTarget::User { namespace:x, index:y }) if a == x && b == y => {}
            _ => return Err("ARM64 page relocations have different/unsupported symbols".into()),
        }
        let hi = u32::from_le_bytes(code.get(high.offset as usize..)
            .and_then(|p| p.first_chunk::<4>()).ok_or("page high bounds")?.to_owned());
        let lo = u32::from_le_bytes(code.get(low.offset as usize..)
            .and_then(|p| p.first_chunk::<4>()).ok_or("page low bounds")?.to_owned());
        let rd = hi & 31;
        if rd == 31 || hi != (0x90000000 | rd)
            || lo != (0x91000000 | (rd << 5) | rd)
        { return Err("ARM64 page pair register/opcode mismatch".into()); }
        let end = low.offset.checked_add(4).ok_or("page low extent")?;
        if !(high.offset..end).all(|i| occupied.insert(i)) {
            return Err("overlapping ARM64 page relocation pair".into());
        }
    }
    Ok(())
}

fn page_type(fixup: &ModuleReloc, code: &[u8]) -> Result<pe::RelocationType, String> {
    // COFF stores the addend in the instruction. Never silently discard an
    // explicit addend or attach a page relocation to a different opcode.
    let at = fixup.offset as usize;
    let bytes = code
        .get(at..)
        .and_then(|tail| tail.first_chunk::<4>())
        .ok_or("Windows ARM64 page fixup outside function")?;
    if at % 4 != 0 || fixup.addend != 0 {
        return Err(format!(
            "unsupported Windows ARM64 page fixup at {at} with addend {}",
            fixup.addend
        ));
    }
    let word = u32::from_le_bytes(*bytes);
    match fixup.kind {
        Reloc::Aarch64AdrPrelPgHi21 if word & 0xffff_ffe0 == 0x9000_0000 => {
            Ok(pe::IMAGE_REL_ARM64_PAGEBASE_REL21)
        }
        Reloc::Aarch64AddAbsLo12Nc if word & 0xffff_fc00 == 0x9100_0000 => {
            Ok(pe::IMAGE_REL_ARM64_PAGEOFFSET_12A)
        }
        _ => Err(format!(
            "invalid Windows ARM64 page instruction {word:#010x} at {at}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_arm64_stock_object_requires_sealed_frame_product(){
        use cranelift_codegen::{cursor::{Cursor,FuncCursor},ir::{self,InstBuilder},settings::{self,Configurable},isa};
        use cranelift_module::{Linkage,default_libcall_names};
        use object::{Object,ObjectSection};
        let mut flags=settings::builder();
        for(n,v)in [("unwind_info","true"),("preserve_frame_pointers","true"),("enable_verifier","true"),("enable_probestack","true"),("probestack_strategy","outline"),("max_final_frame_log2","11")]{flags.set(n,v).unwrap();}
        let isa=isa::lookup("aarch64-pc-windows-msvc".parse().unwrap()).unwrap().finish(settings::Flags::new(flags)).unwrap();
        let mut m=NativeObject::new(ObjectBuilder::new(isa,"exact-arm64-stock-object",default_libcall_names()).unwrap());
        // Structural compiler test only; no profile or actual Windows OS
        // assertion. The actual production path derives these names from a
        // validated immutable provider before entering NativeObject.
        let names=std::collections::BTreeSet::from(["wang_println_int".to_owned()]);
        m.enable_stock_arm64(StockArm64RuntimeAuthority::from_checked_profile(&names).unwrap()).unwrap();
        let mut sink=m.make_signature();sink.params.push(ir::AbiParam::new(ir::types::I64));
        let imported=m.declare_function("wang_println_int",Linkage::Import,&sink).unwrap();
        let mut sig=m.make_signature();sig.returns.push(ir::AbiParam::new(ir::types::I32));
        let id=m.declare_function("main",Linkage::Export,&sig).unwrap();
        assert!(m.define_function_bytes(id,4,&[0;4],&[]).is_err());
        let mut ctx=Context::new();ctx.func.signature=sig;
        let reference=m.declare_runtime_in_func(imported,&mut ctx.func);assert!(ctx.func.dfg.ext_funcs[reference].colocated);
        let block=ctx.func.dfg.make_block();let mut cur=FuncCursor::new(&mut ctx.func);cur.insert_block(block);
        let argument=cur.ins().iconst(ir::types::I64,7);cur.ins().call(reference,&[argument]);let r=cur.ins().iconst(ir::types::I32,0);cur.ins().return_(&[r]);
        m.define_function(id,&mut ctx).unwrap();
        let (bytes,proof)=m.emit_with_qualification().unwrap();let proof=proof.unwrap();assert!(proof.matches(&bytes));assert_eq!(proof.names(),&std::collections::BTreeSet::from(["main".to_owned()]));
        let f=object::File::parse(bytes.as_slice()).unwrap();assert_eq!(f.architecture(),object::Architecture::Aarch64);
        assert_eq!(f.section_by_name(".pdata").unwrap().relocations().count(),2);assert!(f.section_by_name(".xdata").is_some());
        let mut forged=bytes.clone();forged[0]^=1;assert!(!proof.matches(&forged));
    }

    #[test]
    fn rejects_invalid_page_fixups_without_touching_code() {
        let mut fix = ModuleReloc {
            kind: Reloc::Aarch64AdrPrelPgHi21,
            name: ModuleRelocTarget::user(1, 0),
            offset: 0,
            addend: 0,
        };
        let code = 0x9000_0001u32.to_le_bytes();
        assert!(page_type(&fix, &code).is_ok());
        assert!(page_type(&fix, &code[..3]).is_err());
        assert!(page_type(&fix, &0x9100_0001u32.to_le_bytes()).is_err());
        assert!(page_type(&fix, &0x9000_0021u32.to_le_bytes()).is_err());
        fix.addend = 4;
        assert!(page_type(&fix, &code).is_err());
        fix.addend = 0;
        fix.offset = 1;
        assert!(page_type(&fix, &[0, 1, 0, 0, 0x90]).is_err());
        fix.offset = u32::MAX;
        assert!(page_type(&fix, &code).is_err());
    }
}
