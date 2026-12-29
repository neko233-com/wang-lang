//! Compiler-owned Windows x64 D3D12 surface-v1/v2 profile, no host tooling.
use super::win_ed_stock::{self, Profile};
use object::{Object, ObjectSymbol};
const TEMPLATE: &[u8] = include_bytes!("../assets/runtime-x64-windows-d3d12.exe");
const SHA: &str = include_str!("../assets/runtime-x64-windows-d3d12.sha256");
const EXPORTS: &str = include_str!("D3d12Exports.txt");
const IMPORTS: &str = include_str!("D3d12Imports.txt");
const NOTICES: &[u8] = include_bytes!("../assets/stock-windows-d3d12-NOTICES.txt");
pub(super) fn requested(bytes: &[u8]) -> Result<bool, String> {
    if !super::gui_stock_abi::provider_imports(bytes)? {
        return Ok(false);
    }
    let file = object::File::parse(bytes).map_err(|e| e.to_string())?;
    for sym in file.symbols().filter(|s| s.is_undefined()) {
        let n = sym.name().map_err(|e| e.to_string())?;
        if n.starts_with("wang_gui_")
            && !matches!(
                n,
                "wang_gui_surface_open"
                    | "wang_gui_submit_frame"
                    | "wang_gui_readback"
                    | "wang_gui_surface_close"
                    | "wang_gui_texture_upload"
                    | "wang_gui_texture_close"
            )
        {
            return Err("Windows D3D12 unknown provider unsupported; no fallback".into());
        }
    }
    if super::elf_stock::official_provider_imports(bytes)?
        || super::msi_stock_abi::provider_imports(bytes)?
    {
        return Err(
            "combined Windows D3D12 and secure/MSI profiles not bundled; no fallback".into(),
        );
    }
    Ok(true)
}
pub(super) fn prepare(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !requested(bytes)? {
        return Err("missing typed D3D12 surface import".into());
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
    .map_err(|e| e.replace("stock Windows Ed25519 PE:", "stock Windows D3D12 PE:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(source: &str) -> Vec<u8> {
        let b = crate::tests::in_memory_build(source);
        let mut c =
            crate::AotCompiler::new(&b, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false)
                .unwrap();
        c.stock_no_external_ffi = true;
        c.compile().unwrap().0
    }
    #[test]
    fn typed_d3d12_v1_scalable_actual_coff() {
        assert_eq!(crate::linker::WIN_D3D12_STOCK_VALIDATION_ERROR, None);
        let source =
            include_str!("../../wang-cli/tests/fixtures/gui-stock-surface/WinD3d12Probe.wang");
        for backend in [2, 4] {
            let source = source.replace("8,8,2,0", &format!("8,8,{backend},0"));
            let b = object(&source);
            let a = prepare(&b).unwrap();
            assert_eq!(a, prepare(&b).unwrap());
            assert!(a.len() < 256 * 1024);
        }
        let class =
            include_str!("../../wang-cli/tests/fixtures/gui-stock-surface/WinD3d12ClassProbe.wang");
        let class_object = object(class);
        let class_image = prepare(&class_object).unwrap();
        assert_eq!(class_image, prepare(&class_object).unwrap());
        let texture = include_str!(
            "../../wang-cli/tests/fixtures/gui-stock-surface/WinD3d12TextureProbe.wang"
        );
        let texture_object = object(texture);
        let texture_image = prepare(&texture_object).unwrap();
        assert_eq!(texture_image, prepare(&texture_object).unwrap());
        assert!(texture_image.len() < 256 * 1024);
        let literal = "x".repeat(81920);
        let source=format!("fn main(){{const text=\"{literal}\";Io.Println(text.Len());const r=Sys.GuiSurfaceOpen(8,8,2,0);Assert(Result.IsOk(r));const h=Result.UnwrapOr(r,0 as int64);Assert(Result.UnwrapOr(Sys.GuiSurfaceClose(h),false));}}");
        let b = object(&source);
        let file = object::File::parse(b.as_slice()).unwrap();
        use object::ObjectSection;
        assert!(file.sections().any(|s| s.size() >= 81920));
        let image = prepare(&b).unwrap();
        assert_eq!(image, prepare(&b).unwrap());
        assert!(image.len() < 256 * 1024);
        let mut forged = b.clone();
        let name = b"wang_gui_surface_open\0";
        let at = forged.windows(name.len()).position(|w| w == name).unwrap();
        forged[at + name.len() - 2] = b'x';
        assert!(requested(&forged).unwrap_err().contains("unknown"));
        let mut template = TEMPLATE.to_vec();
        template[0] ^= 1;
        assert!(win_ed_stock::prepare_profile(
            Profile {
                template: &template,
                sha: SHA,
                exports: EXPORTS,
                imports: IMPORTS,
                notices: NOTICES,
                capacity: 4 * 1024 * 1024,
                seed: 4096,
                scalable: true
            },
            &b
        )
        .unwrap_err()
        .contains("digest"));
    }
}
