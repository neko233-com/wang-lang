"""Wang 1.1.1 release-maintainer per-target packaging custody handoff.

No build, runtime test, dispatch, upload, release, or installation occurs here.
The actual versioned Freeze/Collect authority must be present; this planner
does not use or reinterpret the frozen 1.1.0 packaging implementation.
"""
import argparse
import hashlib
import json
import re
import importlib.util
import sys
from pathlib import Path

VERSION = "1.1.1"
TARGETS = frozenset((
    "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl",
    "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc",
    "aarch64-apple-darwin",
))
DIRECTORY = "scripts/package-1.1.1"
SCRIPT = DIRECTORY + "/TargetHandoff.py"
SCHEMA = "wang-desktop-package-target-handoff/1"


def need(condition, message):
    if not condition:
        raise ValueError(message)


def canonical(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode("ascii")


def exact_digest(value, width=64):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{" + str(width) + "}", value) is not None


def info_ok(value):
    return (isinstance(value, dict) and set(value) == {"bytes", "sha256"}
            and type(value["bytes"]) is int and 0 < value["bytes"] <= 512 * 1024 * 1024
            and exact_digest(value["sha256"]))


def plan_target(freeze, identity, wasm, target, package_names, status_names,
                read_status, verify_package):
    """Decide one row, with internal trusted verifier callbacks only.

    A non-ready state never calls verify_package or emits a handoff. A
    malformed/wrong-run status or receipt raises; it is not a pending row.
    The production caller binds these callbacks to the versioned collector.
    """
    selected = freeze["selected_targets"]
    need(freeze["version"] == VERSION and isinstance(selected, list)
         and 0 < len(selected) <= len(TARGETS) and len(set(selected)) == len(selected)
         and all(isinstance(t, str) and t in TARGETS for t in selected)
         and target in selected, "unapproved handoff target/version")
    need(set(identity) == {"source_commit", "source_tree", "freeze_sha256", "run_id", "run_attempt"}
         and exact_digest(identity["source_commit"], 40) and exact_digest(identity["source_tree"], 40)
         and exact_digest(identity["freeze_sha256"])
         and isinstance(identity["run_id"], str) and re.fullmatch("[1-9][0-9]{0,15}", identity["run_id"])
         and type(identity["run_attempt"]) is int and 1 <= identity["run_attempt"] <= 100
         and all(identity[k] == freeze[k] for k in ("source_commit", "source_tree", "run_id", "run_attempt")),
         "handoff freeze identity")
    need(info_ok(wasm), "handoff shared Wasm identity")
    attempt = identity["run_attempt"]
    package = f"package-{target}-attempt-{attempt}"
    status = f"status-{target}-attempt-{attempt}"
    expected_packages = {f"package-{t}-attempt-{attempt}" for t in selected}
    expected_statuses = {f"status-{t}-attempt-{attempt}" for t in selected}
    need(set(package_names) <= expected_packages and set(status_names) <= expected_statuses,
         "unexpected artifact name/attempt")
    if status not in status_names:
        return {"state": "pending_status", "target": target}
    observed = read_status(status, target)
    need(isinstance(observed, dict)
         and observed.get("format") == "wang-package-target-status/1"
         and observed.get("target") == target
         and all(observed.get(k) == identity[k] for k in ("source_commit", "run_id", "run_attempt")),
         "status source/run/attempt mismatch")
    if any(observed.get(k) != "success" for k in ("package_outcome", "upload_outcome", "job_status")):
        return {"state": "blocked_status", "target": target}
    if package not in package_names:
        return {"state": "pending_artifact", "target": target}
    receipt, files = verify_package(package, target)
    need(isinstance(receipt, dict) and all(receipt.get(k) == v for k, v in identity.items())
         and receipt.get("format") == "wang-desktop-package/1"
         and receipt.get("version") == VERSION and receipt.get("target") == target
         and receipt.get("selected_targets") == selected and receipt.get("cwang") == "0"
         and receipt.get("wasm") == wasm
         and receipt.get("build_exit") == 0 and receipt.get("package_exit") == 0
         and receipt.get("functional_validation") == receipt.get("installed_validation") == "not_run_in_packaging",
         "package handoff identity/qualification mismatch")
    archive = receipt.get("archive")
    need(isinstance(files, dict) and bool(files)
         and all(isinstance(name, str) and re.fullmatch("[A-Za-z0-9_.-]+", name)
                 and name not in (".", "..") and info_ok(meta) for name, meta in files.items())
         and isinstance(archive, dict) and set(archive) == {"name", "bytes", "sha256"}
         and archive["name"] in files
         and files[archive["name"]] == {"bytes": archive["bytes"], "sha256": archive["sha256"]},
         "verified row archive/file identity")
    body = {
        "format": SCHEMA, "version": VERSION, **identity, "target": target,
        "selected_targets": selected, "wasm": wasm,
        "package_artifact_name": package, "status_artifact_name": status,
        "status_receipt": observed, "package_receipt": receipt, "assets": files,
        "package_state": "package_custody_verified",
        "functional_validation": "separate_receipt_required",
        "installed_validation": "separate_receipt_required",
    }
    handoff_key = hashlib.sha256(canonical(body)).hexdigest()
    return {"state": "ready", "target": target, "handoff_key": handoff_key, "handoff": body}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=sorted(TARGETS))
    parser.add_argument("freeze", type=Path)
    parser.add_argument("wasm", type=Path)
    parser.add_argument("packages", type=Path)
    parser.add_argument("statuses", type=Path)
    q = parser.parse_args()
    here = Path(__file__).resolve().parent
    def load_sibling(name):
        path = here / (name + ".py")
        need(path.is_file() and not path.is_symlink(), "reviewed 1.1.1 sibling verifier required")
        # Explicit file authority, compatible with python -I -B. No caller
        # module name, PYTHONPATH search or historical fallback is admitted.
        spec = importlib.util.spec_from_file_location(name, path)
        need(spec is not None and spec.loader is not None, "versioned verifier load")
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        spec.loader.exec_module(module)
        return module

    Freeze = load_sibling("Freeze")
    Collect = load_sibling("Collect")
    need(Path(Freeze.__file__).resolve() == here / "Freeze.py"
         and Path(Collect.__file__).resolve() == here / "Collect.py"
         and Freeze.VERSION == Collect.VERSION == VERSION and Freeze.BASE == DIRECTORY
         and {SCRIPT, DIRECTORY + "/SourceProof.py", DIRECTORY + "/SourceGate.py"} <= set(Freeze.STATIC), "handoff not in exact 1.1.1 freeze authority")
    # Do not forge GitHub run environment: check_freeze requires the actual
    # source checkout/run. Its future Mac producer adaptation is separate.
    f = Freeze.check_freeze(q.freeze)
    w = Freeze.check_wasm(f, q.freeze, q.wasm)
    identity = Freeze.run_identity(f, q.freeze)
    package_names = Freeze.inventory(q.packages)
    status_names = Freeze.inventory(q.statuses)
    result = plan_target(
        f, identity, w, q.target, package_names, status_names,
        lambda name, target: Collect.status_row(f, q.statuses / name, target),
        lambda name, target: Collect.verify_row(f, q.freeze, w, q.packages / name, target),
    )
    # No file writes or side effects. The caller may retain ready JSON as a
    # bounded handoff receipt and deduplicate by its exact handoff_key.
    print(canonical(result).decode("ascii"), end="")


if __name__ == "__main__":
    main()
