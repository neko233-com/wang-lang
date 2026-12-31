//! Exact compiler-owned default playback route query allowlist; not raw audio FFI.
use cranelift_codegen::ir::{types, Type};
use object::{Object, ObjectSymbol};

pub(super) const TABLE: &str = include_str!("audio_output_capability_abi.txt");

pub(super) fn declarations() -> impl Iterator<Item = (&'static str, usize)> {
    TABLE.lines().map(|line| {
        let mut fields = line.split_ascii_whitespace();
        let name = fields.next().expect("output capability ABI symbol");
        let arity = fields.next().expect("output capability ABI arity").parse().expect("numeric arity");
        assert_eq!(fields.next(), Some("i64"));
        assert_eq!(fields.next(), Some("i64"));
        assert!(fields.next().is_none());
        (name, arity)
    })
}

pub(super) fn expected_arity(symbol: &str) -> Option<usize> {
    declarations().find_map(|(name, n)| (name == symbol).then_some(n))
}

pub(super) fn matches_physical(symbol: &str, params: &[Type], returns: &[Type]) -> bool {
    expected_arity(symbol) == Some(params.len())
        && params.iter().all(|t| *t == types::I64)
        && returns == [types::I64]
}

pub(super) fn provider_imports(bytes: &[u8]) -> Result<bool, String> {
    let file = object::File::parse(bytes).map_err(|e| format!("output capability object: {e}"))?;
    let mut required = false;
    for sym in file.symbols().filter(|s| s.is_undefined()) {
        let name = sym.name().map_err(|_| "invalid imported output capability symbol")?;
        let name = name.strip_prefix('_').unwrap_or(name);
        if name.starts_with("wang_audio_output_") {
            if expected_arity(name).is_none() {
                return Err("unknown official audio output dispatcher".into());
            }
            required = true;
        }
        if name.starts_with("wadc_") || name.starts_with("AudioObject")
            || name.starts_with("AudioHardware") || name.starts_with("AudioDevice")
        {
            return Err("raw audio provider symbol is not an admitted Wang import".into());
        }
    }
    Ok(required)
}
