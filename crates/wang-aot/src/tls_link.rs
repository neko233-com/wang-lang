//! Explicit native TLS archive lane. Ordinary programs never resolve or link it.
use super::*;
use cranelift_object::object::{self, Object, ObjectSymbol};

pub(super) fn supported(target: &Triple) -> bool {
    target.operating_system == OperatingSystem::Linux
        && target.environment == Environment::Musl
        && target.architecture == target_lexicon::Architecture::X86_64
}

pub(super) fn required(obj: &Path) -> Result<bool, AotError> {
    let bytes = fs::read(obj).map_err(|e| AotError::config(format!("cannot inspect TLS imports: {e}")))?;
    let file = object::File::parse(bytes.as_slice())
        .map_err(|e| AotError::config(format!("cannot inspect native object TLS imports: {e}")))?;
    Ok(file.symbols().any(|sym| sym.is_undefined() && sym.name().is_ok_and(|name| name == "wang_tls_op")))
}

pub(super) struct Inputs {
    shim: PathBuf,
    archive: PathBuf,
    unwind: PathBuf,
}

fn archive_env(key: &str) -> Result<PathBuf, AotError> {
    let path = std::env::var_os(key).map(PathBuf::from)
        .ok_or_else(|| AotError::config(format!("TLS requires explicit {key} (a trusted local x86_64 musl static archive)")))?;
    let path = path.canonicalize().map_err(|e| AotError::config(format!("invalid TLS archive {key}: {e}")))?;
    let mut magic = [0u8; 8];
    use std::io::Read;
    fs::File::open(&path).and_then(|mut file| file.read_exact(&mut magic))
        .map_err(|e| AotError::config(format!("cannot read TLS archive {key}: {e}")))?;
    if magic != *b"!<arch>\n" {
        return Err(AotError::config(format!("{key} is not a regular static archive")));
    }
    Ok(path)
}

impl Inputs {
    pub(super) fn resolve(obj: &Path, cache: &Path, target: &Triple, cross: bool) -> Result<Option<Self>, AotError> {
        if !required(obj)? { return Ok(None); }
        if !supported(target) {
            return Err(AotError::unsupported("native TLS currently requires x86_64-unknown-linux-musl"));
        }
        let archive = archive_env("WANG_TLS_STATIC_ARCHIVE")?;
        let unwind = archive_env("WANG_TLS_UNWIND_ARCHIVE")?;
        let source = concat!("#include <stdint.h>\n#include <stddef.h>\n",
            "typedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n",
            include_str!("tls_runtime.inc"));
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        target.to_string().hash(&mut hash);
        runtime_c_flags(target).hash(&mut hash);
        let shim = cache.join(format!("runtime_tls_{:016x}.o", hash.finish()));
        runtime_cache::materialize(&shim, source, |from, to| compile_c(from, to, &[], target, cross, ""))?;
        Ok(Some(Self { shim, archive, unwind }))
    }

    pub(super) fn append(&self, command: &mut Command) {
        command.arg(&self.shim).arg(&self.archive).arg(&self.unwind);
    }
}
