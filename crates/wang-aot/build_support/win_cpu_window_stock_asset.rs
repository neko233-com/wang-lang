//! Verify the optional freestanding CPU window companion before selection.
use object::{Object, ObjectSymbol};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};
fn read(path: &Path) -> Result<Vec<u8>, String> {
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
pub fn validate(root: &Path) -> Result<(), String> {
    let base = root.join("assets/runtime-x64-windows-cpu-window");
    let bytes = read(&base.with_extension("obj"))?;
    if bytes.len() > 2097152
        || read(&base.with_extension("sha256"))?
            != format!("{:x}\n", Sha256::digest(&bytes)).as_bytes()
    {
        return Err("CPU window object hash/size".into());
    }
    let mut manifest = String::new();
    for name in [
        "GuiCpuWindowTypes.c",
        "GuiCpuWindowProvider.c",
        "GuiCpuWindowProvider.h",
        "GuiCpuWindowRuntime.inc",
        "gui_cpu_window_abi.txt",
        "CpuWindowImports.txt",
    ] {
        let src = read(&root.join("src").join(name))?;
        manifest.push_str(&format!("{:x}  {name}\n", Sha256::digest(&src)));
    }
    if read(&base.with_extension("sources"))? != manifest.as_bytes() {
        return Err("CPU window source mismatch".into());
    }
    let file = object::File::parse(bytes.as_slice()).map_err(|e| e.to_string())?;
    if file.format() != object::BinaryFormat::Coff
        || file.architecture() != object::Architecture::X86_64
        || file.kind() != object::ObjectKind::Relocatable
    {
        return Err("expected AMD64 COFF object".into());
    }
    let mut os = BTreeSet::new();
    for line in include_str!("../src/CpuWindowImports.txt").lines() {
        let (dll, name) = line.split_once('!').ok_or("malformed CPU window import")?;
        if !matches!(
            dll,
            "user32.dll" | "kernel32.dll" | "gdi32.dll" | "imm32.dll"
        ) || name.is_empty()
            || !os.insert(name)
        {
            return Err(format!("invalid CPU window import: {line}"));
        }
    }
    let mut abi = BTreeSet::new();
    for row in include_str!("../src/gui_cpu_window_abi.txt").lines() {
        let fields: Vec<_> = row.split_ascii_whitespace().collect();
        if fields.len() != 4
            || fields[2..] != ["i64", "i64"]
            || !matches!(fields[1], "1" | "2" | "3" | "4" | "5")
            || !abi.insert(fields[0])
        {
            return Err("invalid CPU window ABI row".into());
        }
    }
    if abi.len() != 12 {
        return Err("CPU window ABI coverage".into());
    }
    for sym in file.symbols() {
        let n = sym.name().map_err(|e| e.to_string())?;
        if sym.is_undefined() {
            if matches!(
                n,
                "wang_str_new"
                    | "wang_result_new"
                    | "wang_rt_alloc"
                    | "wang_rt_free"
                    | "memcpy"
                    | "memmove"
                    | "memset"
                    | "__chkstk"
                    | "__ImageBase"
            ) {
                continue;
            }
            if !os.remove(n.strip_prefix("__imp_").unwrap_or(n)) {
                return Err(format!("unapproved CPU window dependency: {n}"));
            }
        } else if sym.is_global()
            && n.starts_with("wang_")
            && (sym.kind() != object::SymbolKind::Text || !abi.remove(n))
        {
            return Err(format!("unapproved CPU window definition: {n}"));
        }
    }
    if !os.is_empty() || !abi.is_empty() {
        return Err(format!(
            "missing CPU window imports {os:?} or exports {abi:?}"
        ));
    }
    Ok(())
}
