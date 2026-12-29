//! Explicit opt-in native H2C archive lane, never linked by ordinary code.
use super::*;
use cranelift_object::object::{self, Object, ObjectSymbol};

pub(super) fn supported(target: &Triple) -> bool {
    target.operating_system == OperatingSystem::Linux
        && target.environment == Environment::Musl
        && target.architecture == target_lexicon::Architecture::X86_64
}

fn imported(obj: &Path, symbol: &str) -> Result<bool, AotError> {
    let bytes = fs::read(obj)
        .map_err(|e| AotError::config(format!("cannot inspect H2 imports: {e}")))?;
    let file = object::File::parse(bytes.as_slice())
        .map_err(|e| AotError::config(format!("cannot inspect native object H2 imports: {e}")))?;
    Ok(file.symbols().any(|sym| {
        sym.is_undefined() && sym.name().is_ok_and(|name| name == symbol)
    }))
}

pub(super) fn secure_required(obj: &Path) -> Result<bool, AotError> {
    imported(obj, "wang_h2_op_https")
}
pub(super) fn event_v2_required(obj: &Path) -> Result<bool, AotError> {
    imported(obj, "wang_h2_event_v2")
}
pub(super) fn required(obj: &Path) -> Result<bool, AotError> {
    Ok(imported(obj, "wang_h2_op")? || secure_required(obj)? || event_v2_required(obj)?)
}

#[derive(Clone, Copy)]
pub(super) enum Operand {
    Integer,
    Bool,
    Bytes,
}

impl Operand {
    pub(super) fn accepts(self, ty: &Type) -> bool {
        match self {
            Self::Integer => matches!(ty, Type::Int(_)),
            Self::Bool => *ty == Type::Bool,
            Self::Bytes => *ty == Type::Bytes,
        }
    }
}

pub(super) struct Operation {
    pub(super) code: i64,
    pub(super) operands: &'static [Operand],
}

/// Private C-dispatch ABI; language checker separately fixes public widths.
pub(super) fn operation(name: &str) -> Option<Operation> {
    use Operand::*;
    let (code, operands): (i64, &'static [Operand]) = match name {
        "Net.H2Open" => (0, &[Bool]),
        "Net.H2Close" => (1, &[Integer]),
        "Net.H2Feed" => (2, &[Integer, Bytes, Integer, Integer]),
        "Net.H2Drain" => (3, &[Integer, Bytes, Integer, Integer]),
        "Net.H2TransportEof" => (4, &[Integer]),
        "Net.H2Drive" => (5, &[Integer]),
        "Net.H2Status" => (6, &[Integer]),
        "Net.H2NextEvent" => (7, &[Integer, Bytes, Integer, Integer]),
        "Net.H2Consume" => (8, &[Integer, Integer, Integer]),
        "Net.H2Request" => (9, &[Integer, Bytes, Integer, Integer, Bool]),
        "Net.H2Response" => (10, &[Integer, Integer, Bytes, Integer, Integer, Bool]),
        "Net.H2Data" => (11, &[Integer, Integer, Bytes, Integer, Integer, Bool]),
        "Net.H2Trailers" => (12, &[Integer, Integer, Bytes, Integer, Integer]),
        "Net.H2Reset" => (13, &[Integer, Integer, Integer]),
        "Net.H2GoAway" => (14, &[Integer]),
        "Net.H2NextEventWithEnd" => (15, &[Integer, Bytes, Integer, Integer]),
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
    let path = std::env::var_os(key)
        .map(PathBuf::from)
        .ok_or_else(|| AotError::config(format!(
            "H2C requires explicit {key} (a trusted local x86_64 musl static archive)"
        )))?;
    let path = path.canonicalize()
        .map_err(|e| AotError::config(format!("invalid H2 archive {key}: {e}")))?;
    if !path.is_file() {
        return Err(AotError::config(format!("{key} is not a regular static archive")));
    }
    let mut magic = [0u8; 8];
    use std::io::Read;
    fs::File::open(&path).and_then(|mut file| file.read_exact(&mut magic))
        .map_err(|e| AotError::config(format!("cannot read H2 archive {key}: {e}")))?;
    if magic != *b"!<arch>\n" {
        return Err(AotError::config(format!("{key} is not a regular static archive")));
    }
    Ok(path)
}

impl Inputs {
    pub(super) fn resolve(
        obj: &Path,
        cache: &Path,
        target: &Triple,
        cross: bool,
        combined: bool,
    ) -> Result<Option<Self>, AotError> {
        if !required(obj)? {
            return Ok(None);
        }
        if !supported(target) {
            return Err(AotError::unsupported(
                "native H2C currently requires x86_64-unknown-linux-musl",
            ));
        }
        let archive = archive_env(if combined { "WANG_H2_TLS_STATIC_ARCHIVE" } else { "WANG_H2_STATIC_ARCHIVE" })?;
        let unwind = archive_env(if combined { "WANG_H2_TLS_UNWIND_ARCHIVE" } else { "WANG_H2_UNWIND_ARCHIVE" })?;
        let plain_source = concat!(
            "#include <stdint.h>\n#include <stddef.h>\n",
            "typedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n",
            include_str!("h2_runtime.inc")
        );
        let v2_define = if event_v2_required(obj)? { "#define WANG_H2_EVENT_V2 1\n" } else { "" };
        let combined_define = if combined { "#define WANG_H2_COMBINED 1\n" } else { "" };
        let source = format!("{combined_define}{v2_define}{plain_source}");
        let mut hash = DefaultHasher::new();
        source.hash(&mut hash);
        target.to_string().hash(&mut hash);
        runtime_c_flags(target).hash(&mut hash);
        let shim = cache.join(format!("runtime_h2_{:016x}.o", hash.finish()));
        runtime_cache::materialize(&shim, &source, |from, to| {
            compile_c(from, to, &[], target, cross, "")
        })?;
        Ok(Some(Self { shim, archive, unwind }))
    }

    pub(super) fn append_shim(&self, command: &mut Command) { command.arg(&self.shim); }
    pub(super) fn append_archive(&self, command: &mut Command) {
        command.arg(&self.archive).arg(&self.unwind);
    }
}
