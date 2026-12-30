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
