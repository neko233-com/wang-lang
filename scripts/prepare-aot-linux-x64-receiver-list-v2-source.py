#!/usr/bin/env python3
"""Prepare a private Linux x64 receiver-owned List ABI 2 *source* closure.

No compiler, linker, network, signer, provider asset, target capability or
production runtime is touched. Success leaves one caller-owned scratch tree
for a separately authorized stage; the caller must retire that tree.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import stat
import sys
import tempfile

PROFILE_NAME = "native-receiver-list-v2-linux-x64-source-profile.json"
PROFILE_SHA256 = "382295c26426b918fc806a3eae904ec4f3c7116f586bad9f425065ce356c839b"
PROFILE_FORMAT = "wang-native-receiver-list-v2-linux-x64-source-profile/1"
TARGET = "x86_64-unknown-linux-musl"
PLAN_COMMIT = "8b3a2c38541ef8e2f229fa26ce20e3be27dcf154"
BASELINE_MANIFEST = "crates/wang-aot/assets/runtime-x64-linux-musl.sources"
SOURCE_ROOT = "crates/wang-aot/src"
BASELINE_COUNT = 31
MAX_SOURCE_BYTES = 2 * 1024 * 1024
OLD_INCLUDE = "ownership_runtime.inc"
NEW_INCLUDE = "ownership_runtime_v2.inc"
PRIVATE_IMPORTS = [
    {"name": "wang_ownership_class_new_v2", "parameters": ["i64", "i64"], "result": "i64"},
    {"name": "wang_ownership_list_field_v2", "parameters": ["i64", "i64"], "result": "i64"},
]


class Refusal(Exception):
    pass


def need(value: bool, reason: str) -> None:
    if not value:
        raise Refusal(reason)


def sha(raw: bytes) -> str:
    return hashlib.sha256(raw).hexdigest()


def git_blob(raw: bytes) -> str:
    # Git's blob ID is an additional byte identity, not a signature.
    return hashlib.sha1(
        b"blob " + str(len(raw)).encode("ascii") + b"\0" + raw,
        usedforsecurity=False,
    ).hexdigest()


def identity(raw: bytes) -> dict[str, int | str]:
    return {"bytes": len(raw), "git": git_blob(raw), "sha256": sha(raw)}


def check_identity(raw: bytes, expected: dict, reason: str) -> None:
    need(
        identity(raw) == {key: expected[key] for key in ("bytes", "git", "sha256")},
        reason,
    )


def read_file(path: Path, maximum: int) -> bytes:
    # The caller supplies a stable checkout; never follow a redirected input.
    need(path.is_absolute() and path.resolve(strict=True) == path, "redirected-input")
    before = path.lstat()
    need(stat.S_ISREG(before.st_mode) and 0 <= before.st_size <= maximum, "input-extent")
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    fd = os.open(path, flags)
    try:
        opened = os.fstat(fd)
        key = lambda info: (info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)
        need(stat.S_ISREG(opened.st_mode) and key(opened) == key(before), "input-identity")
        with os.fdopen(fd, "rb", closefd=False) as stream:
            raw = stream.read(maximum + 1)
        need(len(raw) == before.st_size and key(os.fstat(fd)) == key(before), "input-changed")
        need(key(path.lstat()) == key(before), "input-path-changed")
        return raw
    finally:
        os.close(fd)


def read_pinned(path: Path, expected: dict) -> bytes:
    raw = read_file(path, expected["bytes"])
    check_identity(raw, expected, "input-integrity")
    return raw


def unique_pairs(pairs):
    result = {}
    for key, value in pairs:
        need(key not in result, "duplicate-profile-key")
        result[key] = value
    return result


def bad_constant(_value):
    raise Refusal("profile-json-constant")


def flat_name(name: object) -> bool:
    return isinstance(name, str) and re.fullmatch(r"[a-zA-Z0-9_][a-zA-Z0-9_.-]*", name) is not None


def valid_identity(row: dict) -> bool:
    return (
        type(row.get("bytes")) is int
        and 0 < row["bytes"] <= MAX_SOURCE_BYTES
        and isinstance(row.get("git"), str)
        and re.fullmatch(r"[0-9a-f]{40}", row["git"]) is not None
        and isinstance(row.get("sha256"), str)
        and re.fullmatch(r"[0-9a-f]{64}", row["sha256"]) is not None
    )


def load_profile(repo: Path) -> tuple[dict, bytes]:
    # This pin authenticates neither a signer nor a provider. It only keeps
    # the private source-staging recipe distinct and reproducible.
    raw = read_file(repo / "scripts" / PROFILE_NAME, 32 * 1024)
    need(sha(raw) == PROFILE_SHA256, "profile-integrity")
    profile = json.loads(raw.decode("utf-8", errors="strict"), object_pairs_hook=unique_pairs, parse_constant=bad_constant)
    need(
        type(profile) is dict
        and set(profile) == {"format", "activation", "not_a_provider", "target", "private_runtime_abi",
                             "baseline_source_commit", "baseline_source_manifest", "source_root",
                             "baseline_inputs", "isolated_override", "private_imports", "scope"}
        and profile["format"] == PROFILE_FORMAT
        and profile["activation"] == "disabled"
        and profile["not_a_provider"] is True
        and profile["target"] == TARGET
        and type(profile["private_runtime_abi"]) is int
        and profile["private_runtime_abi"] == 2
        and profile["baseline_source_commit"] == PLAN_COMMIT
        and profile["source_root"] == SOURCE_ROOT
        and profile["private_imports"] == PRIVATE_IMPORTS,
        "profile-scope",
    )
    manifest = profile["baseline_source_manifest"]
    need(type(manifest) is dict and set(manifest) == {"path", "bytes", "git", "sha256"}
         and manifest["path"] == BASELINE_MANIFEST and valid_identity(manifest), "baseline-manifest-shape")
    rows = profile["baseline_inputs"]
    need(type(rows) is list and len(rows) == BASELINE_COUNT, "baseline-count")
    for row in rows:
        need(type(row) is dict and set(row) == {"name", "bytes", "git", "sha256"}
             and flat_name(row["name"]) and valid_identity(row), "baseline-row")
    names = [row["name"] for row in rows]
    need(names == sorted(set(names)) and names.count(OLD_INCLUDE) == 1
         and NEW_INCLUDE not in names, "baseline-names")
    override = profile["isolated_override"]
    need(type(override) is dict and set(override) == {"source", "destination", "bytes", "git", "sha256"}
         and override["source"] == NEW_INCLUDE and override["destination"] == OLD_INCLUDE
         and valid_identity(override), "override-shape")
    need(sum(row["bytes"] for row in rows) + override["bytes"] <= MAX_SOURCE_BYTES, "source-byte-budget")
    return profile, raw


def snapshot_inputs(repo: Path, profile: dict) -> tuple[dict[str, bytes], bytes, bytes]:
    manifest = read_pinned(repo / BASELINE_MANIFEST, profile["baseline_source_manifest"])
    rows = profile["baseline_inputs"]
    expected_manifest = "".join(row["sha256"] + "  " + row["name"] + "\n" for row in rows).encode("ascii")
    need(manifest == expected_manifest, "baseline-manifest-rows")
    base = repo / SOURCE_ROOT
    raw = {row["name"]: read_pinned(base / row["name"], row) for row in rows}
    override = read_pinned(base / NEW_INCLUDE, profile["isolated_override"])
    need(raw["runtime_types.c"].count(b'#include "ownership_runtime.inc"') == 1, "include-site")
    return raw, override, manifest


def write_new(path: Path, raw: bytes) -> None:
    with path.open("xb") as stream:
        stream.write(raw)
    path.chmod(0o600)


def prove_scratch_parent(value: str, repo: Path) -> Path:
    parent = Path(value)
    need(parent.is_absolute() and parent.resolve(strict=True) == parent, "scratch-parent-path")
    info = parent.lstat()
    need(stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid()
         and stat.S_IMODE(info.st_mode) & 0o022 == 0, "scratch-parent-owner")
    need(parent != repo and repo not in parent.parents, "scratch-in-checkout")
    return parent


def owned_root(path: Path, key: tuple[int, int], parent: Path) -> bool:
    info = path.lstat()
    return (
        path.parent == parent and path.resolve(strict=True) == path
        and stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid()
        and stat.S_IMODE(info.st_mode) == 0o700
        and (info.st_dev, info.st_ino) == key
        and path.name.startswith("wang-receiver-list-v2-source-")
    )


def materialize(repo: Path, parent: Path) -> dict:
    profile, profile_raw = load_profile(repo)
    before, override, manifest = snapshot_inputs(repo, profile)
    # All exact old preimages have been verified before creating anything.
    need(shutil.rmtree.avoids_symlink_attacks, "owned-cleanup-unavailable")
    need(shutil.disk_usage(parent).free >= 4 * MAX_SOURCE_BYTES, "scratch-capacity")
    root = None
    key = None
    success = False
    try:
        root = Path(tempfile.mkdtemp(prefix="wang-receiver-list-v2-source-", dir=parent))
        info = root.lstat()
        key = (info.st_dev, info.st_ino)
        need(owned_root(root, key, parent), "scratch-root-identity")
        source = root / "src"
        source.mkdir(mode=0o700)
        entries = []
        for row in profile["baseline_inputs"]:
            name = row["name"]
            # Only the isolated include has V2 bytes; originals remain read-only.
            if name == OLD_INCLUDE:
                raw, origin = override, NEW_INCLUDE
            else:
                raw, origin = before[name], name
            path = source / name
            need(owned_root(root, key, parent) and source.resolve(strict=True) == source, "scratch-root-changed")
            write_new(path, raw)
            check_identity(read_file(path, len(raw)), identity(raw), "staged-file-integrity")
            entries.append({"destination": "src/" + name, "origin": SOURCE_ROOT + "/" + origin, **identity(raw)})
        need(sorted(p.name for p in source.iterdir()) == sorted(before), "staged-file-set")
        # Explicitly recheck old immutable inputs after isolated writes.
        after, after_override, after_manifest = snapshot_inputs(repo, profile)
        need(after == before and after_override == override and after_manifest == manifest
             and read_file(repo / "scripts" / PROFILE_NAME, len(profile_raw)) == profile_raw,
             "source-post-integrity")
        closure = {
            "format": "wang-native-receiver-list-v2-linux-x64-source-closure/1",
            "status": "source-only-not-a-provider",
            "activation": "disabled",
            "not_a_provider": True,
            "target": TARGET,
            "private_runtime_abi": 2,
            "baseline_source_commit": PLAN_COMMIT,
            "baseline_source_manifest": identity(manifest),
            "profile_sha256": sha(profile_raw),
            "private_imports_expected": PRIVATE_IMPORTS,
            "source_entries": entries,
            "baseline_unchanged": True,
            "source_bytes": sum(entry["bytes"] for entry in entries),
            "provider_artifacts": 0,
        }
        raw = (json.dumps(closure, sort_keys=True, indent=2, ensure_ascii=True) + "\n").encode("ascii")
        receipt = root / "SOURCE_CLOSURE.json"
        write_new(receipt, raw)
        need(read_file(receipt, len(raw)) == raw and owned_root(root, key, parent), "closure-readback")
        need(sorted(p.name for p in root.iterdir()) == ["SOURCE_CLOSURE.json", "src"], "closure-file-set")
        # This is a source inventory. It grants no signature or capability.
        result = {"status": "source-only-not-a-provider", "scratch": str(root),
                  "source_entries": len(entries), "source_bytes": closure["source_bytes"],
                  "closure_sha256": sha(raw), "retained_for_separate_stage": True,
                  "provider_artifacts": 0}
        success = True
        return result
    finally:
        if root is not None and not success:
            # Never delete the caller's parent or a renamed/replaced root.
            if key is None or not owned_root(root, key, parent):
                raise Refusal("scratch-cleanup-refused")
            shutil.rmtree(root)
            need(not root.exists() and not root.is_symlink(), "scratch-cleanup-incomplete")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch-parent", required=True, help="Existing owner-controlled absolute directory outside checkout")
    args = parser.parse_args()
    try:
        need(sys.platform == "linux" and platform.machine() == "x86_64", "maintainer-linux-x64-only")
        script = Path(os.path.abspath(__file__))
        need(script.resolve(strict=True) == script, "redirected-script")
        repo = script.parent.parent
        need(script.parent.name == "scripts", "script-location")
        parent = prove_scratch_parent(args.scratch_parent, repo)
        result = materialize(repo, parent)
        print(json.dumps(result, sort_keys=True, separators=(",", ":")))
        return 0
    except (Refusal, OSError, ValueError, UnicodeError) as exc:
        # Avoid leaking a path or arbitrary exception content outside the owner.
        reason = str(exc) if isinstance(exc, Refusal) else type(exc).__name__
        print(json.dumps({"status": "refused", "reason": reason, "not_a_provider": True}), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
