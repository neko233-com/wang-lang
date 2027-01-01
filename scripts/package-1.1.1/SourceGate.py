"""Pre-execution pin gate for the Wang 1.1.1 immutable source-proof helper.

The caller must itself be trusted and provide the reviewed helper SHA-256
from outside the candidate checkout. This neither authorizes a source
selection nor proves a build or release.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import stat

VERSION = "1.1.1"
SCRIPT = "scripts/package-1.1.1/SourceProof.py"
MAX_HELPER = 128 * 1024
MAX_RECEIPT = 8 * 1024 * 1024

def need(condition, message):
    if not condition:
        raise ValueError(message)

def exact(value, width):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{" + str(width) + "}", value) is not None

def ordinary(st, predicate):
    return predicate(st.st_mode) and not (
        getattr(st, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0)
    )

def reviewed_bytes(repo, expected):
    need(exact(expected, 64), "reviewed helper SHA-256 required")
    root = Path(repo).absolute()
    need(root.resolve(strict=True) == root and ordinary(root.lstat(), stat.S_ISDIR),
         "ordinary owned checkout required")
    path = root
    parts = SCRIPT.split("/")
    for part in parts[:-1]:
        path = path / part
        need(ordinary(path.lstat(), stat.S_ISDIR), "redirected helper parent")
    path = path / parts[-1]
    before = path.lstat()
    need(ordinary(before, stat.S_ISREG) and 0 < before.st_size <= MAX_HELPER,
         "ordinary bounded helper required")
    fd = os.open(path, os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NOFOLLOW", 0))
    with os.fdopen(fd, "rb") as reader:
        opened = os.fstat(reader.fileno())
        need(ordinary(opened, stat.S_ISREG) and os.path.samestat(before, opened),
             "helper identity changed")
        raw = reader.read(MAX_HELPER + 1)
        after = os.fstat(reader.fileno())
        need(0 < len(raw) == before.st_size == after.st_size <= MAX_HELPER
             and os.path.samestat(opened, after), "helper extent/identity changed")
    need(hashlib.sha256(raw).hexdigest() == expected, "helper bytes differ from reviewed pin")
    return root, path, raw

def bind(proof, commit, tree, selected, expected):
    need(isinstance(proof, dict) and set(proof) == {
        "format", "version", "scope", "source_commit", "source_tree",
        "selected_targets", "provider_closure", "static", "providers",
        "hashed_unique_bytes", "source_proof_key",
    }, "source proof schema")
    need(proof["format"] == "wang-desktop-source-proof/1"
         and proof["version"] == VERSION and proof["scope"] == "immutable_git_objects_only"
         and exact(commit, 40) and exact(tree, 40)
         and proof["source_commit"] == commit and proof["source_tree"] == tree
         and proof["selected_targets"] == selected, "source proof identity mismatch")
    rows = proof["static"]
    need(isinstance(rows, dict) and isinstance(rows.get(SCRIPT), dict)
         and isinstance(rows[SCRIPT].get("sha256"), str)
         and rows[SCRIPT]["sha256"] == expected, "committed helper differs from reviewed bytes")
    body = {k: v for k, v in proof.items() if k != "source_proof_key"}
    encoded = (json.dumps(body, sort_keys=True, separators=(",", ":"),
                          ensure_ascii=True, allow_nan=False) + "\n").encode("ascii")
    need(len(encoded) <= MAX_RECEIPT and proof["source_proof_key"] == hashlib.sha256(encoded).hexdigest(),
         "source proof key/extent mismatch")
    return proof

def prove(repo, commit, tree, selected, helper_sha256):
    """Execute only the explicitly pinned in-memory helper in a trusted caller.

    The caller still must verify actual checkout, host/toolchain, run, Wasm
    and packaging policy; no old verifier or missing sibling is tolerated.
    """
    root, path, raw = reviewed_bytes(repo, helper_sha256)
    code = compile(raw, str(path), "exec")
    namespace = {"__name__": "_verified_wang_111_source_proof", "__file__": str(path)}
    exec(code, namespace)
    need(namespace.get("VERSION") == VERSION and namespace.get("SCRIPT") == SCRIPT
         and callable(namespace.get("audit_objects")) and isinstance(namespace.get("STATIC"), tuple),
         "unexpected reviewed helper contract")
    proof = namespace["audit_objects"](root, commit, tree, selected, namespace["STATIC"])
    return bind(proof, commit, tree, selected, helper_sha256)
