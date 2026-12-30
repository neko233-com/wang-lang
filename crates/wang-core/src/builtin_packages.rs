//! Official packages that are part of the language, not external Git dependencies.
//!
//! The source is embedded into the compiler/VM so `import DateTime;`,
//! `import Cron;` and `import Cli;` work in a fresh project with no
//! `wang.toml` dependency. Canonical names are PascalCase; exact previously
//! published spellings are retired from ordinary loading and retained only
//! for precise diagnostics and explicit local semantic migration.
//! AOT and Wasm use the same embedded source through the normal loader.
//!
//! Only the standard library belongs here. Database clients, UI kits, and other
//! optional packages stay in independent repositories under `libraries/`.

pub struct BuiltinPackage {
    /// Canonical case-sensitive Wang source import name.
    pub name: &'static str,
    /// Previously published exact spellings; never a case-folding lookup.
    pub legacy_name: Option<&'static str>,
    /// Unambiguous capability key; native intrinsic names stay separate.
    pub policy_name: &'static str,
    pub version: &'static str,
    pub source: &'static str,
    pub physical_file: &'static str,
}

macro_rules! builtin {
    ($name:literal, $legacy:literal, $file:literal) => {
        BuiltinPackage {
            name: $name,
            policy_name: concat!("package:", $name),
            legacy_name: Some($legacy),
            version: env!("CARGO_PKG_VERSION"),
            source: include_str!(concat!("../stdlib/", $file)),
            physical_file: $file,
        }
    };
    ($name:literal, $file:literal) => {
        BuiltinPackage {
            name: $name,
            policy_name: concat!("package:", $name),
            legacy_name: None,
            version: env!("CARGO_PKG_VERSION"),
            source: include_str!(concat!("../stdlib/", $file)),
            physical_file: $file,
        }
    };
}

static PACKAGES: &[BuiltinPackage] = &[
    builtin!("BaseEnc", "baseenc", "BaseEnc.wang"),
    builtin!("Utf8", "utf8", "Utf8.wang"),
    builtin!("Uri", "uri", "Uri.wang"),
    builtin!("JsonWire", "jsonwire", "JsonWire.wang"),
    builtin!("BigInt", "bigint", "BigInt.wang"),
    builtin!("Soa", "soa", "Soa.wang"),
    builtin!("SoaFloat", "soa_float", "SoaFloat.wang"),
    builtin!("Binary", "binary", "Binary.wang"),
    builtin!("BinaryFloat", "binary_float", "BinaryFloat.wang"),
    builtin!("Framing", "framing", "Framing.wang"),
    builtin!("Checksum", "checksum", "Checksum.wang"),
    builtin!("Zlib", "zlib", "Zlib.wang"),
    builtin!("CsvBytes", "csvbytes", "CsvBytes.wang"),
    builtin!("CsvStream", "csvstream", "CsvStream.wang"),
    builtin!("Decimal", "decimal", "Decimal.wang"),
    builtin!("DateTime", "datetime", "DateTime.wang"),
    builtin!("Cron", "cron", "Cron.wang"),
    builtin!("Cli", "cli", "Cli.wang"),
    builtin!("Stopwatch", "stopwatch", "Stopwatch.wang"),
    builtin!("Heap", "heap", "Heap.wang"),
    builtin!("Timer", "timer", "Timer.wang"),
    builtin!("TimerWheel", "TimerWheel.wang"),
    builtin!("Flags", "flags", "Flags.wang"),
    builtin!("FileSystem", "fs", "Fs.wang"),
    builtin!("IoStreams", "io", "Io.wang"),
    builtin!("OperatingSystem", "os", "Os.wang"),
    builtin!("Sync", "sync", "Sync.wang"),
    builtin!("TlsRaw", "tlsraw", "TlsRaw.wang"),
    builtin!("Server", "server", "Server.wang"),
    builtin!("YamlConfig", "yamlconfig", "YamlConfig.wang"),
    builtin!("Png", "png", "Png.wang"),
    builtin!("PngCompressed", "png_compressed", "PngCompressed.wang"),
    builtin!("TickTrace", "ticktrace", "TickTrace.wang"),
    builtin!("MinStd", "minstd", "MinStd.wang"),
    builtin!("Hit2D", "hit2d", "Hit2D.wang"),
    builtin!("Wav", "wav", "Wav.wang"),
];

/// Ordinary source/host lookup accepts canonical exact names only.
pub fn lookup(name: &str) -> Option<&'static BuiltinPackage> {
    PACKAGES.iter().find(|package| package.name == name)
}
/// Exact retired spelling: diagnostics and explicit local migration only.
pub(crate) fn lookup_retired(name:&str)->Option<&'static BuiltinPackage>{
    PACKAGES.iter().find(|package|package.legacy_name==Some(name))
}
pub(crate) fn lookup_migration(name:&str)->Option<&'static BuiltinPackage>{
    lookup(name).or_else(||lookup_retired(name))
}
/// Reservation only; this does not resolve a source import.
pub(crate) fn is_reserved_name(name:&str)->bool{lookup(name).is_some()||lookup_retired(name).is_some()}

pub fn all() -> &'static [BuiltinPackage] {
    PACKAGES
}

pub fn names() -> impl Iterator<Item = &'static str> {
    PACKAGES.iter().map(|package| package.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_sources_and_runnable_suites() {
        use std::{collections::BTreeSet, fs, path::Path};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../../libraries/libraries.json")).unwrap();
        let mut registered = BTreeSet::new();
        let mut files = BTreeSet::new();
        for item in catalog["builtin_packages"].as_array().unwrap() {
            let name = item["name"].as_str().unwrap();
            assert!(registered.insert(name), "duplicate catalog entry: {name}");
            let package = lookup(name).unwrap_or_else(|| panic!("unregistered package: {name}"));
            assert_eq!(package.version, env!("CARGO_PKG_VERSION"));
            assert!(files.insert(package.physical_file.to_owned()), "{name}");
            assert_eq!(
                item["source"],
                format!("crates/wang-core/stdlib/{}", package.physical_file)
            );
            let file_stem = package.physical_file.strip_suffix(".wang").unwrap();
            let tests = format!("crates/wang-core/stdlib/tests/{file_stem}.test.wang");
            assert_eq!(item["tests"], tests);
            let source = fs::read_to_string(root.join(tests)).unwrap();
            assert!(
                source.lines().any(|line| line.trim_start().strip_prefix('@')
                    .and_then(|text| text.strip_prefix(crate::ast::test_annotation::TEST))
                    .is_some_and(|tail| tail.is_empty() || tail.starts_with('(')
                        || tail.starts_with(char::is_whitespace))),
                "{name}"
            );
        }
        let sources: BTreeSet<_> = fs::read_dir(root.join("crates/wang-core/stdlib"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "wang"))
            .map(|p| p.file_name().unwrap().to_str().unwrap().to_owned())
            .collect();
        assert_eq!(registered.len(), PACKAGES.len());
        // Embedded by wang-cli's generator, not a registered importable package.
        assert!(files.insert("ByteMsg233.wang".to_owned()));
        assert_eq!(files, sources);
    }

    #[test]
    fn builtins_are_named_and_non_empty() {
        assert!(lookup("baseenc").is_none());
        assert_eq!(lookup_migration("baseenc").unwrap().name,"BaseEnc");
        assert!(lookup("bigint").is_none());
        assert!(lookup_migration("bigint").is_some());
        assert!(lookup("soa").is_none());
        assert!(lookup_migration("soa").is_some());
        assert!(lookup("binary").is_none());
        assert!(lookup_migration("binary").is_some());
        assert!(lookup("framing").is_none());
        assert!(lookup_migration("framing").is_some());
        assert!(lookup("checksum").is_none());
        assert!(lookup_migration("checksum").is_some());
        assert!(lookup("csvstream").is_none());
        assert!(lookup_migration("csvstream").is_some());
        assert!(lookup("utf8").is_none());
        assert!(lookup_migration("utf8").is_some());
        assert!(lookup("uri").is_none());
        assert!(lookup_migration("uri").is_some());
        assert!(lookup("decimal").is_none());
        assert!(lookup_migration("decimal").is_some());
        assert!(lookup("datetime").is_none());
        assert!(lookup_migration("datetime").is_some());
        assert!(lookup("cron").is_none());
        assert!(lookup_migration("cron").is_some());
        assert!(lookup("cli").is_none());
        assert!(lookup_migration("cli").is_some());
        assert!(lookup("stopwatch").is_none());
        assert!(lookup_migration("stopwatch").is_some());
        assert!(lookup("fs").is_none());
        assert!(lookup_migration("fs").is_some());
        assert!(lookup("flags").is_none());
        assert!(lookup_migration("flags").is_some());
        assert!(lookup("heap").is_none());
        assert!(lookup_migration("heap").is_some());
        assert!(lookup("timer").is_none());
        assert!(lookup_migration("timer").is_some());
        assert!(lookup("TimerWheel").is_some());
        assert!(lookup("timerwheel").is_none(), "not an embedded alias; external import keys are canonical");
        assert!(lookup("timer_wheel").is_none(), "never previously registered");
        assert!(lookup("io").is_none());
        assert!(lookup_migration("io").is_some());
        assert!(lookup("os").is_none());
        assert!(lookup_migration("os").is_some());
        assert!(lookup("sync").is_none());
        assert!(lookup_migration("sync").is_some());
        assert!(lookup("tlsraw").is_none());
        assert!(lookup_migration("tlsraw").is_some());
        assert!(lookup("server").is_none());
        assert!(lookup_migration("server").is_some());
        assert!(lookup("yamlconfig").is_none());
        assert!(lookup_migration("yamlconfig").is_some());
        assert!(lookup("redis").is_none());
        for reserved in ["Io", "Fs", "Os"] { assert!(lookup(reserved).is_none()); }
        assert_eq!(lookup_migration("io").unwrap().name, "IoStreams");
        assert_eq!(lookup_migration("fs").unwrap().name, "FileSystem");
        assert_eq!(lookup_migration("os").unwrap().name, "OperatingSystem");
        let mut spellings = std::collections::BTreeSet::new();
        for package in PACKAGES {
            assert!(spellings.insert(package.name));
            assert!(package.name.starts_with(|c: char| c.is_ascii_uppercase()));
            assert!(package.name.chars().all(|c| c.is_ascii_alphanumeric()));
            assert!(std::ptr::eq(lookup(package.name).unwrap(), package));
            assert_eq!(package.policy_name, format!("package:{}", package.name));
            if let Some(legacy) = package.legacy_name {
                assert!(spellings.insert(legacy));
                assert!(lookup(legacy).is_none());
                assert!(std::ptr::eq(lookup_retired(legacy).unwrap(),package));
                assert!(std::ptr::eq(lookup_migration(legacy).unwrap(),package));
            }
            assert!(lookup(&package.name.to_ascii_uppercase()).is_none());
            assert!(!package.source.trim().is_empty(), "{}", package.name);
            assert!(
                package.source.contains(package.legacy_name.unwrap_or(package.name))
                    || package.name == "DateTime"
                    || package.name == "Stopwatch"
            );
        }
    }
}
