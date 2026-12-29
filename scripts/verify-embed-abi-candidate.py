#!/usr/bin/env python3
"""Run the exact public C ABI v2 fixtures against a supplied frozen library.

No Cargo, downloads, external network, or repository cache mutation. A receipt
is a host execution result, not a common-candidate source freeze by itself.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = (
    "embed-handle-abi", "embed-scalar-abi", "embed-string-abi",
    "embed-checked-abi", "embed-checked-package-ceiling",
    "embed-private-callable-abi", "embed-checked-wbc-call", "embed-checked-list-abi",
    "embed-checked-collections-abi", "embed-checked-source-call",
)

def digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()

def checked(path: Path, sha256: str) -> Path:
    path = path.resolve(strict=True)
    if not path.is_file() or path.stat().st_size > 512 * 1024 * 1024 or digest(path) != sha256.lower():
        raise ValueError(f"not exact bounded artifact: {path}")
    return path

def run(argv: list[str], cwd: Path, env: dict[str, str], timeout: int = 45) -> str:
    result = subprocess.run(argv, cwd=cwd, env=env, text=True, encoding="utf-8",
                            errors="replace", stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, timeout=timeout, check=False)
    if result.returncode:
        raise RuntimeError(f"{argv[0]} exit {result.returncode}: {result.stdout[-12000:]}")
    return result.stdout

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("compiler", "library"):
        parser.add_argument(f"--{name}", type=Path, required=True)
        parser.add_argument(f"--{name}-sha256", required=True)
    parser.add_argument("--cc", help="explicit C11 compiler, defaults to cc or cl.exe")
    parser.add_argument("--import-library", type=Path)
    parser.add_argument("--import-library-sha256")
    parser.add_argument("--legacy-compiler", type=Path,
                        help="optional exact pre-section26 compiler for independent older archive proof")
    parser.add_argument("--legacy-compiler-sha256")
    args = parser.parse_args()
    compiler = checked(args.compiler, args.compiler_sha256)
    library = checked(args.library, args.library_sha256)
    if bool(args.legacy_compiler) != bool(args.legacy_compiler_sha256):
        raise ValueError("legacy compiler and SHA-256 must be provided together")
    legacy_compiler = checked(args.legacy_compiler,args.legacy_compiler_sha256) if args.legacy_compiler else None
    machine = platform.machine().lower()
    system = platform.system()
    if machine not in ("x86_64", "amd64", "arm64", "aarch64") or system not in ("Darwin", "Linux", "Windows"):
        raise ValueError("expected actual supported 64-bit host")
    windows = system == "Windows"
    if windows and machine not in ("x86_64", "amd64"):
        raise ValueError("Windows ABI gate requires actual x64")
    cc = shutil.which(args.cc or ("cl.exe" if windows else "cc"))
    if cc is None:
        raise ValueError("C11 compiler not installed")
    import_library = None
    if windows:
        if not args.import_library or not args.import_library_sha256:
            raise ValueError("Windows requires exact matching DLL import library and SHA-256")
        import_library = checked(args.import_library, args.import_library_sha256)
    elif args.import_library or args.import_library_sha256:
        raise ValueError("import library only used by Windows")
    env = dict(os.environ)
    for key in ("LD_PRELOAD", "DYLD_INSERT_LIBRARIES", "LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH", "DYLD_FALLBACK_LIBRARY_PATH"):
        env.pop(key, None)
    receipt = {"format":"wang-embed-candidate/1", "system":system, "machine":machine,
               "compilerSha256":digest(compiler), "librarySha256":digest(library),
               "headerSha256":digest(ROOT / "examples/embed/wang_embed.h"), "cases":[]}
    if import_library:
        receipt["importLibrarySha256"] = digest(import_library)
    with tempfile.TemporaryDirectory(prefix="wang-embed-candidate-") as directory:
        scratch = Path(directory)
        project = scratch / "private"
        project.mkdir()
        for path in sorted((ROOT / "tests/fixtures/EmbedPrivateFields").glob("*.wang")):
            shutil.copyfile(path, project / path.name)
        (project / "wang.toml").write_text(
            "[package]\nname='embed-private'\nstable_id='test.embed.private'\nversion='0.1.0'\nentry='Main.wang'\n", encoding="utf-8")
        run([str(compiler), "check", "--ownership", str(project)], scratch, env)
        archive = scratch / "private.wanglib"
        run([str(compiler), "build-lib", str(project), "-o", str(archive)], scratch, env)
        receipt["archiveSha256"] = digest(archive)
        legacy_archive = None
        if legacy_compiler:
            legacy_archive = scratch / "legacy.wanglib"
            run([str(legacy_compiler), "build-lib", str(project), "-o", str(legacy_archive)], scratch, env)
            receipt["legacyCompilerSha256"]=digest(legacy_compiler)
            receipt["legacyArchiveSha256"]=digest(legacy_archive)
        if windows:
            copied = scratch / "wang_embed.dll"
            shutil.copyfile(library, copied)
            checked(copied, args.library_sha256)
        elif system == "Darwin":
            env["DYLD_LIBRARY_PATH"] = str(library.parent)
        else:
            env["LD_LIBRARY_PATH"] = str(library.parent)
        for name in FIXTURES:
            source = ROOT / "tests" / (name + ".c")
            exe = scratch / (name + (".exe" if windows else ""))
            if windows:
                command = [cc, "/nologo", "/std:c11", "/utf-8", "/W4", "/WX",
                           "/I" + str(ROOT / "examples/embed"),
                           "/Fo" + str(scratch / (name + ".obj")), "/Fe" + str(exe),
                           str(source), str(import_library)]
            else:
                command = [cc, "-std=c11", "-Wall", "-Wextra", "-I", str(ROOT / "examples/embed"),
                           str(source), str(library), "-Wl,-rpath," + str(library.parent), "-o", str(exe)]
            run(command, scratch, env)
            args_for_fixture = [str(archive)] if name in ("embed-private-callable-abi","embed-checked-wbc-call") else []
            if args_for_fixture and legacy_archive:
                args_for_fixture.append(str(legacy_archive))
            output = run([str(exe)] + args_for_fixture, scratch, env)
            receipt["cases"].append({"name":name,"sourceSha256":digest(source),"output":output.strip()})
        checked(compiler,args.compiler_sha256); checked(library,args.library_sha256)
        if legacy_compiler:
            checked(legacy_compiler,args.legacy_compiler_sha256)
    receipt["passed"] = len(receipt["cases"])
    print(json.dumps(receipt,ensure_ascii=False,sort_keys=True))
if __name__ == "__main__":
    main()
