use std::path::Path;
use target_lexicon::{Architecture, Environment, OperatingSystem, Triple};

/// Known short names for the five active native deployment platforms. A
/// catalog entry describes configuration; it is not a platform test result.
#[derive(Debug)]
pub struct NativeTarget {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub triple: &'static str,
    pub platform: &'static str,
    pub sdk: Option<&'static str>,
}

pub static NATIVE_TARGETS: &[NativeTarget] = &[
    NativeTarget {
        name: "windows",
        aliases: &["win", "win64"],
        triple: "x86_64-pc-windows-msvc",
        platform: "windows",
        sdk: None,
    },
    NativeTarget {
        name: "windows-gnu",
        aliases: &["win-gnu", "mingw"],
        triple: "x86_64-pc-windows-gnu",
        platform: "windows",
        sdk: None,
    },
    NativeTarget {
        name: "windows-arm64",
        aliases: &["win-arm64"],
        triple: "aarch64-pc-windows-msvc",
        platform: "windows",
        sdk: None,
    },
    NativeTarget {
        name: "linux",
        aliases: &[],
        triple: "x86_64-unknown-linux-musl",
        platform: "linux",
        sdk: None,
    },
    NativeTarget {
        name: "linux-arm64",
        aliases: &[],
        triple: "aarch64-unknown-linux-musl",
        platform: "linux",
        sdk: None,
    },
    NativeTarget {
        name: "macos",
        aliases: &["darwin", "osx"],
        triple: "aarch64-apple-darwin",
        platform: "macos",
        sdk: None,
    },
    NativeTarget {
        name: "android",
        aliases: &[],
        triple: "aarch64-linux-android",
        platform: "android",
        sdk: Some("ndk"),
    },
    NativeTarget {
        name: "android-x64",
        aliases: &[],
        triple: "x86_64-linux-android",
        platform: "android",
        sdk: Some("ndk"),
    },
    NativeTarget {
        name: "ios",
        aliases: &[],
        triple: "aarch64-apple-ios",
        platform: "ios",
        sdk: Some("xcode"),
    },
];

pub fn parse_target(raw: &str) -> Result<Triple, String> {
    let unsupported_mac = || format!("unsupported AOT target `{raw}`: macOS requires Apple Silicon (arm64)");
    if raw == "macos-x64" {
        return Err(unsupported_mac());
    }
    let text = NATIVE_TARGETS
        .iter()
        .find(|target| target.name == raw || target.aliases.contains(&raw))
        .map_or(raw, |target| target.triple);
    let triple = text.parse::<Triple>()
        .map_err(|e| format!("invalid AOT target `{}`: {}", raw, e))?;
    if matches!(triple.operating_system, OperatingSystem::Darwin(_) | OperatingSystem::MacOSX(_))
        && !matches!(triple.architecture, Architecture::Aarch64(_))
    {
        return Err(unsupported_mac());
    }
    Ok(triple)
}

pub(crate) fn supports_resumable_tasks(host: &Triple, target: &Triple) -> bool {
    // The x64 static Linux link uses the same pthread WResume runtime and
    // fixed i64 slots as hosted POSIX. Do not infer Android/ARM64/glibc
    // cross-support from this exact musl lane.
    target == host || (is_win64_msvc(target) && target.environment == Environment::Msvc)
        || (target.architecture == Architecture::X86_64
            && target.operating_system == OperatingSystem::Linux
            && target.environment == Environment::Musl)
}

pub(crate) fn is_win64_msvc(target: &Triple) -> bool {
    // The freestanding Win64 runtime and in-tree PE linker use the Windows
    // x64 ABI and COFF/PE format; both the MSVC and GNU spellings of that
    // target are served by the same host-independent path.
    target.operating_system == OperatingSystem::Windows
        && target.architecture == Architecture::X86_64
        && matches!(target.environment, Environment::Msvc | Environment::Gnu)
}

/// Separate Windows AArch64 MSVC COFF stock profile. Never aliases Win64
/// x86-64, its typed executor, GUI, crypto or installer provider lanes.
pub(super) fn is_stock_win_arm64(target:&Triple)->bool{
    target.architecture==Architecture::Aarch64(target_lexicon::Aarch64Architecture::Aarch64)
        &&target.vendor==target_lexicon::Vendor::Pc&&target.operating_system==OperatingSystem::Windows
        &&target.environment==Environment::Msvc&&target.binary_format==target_lexicon::BinaryFormat::Coff
}
pub(crate) fn target_label(target: &Triple) -> String {
    target
        .to_string()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

pub(crate) fn compiler_from(
    target: &Triple,
    mut read: impl FnMut(&str) -> Option<String>,
) -> Option<(String, String)> {
    for name in [
        "TARGET_CC".to_string(),
        format!("CC_{}", target_label(target)),
    ] {
        if let Some(value) = read(&name).filter(|value| !value.trim().is_empty()) {
            return Some((name, value));
        }
    }
    None
}

pub(crate) fn target_cc(target: &Triple) -> String {
    compiler_from(target, |name| std::env::var(name).ok())
        .map(|(_, value)| value)
        .unwrap_or_else(|| "cc".to_string())
}

/// Whether the selected C driver is a clang-family compiler. Apple Command
/// Line Tools expose `cc` and `clang` as sibling wrappers; treat the macOS
/// default `cc` as clang so `--target` cross-arch selection applies.
pub(crate) fn is_clang_family(cc: &str) -> bool {
    if cc.contains("clang") {
        return true;
    }
    let base = Path::new(cc).file_stem().and_then(|s| s.to_str()).unwrap_or(cc);
    cfg!(target_os = "macos") && (base == "cc" || base == "clang")
}

/// Stock is the default across all native delivery. An unimplemented
/// provider fails closed; only exact CWANG=1 admits external C tools.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CwangMode { Stock, Hosted }
pub fn cwang_mode() -> Result<CwangMode,String> {
    match std::env::var_os("CWANG") {
        None => Ok(CwangMode::Stock),
        Some(v) if v == "0" => Ok(CwangMode::Stock),
        Some(v) if v == "1" => Ok(CwangMode::Hosted),
        _ => Err("CWANG must be exactly 0 or 1".into()),
    }
}
pub fn is_stock_linux(target:&Triple)->bool {
    target.architecture==Architecture::X86_64 && target.operating_system==OperatingSystem::Linux
        && target.environment==Environment::Musl && target.binary_format==target_lexicon::BinaryFormat::Elf
}
pub fn is_stock_linux_arm64(target:&Triple)->bool{
    target.architecture==Architecture::Aarch64(target_lexicon::Aarch64Architecture::Aarch64)
        && target.operating_system==OperatingSystem::Linux && target.environment==Environment::Musl
        && target.binary_format==target_lexicon::BinaryFormat::Elf
}
/// Exact LC_BUILD_VERSION minimum of every current Apple stock profile.
/// This is the asset's declaration, not a physical macOS 12 execution claim.
pub const APPLE_STOCK_MINIMUM_MACOS: &str = "12.0.0";
pub(crate) const APPLE_STOCK_MINIMUM_BUILD_VERSION: u32 = 12 << 16;
fn is_apple_arm64_macho(target:&Triple)->bool {
    target.architecture==Architecture::Aarch64(target_lexicon::Aarch64Architecture::Aarch64)
        && matches!(target.operating_system,OperatingSystem::Darwin(_)|OperatingSystem::MacOSX(_))
        && target.binary_format==target_lexicon::BinaryFormat::Macho
}
fn stock_apple_deployment(target:&Triple)->Result<(),String>{
    // macOS 12 starts at Darwin kernel major 21. Distinguish the two
    // explicit triple spellings; never compare a Darwin major to macOS 12.
    let too_old=match target.operating_system {
        OperatingSystem::MacOSX(Some(v))=>v.major<12,
        OperatingSystem::Darwin(Some(v))=>v.major<21,
        _=>false,
    };
    if is_apple_arm64_macho(target)&&too_old {
        return Err("E_APPLE_STOCK_DEPLOYMENT: CWANG=0 Apple arm64 stock assets require macOS 12.0.0 or newer (Darwin 21 or newer); use a supported target".into());
    }
    Ok(())
}
pub fn is_stock_apple(target:&Triple)->bool {
    is_apple_arm64_macho(target)&&stock_apple_deployment(target).is_ok()
}
pub(crate) fn selected_target(raw:Option<&str>, mode:CwangMode)->Result<Triple,String>{
    match raw {
        Some(raw)=>parse_target(raw),
        None if mode==CwangMode::Stock && cfg!(all(target_os="linux",target_arch="x86_64"))=>parse_target("linux"),
        None if mode==CwangMode::Stock && cfg!(all(target_os="linux",target_arch="aarch64"))=>parse_target("linux-arm64"),
        None=>Ok(Triple::host()),
    }
}
fn stock_win_runtime_ready(error:Option<&str>)->Result<(),String>{
    if let Some(e)=error{return Err(format!("CWANG=0 stock Windows runtime release asset invalid: {e}"));}
    Ok(())
}
/// Admission only, before user hooks, output creation, or external tool discovery.
pub fn admit_native(raw:Option<&str>, plugins:bool)->Result<CwangMode,String>{
    let mode=cwang_mode()?;
    if mode==CwangMode::Stock {
        let target=selected_target(raw,mode)?;
        if plugins {return Err("CWANG=0 stock native plugin host is not admitted; use CWANG=1 for external native adapters".into());}
        stock_apple_deployment(&target)?;
        if !is_win64_msvc(&target) && !is_stock_win_arm64(&target) && !is_stock_linux(&target) && !is_stock_linux_arm64(&target) && !is_stock_apple(&target) {
            return Err(format!("CWANG=0 stock native target {target} is not implemented; CWANG=1 explicitly selects hosted tooling"));
        }
        if is_win64_msvc(&target){stock_win_runtime_ready(crate::linker::WINDOWS_RUNTIME_VALIDATION_ERROR)?;}
        if is_stock_win_arm64(&target){crate::win_arm64_stock::base_ready()?;}
        if is_stock_linux(&target) {if let Some(e)=crate::linker::LINUX_STOCK_VALIDATION_ERROR {return Err(format!("CWANG=0 stock Linux runtime release asset invalid: {e}"));}}
        if is_stock_linux_arm64(&target){if let Some(e)=crate::linker::ARM64_LINUX_STOCK_VALIDATION_ERROR{return Err(format!("CWANG=0 Linux ARM64 runtime release asset invalid: {e}"));}}
        if is_stock_apple(&target) {if let Some(e)=crate::linker::APPLE_STOCK_VALIDATION_ERROR {return Err(format!("CWANG=0 stock Apple runtime release asset invalid: {e}"));}}
    }
    Ok(mode)
}
pub(crate) fn hosted_win_override()->bool{
    cwang_mode()==Ok(CwangMode::Hosted) && std::env::var_os("WANG_AOT_CC").is_some()
}

/// Read only the selection used by the actual native linker. Never run a C
/// compiler, inspect an alternative SDK, or disclose environment values.
#[derive(Debug, PartialEq, Eq)]
pub enum TargetTooling {
    InTreePe,
    InTreePeExperimental,
    InTreeElfExperimental,
    InTreeMachoExperimental,
    StockUnsupported,
    HostToolchain,
    ConfiguredCrossCompiler(String),
    DefaultCrossCompiler,
}

pub fn target_tooling(raw: &str) -> Result<TargetTooling, String> {
    let target = parse_target(raw)?;
    let host = Triple::host();
    if cwang_mode()?==CwangMode::Stock {
        stock_apple_deployment(&target)?;
        return Ok(if is_win64_msvc(&target)&&stock_win_runtime_ready(crate::linker::WINDOWS_RUNTIME_VALIDATION_ERROR).is_ok(){TargetTooling::InTreePe}
            else if is_stock_win_arm64(&target)&&crate::win_arm64_stock::base_ready().is_ok(){TargetTooling::InTreePeExperimental}
            else if is_stock_linux(&target) && crate::linker::LINUX_STOCK_VALIDATION_ERROR.is_none(){TargetTooling::InTreeElfExperimental}
            else if is_stock_linux_arm64(&target)&&crate::linker::ARM64_LINUX_STOCK_VALIDATION_ERROR.is_none(){TargetTooling::InTreeElfExperimental}
            else if is_stock_apple(&target) && crate::linker::APPLE_STOCK_VALIDATION_ERROR.is_none(){TargetTooling::InTreeMachoExperimental}
            else {TargetTooling::StockUnsupported});
    }
    // The in-tree PE linker is host-independent: whenever the target is Win64
    // MSVC it links the embedded freestanding runtime without an external
    // compiler. `WANG_AOT_CC` is the explicit hosted-MSVC override for a
    // Windows host only; cross hosts never use it.
    if is_win64_msvc(&target)
        && (target != host || std::env::var("WANG_AOT_CC").is_err())
    {
        return Ok(TargetTooling::InTreePe);
    }
    if target == host {
        return Ok(TargetTooling::HostToolchain);
    }
    Ok(
        match compiler_from(&target, |name| std::env::var(name).ok()) {
            Some((name, _)) => TargetTooling::ConfiguredCrossCompiler(name),
            None => TargetTooling::DefaultCrossCompiler,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumable_tasks_use_actual_host_windows_x64_or_static_linux_x64() {
        let linux = parse_target("x86_64-unknown-linux-musl").unwrap();
        let arm = parse_target("aarch64-unknown-linux-musl").unwrap();
        let glibc = parse_target("x86_64-unknown-linux-gnu").unwrap();
        let darwin = parse_target("aarch64-apple-darwin").unwrap();
        let win = parse_target("x86_64-pc-windows-msvc").unwrap();
        let win_arm = parse_target("aarch64-pc-windows-msvc").unwrap();
        for host in [&linux, &arm, &glibc, &darwin] {
            assert!(supports_resumable_tasks(host, host), "{host}");
            assert!(supports_resumable_tasks(host, &win));
            assert!(supports_resumable_tasks(host, &linux));
        }
        assert!(supports_resumable_tasks(&win, &linux));
        let android = parse_target("android-x64").unwrap();
        let ios = parse_target("ios").unwrap();
        for (host, target) in [
            (&linux, &arm),
            (&linux, &glibc),
            (&darwin, &glibc),
            (&win, &win_arm),
            (&darwin, &android),
            (&darwin, &ios),
        ] {
            assert!(!supports_resumable_tasks(host, target), "{host} -> {target}");
        }
    }
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn catalog_has_unique_aliases_and_exact_platform_scope() {
        let mut names = BTreeSet::new();
        let mut platforms = BTreeSet::new();
        for row in NATIVE_TARGETS {
            let triple = row.triple.parse::<Triple>().unwrap();
            platforms.insert(row.platform);
            for name in std::iter::once(row.name).chain(row.aliases.iter().copied()) {
                assert!(names.insert(name));
                assert_eq!(parse_target(name).unwrap(), triple);
            }
        }
        assert_eq!(
            platforms,
            BTreeSet::from(["windows", "linux", "macos", "ios", "android"])
        );
        assert!(parse_target("console").is_err());
        assert!(parse_target("wasm").is_err());
    }

    #[test]
    fn macos_targets_require_apple_silicon_even_for_explicit_triples() {
        for rejected in [
            "macos-x64", "x86_64-apple-darwin", "x86_64-apple-darwin23.0.0",
            "x86_64-apple-macosx13.0.0", "i686-apple-darwin",
        ] {
            assert!(parse_target(rejected).is_err(), "{rejected}");
            assert!(target_tooling(rejected).is_err(), "{rejected}");
        }
        for accepted in ["darwin", "macos", "osx", "aarch64-apple-darwin"] {
            assert_eq!(parse_target(accepted).unwrap().to_string(), "aarch64-apple-darwin");
        }
        for accepted in ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-musl",
                         "x86_64-linux-android", "aarch64-apple-ios"] {
            assert!(parse_target(accepted).is_ok(), "{accepted}");
        }
    }

    #[test]
    fn apple_stock_deployment_floor_distinguishes_macos_and_darwin() {
        for raw in ["aarch64-apple-macosx10.14.6","aarch64-apple-macosx11.7.0","aarch64-apple-darwin20.6.0"] {
            let t=parse_target(raw).unwrap();assert!(!is_stock_apple(&t));assert!(stock_apple_deployment(&t).unwrap_err().contains("E_APPLE_STOCK_DEPLOYMENT"),"{raw}");
        }
        for raw in ["macos","aarch64-apple-macosx","aarch64-apple-macosx12.0.0","aarch64-apple-macosx13.0.0","aarch64-apple-darwin21.0.0","aarch64-apple-darwin23.0.0"] {
            let t=parse_target(raw).unwrap();assert!(is_stock_apple(&t),"{raw}");assert!(stock_apple_deployment(&t).is_ok());
        }
    }
    #[test]
    fn stale_win_runtime_is_not_stock_ready(){
        assert!(stock_win_runtime_ready(None).is_ok());
        let error=stock_win_runtime_ready(Some("stale or invalid types source marker")).unwrap_err();
        assert!(error.contains("CWANG=0 stock Windows runtime release asset invalid")&&error.contains("stale or invalid types source marker"));
    }
    #[test]
    fn linux_defaults_to_static_self_contained_targets() {
        assert_eq!(
            parse_target("linux").unwrap().to_string(),
            "x86_64-unknown-linux-musl"
        );
        assert_eq!(
            parse_target("linux-arm64").unwrap().to_string(),
            "aarch64-unknown-linux-musl"
        );
    }

    #[test]
    fn actual_cross_selector_prefers_override_then_canonical_target_key() {
        let target = parse_target("android").unwrap();
        let key = "CC_aarch64_linux_android";
        assert_eq!(format!("CC_{}", target_label(&target)), key);
        let mut vars = BTreeMap::from([
            ("TARGET_CC", "override"),
            (key, "specific"),
            ("CC", "not_used"),
        ]);
        let pick = |vars: &BTreeMap<_, _>| {
            compiler_from(&target, |k| vars.get(k).map(|s| String::from(*s)))
        };
        assert_eq!(pick(&vars), Some(("TARGET_CC".into(), "override".into())));
        vars.insert("TARGET_CC", " ");
        assert_eq!(pick(&vars), Some((key.into(), "specific".into())));
        vars.remove(key);
        assert_eq!(pick(&vars), None);
    }
}
