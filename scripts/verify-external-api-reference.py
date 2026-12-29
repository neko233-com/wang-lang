#!/usr/bin/env python3
"""Small isolated adapter tests; no compiler build or consumer modification."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("external_api", Path(__file__).with_name("build-external-api-reference.py"))
api = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(api)


class AdapterTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="wang-api-adapter-")
        self.root = Path(self.temp.name)
        self.entry = self.root / "Entry.wang"
        self.entry.write_text("pub class Same {}\npub fn Same(x:int64)->int64{return x;}\nconst HiddenInitializer:string=\"synthetic-secret\";\nfn privateHelper(){}\n")
        self.manifest("Entry.wang")

    def tearDown(self):
        self.temp.cleanup()

    def manifest(self, relative):
        (self.root / "wang.toml").write_text(f'[package]\nname="example"\nversion="1.0.0"\nentry="{relative}"\n')

    def checked(self):
        b = self.entry.read_bytes()
        rows = []
        for kind, name, signature in [
            ("class", "Same", b"class Same {}"),
            ("fn", "Same", b"fn Same(x:int64)->int64"),
            ("global", "HiddenInitializer", b'const HiddenInitializer:string="synthetic-secret";'),
            ("fn", "privateHelper", b"fn privateHelper()"),
        ]:
            start = b.index(signature)
            rows.append({"kind":kind, "name":name, "qualified_name":"m0::"+name, "start":start, "end":start+len(signature)})
        return {"modules":[{"id":"m0", "file":str(self.entry)}], "symbols":rows}

    def test_real_namespace_collision_and_global_value_omission(self):
        with patch.object(api, "capture_symbols", return_value=self.checked()):
            inventory, metadata, omitted = api.assemble(Path("unused"), [self.root], None)
        self.assertEqual(omitted, 1)
        self.assertEqual([r["id"] for r in inventory["entries"]], ["example::class:Same", "example::function:Same"])
        self.assertNotIn("synthetic-secret", json.dumps(inventory))
        self.assertNotIn(str(self.root), json.dumps(inventory))
        self.assertFalse(metadata["entries"])

    def test_traversal_and_link_refusal(self):
        self.manifest("../Entry.wang")
        with self.assertRaises(ValueError):
            api.project_entry(self.root)
        self.manifest("Linked.wang")
        try:
            (self.root / "Linked.wang").symlink_to(self.entry)
        except (OSError, NotImplementedError):
            self.skipTest("symlink creation unavailable")
        with self.assertRaises(ValueError):
            api.project_entry(self.root)

    def test_duplicate_identity_and_unknown_metadata_refusal(self):
        with patch.object(api, "capture_symbols", return_value=self.checked()):
            with self.assertRaises(ValueError):
                api.assemble(Path("unused"), [self.root,self.root], None)
            metadata = self.root / "meta.json"
            metadata.write_text('{"format":"wang-api-metadata/1","entries":[{"id":"example::function:Missing","en":{"summary":"x","details":"x"},"zh-CN":{"summary":"x","details":"x"}}]}')
            with self.assertRaises(ValueError):
                api.assemble(Path("unused"), [self.root], metadata)
            metadata.write_text('{"format":"wang-api-metadata/1","entries":[{"id":"example::function:Same","en":{"summary":"x","details":"x"},"zh-CN":{"summary":"","details":"x"}}]}')
            with self.assertRaises(ValueError):
                api.assemble(Path("unused"), [self.root], metadata)

    def test_changed_source_refusal(self):
        data = self.checked()
        def change(*args):
            self.entry.write_text("pub fn Changed(){}")
            return data
        with patch.object(api, "capture_symbols", side_effect=change):
            with self.assertRaises(ValueError):
                api.inventory_for(Path("unused"), self.root)


if __name__ == "__main__":
    unittest.main()
