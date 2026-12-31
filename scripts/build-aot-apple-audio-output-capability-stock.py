#!/usr/bin/env python3
"""Maintainer-only scoped Apple ARM64 default audio output route metadata asset."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shlex
import subprocess
import sys
import tempfile

STEM = "runtime-arm64-macos-audio-capability"
NOTICE_NAME = "stock-apple-audio-capability-NOTICES.txt"
EXTRA = (
    "AudioOutputCapabilityProvider.h", "AppleAudioOutputCapabilityProvider.c",
    "AudioOutputCapabilityRuntime.inc", "audio_output_capability_abi.txt",
)
ABI = b"wang_audio_output_default_availability 1 i64 i64\n"
IMPORTS = [
    "/System/Library/Frameworks/CoreAudio.framework/Versions/A/CoreAudio",
    "/usr/lib/libSystem.B.dylib",
]
CLT = Path("/Library/Developer/CommandLineTools/usr/bin")
SDK = Path("/Library/Developer/CommandLineTools/SDKs/MacOSX27.3.sdk")
CLANG = CLT / "clang"
NM = CLT / "nm"
OTOOL = CLT / "otool"
DYLD_INFO = CLT / "dyld_info"
PINNED = {
    "clang_sha256": (CLANG, "47329d4bda4a5d8b231eafd906eb54d319e430157cd435bd89b7809cdbba70af"),
    "ld_sha256": (CLT / "ld", "3db20114ada65fb60ef3be5e40ed53d76c8bd6d3cf58a9ac00abfcdaccdb0e10"),
    "nm_sha256": (NM, "97df128aaf43541db656d2babbb15ba683d3053d33c723bca12c536feab56bb1"),
    "otool_sha256": (OTOOL, "21760abed8cbe593017696caf6d903b5840f8286a7f5b7e4fca5bf80dba764e7"),
    "dyld_info_sha256": (DYLD_INFO, "0b984f63fabcef075db2cb8b5198ebf79f5546c5dee19e5416cf996b1498d30c"),
    "sdk_settings_sha256": (SDK / "SDKSettings.json", "b57cfc491bdb4fd38c1c044fa558b2578fb560d630219a82f76b9b181f45789c"),
    "sdk_coreaudio_tbd_sha256": (SDK / "System/Library/Frameworks/CoreAudio.framework/CoreAudio.tbd", "78cbfd0cdef38c7b0c60f5b4c807fd34388cf964737e49a4cc0af85f3dc89a31"),
}
SDK_VERSION = "macosx27.3"
CLANG_VERSION = "Apple clang version 21.0.0 (clang-2100.5.3.3)"
ORDINARY_IMPORTS = ["/usr/lib/libSystem.B.dylib"]
CORE_AUDIO_SYMBOLS = {"_AudioObjectHasProperty", "_AudioObjectGetPropertyData"}
NOTICE_PREFIX = (
    b"Wang compiler-owned macOS ARM64 default audio output route capability (MIT).\n"
    b"Only Wang runtime code and compiler-generated linking metadata are embedded.\n"
    b"Apple CoreAudio and libSystem are OS ABI dynamic imports, not redistributed SDK stubs.\n"
    b"Read-only default-route metadata only; no playback, capture, device identity or permission.\n"
    b"Maintainer SDK and toolchain prepare this release asset only; users do not invoke them.\n\n"
)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def digest_file(path):
    sha = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024*1024), b""):
            sha.update(chunk)
    return sha.hexdigest()

def command(*args):
    return subprocess.run([str(arg) for arg in args], check=True, capture_output=True, text=True, timeout=120).stdout

def global_exports(path):
    names = []
    for line in command(NM, "-gU", path).splitlines():
        fields = line.split()
        assert len(fields) == 3 and re.fullmatch(r"[a-fA-F0-9]+", fields[0]) and fields[1] in ("T","D","B","S","R"), line
        names.append(fields[2])
    assert len(names) == len(set(names))
    return names

def verify_pins():
    assert SDK.is_dir() and SDK.resolve() == SDK
    for key, (path, sha) in PINNED.items():
        assert digest_file(path) == sha, f"changed exact maintainer input: {key}"
    assert command(CLANG, "--version").splitlines()[0] == CLANG_VERSION
    assert json.loads((SDK / "SDKSettings.json").read_bytes())["CanonicalName"] == SDK_VERSION
    return {key: sha for key, (_, sha) in PINNED.items()}

def binding_digest(rows, libraries):
    return digest("".join(f"{name}\t{ordinal}\t{libraries[ordinal-1]}\n" for name, ordinal in sorted(rows.items())).encode())

def bind_evidence(path, libraries):
    actual = [line.strip().split(" (",1)[0] for line in command(OTOOL, "-L", path).splitlines()[1:]]
    assert actual == libraries, actual
    short = {Path(lib).name.split(".",1)[0]: i+1 for i, lib in enumerate(libraries)}
    assert len(short) == len(libraries)
    nm = {}
    for line in command(NM, "-m", "-u", path).splitlines():
        match = re.fullmatch(r"\s*\(undefined\) external (\S+) \(from ([^)]+)\)\s*", line)
        assert match, ("unexpected or weak/flat nm undefined symbol", line)
        name, lib = match.groups()
        assert name.startswith("_") and name not in nm and lib in short
        nm[name] = short[lib]
    dyld = {}
    lines = command(DYLD_INFO, "-imports", path).splitlines()
    assert len(lines) >= 2 and lines[0].endswith("[arm64]:") and lines[1].strip() == "-imports:"
    for index, line in enumerate(lines[2:]):
        match = re.fullmatch(r"\s*0x([a-fA-F0-9]+)\s+(\S+)\s+\(from ([^)]+)\)\s*", line)
        assert match, ("unexpected or weak/flat chained import", line)
        idx, name, lib = match.groups()
        assert int(idx, 16) == index and name.startswith("_") and name not in dyld and lib in short
        dyld[name] = short[lib]
    assert dyld == nm, "nlist and chained dyld import evidence disagree"
    return nm, binding_digest(nm,libraries), binding_digest(dyld,libraries)

def main():
    # Non-assert guard: python -O must never be able to erase the safeguards.
    if not sys.flags.isolated or not sys.dont_write_bytecode or sys.flags.optimize != 0:
        raise RuntimeError("run with python -I -B and optimization disabled")
    allowed = {"PATH","HOME","TMPDIR","LANG","LC_ALL","__CF_USER_TEXT_ENCODING"}
    if ("PYTHONOPTIMIZE" in os.environ or not set(os.environ) <= allowed
            or os.environ.get("PATH") != "/usr/bin:/bin"
            or os.environ.get("LANG") != "C" or os.environ.get("LC_ALL") != "C"):
        raise RuntimeError("run from the reviewed scrubbed environment")
    pins = verify_pins()
    parser = argparse.ArgumentParser()
    parser.add_argument("--maintainer", action="store_true", required=True)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--out-dir", type=Path, required=True)
    args = parser.parse_args()
    assert args.maintainer and os.uname().sysname == "Darwin" and os.uname().machine == "arm64"
    repo = args.repo.resolve()
    src = repo / "crates/wang-aot/src"
    assets = repo / "crates/wang-aot/assets"
    out = args.out_dir.resolve()
    # Private output directory only; never overwrite historical repository assets.
    assert out.is_dir() and out != assets.resolve() and not out.is_relative_to(repo)
    # The maintainer launcher must provide private owned HOME/TMPDIR siblings
    # under the same isolated root, not user-home compiler configuration.
    for key in ("HOME", "TMPDIR"):
        directory = Path(os.environ[key]).resolve()
        assert directory.is_dir() and directory.is_relative_to(out.parent)
        assert directory.stat().st_uid == os.getuid() and directory.stat().st_mode & 0o077 == 0
    outputs = [STEM + ".macho", STEM + ".sha256", STEM + ".sources", STEM + ".release.json", NOTICE_NAME]
    assert all(not (out / name).exists() for name in outputs)
    renderer = repo / "scripts/build-aot-apple-stock.py"
    base_module = runpy.run_path(str(renderer))
    base_sources = base_module["sources"](src)
    base_manifest = "".join(f"{digest(data)}  {name}\n" for name, data in sorted(base_sources.items())).encode()
    assert base_manifest == (assets / "runtime-arm64-macos.sources").read_bytes(), "ordinary stock runtime source closure is stale"
    base_asset = assets / "runtime-arm64-macos.macho"
    base_sha = digest(base_asset.read_bytes())
    assert (assets / "runtime-arm64-macos.sha256").read_bytes() == (base_sha + "\n").encode()
    ordinary = global_exports(base_asset)
    ordinary_export_bytes = ("\n".join(sorted(ordinary)) + "\n").encode()
    assert len(ordinary) == 273 and digest(ordinary_export_bytes) == "ecc5cdf57b9bca06be279f1568ceb331249d25c603761b433f38006f44775ae9"
    expected = set(ordinary) | {"_wang_audio_output_default_availability"}
    assert len(expected) == 274
    ordinary_bindings, ordinary_binding_sha, ordinary_dyld_sha = bind_evidence(base_asset, ORDINARY_IMPORTS)
    assert len(ordinary_bindings) == 155 and set(ordinary_bindings.values()) == {1}
    assert ordinary_binding_sha == ordinary_dyld_sha == "7416a79ad55fa92c55a996a194747091a9a4d555a1682cd7ec78acda360c10ab"
    expected_bindings = {symbol:2 for symbol in ordinary_bindings}
    assert not (CORE_AUDIO_SYMBOLS & set(expected_bindings))
    expected_bindings.update({symbol:1 for symbol in CORE_AUDIO_SYMBOLS})
    assert len(expected_bindings) == 157
    source = dict(base_sources)
    for name in EXTRA:
        assert name not in source
        source[name] = (src / name).read_bytes()
    assert source["audio_output_capability_abi.txt"] == ABI
    manifest = "".join(f"{digest(data)}  {name}\n" for name, data in sorted(source.items())).encode()
    notice = NOTICE_PREFIX + (repo / "LICENSE").read_bytes()
    with tempfile.TemporaryDirectory(prefix="wang-apple-audio-capability-release-") as temp:
        root = Path(temp)
        os.chmod(root, 0o700)
        for name, data in source.items():
            (root / name).write_bytes(data)
        (root / "base.c").write_bytes(source["runtime.c"] + b"\n" + source["log_runtime.c"])
        (root / "capability_types.c").write_bytes(source["runtime_types.c"] + b'\n#include "AudioOutputCapabilityRuntime.inc"\n')
        common = ["-arch", "arm64", "-mmacosx-version-min=12.0", "-isysroot", SDK, "-B" + str(CLT), "-O2", "-DNDEBUG"]
        command(CLANG, *common, "-I", root, "-c", root / "base.c", "-o", root / "base.o")
        command(CLANG, *common, "-I", root, "-c", root / "capability_types.c", "-o", root / "types.o")
        command(CLANG, *common, "-c", root / "apple_stock_slots.S", "-o", root / "slots.o")
        template = root / STEM
        link = [
            CLANG, *common, root / "slots.o", root / "base.o", root / "types.o",
            "-framework", "CoreAudio", "-Wl,-fixup_chains", "-Wl,-segprot,__WANG_RX,r-x,r-x",
            "-Wl,-segprot,__WANG_RO,r--,r--", "-Wl,-segprot,__WANG_RW,rw-,rw-",
            "-Wl,-segaddr,__WANG_RX,0x100400000", "-Wl,-segaddr,__WANG_RO,0x100800000",
            "-Wl,-segaddr,__WANG_RW,0x100c00000", "-Wl,-segaddr,__LINKEDIT,0x101000000",
            "-Wl,-map," + str(root / "link.map"), "-o", template,
        ]
        trace = subprocess.run([str(arg) for arg in link] + ["-###"], check=True, capture_output=True, text=True, timeout=15).stderr
        trace_commands = [shlex.split(line) for line in trace.splitlines() if line.strip().startswith('"')]
        assert len(trace_commands) == 1 and trace_commands[0][0] == str(CLT / "ld"), "unexpected selected linker"
        ld_args = trace_commands[0]
        assert "-syslibroot" in ld_args and ld_args[ld_args.index("-syslibroot")+1] == str(SDK), "unexpected selected SDK root"
        command(*link)
        first = template.read_bytes()
        command(*link)
        data = template.read_bytes()
        assert first == data, "non-reproducible audio capability repeat link"
        command("/usr/bin/codesign", "--verify", "--strict", template)
        actual_bindings, nm_binding_sha, dyld_binding_sha = bind_evidence(template, IMPORTS)
        assert actual_bindings == expected_bindings
        assert nm_binding_sha == dyld_binding_sha == binding_digest(expected_bindings, IMPORTS) == "3cfa99f443f6248dd868ae1b68b62620cf5ebc71c81612c7e4e808c6ad696761"
        imports = IMPORTS
        actual = global_exports(template)
        assert set(actual) == expected
        export_bytes = ("\n".join(sorted(actual)) + "\n").encode()
        for line in (root / "link.map").read_text().split("# Sections:",1)[0].splitlines():
            if not re.match(r"^\[\s*\d+\]", line):
                continue
            name = line.split("]",1)[1].strip()
            assert name == "linker synthesized" or name in {str(root / n) for n in ("slots.o","base.o","types.o")} or name.endswith(".tbd"), name
        assert 0 < len(data) < 2 * 1024 * 1024
        assert all((src / name).read_bytes() == content for name, content in source.items())
        assert digest(base_asset.read_bytes()) == base_sha
        assert verify_pins() == pins
        receipt = {
            "asset_sha256": digest(data), "notices_sha256": digest(notice), "source_manifest_sha256": digest(manifest),
            "renderer_sha256": digest(Path(__file__).read_bytes()), "base_renderer_sha256": digest(renderer.read_bytes()),
            "base_asset_sha256": base_sha, "provider_abi_sha256": digest(ABI),
            "toolchain": CLANG_VERSION, "sdk_version": SDK_VERSION, **pins,
            "layout": "sparse-virtual-user-segments/1", "provider": "default-audio-output-route/1",
            "slots_bytes_each": 16384, "virtual_slot_capacity_bytes_each": 4194304,
            "repeat_link_equal": True, "sdk_stubs_redistributed": False, "link_driver_verified": True,
            "exact_export_count": len(actual), "exact_export_names_sha256": digest(export_bytes),
            "system_imports": imports,
            "ordinary_import_count": len(ordinary_bindings), "ordinary_import_bindings_sha256": ordinary_binding_sha,
            "exact_import_count": len(actual_bindings), "exact_import_bindings_sha256": nm_binding_sha,
            "nm_bindings_sha256": nm_binding_sha, "dyld_bindings_sha256": dyld_binding_sha,
            "scope": "Read-only route metadata; not audio playback, capture, permission, devices or user-side toolchain.",
        }
        assert receipt["toolchain"].isascii()
        files = {STEM + ".macho": data, STEM + ".sha256": (digest(data) + "\n").encode(),
            STEM + ".sources": manifest, STEM + ".release.json": (json.dumps(receipt, indent=2, sort_keys=True) + "\n").encode(),
            NOTICE_NAME: notice}
        for name, contents in files.items():
            with (out / name).open("xb") as handle:
                handle.write(contents)
        print(json.dumps(receipt, sort_keys=True))

if __name__ == "__main__":
    main()
