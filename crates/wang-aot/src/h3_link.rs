//! Explicit isolated H3 archive lane; ordinary and H2/TLS programs never link it.
use super::*;
use cranelift_object::object::{self, Object, ObjectSymbol};

pub(super) fn supported(target: &Triple) -> bool {
    target.operating_system == OperatingSystem::Linux
        && target.environment == Environment::Musl
        && target.architecture == target_lexicon::Architecture::X86_64
}
fn imported(obj: &Path, symbol: &str) -> Result<bool, AotError> {
    let bytes =
        fs::read(obj).map_err(|e| AotError::config(format!("cannot inspect H3 imports: {e}")))?;
    let file = object::File::parse(bytes.as_slice())
        .map_err(|e| AotError::config(format!("cannot inspect H3 object imports: {e}")))?;
    Ok(file
        .symbols()
        .any(|s| s.is_undefined() && s.name().is_ok_and(|n| n == symbol)))
}
pub(super) fn drain_required(obj: &Path) -> Result<bool, AotError> {
    imported(obj, "wang_h3_drain_op")
}
pub(super) fn required(obj: &Path) -> Result<bool, AotError> {
    Ok(imported(obj, "wang_h3_op")? || drain_required(obj)?)
}
#[derive(Clone, Copy)]
pub(super) enum Operand {
    Integer,
    Bytes,
    Text,
    Bool,
}
impl Operand {
    pub(super) fn accepts(self, t: &Type) -> bool {
        match self {
            Self::Integer => matches!(t, Type::Int(_)),
            Self::Bytes => *t == Type::Bytes,
            Self::Text => *t == Type::Str,
            Self::Bool => *t == Type::Bool,
        }
    }
}
pub(super) struct Operation {
    pub(super) code: i64,
    pub(super) operands: &'static [Operand],
}
pub(super) fn operation(name: &str) -> Option<Operation> {
    use Operand::*;
    let (code, operands): (i64, &'static [Operand]) = match name {
        "Net.H3Listen" => (0, &[Bytes, Bytes, Text]),
        "Net.H3Connect" => (1, &[Bytes, Text, Text]),
        "Net.H3Drive" => (2, &[Integer, Integer]),
        "Net.H3Status" => (3, &[Integer]),
        "Net.H3LocalAddr" => (4, &[Integer, Bytes, Integer, Integer]),
        "Net.H3NextEvent" => (5, &[Integer, Bytes, Integer, Integer]),
        "Net.H3Request" => (6, &[Integer, Integer, Bytes, Integer, Integer, Bool]),
        "Net.H3Response" => (7, &[Integer, Integer, Bytes, Integer, Integer, Bool]),
        "Net.H3Data" => (8, &[Integer, Integer, Bytes, Integer, Integer, Bool]),
        "Net.H3Trailers" => (9, &[Integer, Integer, Bytes, Integer, Integer]),
        "Net.H3Consume" => (10, &[Integer, Integer, Integer]),
        "Net.H3Cancel" => (11, &[Integer, Integer]),
        "Net.H3CloseConnection" => (12, &[Integer, Integer]),
        "Net.H3Close" => (13, &[Integer]),
        "Net.H3BeginDrain" => (14, &[Integer]),
        _ => return None,
    };
    Some(Operation { code, operands })
}
pub(super) struct Inputs {
    shim: PathBuf,
    archive: PathBuf,
    unwind: PathBuf,
}
fn archive_env(key: &str) -> Result<PathBuf, AotError> {
    let path = std::env::var_os(key).map(PathBuf::from).ok_or_else(|| {
        AotError::config(format!(
            "H3 requires explicit {key} (a trusted local x86_64 musl static archive)"
        ))
    })?;
    let path = path
        .canonicalize()
        .map_err(|e| AotError::config(format!("invalid H3 archive {key}: {e}")))?;
    if !path.is_file() {
        return Err(AotError::config(format!(
            "{key} is not a regular static archive"
        )));
    }
    let mut magic = [0u8; 8];
    use std::io::Read;
    fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map_err(|e| AotError::config(format!("cannot read H3 archive {key}: {e}")))?;
    if magic != *b"!<arch>\n" {
        return Err(AotError::config(format!(
            "{key} is not a regular static archive"
        )));
    }
    Ok(path)
}
impl Inputs {
    pub(super) fn resolve(
        obj: &Path,
        cache: &Path,
        target: &Triple,
        cross: bool,
    ) -> Result<Option<Self>, AotError> {
        if !required(obj)? {
            return Ok(None);
        }
        if !supported(target) {
            return Err(AotError::unsupported(
                "native H3 currently requires x86_64-unknown-linux-musl",
            ));
        }
        let archive = archive_env("WANG_H3_STATIC_ARCHIVE")?;
        let unwind = archive_env("WANG_H3_UNWIND_ARCHIVE")?;
        let plain=concat!("#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\n","typedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n",include_str!("h3_runtime.inc"));
        let source = if drain_required(obj)? {
            format!("#define WANG_H3_DRAIN 1\n{plain}")
        } else {
            plain.to_string()
        };
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        target.to_string().hash(&mut hash);
        runtime_c_flags(target).hash(&mut hash);
        let shim = cache.join(format!("runtime_h3_{:016x}.o", hash.finish()));
        runtime_cache::materialize(&shim, &source, |from, to| {
            compile_c(from, to, &[], target, cross, "")
        })?;
        Ok(Some(Self {
            shim,
            archive,
            unwind,
        }))
    }
    pub(super) fn append(&self, command: &mut Command) {
        command.arg(&self.shim).arg(&self.archive).arg(&self.unwind);
    }
}
