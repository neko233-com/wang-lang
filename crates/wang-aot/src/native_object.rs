//! Cranelift's object writer supports ARM64 calls on COFF but only translates
//! ADRP/ADD page references on ELF and Mach-O. Keep the Windows ISA and let
//! the same object writer place symbols before attaching these two fixups.
use cranelift_codegen::{binemit::Reloc, Context};
use cranelift_module::{DataId, FuncId, Module, ModuleReloc, ModuleRelocTarget};
use cranelift_object::{
    object::{pe, write::Relocation, RelocationFlags},
    ObjectBuilder, ObjectModule,
};
use std::ops::{Deref, DerefMut};
use target_lexicon::{Architecture, BinaryFormat};

pub(crate) struct NativeObject {
    module: ObjectModule,
    pages: Vec<(FuncId, ModuleReloc, pe::RelocationType)>,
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
        }
    }

    pub(crate) fn define_function(&mut self, id: FuncId, ctx: &mut Context) -> Result<(), String> {
        let triple = self.module.isa().triple();
        if triple.binary_format != BinaryFormat::Coff
            || !matches!(triple.architecture, Architecture::Aarch64(_))
        {
            return self
                .module
                .define_function(id, ctx)
                .map_err(|e| e.to_string());
        }
        ctx.compile(self.module.isa(), &mut Default::default())
            .map_err(|e| format!("Windows ARM64 code generation: {e:?}"))?;
        let buffer = &ctx
            .compiled_code()
            .ok_or("missing ARM64 function bytes")?
            .buffer;
        let mut ordinary = Vec::new();
        for machine in buffer.relocs() {
            let reloc = ModuleReloc::from_mach_reloc(machine, &ctx.func, id);
            match reloc.kind {
                Reloc::Aarch64AdrPrelPgHi21 | Reloc::Aarch64AddAbsLo12Nc => {
                    let typ = page_type(&reloc, buffer.data())?;
                    self.pages.push((id, reloc, typ));
                }
                Reloc::Arm64Call | Reloc::Abs8 | Reloc::Abs4 => ordinary.push(reloc),
                other => {
                    return Err(format!(
                        "unsupported Windows ARM64 COFF relocation {other:?}"
                    ))
                }
            }
        }
        self.module
            .define_function_bytes(
                id,
                u64::from(buffer.min_alignment),
                buffer.data(),
                &ordinary,
            )
            .map_err(|e| e.to_string())
    }

    pub(crate) fn emit(self) -> Result<Vec<u8>, String> {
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
        product.emit().map_err(|e| e.to_string())
    }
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
