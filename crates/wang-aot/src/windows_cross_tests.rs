//! Cross-target AOT object contracts for Windows x64.
//!
//! These tests run on any supported host (including macOS arm64) and compile
//! Wang source for `x86_64-pc-windows-msvc`, then verify the emitted COFF
//! object keeps the expected runtime boundaries for the latest fixes.
#![cfg(test)]

use crate::tests::in_memory_build;
use crate::AotCompiler;
use cranelift_object::object::{self, Object, ObjectSection, ObjectSymbol, RelocationTarget};
use std::collections::BTreeSet;

#[test]
fn freestanding_windows_types_do_not_require_host_sort_or_c_string_search() {
    let types = include_bytes!("../assets/runtime-types-x64-windows.obj");
    let imports = undefined_symbols(types);
    for name in ["qsort", "strcmp", "strchr"] {
        assert!(!imports.contains(name), "unavailable freestanding import: {name}");
    }
}

#[test]
fn win_arm64_snapshot_emits_real_page_relocations() {
    let build = in_memory_build(include_str!("../../../examples/MatchSnapshot.wang"));
    let compiler = AotCompiler::new(&build, false, Some("windows-arm64"), Vec::new(), false).unwrap();
    let (bytes, _, _) = compiler.compile().unwrap();
    let file = object::File::parse(bytes.as_slice()).unwrap();
    assert_eq!(file.format(), object::BinaryFormat::Coff);
    assert_eq!(file.architecture(), object::Architecture::Aarch64);
    let mut pages = BTreeSet::new();
    let mut offsets = BTreeSet::new();
    for section in file.sections() {
        for (at, reloc) in section.relocations() {
            let object::RelocationFlags::Coff { typ } = reloc.flags() else { panic!() };
            let mask = match typ {
                object::pe::IMAGE_REL_ARM64_PAGEBASE_REL21 => 0x9f00_0000,
                object::pe::IMAGE_REL_ARM64_PAGEOFFSET_12A => 0xffc0_0000,
                _ => continue,
            };
            assert_eq!(at % 4, 0);
            let data = section.data().unwrap();
            let op = u32::from_le_bytes(data[at as usize..][..4].try_into().unwrap());
            let RelocationTarget::Symbol(index) = reloc.target() else { panic!() };
            let name = file.symbol_by_index(index).unwrap().name().unwrap();
            assert!(!name.is_empty());
            if typ == object::pe::IMAGE_REL_ARM64_PAGEBASE_REL21 {
                assert_eq!(op & mask, 0x9000_0000);
                pages.insert(index.0);
            } else {
                assert_eq!(op & mask, 0x9100_0000);
                offsets.insert(index.0);
            }
        }
    }
    assert!(!pages.is_empty());
    assert_eq!(pages, offsets);
    assert!(!undefined_symbols(&bytes).is_empty());
}

fn win64_object(source: &str) -> Vec<u8> {
    let build = in_memory_build(source);
    let compiler = AotCompiler::new(
        &build,
        false,
        Some("x86_64-pc-windows-msvc"),
        Vec::new(),
        false,
    )
    .unwrap();
    assert!(
        compiler.self_link_win64,
        "Win64 cross builds now share the host-independent in-tree PE linker"
    );
    let (bytes, _, _) = compiler.compile().unwrap();
    let coff = object::File::parse(bytes.as_slice()).unwrap();
    assert_eq!(coff.format(), object::BinaryFormat::Coff);
    assert_eq!(coff.architecture(), object::Architecture::X86_64);
    bytes
}

fn undefined_symbols(bytes: &[u8]) -> BTreeSet<String> {
    let file = object::File::parse(bytes).unwrap();
    let mut names = BTreeSet::new();
    for section in file.sections() {
        for (_, relocation) in section.relocations() {
            let RelocationTarget::Symbol(index) = relocation.target() else {
                continue;
            };
            let symbol = file.symbol_by_index(index).unwrap();
            if symbol.is_undefined() {
                if let Ok(name) = symbol.name() {
                    names.insert(name.to_owned());
                }
            }
        }
    }
    names
}

#[test]
fn windows_x64_cross_json_wide_unicode_and_atomics_keep_runtime_boundaries() {
    let bytes = win64_object(
        r#"
import Sync;

fn main() {
    const text = "0123456789abcd字";
    const doc = Json.Parse("[9223372036854775808,18446744073709551615]");
    const wide = Json.AsI64(Json.Get(doc, "[1]"));
    const rendered = Json.Stringify(doc);
    const atom = Json.AsI64(Json.Get(Sys.SyncAtomI64New(7), "value"));
    const stored = Sys.SyncAtomI64Store(atom, 9, "release");
    const loaded = Json.AsI64(Json.Get(Sys.SyncAtomI64Load(atom, "acquire"), "value"));
    const saved = Json.AsI64(Json.Get(stored, "ok"));
    Io.Println(ToString(wide) + ToString(text.Len()) + rendered + ToString(loaded + saved));
}
"#,
    );
    let symbols = undefined_symbols(&bytes);
    for required in [
        "wang_json_parse",
        "wang_json_get_path",
        "wang_json_checked_i64",
        "wang_json_sorted",
        "wang_str_len",
        "wang_win_atomic",
    ] {
        assert!(
            symbols.contains(required),
            "missing Windows runtime import {required}; got {symbols:?}"
        );
    }
    assert!(
        !symbols.contains("wang_posix_atomic"),
        "Windows x64 object must not route ordered atomics to POSIX: {symbols:?}"
    );
    assert!(
        !symbols.contains("wang_posix_sync"),
        "Windows x64 object must not import POSIX sync: {symbols:?}"
    );
}

#[test]
fn windows_x64_cross_runtime_info_and_string_trim_compile() {
    let bytes = win64_object(
        r#"
fn main() {
    const info = Runtime.Info();
    const platform = Runtime.Platform();
    const text = "\u{3000} 2024 September 字 🌱 \t";
    Io.Println(Json.Stringify(info) + Json.Stringify(platform) + text.Trim());
}
"#,
    );
    let symbols = undefined_symbols(&bytes);
    assert!(
        symbols.contains("wang_win_os"),
        "missing Windows OS/Runtime import: {symbols:?}"
    );
    assert!(
        symbols.contains("wang_str_trim"),
        "missing trim runtime import: {symbols:?}"
    );
}
