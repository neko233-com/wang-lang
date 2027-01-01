"""Tiny synthetic source proof controls; no package, artifact or network."""
import hashlib
import json
import pathlib
import subprocess
import tempfile
import unittest

import SourceProof as proof

TARGET = "aarch64-apple-darwin"
REQUIRED = (proof.POLICY, "Cargo.toml", *proof.SIGNED_INPUTS)


def git(root, *args):
    env = proof.git_env()
    env.update(GIT_AUTHOR_NAME="fixture", GIT_AUTHOR_EMAIL="fixture@example.invalid",
               GIT_COMMITTER_NAME="fixture", GIT_COMMITTER_EMAIL="fixture@example.invalid")
    result = subprocess.run(proof.git_argv(root, args), env=env, check=True,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=10)
    return result.stdout


def put(root, name, raw):
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(raw)


def policy(pin):
    return {"format": "wang-desktop-package-policy/1", "version": "1.1.1",
            "approved": True, "approved_targets": sorted(proof.TARGETS),
            "targets": {target: {} for target in proof.TARGETS},
            "rust": {"version": "1.97.0", "commit": "1" * 40},
            "sdk_scope": "required-windows-x64-embed-if-selected",
            "provider_closure": pin}


def fixture(root):
    git(root, "init", "-q", "--initial-branch=main", "--template=", "--object-format=sha1")
    put(root, "crates/wang-aot/build.rs", b"fn main() {}\n")
    put(root, "crates/wang-aot/assets/tiny.bin", b"\x00\xff\x80")
    git(root, "add", "--", "crates/wang-aot")
    index = git(root, "write-tree").decode().strip()
    provider_tree = git(root, "rev-parse", index + ":crates/wang-aot").decode().strip()
    raw = git(root, "ls-tree", "-r", "-z", "--full-tree", index, "--", proof.PROVIDER)
    _, providers = proof.parse_tree(raw, ())
    pin = proof.provider_pin(provider_tree, providers)
    put(root, proof.POLICY, proof.canonical(policy(pin)))
    put(root, "Cargo.toml", b"[workspace]\n")
    for name in proof.SIGNED_INPUTS:
        put(root, name, b"synthetic signed input marker only\n")
    git(root, "add", "--all")
    git(root, "-c", "commit.gpgsign=false", "commit", "-qm", "synthetic fixture")
    return (git(root, "rev-parse", "HEAD").decode().strip(),
            git(root, "rev-parse", "HEAD^{tree}").decode().strip(), pin)


def row(path, mode="100644"):
    return (mode + " blob " + "a" * 40 + "\t" + path + "\0").encode()


class SourceProofTests(unittest.TestCase):
    def test_real_tiny_git_source_objects_and_exact_tree(self):
        with tempfile.TemporaryDirectory(prefix="wang-source-proof-fixture-") as temp:
            root = pathlib.Path(temp).resolve()
            commit, tree, pin = fixture(root)
            result = proof.audit_objects(root, commit, tree, [TARGET], REQUIRED)
            self.assertEqual(result["source_tree"], tree)
            self.assertEqual(result["provider_closure"], pin)
            self.assertEqual(result["providers"]["crates/wang-aot/assets/tiny.bin"]["sha256"],
                             hashlib.sha256(b"\x00\xff\x80").hexdigest())
            self.assertEqual(set(result["static"]), set(REQUIRED))
            self.assertEqual(len({result["static"][p]["git"] for p in proof.SIGNED_INPUTS}), 1)
            expected = sum(x["bytes"] for x in {r["git"]: r for r in
                           (*result["static"].values(), *result["providers"].values())}.values())
            self.assertEqual(result["hashed_unique_bytes"], expected)
            key = result.pop("source_proof_key")
            self.assertEqual(key, hashlib.sha256(proof.canonical(result)).hexdigest())
            self.assertEqual(result["scope"], "immutable_git_objects_only")
            with self.assertRaisesRegex(ValueError, "identity mismatch"):
                proof.audit_objects(root, commit, "f" * 40, [TARGET], REQUIRED)
            with self.assertRaisesRegex(ValueError, "missing required 1.1.1 source inputs"):
                proof.audit_objects(root, commit, tree, [TARGET], proof.STATIC)
        self.assertFalse(root.exists(), "owned synthetic source directory was not removed")

    def test_static_authority_requires_real_versioned_siblings(self):
        for name in ("SourceProof.py", "Freeze.py", "Collect.py", "TargetPolicy.json",
                     "TargetHandoff.py"):
            self.assertIn(proof.BASE + "/" + name, proof.STATIC)
        self.assertIn(".github/workflows/package-1.1.1.yml", proof.STATIC)
        for name in proof.SIGNED_INPUTS:
            self.assertIn(name, proof.STATIC)
        with self.assertRaisesRegex(ValueError, "missing required"):
            proof.parse_tree(b"", REQUIRED)

    def test_tree_refuses_symlink_duplicate_or_unrelated_path(self):
        valid = row("crates/wang-aot/build.rs") + row("crates/wang-aot/assets/tiny.bin")
        self.assertEqual(len(proof.parse_tree(valid, ())[1]), 2)
        for bad in (row("crates/wang-aot/assets/tiny.bin", "120000"),
                    row("crates/wang-aot/build.rs"), row("outside"),
                    row("crates/wang-aot/../outside")):
            with self.assertRaises(ValueError):
                proof.parse_tree(valid + bad, ())

    def test_policy_refuses_bad_source_or_targets(self):
        pin = {"tree": "a" * 40, "count": 2, "git_map_sha256": "b" * 64}
        p = policy(pin)
        self.assertEqual(proof.policy_slice(proof.canonical(p), [TARGET], pin), p)
        for invalid in ([TARGET, TARGET], ["mac-intel"], []):
            with self.assertRaises(ValueError):
                proof.policy_slice(proof.canonical(p), invalid, pin)
        for replacement in ({"version": "1.1.0"}, {"approved": False},
                            {"provider_closure": {**pin, "count": 3}}):
            with self.assertRaises(ValueError):
                proof.policy_slice(proof.canonical({**p, **replacement}), [TARGET], pin)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            proof.policy_slice(b'{"approved":true,"approved":false}', [TARGET], pin)
        with self.assertRaisesRegex(ValueError, "nonfinite"):
            proof.policy_slice(b'{"approved":NaN}', [TARGET], pin)
        # Valid source fields plus an unknown overflowed float must not pass.
        for numeric in (b"1e999", b"-1e999"):
            raw = proof.canonical(p).rstrip()[:-1] + b',"unknown":[' + numeric + b']}'
            with self.assertRaisesRegex(ValueError, "nonfinite"):
                proof.policy_slice(raw, [TARGET], pin)
        raw = proof.canonical(p).rstrip()[:-1] + b',"unknown":[1e3]}'
        self.assertEqual(proof.policy_slice(raw, [TARGET], pin)["unknown"], [1000.0])

    def test_blob_header_refuses_large_or_malformed_extent_before_read(self):
        oid = "d" * 40
        self.assertEqual(proof.blob_header((oid + " blob 3\n").encode(), oid, 3), 3)
        for text in ("blob 4\n", "blob 03\n", "blob -1\n", "blob 3",
                     "tree 3\n", "missing\n", "blob 536870913\n"):
            with self.assertRaises(ValueError):
                proof.blob_header((oid + " " + text).encode(), oid, 3)


if __name__ == "__main__":
    unittest.main()
