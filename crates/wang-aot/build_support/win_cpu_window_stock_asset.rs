use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
fn hash(b: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn read(p: &Path) -> Result<Vec<u8>, String> {
    println!("cargo:rerun-if-changed={}", p.display());
    fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}
fn text(p: &Path) -> Result<String, String> {
    Ok(String::from_utf8(read(p)?)
        .map_err(|_| format!("{} UTF8", p.display()))?
        .replace("\r\n", "\n"))
}
fn safe(n: &str) -> bool {
    !n.is_empty()
        && n != "."
        && n != ".."
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
fn field(receipt: &str, key: &str, want: &str) -> Result<(), String> {
    let prefix = format!("  \"{key}\": ");
    let mut rows = receipt.lines().filter_map(|l| l.strip_prefix(&prefix));
    let v = rows
        .next()
        .ok_or_else(|| format!("missing Windows CPU window receipt {key}"))?;
    if v.trim_end_matches(',') != want || rows.next().is_some() {
        return Err(format!("Windows CPU window receipt mismatch: {key}"));
    }
    Ok(())
}
pub fn validate(root: &Path) -> Result<(), String> {
    let repo = root.parent().and_then(Path::parent).ok_or("repo root")?;
    let src = root.join("src");
    let assets = root.join("assets");
    let stem = "runtime-x64-windows-cpu-window";
    let template = read(&assets.join(format!("{stem}.exe")))?;
    let digest = hash(&template);
    if template.is_empty()
        || template.len() > 2 * 1024 * 1024
        || text(&assets.join(format!("{stem}.sha256")))?.trim() != digest
    {
        return Err("Windows CPU window asset hash/size".into());
    }
    let source = text(&assets.join(format!("{stem}.sources")))?;
    let notices = text(&assets.join("stock-windows-cpu-window-NOTICES.txt"))?;
    if notices.is_empty() || notices.len() > 4 * 1024 * 1024 {
        return Err("Windows CPU window notices bounds".into());
    }
    let receipt = text(&assets.join(format!("{stem}.release.json")))?;
    let exports = text(&src.join("CpuWindowExports.txt"))?;
    let imports = text(&src.join("CpuWindowImports.txt"))?;
    for (k, v) in [
        ("asset_sha256", digest),
        ("source_manifest_sha256", hash(source.as_bytes())),
        ("notices_sha256", hash(notices.as_bytes())),
        ("exports_sha256", hash(exports.as_bytes())),
        ("imports_sha256", hash(imports.as_bytes())),
        ("kind", "official-win64-cpu-window-template".into()),
        ("target", "x86_64-pc-windows-msvc".into()),
        ("format", "PE32+/AMD64".into()),
        ("provider_abi", "WGW1/1+WGCP/1+WGIE/1 CPU window".into()),
    ] {
        field(&receipt, k, &format!("\"{v}\""))?
    }
    field(&receipt, "asset_bytes", &template.len().to_string())?;
    field(&receipt, "slots_bytes_each", "4194304")?;
    field(&receipt, "raw_seed_bytes_each", "4096")?;
    field(&receipt, "repeat_link_equal", "true")?;
    field(&receipt, "sdk_stubs_redistributed", "false")?;
    field(
        &receipt,
        "physical_windows_runtime",
        "\"CPU window provider: structural and native typed fixture qualified\"",
    )?;
    for line in imports.lines() {
        if !(line.starts_with("KERNEL32.dll!")
            || line.starts_with("USER32.dll!")
            || line.starts_with("GDI32.dll!")
            || line.starts_with("IMM32.dll!")
            || line.starts_with("api-ms-win-crt-"))
        {
            return Err(format!("Windows CPU window forbidden OS import {line}"));
        }
    }
    let abi = text(&src.join("gui_cpu_window_abi.txt"))?;
    for row in [
        "wang_gui_cpu_window_open 4 i64 i64",
        "wang_gui_window_info 1 i64 i64",
        "wang_gui_window_poll 3 i64 i64",
        "wang_gui_window_close 1 i64 i64",
        "wang_gui_cpu_window_begin 2 i64 i64",
        "wang_gui_cpu_window_write_tile 5 i64 i64",
        "wang_gui_cpu_window_commit 3 i64 i64",
        "wang_gui_cpu_window_cancel 3 i64 i64",
        "wang_gui_cpu_window_readback_tile 4 i64 i64",
    ] {
        if abi.lines().filter(|v| *v == row).count() != 1 {
            return Err("CPU window typed ABI mismatch".into());
        }
    }
    let mut entries = BTreeMap::new();
    for line in source.lines() {
        let (h, n) = line.split_once("  ").ok_or("source manifest row")?;
        if h.len() != 64
            || !h
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || !n.split('/').all(safe)
            || entries.insert(n, h).is_some()
        {
            return Err("invalid Windows CPU window source manifest".into());
        }
    }
    let mut todo: Vec<String> = [
        "win_ed_runtime.c",
        "GuiCpuWindowTypes.c",
        "GuiCpuWindowProvider.c",
        "CpuWindowSlots.S",
        "sync_runtime.c",
        "log_runtime.c",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let mut seen = BTreeSet::new();
    while let Some(n) = todo.pop() {
        if !safe(&n) {
            return Err("invalid runtime include name".into());
        }
        if !seen.insert(n.clone()) {
            continue;
        }
        let contents = text(&src.join(&n))?;
        let path = format!("crates/wang-aot/src/{n}");
        if entries.get(path.as_str()).copied() != Some(hash(contents.as_bytes()).as_str()) {
            return Err(format!("stale Windows CPU window source {n}"));
        }
        for line in contents.lines() {
            let Some(rest) = line.trim_start().strip_prefix('#') else {
                continue;
            };
            let Some(rest) = rest.trim_start().strip_prefix("include") else {
                continue;
            };
            if let Some(rest) = rest.trim_start().strip_prefix('"') {
                let (n, _) = rest.split_once('"').ok_or("unterminated include")?;
                todo.push(n.to_owned());
            }
        }
    }
    let extras = [
        "crates/wang-aot/src/CpuWindowExports.txt",
        "crates/wang-aot/src/CpuWindowImports.txt",
        "crates/wang-aot/src/gui_cpu_window_abi.txt",
        "LICENSE",
    ];
    for n in extras {
        if entries.get(n).copied() != Some(hash(text(&repo.join(n))?.as_bytes()).as_str()) {
            return Err(format!("stale Windows CPU window source {n}"));
        }
    }
    if entries.len() != seen.len() + extras.len() {
        return Err("Windows CPU window source coverage mismatch".into());
    }
    Ok(())
}
