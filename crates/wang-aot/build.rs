//! Build the runtime-object table for the in-tree AOT linker.
//!
//! All four freestanding Win64 runtime COFF objects are tracked so the
//! host-independent in-tree PE linker works from macOS/Linux cross builds as
//! well as Windows. `scripts/build-aot-runtime.ps1` (MSVC) and
//! `scripts/build-aot-runtime-cross.sh` (clang cross) regenerate them; the
//! manifest still tolerates partial checkouts without falling back to the VM.

#[path = "build_support/asset_manifest.rs"]
mod asset_manifest;
#[path = "build_support/windows_pair.rs"]
mod windows_pair;
#[path = "build_support/linux_stock_asset.rs"]
mod linux_stock_asset;
#[path = "build_support/linux_arm64_stock_asset.rs"]
mod linux_arm64_stock_asset;
#[path = "build_support/apple_stock_asset.rs"]
mod apple_stock_asset;
#[path = "build_support/apple_gui_stock_asset.rs"]
mod apple_gui_stock_asset;
#[path = "build_support/apple_gui_secure_stock_asset.rs"]
mod apple_gui_secure_stock_asset;
#[path = "build_support/apple_font_stock_asset.rs"]
mod apple_font_stock_asset;
#[path = "build_support/apple_font_secure_stock_asset.rs"]
mod apple_font_secure_stock_asset;
#[path = "build_support/secure_stock_asset.rs"]
mod secure_stock_asset;
#[cfg(feature = "linux-x64-stock-http-local")]
#[path = "build_support/http_stock_local_asset.rs"]
mod http_stock_local_asset;
#[path = "build_support/win_arm64_base_asset.rs"]
mod win_arm64_base_asset;
#[path = "build_support/win_arm64_signed_base214_asset.rs"]
mod win_arm64_signed_base214_asset;
#[path = "build_support/win_arm64_signed_secure223_asset.rs"]
mod win_arm64_signed_secure223_asset;
#[path = "build_support/win_arm64_secure_asset.rs"]
mod win_arm64_secure_asset;
#[path = "build_support/win_ed_stock_asset.rs"]
mod win_ed_stock_asset;
#[path = "build_support/win_secure_stock_asset.rs"]
mod win_secure_stock_asset;
#[path = "build_support/win_d3d12_stock_asset.rs"]
mod win_d3d12_stock_asset;
#[path = "build_support/win_cpu_window_stock_asset.rs"]
mod win_cpu_window_stock_asset;
#[path = "build_support/win64_deadline_production_assets.rs"]
mod win64_deadline_production_assets;

use std::{env, fs, path::PathBuf};

fn main() {
    let package = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // The frozen provider dispatchers retain their original runtime identity.
    // Runtime.Version and Runtime.Info use the compiler's workspace version
    // in generated code. A release bump must not retag the embedded assets.
    const PROVIDER_VERSION: &str = "\"1.0.11\"";
    let runtime = package.join("src/runtime_types.c");
    println!("cargo:rerun-if-changed={}", runtime.display());
    let definitions = fs::read_to_string(&runtime).expect("read native runtime version");
    let mut versions = definitions.lines().filter_map(|line| line.strip_prefix("#define WANG_LANGUAGE_VERSION "));
    assert_eq!(versions.next(), Some(PROVIDER_VERSION),
               "native provider version changed without a coordinated asset refresh");
    assert_eq!(versions.next(), None, "ambiguous native runtime version");

    let assets = package.join("assets");
    println!("cargo:rerun-if-changed={}", assets.display());
    let names = asset_manifest::discover(&assets)
        .unwrap_or_else(|e| panic!("cannot enumerate AOT assets in {}: {e}", assets.display()));

    // The PE linker is host-independent. Always evaluate the selected
    // embedded COFF marker against current C inputs, including non-Windows
    // development hosts. Keep the native Windows build-time guard and
    // defer refusal on other hosts to Win64 link, not unrelated VM work.
    let windows_validation_error = windows_pair::validate(&assets, &names).err();
    if env::var("TARGET").is_ok_and(|t| t.starts_with("x86_64-pc-windows-")) {
        if let Some(e) = &windows_validation_error {
            panic!(
                "Incompatible Windows AOT runtime: {e}. Run pwsh -NoProfile -File \
                 scripts/build-aot-runtime.ps1 and rebuild wang-cli. For just a stale types \
                 marker, pass -TypesOnly to the script."
            );
        }
        let missing = asset_manifest::missing_windows_objects(&names);
        if !missing.is_empty() {
            println!(
                "cargo:warning=Incomplete Windows AOT runtime: missing {}. Native linking may fail; \
                 run pwsh -NoProfile -File scripts/build-aot-runtime.ps1 and rebuild wang-cli.",
                missing.join(", ")
            );
        }
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut generated = asset_manifest::render(&names);
    generated.push_str(&format!(
        "pub const WINDOWS_RUNTIME_VALIDATION_ERROR: Option<&str> = {:?};\n",
        windows_validation_error.as_deref()
    ));
    let linux_stock_error = linux_stock_asset::validate(&package).err();
    generated.push_str(&format!(
        "pub const LINUX_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",
        linux_stock_error.as_deref()
    ));
    let arm64_linux_error=linux_arm64_stock_asset::validate(&package).err();
    let arm64_secure_error=secure_stock_asset::validate_linux_arm64(&package).err();
    generated.push_str(&format!("pub const ARM64_LINUX_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",arm64_linux_error.as_deref()));
    generated.push_str(&format!("pub const ARM64_LINUX_SECURE_VALIDATION_ERROR: Option<&str> = {:?};\n",arm64_secure_error.as_deref()));
    for (prefix,stem,notice,valid) in [
        ("ARM64_LINUX_STOCK","runtime-arm64-linux-musl","stock-linux-arm64-NOTICES.txt",arm64_linux_error.is_none()),
        ("ARM64_LINUX_SECURE","runtime-arm64-linux-secure-musl","stock-linux-arm64-secure-NOTICES.txt",arm64_secure_error.is_none()),
    ]{
        for (suffix,path,ty,mac) in [
            ("TEMPLATE",format!("{stem}.elf"),"&[u8]","include_bytes"),
            ("SHA",format!("{stem}.sha256"),"&str","include_str"),
            ("NOTICES",notice.to_owned(),"&[u8]","include_bytes"),
        ]{
            let value=if valid{format!("Some({mac}!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/assets/{path}\")))")}else{"None".to_owned()};
            generated.push_str(&format!("pub const {prefix}_{suffix}: Option<{ty}> = {value};\n"));
        }
    }
    let apple_stock_error = apple_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const APPLE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_stock_error.as_deref()));
    let window_error=apple_gui_stock_asset::validate_window(&package).err();
    generated.push_str(&format!("pub const APPLE_WINDOW_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",window_error.as_deref()));
    let apple_gui_error=apple_gui_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const APPLE_GUI_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_gui_error.as_deref()));
    let secure_stock_error = secure_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",secure_stock_error.as_deref()));
    let apple_secure_error=secure_stock_asset::validate_apple(&package).err();
    generated.push_str(&format!("pub const APPLE_SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_secure_error.as_deref()));
    let win_gui_error=win_d3d12_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_D3D12_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",win_gui_error.as_deref()));
    let win_cpu_window_error=win_cpu_window_stock_asset::validate(&package).err();
    let private_session_error=win_cpu_window_stock_asset::validate_session(&package).err();
    generated.push_str(&format!("pub const WIN_SESSION_VALIDATION_ERROR: Option<&str> = {:?};\n",private_session_error.as_deref()));
    generated.push_str(&format!("pub const WIN_CPU_WINDOW_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",win_cpu_window_error.as_deref()));
    let win_arm64_error=win_arm64_base_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_ARM64_BASE_VALIDATION_ERROR: Option<&str> = {:?};\n",win_arm64_error.as_deref()));
    for (symbol,path,ty,mac) in [
        ("TEMPLATE","assets/runtime-arm64-windows-base.exe","&[u8]","include_bytes"),
        ("SHA","assets/runtime-arm64-windows-base.sha256","&str","include_str"),
        ("EXPORTS","src/win_arm64_base_exports.txt","&str","include_str"),
        ("IMPORTS","src/win_arm64_base_imports.txt","&str","include_str"),
        ("NOTICES","assets/stock-windows-arm64-NOTICES.txt","&[u8]","include_bytes"),
    ]{
        let value=if win_arm64_error.is_none(){format!("Some({mac}!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\")))")}else{"None".into()};
        generated.push_str(&format!("pub const WIN_ARM64_BASE_{symbol}: Option<{ty}> = {value};\n"));
    }
    let signed_base_error=win_arm64_signed_base214_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_ARM64_SIGNED_BASE214_VALIDATION_ERROR: Option<&str> = {:?};\n",signed_base_error.as_deref()));
    for (symbol,path,ty,mac) in [
        ("TEMPLATE","assets/runtime-arm64-windows-signed-base214.exe","&[u8]","include_bytes"),
        ("EXPORTS","src/win_arm64_signed_base214_exports.txt","&str","include_str"),
        ("IMPORTS","../../scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt","&str","include_str"),
        ("NOTICES","assets/stock-windows-arm64-signed-base214-NOTICES.txt","&[u8]","include_bytes"),
    ]{
        let value=if signed_base_error.is_none(){format!("Some({mac}!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\")))")}else{"None".into()};
        generated.push_str(&format!("pub const WIN_ARM64_SIGNED_BASE214_{symbol}: Option<{ty}> = {value};\n"));
    }
    let signed_secure_error=win_arm64_signed_secure223_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_ARM64_SIGNED_SECURE223_VALIDATION_ERROR: Option<&str> = {:?};\n",signed_secure_error.as_deref()));
    for (symbol,path,ty,mac) in [
        ("TEMPLATE","assets/runtime-arm64-windows-signed-secure223.exe","&[u8]","include_bytes"),
        ("EXPORTS","src/win_arm64_signed_secure223_exports.txt","&str","include_str"),
        ("IMPORTS","../../scripts/package-1.1.0/WindowsArm64SignedSecure223Imports.txt","&str","include_str"),
        ("NOTICES","assets/stock-windows-arm64-signed-secure223-NOTICES.txt","&[u8]","include_bytes"),
    ]{
        let value=if signed_secure_error.is_none(){format!("Some({mac}!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\")))")}else{"None".into()};
        generated.push_str(&format!("pub const WIN_ARM64_SIGNED_SECURE223_{symbol}: Option<{ty}> = {value};\n"));
    }
    let win_arm64_secure_error=win_arm64_secure_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_ARM64_SECURE_VALIDATION_ERROR: Option<&str> = {:?};\n",win_arm64_secure_error.as_deref()));
    for (symbol,path,ty,mac) in [
        ("TEMPLATE","assets/runtime-arm64-windows-secure.exe","&[u8]","include_bytes"),
        ("SHA","assets/runtime-arm64-windows-secure.sha256","&str","include_str"),
        ("EXPORTS","src/win_arm64_secure_exports.txt","&str","include_str"),
        ("IMPORTS","src/win_arm64_secure_imports.txt","&str","include_str"),
        ("NOTICES","assets/stock-windows-arm64-secure-NOTICES.txt","&[u8]","include_bytes"),
    ]{
        let value=if win_arm64_secure_error.is_none(){format!("Some({mac}!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\")))")}else{"None".into()};
        generated.push_str(&format!("pub const WIN_ARM64_SECURE_{symbol}: Option<{ty}> = {value};\n"));
    }
    let win_ed_error=win_ed_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_ED_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",win_ed_error.as_deref()));
    let win_secure_error=win_secure_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const WIN_SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",win_secure_error.as_deref()));
    let apple_combined_error=apple_gui_secure_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const APPLE_GUI_SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_combined_error.as_deref()));
    let apple_font_error=apple_font_stock_asset::validate(&package).err();
    generated.push_str(&format!("pub const APPLE_FONT_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_font_error.as_deref()));
    let apple_gui_font_error=apple_font_stock_asset::validate_gui_font(&package).err();
    generated.push_str(&format!("pub const APPLE_GUI_FONT_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_gui_font_error.as_deref()));
    let apple_font_secure_error=apple_font_secure_stock_asset::validate(&package,false).err();
    generated.push_str(&format!("pub const APPLE_FONT_SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_font_secure_error.as_deref()));
    let apple_gui_font_secure_error=apple_font_secure_stock_asset::validate(&package,true).err();
    generated.push_str(&format!("pub const APPLE_GUI_FONT_SECURE_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",apple_gui_font_secure_error.as_deref()));
    // Optional HTTP-only profile metadata; no compiler/runtime selector uses
    // these declarations in this source stage. Absent or disabled stays None.
    #[cfg(feature = "linux-x64-stock-http-local")]
    let http_local_error=http_stock_local_asset::validate(&package).err();
    #[cfg(not(feature = "linux-x64-stock-http-local"))]
    let http_local_error=Some("stock Linux HTTP local asset: build feature disabled".to_owned());
    generated.push_str(&format!("pub const HTTP_LOCAL_STOCK_VALIDATION_ERROR: Option<&str> = {:?};\n",http_local_error.as_deref()));
    for (symbol,path) in [
        ("TEMPLATE","runtime-x64-linux-http-local-musl.elf"),
        ("NOTICES","stock-linux-http-local-NOTICES.txt"),
    ] {
        let value=if http_local_error.is_none(){format!("Some(include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/assets/{path}\")))")}else{"None".into()};
        generated.push_str(&format!("pub const HTTP_LOCAL_STOCK_{symbol}: Option<&[u8]> = {value};\n"));
    }
    fs::write(out.join("wang_aot_assets.rs"), generated)
        .expect("cannot write AOT asset manifest");

    if env::var_os("CARGO_FEATURE_WIN64_DEADLINE_PRODUCTION_ASSETS").is_some() {
        let host = env::var("HOST").expect("Cargo HOST is required");
        let target = env::var("TARGET").expect("Cargo TARGET is required");
        win64_deadline_production_assets::checked_build_snapshot(&package, &out, &host, &target)
            .unwrap_or_else(|e| panic!("Cannot qualify Win64 deadline production assets: {e}"));
    }
}
