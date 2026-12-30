//! Compiler-owned Linux ARM64 profile selection; experimental until actual qualification.
use object::{Object,ObjectSymbol};
use sha2::{Digest,Sha256};
use std::collections::BTreeSet;
use super::{elf_stock,elf_stock_aarch64,linker};
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String>{
    if let Some(e)=linker::ARM64_LINUX_STOCK_VALIDATION_ERROR{return Err(format!("CWANG=0 stock Linux ARM64 runtime asset invalid: {e}"));}
    let base=linker::ARM64_LINUX_STOCK_TEMPLATE.ok_or("missing validated Linux ARM64 base template")?;
    let base_sha=linker::ARM64_LINUX_STOCK_SHA.ok_or("missing Linux ARM64 base digest")?;
    let notice=linker::ARM64_LINUX_STOCK_NOTICES.ok_or("missing Linux ARM64 base notice")?;
    if format!("{:x}",Sha256::digest(base))!=base_sha.trim(){return Err("Linux ARM64 base digest mismatch".into());}
    let public=elf_stock::public_runtime_imports()?;
    if elf_stock::official_provider_imports(bytes)?{
        if let Some(e)=linker::ARM64_LINUX_SECURE_VALIDATION_ERROR{return Err(format!("CWANG=0 official Linux ARM64 secure provider asset invalid: {e}"));}
        let template=linker::ARM64_LINUX_SECURE_TEMPLATE.ok_or("missing validated Linux ARM64 secure template")?;
        let digest=linker::ARM64_LINUX_SECURE_SHA.ok_or("missing Linux ARM64 secure digest")?;
        let notices=linker::ARM64_LINUX_SECURE_NOTICES.ok_or("missing Linux ARM64 secure notices")?;
        if format!("{:x}",Sha256::digest(template))!=digest.trim(){return Err("Linux ARM64 secure digest mismatch".into());}
        let base_file=object::File::parse(base).map_err(|e|e.to_string())?;
        let mut allowed=BTreeSet::new();
        for symbol in base_file.symbols().filter(|s|s.is_definition()&&s.is_global()){allowed.insert(symbol.name().map_err(|e|e.to_string())?.to_owned());}
        allowed.extend(super::secure_stock_abi::declarations().map(|(n,_)|n.to_owned()));
        elf_stock_aarch64::prepare_arm64_with(template,bytes,notices,Some(&allowed),&public)
    }else{elf_stock_aarch64::prepare_arm64_with(base,bytes,notice,None,&public)}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn arm64_stock_empty_literal_keeps_real_extent_and_refuses_forged_symbol() {
        use object::ObjectSection;
        let build=crate::tests::in_memory_build(r#"fn main(){Io.Println("");Io.Println("Z");}"#);
        let mut compiler=crate::AotCompiler::new(&build,false,Some("aarch64-unknown-linux-musl"),Vec::new(),false).unwrap();
        compiler.stock_no_external_ffi=true;
        let (bytes,_,_)=compiler.compile().unwrap();
        let obj=object::File::parse(&*bytes).unwrap();
        let mut empty=None;let mut nonempty=false;
        for sym in obj.symbols().filter(|s|s.is_definition()&&s.name().is_ok_and(|n|n.starts_with(".wang.str."))){
            let sec=obj.section_by_index(sym.section_index().unwrap()).unwrap();
            let start=usize::try_from(sym.address()-sec.address()).unwrap();
            let end=start+usize::try_from(sym.size()).unwrap();
            let data=sec.data().unwrap();
            assert!(sym.size()>0&&end<=data.len(),"literal symbol must own actual bytes");
            if &data[start..end]==b"\0"{empty=Some((sym.index().0,sec.size()));}
            if &data[start..end]==b"Z"{nonempty=true;}
        }
        let (index,section_size)=empty.expect("empty literal one-byte zero backing symbol");
        assert!(nonempty,"nonempty literal bytes must remain unchanged");
        assert!(prepare(&bytes).is_ok(),"genuine generated zero-length logical string must link");
        // ELF64 symbol st_size at byte16 of the 24-byte record. Mutate only
        // the selected actual object's symbol extent, preserving relocation.
        let (symtab_offset,symtab_size)=obj.section_by_name(".symtab").unwrap().file_range().unwrap();
        let relative=index.checked_mul(24).and_then(|n|n.checked_add(16)).unwrap();
        assert!((relative+8) as u64<=symtab_size);
        let at=usize::try_from(symtab_offset).unwrap()+relative;
        for length in [0,section_size+1]{
            let mut forged=bytes.clone();
            forged[at..at+8].copy_from_slice(&length.to_le_bytes());
            let error=prepare(&forged).unwrap_err();
            assert!(error.contains("symbol extent outside allocated section"),"{error}");
        }
    }
    #[test]
    fn arm64_stock_sha_and_new_atomic_dispatches(){
        for source in [
            "fn main(){const r=Crypto.Sha256Begin(0 as int64);Io.Println(Result.IsOk(r));}",
            "fn main(){const b=Bytes.New(1);const r=Sys.FsWriteByteBufNewAtomic(\"ignored\",b);Io.Println(Result.IsOk(r));}",
        ]{
            let build=crate::tests::in_memory_build(source);
            let mut compiler=crate::AotCompiler::new(&build,false,Some("aarch64-unknown-linux-musl"),Vec::new(),false).unwrap();
            compiler.stock_no_external_ffi=true;
            let (bytes,_,_)=compiler.compile().unwrap();
            let obj=object::File::parse(&*bytes).unwrap();
            assert!(obj.symbols().any(|s|s.is_undefined()&&s.name().ok()==Some("wang_posix_fs")));
            assert!(prepare(&bytes).is_ok());
        }
    }
}
