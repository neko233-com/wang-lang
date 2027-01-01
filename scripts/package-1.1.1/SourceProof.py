"""Wang 1.1.1 immutable source-object custody, not a package freeze.

This read-only helper is a prerequisite for the future versioned Freeze and
Collect integration. It does not authorize a build, handoff, test or release.
Only committed Git objects are inspected; a later producer must prove its
actual checkout, host, toolchain, run/attempt, Wasm and payload independently.
"""
import argparse
import hashlib
import json
import math
import os
import pathlib
import re
import stat
import subprocess
import threading

VERSION = "1.1.1"
BASE = "scripts/package-1.1.1"
SCRIPT = BASE + "/SourceProof.py"
POLICY = BASE + "/TargetPolicy.json"
PROVIDER = "crates/wang-aot"
TARGETS = frozenset((
    "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl",
    "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc",
    "aarch64-apple-darwin",
))
# Historical signed materialization metadata remains immutable provider input.
# These are not historical Freeze/Collect code, policy or release authority.
SIGNED_INPUTS = (
    "scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt",
    "scripts/package-1.1.0/WindowsArm64SignedBase214Materialization.json",
    "scripts/package-1.1.0/WindowsArm64SignedSecure223Imports.txt",
    "scripts/package-1.1.0/WindowsArm64SignedSecure223Materialization.json",
)
STATIC = (
    POLICY, SCRIPT, BASE + "/SourceGate.py", BASE + "/Freeze.py", BASE + "/Collect.py",
    BASE + "/TargetHandoff.py", BASE + "/AcceptanceController.py", BASE + "/QualifyPosix.py", BASE + "/QualifyWindows.ps1", ".github/workflows/package-1.1.1.yml",
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml",
    ".gitattributes", "scripts/stage-release-wasm-input.ps1",
    "scripts/build-msi.ps1", "deploy/wang.msi.wxs",
    "scripts/package-windows-embed-sdk.ps1", "examples/embed/wang_embed.h",
    "crates/wang-core/assets/wang_wasm.wasm",
    "scripts/install.sh", "scripts/install.ps1", "LICENSE",
    *SIGNED_INPUTS,
)
MAX_FILE = 512 * 1024 * 1024
MAX_TOTAL = 2 * 1024 * 1024 * 1024
MAX_POLICY = 1024 * 1024
MAX_TREE = 8 * 1024 * 1024
MAX_RECEIPT = 8 * 1024 * 1024
MAX_PROVIDER = 4096
CHUNK = 1024 * 1024


def need(ok, message):
    if not ok:
        raise ValueError(message)


def exact(value, width):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{" + str(width) + "}", value) is not None


def canonical(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True) + "\n").encode("ascii")


def pairs(rows):
    out = {}
    for k, v in rows:
        need(k not in out, "duplicate source policy key")
        out[k] = v
    return out


def invalid_json_constant(value):
    raise ValueError("invalid nonfinite source policy constant")


def finite_json_float(value):
    number = float(value)
    need(math.isfinite(number), "nonfinite source policy number")
    return number


def ordinary_dir(path):
    st = path.lstat()
    return (stat.S_ISDIR(st.st_mode) and not path.is_symlink()
            and not getattr(st, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0))


def git_env():
    # No remote, lazy promisor fetch, replace ref or injected command/config.
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_CONFIG_SYSTEM=os.devnull, GIT_CONFIG_COUNT="0",
               GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1",
               GIT_OPTIONAL_LOCKS="0", GIT_TERMINAL_PROMPT="0",
               GIT_ALLOW_PROTOCOL="")
    return env


def git_argv(root, args):
    return ["git", "--no-replace-objects", "--literal-pathspecs",
            "-C", str(root), *args]


def stop(proc):
    if proc.poll() is None:
        try:
            proc.kill()
        except ProcessLookupError:
            pass


def bounded_git(root, args, cap, timeout=20):
    # One local Git process; no shell, stderr capture, transport or temp file.
    with subprocess.Popen(git_argv(root, args), env=git_env(),
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL) as proc:
        timer = threading.Timer(timeout, stop, (proc,))
        timer.daemon = True
        timer.start()
        try:
            data = proc.stdout.read(cap + 1)
            need(len(data) <= cap, "Git metadata exceeds bound")
            need(proc.wait(timeout=5) == 0, "Git metadata read failed or timed out")
            return data
        finally:
            timer.cancel()
            stop(proc)


def git_text(root, args):
    raw = bounded_git(root, args, 4096)
    need(raw.endswith(b"\n") and raw.count(b"\n") == 1, "unexpected Git text output")
    return raw[:-1].decode("utf-8", errors="strict").removesuffix("\r")


def root_identity(root, commit, tree):
    root = root.resolve(strict=True)
    need(ordinary_dir(root) and ordinary_dir(root / ".git")
         and ordinary_dir(root / ".git" / "objects"), "ordinary source checkout required")
    info = root / ".git" / "objects" / "info"
    need(not info.is_symlink() and (not info.exists() or ordinary_dir(info)),
         "redirected Git object info")
    alternate = info / "alternates"
    need(not alternate.exists() and not alternate.is_symlink(), "external Git object alternates not admitted")
    need(exact(commit, 40) and exact(tree, 40), "exact SHA1 source identity required")
    need(pathlib.Path(git_text(root, ["rev-parse", "--show-toplevel"])).resolve() == root
         and git_text(root, ["rev-parse", "--show-object-format"]) == "sha1"
         and git_text(root, ["rev-parse", "--verify", "HEAD^{commit}"]) == commit
         and git_text(root, ["rev-parse", "--verify", "HEAD^{tree}"]) == tree,
         "checked source identity mismatch")
    return root


def safe_path(path):
    return (isinstance(path, str) and 0 < len(path.encode("utf-8")) <= 1024
            and "\\" not in path and ":" not in path and all(ord(c) >= 32 and ord(c) != 127 for c in path)
            and all(x not in ("", ".", "..") and not x.endswith((" ", ".")) for x in path.split("/")))


def parse_tree(raw, required):
    need(len(raw) <= MAX_TREE and (not raw or raw.endswith(b"\0")), "Git tree framing/extent")
    need(len(required) == len(set(required)) and all(safe_path(p) for p in required),
         "invalid static source authority")
    names = {}
    providers = {}
    for item in (raw[:-1].split(b"\0") if raw else []):
        fields = item.split(b"\t", 1)
        need(len(fields) == 2, "malformed Git tree row")
        meta = fields[0].decode("ascii").split(" ")
        path = fields[1].decode("utf-8", errors="strict")
        need(len(meta) == 3 and meta[0] in ("100644", "100755") and meta[1] == "blob"
             and exact(meta[2], 40) and safe_path(path) and path not in names
             and path not in providers, "nonordinary/duplicate Git source row")
        row = {"git": meta[2], "mode": meta[0]}
        if path in required:
            names[path] = row
        elif path.startswith(PROVIDER + "/"):
            need(len(providers) < MAX_PROVIDER, "provider tree row budget")
            providers[path] = row
        else:
            raise ValueError("unexpected Git source path")
    missing = sorted(set(required) - set(names))
    need(not missing, "missing required 1.1.1 source inputs: " + ", ".join(missing))
    need(PROVIDER + "/build.rs" in providers
         and any(p.startswith(PROVIDER + "/assets/") for p in providers),
         "incomplete provider closure")
    return names, providers


def provider_pin(tree, providers):
    need(exact(tree, 40), "provider tree identity")
    # Same canonical path->Git blob digest convention as prior signed evidence.
    mapping = {p: row["git"] for p, row in providers.items()}
    digest = hashlib.sha256(json.dumps(mapping, sort_keys=True, separators=(",", ":")).encode("utf-8")).hexdigest()
    return {"tree": tree, "count": len(providers), "git_map_sha256": digest}


def policy_slice(raw, selected, pin):
    need(0 < len(raw) <= MAX_POLICY, "source policy extent")
    policy = json.loads(raw.decode("utf-8", errors="strict"), object_pairs_hook=pairs,
                        parse_constant=invalid_json_constant, parse_float=finite_json_float)
    need(isinstance(policy, dict) and policy.get("format") == "wang-desktop-package-policy/1"
         and policy.get("version") == VERSION and policy.get("approved") is True,
         "reviewed versioned source policy required")
    allowed = policy.get("approved_targets")
    need(isinstance(allowed, list) and 0 < len(allowed) <= len(TARGETS)
         and all(isinstance(t, str) and t in TARGETS for t in allowed)
         and allowed == sorted(set(allowed)) and isinstance(selected, list)
         and 0 < len(selected) <= len(allowed) and all(isinstance(t, str) and t in allowed for t in selected)
         and selected == sorted(set(selected)), "unapproved target subset")
    need(isinstance(policy.get("targets"), dict) and set(policy["targets"]) == TARGETS,
         "incomplete five-target source policy")
    rust = policy.get("rust")
    need(isinstance(rust, dict) and isinstance(rust.get("version"), str)
         and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", rust["version"]) is not None
         and exact(rust.get("commit"), 40), "missing exact Rust source pin")
    need(policy.get("sdk_scope") == "required-windows-x64-embed-if-selected"
         and policy.get("provider_closure") == pin, "source provider closure/SDK mismatch")
    # Only the source slice is validated, not producer/linker/host rules.
    return policy


def blob_header(header, oid, cap):
    parts = header.split(b" ")
    need(len(parts) == 3 and parts[0] == oid.encode("ascii") and parts[1] == b"blob"
         and re.fullmatch(rb"0|[1-9][0-9]{0,9}", parts[2].removesuffix(b"\n")) is not None
         and header.endswith(b"\n"), "invalid Git blob header")
    size = int(parts[2])
    need(0 <= size <= cap and size <= MAX_FILE, "Git blob exceeds source bound")
    return size


class BlobBatch:
    """Bounded immutable Git object reads: one process, one overall deadline."""
    def __init__(self, root):
        self.proc = subprocess.Popen(git_argv(root, ["cat-file", "--batch"]),
                    env=git_env(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                    stderr=subprocess.DEVNULL)
        self.timer = threading.Timer(180, stop, (self.proc,))
        self.timer.daemon = True
        self.timer.start()
        self.total = 0

    def read(self, oid, capture=False):
        need(exact(oid, 40), "invalid Git blob id")
        p = self.proc
        p.stdin.write(oid.encode("ascii") + b"\n")
        p.stdin.flush()
        header = p.stdout.readline(257)
        cap = min(MAX_POLICY if capture else MAX_FILE, MAX_TOTAL - self.total)
        size = blob_header(header, oid, cap)
        verified = hashlib.sha1(("blob " + str(size) + "\0").encode("ascii"))
        digest = hashlib.sha256()
        left = size
        data = bytearray() if capture else None
        while left:
            chunk = p.stdout.read(min(CHUNK, left))
            need(bool(chunk), "short Git blob read")
            left -= len(chunk)
            verified.update(chunk)
            digest.update(chunk)
            if data is not None:
                data.extend(chunk)
        need(p.stdout.read(1) == b"\n" and verified.hexdigest() == oid,
             "Git blob framing/hash mismatch")
        self.total += size
        return {"bytes": size, "sha256": digest.hexdigest()}, bytes(data) if data is not None else None

    def close(self, success):
        try:
            if success:
                self.proc.stdin.close()
                need(self.proc.stdout.read(1) == b"" and self.proc.wait(timeout=5) == 0,
                     "unexpected Git batch output/exit")
        finally:
            self.timer.cancel()
            stop(self.proc)
            self.proc.wait(timeout=5)
            self.proc.stdout.close()
            if not self.proc.stdin.closed:
                self.proc.stdin.close()


def audit_objects(root, commit, tree, selected, required):
    """Internal synthetic test seam; production CLI always passes STATIC."""
    root = root_identity(root, commit, tree)
    raw = bounded_git(root, ["ls-tree", "-r", "-z", "--full-tree", commit,
                            "--", *required, PROVIDER], MAX_TREE)
    names, providers = parse_tree(raw, required)
    provider_tree = git_text(root, ["rev-parse", commit + ":" + PROVIDER])
    pin = provider_pin(provider_tree, providers)
    batch = BlobBatch(root)
    good = False
    try:
        policy_info, policy_raw = batch.read(names[POLICY]["git"], capture=True)
        policy_slice(policy_raw, selected, pin)
        # Canonical committed file bytes; shared Git blobs hash just once.
        memo = {names[POLICY]["git"]: policy_info}
        def materialize(rows):
            out = {}
            for path, row in sorted(rows.items()):
                oid = row["git"]
                if oid not in memo:
                    memo[oid], _ = batch.read(oid)
                out[path] = {**row, **memo[oid]}
            return out
        static = materialize(names)
        provider_files = materialize(providers)
        good = True
    finally:
        batch.close(good)
    root_identity(root, commit, tree)
    body = {"format": "wang-desktop-source-proof/1", "version": VERSION,
            "scope": "immutable_git_objects_only", "source_commit": commit,
            "source_tree": tree, "selected_targets": selected,
            "provider_closure": pin, "static": static, "providers": provider_files,
            "hashed_unique_bytes": batch.total}
    return {**body, "source_proof_key": hashlib.sha256(canonical(body)).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=pathlib.Path)
    parser.add_argument("commit")
    parser.add_argument("tree")
    parser.add_argument("targets", help="exact sorted comma-separated approved subset")
    args = parser.parse_args()
    repo = args.repo.resolve(strict=True)
    proof = audit_objects(repo, args.commit, args.tree, args.targets.split(","), STATIC)
    # Ensure this invoked source helper is itself the committed reviewed blob.
    script = repo / SCRIPT
    need(script.resolve(strict=True) == script == pathlib.Path(__file__).resolve()
         and not script.is_symlink() and stat.S_ISREG(script.lstat().st_mode),
         "source proof helper is not the selected checkout input")
    with script.open("rb") as fd:
        raw_script = fd.read(128 * 1024 + 1)
    need(len(raw_script) <= 128 * 1024 and hashlib.sha256(raw_script).hexdigest() == proof["static"][SCRIPT]["sha256"],
         "source proof helper differs from selected object or exceeds bound")
    encoded = canonical(proof)
    need(len(encoded) <= MAX_RECEIPT, "source proof receipt extent")
    print(encoded.decode("ascii"), end="")


if __name__ == "__main__":
    main()
