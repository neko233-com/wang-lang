//! Windows ARM64 frame qualification from the pinned Cranelift CompiledCode.
//! Each .pdata row is bound to the exact emitted object.
use super::win_arm64_unwind_pair::SavedRegisters;
use super::win_arm64_unwind_simple::Meta;
use cranelift_codegen::{
    binemit::Reloc,
    isa::{
        unwind::{UnwindInfo, UnwindInst},
        TargetIsa,
    },
    CompiledCode,
};
use cranelift_module::FuncId;
use cranelift_object::{
    object::{
        pe,
        write::{Relocation, Symbol, SymbolSection},
        RelocationFlags, SectionKind, SymbolFlags, SymbolKind, SymbolScope,
    },
    ObjectProduct,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct VerifiedFrame {
    code_hash: [u8; 32],
    code_len: usize,
    xdata: Vec<u8>,
}
impl VerifiedFrame {
    pub(super) fn from_compiled(code: &CompiledCode, isa: &dyn TargetIsa) -> Result<Self, String> {
        if !matches!(
            isa.triple().architecture,
            target_lexicon::Architecture::Aarch64(_)
        ) || isa.triple().operating_system != target_lexicon::OperatingSystem::Windows
        {
            return Err("ARM64 Windows unwind requires exact Windows AArch64 ISA".into());
        }
        let code_bytes = code.buffer.data();
        // Constant data is covered by the full symbol hash. Only a single
        // terminal island explicitly recorded by the producer can be outside
        // the unwind range. Branches and epilogue checks use the shorter
        // executable extent, so no return path can enter this pool.
        let executable = match code.buffer.constant_islands() {
            [] => code_bytes,
            &[(start, end)]
                if start > 0
                    && start % 4 == 0
                    && start < end
                    && end as usize == code_bytes.len()
                    && code.buffer.traps().iter().all(|t| t.offset < start)
                    && code.buffer.relocs().iter().all(|r| r.offset < start) =>
            {
                &code_bytes[..start as usize]
            }
            _ => return Err("unqualified Windows ARM64 constant islands".into()),
        };
        let mut meta = Vec::new();
        let mut saved = Vec::new();
        let mut literals = Vec::new();
        for &(at, ref inst) in code.buffer.unwind_info() {
            match *inst {
                UnwindInst::PushFrameRegs {
                    offset_upward_to_caller_sp: upward,
                } if meta.is_empty() => meta.push(Meta::Push { at, upward }),
                UnwindInst::DefineNewFrame {
                    offset_upward_to_caller_sp: upward,
                    offset_downward_to_clobbers: downward,
                } if meta.len() == 1 => meta.push(Meta::Define {
                    at,
                    upward,
                    downward,
                }),
                UnwindInst::StackAlloc { size: bytes } if meta.len() == 2 => {
                    meta.push(Meta::Alloc { at, bytes })
                }
                UnwindInst::SaveReg {
                    clobber_offset,
                    reg,
                } if meta.len() == 2
                    && saved.len() < 10
                    && reg.class() == cranelift_codegen::RegClass::Int =>
                {
                    saved.push((at, clobber_offset, reg.hw_enc()));
                }
                _ => return Err(
                    "unsupported Windows ARM64 unwind metadata (FP regs/probe/PAC/complex frame)"
                        .into(),
                ),
            }
        }
        for r in code.buffer.relocs() {
            if r.kind == Reloc::Arm64Call {
                let w = code_bytes
                    .get(r.offset as usize..)
                    .and_then(|x| x.first_chunk::<4>())
                    .ok_or("call offset")?;
                if u32::from_le_bytes(*w) & 0xfc000000 != 0x94000000 {
                    return Err("unqualified external ARM64 tail branch".into());
                }
            }
            if r.kind == Reloc::Abs8 {
                if r.addend != 0 {
                    return Err("unqualified literal relocation addend".into());
                }
                literals.push(r.offset);
            }
        }
        let frame = SavedRegisters::from_metadata(&meta, &saved)?;
        let Some(UnwindInfo::WindowsArm64(raw)) =
            code.create_unwind_info(isa).map_err(|e| e.to_string())?
        else {
            return Err("missing genuine Windows ARM64 unwind information".into());
        };
        let words = usize::from(raw.code_words());
        if words != frame.code_words() {
            return Err("unexpected Windows ARM64 unwind code-word count".into());
        }
        let mut bytes = vec![0xff; words * 4];
        raw.emit(&mut bytes);
        let trap = code.buffer.traps().last().map(|t| t.offset);
        let xdata = frame.verify_compiled(executable, &bytes, &literals, trap)?;
        Ok(Self {
            code_hash: Sha256::digest(code_bytes).into(),
            code_len: code_bytes.len(),
            xdata,
        })
    }
}

/// Candidate assembler boundary. Re-read function bytes from the genuine
/// product and require a unique verified frame for every defined text symbol.
/// The caller must not mutate product after this operation and must couple
/// exact emitted bytes hash to covered function names before PE admission.
pub(super) fn append_verified_records(
    product: &mut ObjectProduct,
    frames: BTreeMap<FuncId, VerifiedFrame>,
) -> Result<BTreeSet<String>, String> {
    if frames.is_empty() {
        return Err("no verified ARM64 functions".into());
    }
    let mut names = BTreeSet::new();
    let mut rows = Vec::new();
    for (id, frame) in frames {
        let symbol = product
            .functions
            .get(id)
            .and_then(|x| *x)
            .ok_or("frame function not declared")?
            .0;
        let s = product.object.symbol(symbol);
        let section = s.section.id().ok_or("frame function undefined")?;
        let offset = usize::try_from(s.value).map_err(|_| "frame symbol offset")?;
        let end = offset
            .checked_add(frame.code_len)
            .ok_or("frame extent overflow")?;
        let code = product
            .object
            .section(section)
            .data()
            .get(offset..end)
            .ok_or("frame product bytes bounds")?;
        if s.kind != SymbolKind::Text
            || s.size != frame.code_len as u64
            || <[u8; 32]>::from(Sha256::digest(code)) != frame.code_hash
        {
            return Err("frame bytes differ from actual compiled function".into());
        }
        let name = s.name().ok_or("frame symbol UTF8")?.to_owned();
        if name.is_empty() || !names.insert(name) {
            return Err("duplicate function frame identity".into());
        }
        rows.push((symbol, frame.xdata));
    }
    // Reject any function not participating, including a true leaf until
    // zero-frame/leaf proof is implemented rather than invented unwind.
    for (_, entry) in product.functions.iter() {
        if let Some((symbol, _)) = entry {
            let s = product.object.symbol(*symbol);
            if s.kind == SymbolKind::Text
                && s.section.id().is_some()
                && !names.contains(s.name().ok_or("function UTF8")?)
            {
                return Err("defined ARM64 function lacks unwind proof".into());
            }
        }
    }
    let pdata =
        product
            .object
            .add_section(Vec::new(), b".pdata".to_vec(), SectionKind::ReadOnlyData);
    let xdata =
        product
            .object
            .add_section(Vec::new(), b".xdata".to_vec(), SectionKind::ReadOnlyData);
    for (index, (function, bytes)) in rows.into_iter().enumerate() {
        let record = product.object.add_symbol(Symbol {
            name: format!(".Lwang_xdata_{index}").into_bytes(),
            value: 0,
            size: 0,
            kind: SymbolKind::Data,
            scope: SymbolScope::Compilation,
            weak: false,
            section: SymbolSection::Section(xdata),
            flags: SymbolFlags::None,
        });
        product.object.add_symbol_data(record, xdata, &bytes, 4);
        let offset = product.object.append_section_data(pdata, &[0; 8], 4);
        for (at, symbol) in [(offset, function), (offset + 4, record)] {
            product
                .object
                .add_relocation(
                    pdata,
                    Relocation {
                        offset: at,
                        symbol,
                        addend: 0,
                        flags: RelocationFlags::Coff {
                            typ: pe::IMAGE_REL_ARM64_ADDR32NB,
                        },
                    },
                )
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(names)
}

/// Non-serializable proof paired with the exact actual emitted object bytes.
/// Only this module, after complete actual frame coverage, can mint it.
pub(super) struct QualifiedUnwind {
    object_sha: [u8; 32],
    function_names: BTreeSet<String>,
}
impl QualifiedUnwind {
    pub(super) fn matches(&self, bytes: &[u8]) -> bool {
        self.object_sha == <[u8; 32]>::from(Sha256::digest(bytes))
    }
    pub(super) fn names(&self) -> &BTreeSet<String> {
        &self.function_names
    }
}
pub(super) fn emit_verified_product(
    mut product: ObjectProduct,
    frames: BTreeMap<FuncId, VerifiedFrame>,
) -> Result<(Vec<u8>, QualifiedUnwind), String> {
    let function_names = append_verified_records(&mut product, frames)?;
    let bytes = product.emit().map_err(|e| e.to_string())?;
    let proof = QualifiedUnwind {
        object_sha: Sha256::digest(&bytes).into(),
        function_names,
    };
    Ok((bytes, proof))
}

#[cfg(test)]
mod tests {
    use super::*;
    use object::{Object, ObjectSection};

    #[test]
    fn arm64_real_frames_reach_ordinary_and_secure_images() {
        for (source, secure) in [
            (include_str!("../../../examples/Hello.wang"), false),
            (
                "fn main(){Assert(Ptr.IsNull(Ptr.Null()));Io.Println(1);}",
                false,
            ),
            (
                include_str!("../../../tests/fixtures/RuntimeInfoProvider.wang"),
                true,
            ),
        ] {
            let build = crate::tests::in_memory_build(source);
            let compiler = crate::AotCompiler::with_source_symbols_mode(
                &build,
                false,
                Some("aarch64-pc-windows-msvc"),
                Vec::new(),
                false,
                &BTreeSet::new(),
                None,
                crate::private_symbols::Policy::Preserve,
                true,
            )
            .unwrap();
            let (mut bytes, _, _, proof) = compiler.compile_with_leaf_cache(None).unwrap();
            let proof = proof.expect("all compiler-owned frames must be covered");
            let image = crate::win_arm64_stock::prepare_selected(&bytes, &proof, secure).unwrap();
            assert_eq!(&image[..2], b"MZ");
            let object = object::File::parse(bytes.as_slice()).unwrap();
            let (start, len) = object
                .section_by_name(".xdata")
                .unwrap()
                .file_range()
                .unwrap();
            assert!(len > 8);
            bytes[start as usize] ^= 1;
            assert!(!proof.matches(&bytes));
            assert!(crate::win_arm64_stock::prepare_selected(&bytes, &proof, secure).is_err());
        }
    }
}
