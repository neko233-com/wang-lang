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


class LockedProjectionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="wang-locked-api-adapter-")
        self.root = Path(self.temp.name).resolve()
        self.owner = self.root/"owner"
        self.owner.mkdir()
        self.cache = self.root/"cache"
        self.repo = self.cache/"pkg"/"installed-v1"/("a"*64)/"repo"
        self.child = self.repo/"child"
        self.child.mkdir(parents=True)
        self.entry = self.child/"Entry.wang"
        self.source = b"pub fn Stable(x:int64)->int64{return x;}\n"
        self.entry.write_bytes(self.source)
        self.child_manifest = b'[package]\nname="fixture-child"\nversion="1.0.0"\nentry="Entry.wang"\n'
        (self.child/"wang.toml").write_bytes(self.child_manifest)
        self.origin = "https://example.invalid/public/fixture"
        self.commit = "b"*40
        (self.owner/"wang.toml").write_text('[package]\nname="owner"\nversion="1"\nentry="Main.wang"\n'
             '[dependencies]\nfixture={git_package={origin="'+self.origin+'",branch="main",subdir="child"}}\n')
        self.lock = ('version=3\n[[packages]]\nname="fixture"\ngit="'+self.origin+'"\n'
                     'selector="branch"\ntag="main"\nsubdir="child"\ncommit="'+self.commit+'"\n')
        (self.owner/"wang.lock").write_text(self.lock)
        self.checked = {"modules":[{"id":"m1","file":str(self.entry)}],
                        "symbols":[{"kind":"fn","name":"Stable","qualified_name":"m1::Stable",
                                    "start":4,"end":len(b"pub fn Stable(x:int64)->int64")}]}

    def tearDown(self):
        self.temp.cleanup()

    def git(self, repo, args, cap=65536):
        self.assertEqual(repo, self.repo)
        if args == ["rev-parse","--verify","HEAD"]: return (self.commit+"\n").encode()
        if args[-1] == "remote.origin.url": return (self.origin+"\n").encode()
        if args[-1] == "--show-toplevel": return (str(self.repo)+"\n").encode()
        if args[-1] == "wang.install-full-ref": return b"refs/heads/main\n"
        if args[-1] == "wang.install-raw-ref" or args[-1] == "refs/wang/install-selected": return (self.commit+"\n").encode()
        raise AssertionError(args)

    def committed(self, repo, commit, relative, cap):
        self.assertEqual(repo,self.repo)
        self.assertEqual(commit,self.commit)
        return {"child/wang.toml":self.child_manifest, "child/Entry.wang":self.source}[relative]

    def test_exact_child_and_repeated_scan(self):
        with patch.object(api,"capture_symbols",return_value=self.checked) as symbols, patch.object(api,"git_read",side_effect=self.git), patch.object(api,"git_committed",side_effect=self.committed):
            inventory,metadata,count=api.assemble(Path("unused"),[],None,lock_owner=self.owner,locked_aliases=["fixture"],cache_root=self.cache)
        self.assertEqual(symbols.call_count,2)
        self.assertEqual(inventory["entries"][0]["id"],"fixture-child::function:Stable")
        self.assertEqual(inventory["lockedProvenance"][0]["commit"],self.commit)
        self.assertNotIn(str(self.root),json.dumps(inventory))
        self.assertEqual(count,0)

    def test_reject_wrong_alias_and_lock_selector(self):
        with self.assertRaises(ValueError):
            api.locked_specs(self.owner,["unknown"])
        (self.owner/"wang.lock").write_text(self.lock.replace('tag="main"','tag="different"'))
        with self.assertRaises(ValueError):
            api.locked_specs(self.owner,["fixture"])

    def test_reject_wrong_origin_or_commit(self):
        (self.owner/"wang.lock").write_text(self.lock.replace(self.origin,"https://other.invalid/public/fixture"))
        with self.assertRaises(ValueError):
            api.locked_specs(self.owner,["fixture"])
        (self.owner/"wang.lock").write_text(self.lock.replace(self.commit,"c"*40))
        _,_,specs=api.locked_specs(self.owner,["fixture"])
        with patch.object(api,"git_read",side_effect=self.git), patch.object(api,"git_committed",side_effect=self.committed):
            with self.assertRaises(ValueError): api.cached_child_entry(self.cache,self.checked,specs[0])

    def test_reject_entry_change_or_unchecked_path(self):
        _,_,specs=api.locked_specs(self.owner,["fixture"])
        self.entry.write_bytes(self.source+b"// changed")
        with patch.object(api,"git_read",side_effect=self.git), patch.object(api,"git_committed",side_effect=self.committed):
            with self.assertRaises(ValueError): api.cached_child_entry(self.cache,self.checked,specs[0])
            with self.assertRaises(ValueError): api.cached_child_entry(self.cache,{"modules":[]},specs[0])

    def test_reject_stale_lock_between_scans(self):
        calls=0
        def symbols(*args):
            nonlocal calls
            calls+=1
            if calls==2: (self.owner/"wang.lock").write_text(self.lock+"\n")
            return self.checked
        with patch.object(api,"capture_symbols",side_effect=symbols), patch.object(api,"git_read",side_effect=self.git), patch.object(api,"git_committed",side_effect=self.committed):
            with self.assertRaises(ValueError): api.locked_inventories(Path("unused"),self.owner,["fixture"],self.cache)


if __name__ == "__main__":
    unittest.main()
