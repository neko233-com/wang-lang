//! Compiler-owned Windows x64 stock0 CPU window profile (Win32/GDI only).
use super::win_ed_stock::{self, Profile};
use object::{Object, ObjectSymbol};
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-x64-windows-cpu-window.exe");
const SHA: &str = include_str!("../assets/runtime-x64-windows-cpu-window.sha256");
const EXPORTS: &str = include_str!("CpuWindowExports.txt");
const IMPORTS: &str = include_str!("CpuWindowImports.txt");
const NOTICES: &[u8] = include_bytes!("../assets/stock-windows-cpu-window-NOTICES.txt");
pub(super) const TABLE: &str = include_str!("gui_cpu_window_abi.txt");
fn declarations() -> impl Iterator<Item = (&'static str, usize)> {
    TABLE.lines().map(|line| {
        let mut f = line.split_ascii_whitespace();
        let name = f.next().expect("CPU window ABI symbol");
        let arity = f
            .next()
            .expect("CPU window ABI arity")
            .parse()
            .expect("CPU window ABI numeric arity");
        assert_eq!(f.next(), Some("i64"));
        assert_eq!(f.next(), Some("i64"));
        assert!(f.next().is_none());
        (name, arity)
    })
}
fn listed(symbol: &str) -> bool {
    declarations().any(|(s, n)| s == symbol && n > 0)
}
pub(super) fn requested(bytes: &[u8]) -> Result<bool, String> {
    let file = object::File::parse(bytes).map_err(|e| e.to_string())?;
    let mut required = false;
    let mut old_gui = false;
    for sym in file.symbols().filter(|s| s.is_undefined()) {
        let n = sym.name().map_err(|e| e.to_string())?;
        let n = n.strip_prefix('_').unwrap_or(n);
        if n.starts_with("wang_gui_") {
            if listed(n) {
                required = true;
            } else if super::gui_stock_abi::expected_arity(n).is_some() {
                old_gui = true;
            } else {
                return Err(
                    "Windows CPU window unknown/combined GUI provider unsupported; no fallback"
                        .into(),
                );
            }
        }
        if n.starts_with("wg_") {
            return Err("raw Windows GUI provider symbol is not admitted; no fallback".into());
        }
    }
    if !required {
        return Ok(false);
    }
    if old_gui {
        return Err(
            "combined Windows CPU window and offscreen GUI profiles not bundled; no fallback"
                .into(),
        );
    }
    if super::elf_stock::official_provider_imports(bytes)?
        || super::msi_stock_abi::provider_imports(bytes)?
        || super::font_stock_abi::provider_imports(bytes)?
        || !win_ed_stock::secure_official_set(bytes)?.is_empty()
    {
        return Err(
            "combined Windows CPU window and secure/MSI/font/TLS profiles not bundled; no fallback"
                .into(),
        );
    }
    Ok(true)
}
pub(super) fn prepare(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !requested(bytes)? {
        return Err("missing typed CPU window import".into());
    }
    win_ed_stock::prepare_profile(
        Profile {
            template: TEMPLATE,
            sha: SHA,
            exports: EXPORTS,
            imports: IMPORTS,
            notices: NOTICES,
            capacity: 4 * 1024 * 1024,
            seed: 4096,
            scalable: true,
        },
        bytes,
    )
    .map_err(|e| e.replace("stock Windows Ed25519 PE:", "stock Windows CPU window PE:"))
}
