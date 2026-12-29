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
        .ok_or_else(|| format!("missing Windows Ed25519 receipt {key}"))?;
    if v.trim_end_matches(',') != want || rows.next().is_some() {
        return Err(format!("Windows Ed25519 receipt mismatch: {key}"));
    }
    Ok(())
}
pub fn validate(root: &Path) -> Result<(), String> {
    let repo = root.parent().and_then(Path::parent).ok_or("repo root")?;
    let src = root.join("src");
    let assets = root.join("assets");
    let stem = "runtime-x64-windows-ed25519";
    let template = read(&assets.join(format!("{stem}.exe")))?;
    let digest = hash(&template);
    if template.is_empty()
        || template.len() > 2 * 1024 * 1024
        || text(&assets.join(format!("{stem}.sha256")))?.trim() != digest
    {
        return Err("Windows Ed25519 asset hash/size".into());
    }
    let source = text(&assets.join(format!("{stem}.sources")))?;
    let notices = text(&assets.join("stock-windows-ed25519-NOTICES.txt"))?;
    if notices.is_empty() || notices.len() > 4 * 1024 * 1024 {
        return Err("Windows Ed25519 notices bounds".into());
    }
    let receipt = text(&assets.join(format!("{stem}.release.json")))?;
    let exports = text(&src.join("win_ed_exports.txt"))?;
    let imports = text(&src.join("win_ed_imports.txt"))?;
    for (k, v) in [
        ("asset_sha256", digest),
        ("source_manifest_sha256", hash(source.as_bytes())),
        ("notices_sha256", hash(notices.as_bytes())),
        ("exports_sha256", hash(exports.as_bytes())),
        ("imports_sha256", hash(imports.as_bytes())),
        ("kind", "official-win64-ed25519-template".into()),
        ("target", "x86_64-pc-windows-msvc".into()),
        ("format", "PE32+/AMD64".into()),
        (
            "provider_abi",
            "wang_crypto_verify_ed25519 3 i64 i64".into(),
        ),
    ] {
        field(&receipt, k, &format!("\"{v}\""))?
    }
    field(&receipt, "asset_bytes", &template.len().to_string())?;
    field(&receipt, "slots_bytes_each", "4194304")?;
    field(&receipt, "raw_seed_bytes_each", "4096")?;
    field(&receipt, "repeat_link_equal", "true")?;
    field(&receipt, "remapped_build_paths", "true")?;
    field(&receipt, "sdk_stubs_redistributed", "false")?;
    let abi = text(&src.join("secure_stock_abi.txt"))?;
    if abi
        .lines()
        .filter(|l| *l == "wang_crypto_verify_ed25519 3 i64 i64")
        .count()
        != 1
    {
        return Err("Windows Ed25519 typed ABI mismatch".into());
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
            return Err("invalid Windows Ed25519 source manifest".into());
        }
    }
    let mut todo: Vec<String> = [
        "win_ed_runtime.c",
        "win_ed_crypto.c",
        "win_ed_slots.S",
        "runtime_types.c",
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
            return Err(format!("stale Windows Ed25519 source {n}"));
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
        "crates/wang-aot/src/win_ed_exports.txt",
        "crates/wang-aot/src/win_ed_imports.txt",
        "crates/wang-aot/src/secure_stock_abi.txt",
        "crates/wang-win-ed25519-runtime/Cargo.toml",
        "crates/wang-win-ed25519-runtime/Cargo.lock",
        "crates/wang-win-ed25519-runtime/src/lib.rs",
        "LICENSE",
    ];
    for n in extras {
        if entries.get(n).copied() != Some(hash(text(&repo.join(n))?.as_bytes()).as_str()) {
            return Err(format!("stale Windows Ed25519 source {n}"));
        }
    }
    if entries.len() != seen.len() + extras.len() {
        return Err("Windows Ed25519 source coverage mismatch".into());
    }
    Ok(())
}
