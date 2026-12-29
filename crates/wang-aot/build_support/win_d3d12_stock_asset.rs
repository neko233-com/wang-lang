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
        .ok_or_else(|| format!("missing Windows D3D12 receipt {key}"))?;
    if v.trim_end_matches(',') != want || rows.next().is_some() {
        return Err(format!("Windows D3D12 receipt mismatch: {key}"));
    }
    Ok(())
}
pub fn validate(root: &Path) -> Result<(), String> {
    let repo = root.parent().and_then(Path::parent).ok_or("repo root")?;
    let src = root.join("src");
    let assets = root.join("assets");
    let stem = "runtime-x64-windows-d3d12";
    let template = read(&assets.join(format!("{stem}.exe")))?;
    let digest = hash(&template);
    if template.is_empty()
        || template.len() > 2 * 1024 * 1024
        || text(&assets.join(format!("{stem}.sha256")))?.trim() != digest
    {
        return Err("Windows D3D12 asset hash/size".into());
    }
    let source = text(&assets.join(format!("{stem}.sources")))?;
    let notices = text(&assets.join("stock-windows-d3d12-NOTICES.txt"))?;
    if notices.is_empty() || notices.len() > 4 * 1024 * 1024 {
        return Err("Windows D3D12 notices bounds".into());
    }
    let receipt = text(&assets.join(format!("{stem}.release.json")))?;
    let exports = text(&src.join("D3d12Exports.txt"))?;
    let imports = text(&src.join("D3d12Imports.txt"))?;
    for (k, v) in [
        ("asset_sha256", digest),
        ("source_manifest_sha256", hash(source.as_bytes())),
        ("notices_sha256", hash(notices.as_bytes())),
        ("exports_sha256", hash(exports.as_bytes())),
        ("imports_sha256", hash(imports.as_bytes())),
        ("kind", "official-win64-d3d12-template".into()),
        ("target", "x86_64-pc-windows-msvc".into()),
        ("format", "PE32+/AMD64".into()),
        (
            "provider_abi",
            "WGDL/v1+v2 surface and immutable texture".into(),
        ),
    ] {
        field(&receipt, k, &format!("\"{v}\""))?
    }
    field(&receipt, "asset_bytes", &template.len().to_string())?;
    field(&receipt, "slots_bytes_each", "4194304")?;
    field(&receipt, "raw_seed_bytes_each", "4096")?;
    field(&receipt, "repeat_link_equal", "true")?;
    field(&receipt, "sdk_stubs_redistributed", "false")?;
    for (header, blobs) in [
        (
            "GuiD3d12Shaders.h",
            [
                ("wg_d3d12_vs", "shader_vs_sha256", 1384),
                ("wg_d3d12_ps", "shader_ps_sha256", 520),
                ("wg_d3d12_root", "shader_root_sha256", 92),
            ],
        ),
        (
            "GuiD3d12TextureShaders.h",
            [
                ("wg_d3d12_tex_vs", "texture_vs_sha256", 1280),
                ("wg_d3d12_tex_ps", "texture_ps_sha256", 2452),
                ("wg_d3d12_tex_root", "texture_root_sha256", 132),
            ],
        ),
    ] {
        let shader = text(&src.join(header))?;
        for (name, key, size) in blobs {
            let marker = format!("static const unsigned char {name}[] = {{");
            let body = shader
                .split_once(&marker)
                .and_then(|(_, tail)| tail.split_once("};"))
                .ok_or("missing D3D12 shader array")?
                .0;
            let mut bytes = Vec::new();
            for row in body.split(',').map(str::trim).filter(|v| !v.is_empty()) {
                let x = row.strip_prefix("0x").ok_or("D3D12 shader token")?;
                if x.len() != 2 {
                    return Err("D3D12 shader token width".into());
                }
                bytes.push(u8::from_str_radix(x, 16).map_err(|_| "D3D12 shader hex")?);
            }
            if bytes.len() != size || !bytes.starts_with(b"DXBC") {
                return Err("D3D12 shader size/header".into());
            }
            field(&receipt, key, &format!("\"{}\"", hash(&bytes)))?;
        }
    }
    let abi = text(&src.join("gui_stock_abi.txt"))?;
    for row in [
        "wang_gui_surface_open 4 i64 i64",
        "wang_gui_submit_frame 2 i64 i64",
        "wang_gui_readback 2 i64 i64",
        "wang_gui_surface_close 1 i64 i64",
        "wang_gui_texture_upload 4 i64 i64",
        "wang_gui_texture_close 2 i64 i64",
    ] {
        if abi.lines().filter(|v| *v == row).count() != 1 {
            return Err("D3D12 typed ABI mismatch".into());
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
            return Err("invalid Windows D3D12 source manifest".into());
        }
    }
    let mut todo: Vec<String> = [
        "win_ed_runtime.c",
        "GuiD3d12Types.c",
        "GuiD3d12Provider.c",
        "D3d12Slots.S",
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
            return Err(format!("stale Windows D3D12 source {n}"));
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
        "crates/wang-aot/src/D3d12Exports.txt",
        "crates/wang-aot/src/D3d12Imports.txt",
        "crates/wang-aot/src/gui_stock_abi.txt",
        "crates/wang-aot/src/GuiD3d12Geometry.hlsl",
        "crates/wang-aot/src/GuiD3d12Texture.hlsl",
        "LICENSE",
    ];
    for n in extras {
        if entries.get(n).copied() != Some(hash(text(&repo.join(n))?.as_bytes()).as_str()) {
            return Err(format!("stale Windows D3D12 source {n}"));
        }
    }
    if entries.len() != seen.len() + extras.len() {
        return Err("Windows D3D12 source coverage mismatch".into());
    }
    Ok(())
}
