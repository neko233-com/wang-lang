import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import SourceGate as gate

COMMIT = "a" * 40
TREE = "b" * 40
TARGETS = ["aarch64-apple-darwin"]
PIN = "c" * 64

def tiny_proof():
    body = {"format": "wang-desktop-source-proof/1", "version": "1.1.1",
            "scope": "immutable_git_objects_only", "source_commit": COMMIT,
            "source_tree": TREE, "selected_targets": TARGETS,
            "provider_closure": {}, "static": {gate.SCRIPT: {"sha256": PIN}},
            "providers": {}, "hashed_unique_bytes": 1}
    key = hashlib.sha256((json.dumps(body, sort_keys=True, separators=(",", ":"))+"\n").encode()).hexdigest()
    return {**body, "source_proof_key": key}

class SourceGateTests(unittest.TestCase):
    def test_pin_before_execution_and_bounded_ordinary_bytes(self):
        with tempfile.TemporaryDirectory(prefix="wang-source-gate-fixture-") as tmp:
            root = Path(tmp).resolve()
            helper = root / gate.SCRIPT
            helper.parent.mkdir(parents=True)
            raw = b"raise AssertionError('must not execute a mismatched helper')\n"
            helper.write_bytes(raw)
            with self.assertRaisesRegex(ValueError, "reviewed pin"):
                gate.prove(root, COMMIT, TREE, TARGETS, PIN)
            sha = hashlib.sha256(raw).hexdigest()
            self.assertEqual(gate.reviewed_bytes(root, sha), (root, helper, raw))
            helper.write_bytes(b"x" * (gate.MAX_HELPER + 1))
            with self.assertRaisesRegex(ValueError, "bounded"):
                gate.reviewed_bytes(root, sha)
        self.assertFalse(root.exists())

    def test_scope_identity_key_and_pin_refuse(self):
        p = tiny_proof()
        self.assertEqual(gate.bind(p, COMMIT, TREE, TARGETS, PIN), p)
        for change, message in (({"source_tree": "d"*40}, "identity"),
                                ({"scope": "actual_package"}, "identity"),
                                ({"static": {gate.SCRIPT: {"sha256": "e"*64}}}, "reviewed bytes"),
                                ({"hashed_unique_bytes": 2}, "key")):
            with self.assertRaisesRegex(ValueError, message):
                gate.bind({**p, **change}, COMMIT, TREE, TARGETS, PIN)
        with self.assertRaisesRegex(ValueError, "identity"):
            gate.bind(p, COMMIT, TREE, ["x86_64-unknown-linux-musl"], PIN)

if __name__ == "__main__":
    unittest.main()
