//! Verify optional freestanding Win64 companions before selection.
use object::{Object, ObjectSymbol};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};
fn read(path: &Path) -> Result<Vec<u8>, String> {
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
pub fn validate(root: &Path) -> Result<(), String> {
    let abi = include_str!("../src/gui_cpu_window_abi.txt");
    validate_companion(
        root,
        "cpu-window",
        &[
            "GuiCpuWindowTypes.c",
            "GuiCpuWindowProvider.c",
            "GuiCpuWindowProvider.h",
            "GuiCpuWindowRuntime.inc",
            "gui_cpu_window_abi.txt",
            "CpuWindowImports.txt",
        ],
        include_str!("../src/CpuWindowImports.txt"),
        abi,
    )
}
pub fn validate_session(root: &Path) -> Result<(), String> {
    validate_companion(
        root,
        "private-session",
        &[
            "PrivateSessionWindows.c",
            "PrivateSessionWindows.h",
            "PrivateSessionImports.txt",
        ],
        include_str!("../src/PrivateSessionImports.txt"),
        "",
    )
}
fn validate_companion(
    root: &Path,
    role: &str,
    inputs: &[&str],
    imports: &str,
    entries: &str,
) -> Result<(), String> {
    let private = role == "private-session";
    let base = root.join(format!("assets/runtime-x64-windows-{role}"));
    let bytes = read(&base.with_extension("obj"))?;
    if bytes.len() > 2097152
        || read(&base.with_extension("sha256"))?
            != format!("{:x}\n", Sha256::digest(&bytes)).as_bytes()
    {
        return Err(format!("{role} object hash/size"));
    }
    let mut manifest = String::new();
    for name in inputs {
        let src = read(&root.join("src").join(name))?;
        manifest.push_str(&format!("{:x}  {name}\n", Sha256::digest(&src)));
    }
    if read(&base.with_extension("sources"))? != manifest.as_bytes() {
        return Err(format!("{role} source mismatch"));
    }
    let file = object::File::parse(bytes.as_slice()).map_err(|e| e.to_string())?;
    if file.format() != object::BinaryFormat::Coff
        || file.architecture() != object::Architecture::X86_64
        || file.kind() != object::ObjectKind::Relocatable
    {
        return Err("expected AMD64 COFF object".into());
    }
    let mut os = BTreeSet::new();
    for line in imports.lines() {
        let (dll, name) = line.split_once('!').ok_or("malformed provider import")?;
        let allowed = if private {
            matches!(dll, "kernel32.dll" | "ntdll.dll" | "advapi32.dll")
        } else {
            matches!(
                dll,
                "user32.dll" | "kernel32.dll" | "gdi32.dll" | "imm32.dll"
            )
        };
        if !allowed || name.is_empty() || !os.insert(name) {
            return Err(format!("invalid {role} import: {line}"));
        }
    }
    let mut abi = BTreeSet::new();
    // Internal session helper has a typed native prototype in its pinned
    // header. Only the public window wrappers use the uniform i64 carrier.
    if private {
        abi.insert("wg_read_private_session");
    }
    for row in entries.lines() {
        let fields: Vec<_> = row.split_ascii_whitespace().collect();
        if fields.len() != 4
            || fields[2..] != ["i64", "i64"]
            || !matches!(fields[1], "1" | "2" | "3" | "4" | "5")
            || !abi.insert(fields[0])
        {
            return Err(format!("invalid {role} ABI row"));
        }
    }
    if abi.len() != if private { 1 } else { 12 } {
        return Err(format!("{role} ABI coverage"));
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
                return Err(format!("unapproved {role} dependency: {n}"));
            }
        } else if sym.is_global()
            && (n.starts_with("wang_") || (private && n.starts_with("wg_")))
            && (sym.kind() != object::SymbolKind::Text || !abi.remove(n))
        {
            return Err(format!("unapproved {role} definition: {n}"));
        }
    }
    if !os.is_empty() || !abi.is_empty() {
        return Err(format!("missing {role} imports {os:?} or exports {abi:?}"));
    }
    Ok(())
}
