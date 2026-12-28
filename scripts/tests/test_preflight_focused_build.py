"""Small source fixtures for the read-only focused build and library preflights."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import preflight_focused_build as proof
import preflight_library_inputs as libraries


class FocusedPreflight(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.files = {}
        self.write("Cargo.toml", '[workspace]\nmembers=["crates/wang-core","crates/wang-cli"]\n')
        self.write("crates/wang-core/Cargo.toml", '[package]\nname="wang-core"\n')
        self.write(proof.CLI_MANIFEST, '[package]\nname="wang-cli"\n[[bin]]\nname="wang"\npath="src/main.rs"\n')
        self.write("crates/wang-cli/src/main.rs", "")
        for folder in ("wang-core", "wang-cli"):
            self.write(f"crates/{folder}/tests/scoped_window_match.rs", "")

    def write(self, path, content):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        raw = content.encode()
        file.write_bytes(raw)
        self.files[path] = hashlib.sha256(raw).hexdigest()

    def role(self, package, kind, name, display, purpose, source):
        return dict(id=display, disposition=purpose, manifest=f"crates/{package}/Cargo.toml",
                    kind=kind, name=name, source=source, profile_test=kind != "bin",
                    dep_edges=[source])

    def test_same_name_in_core_and_cli_is_disambiguated_by_package(self):
        core = "crates/wang-core/tests/scoped_window_match.rs"
        cli = "crates/wang-cli/tests/scoped_window_match.rs"
        selected = self.role("wang-core", "test", "scoped_window_match", "selected", "selected", core)
        trigger = self.role("wang-cli", "test", "scoped_window_match", "trigger",
                            "compile_only_trigger", cli)
        stock = self.role("wang-cli", "bin", "wang", "wang", "stock", "crates/wang-cli/src/main.rs")
        proof.check_roles(self.root, [selected, trigger, stock], self.files)
        with self.assertRaisesRegex(ValueError, "source mismatch"):
            proof.check_roles(self.root, [dict(selected, source=cli, dep_edges=[cli]), trigger, stock],
                              self.files)
        with self.assertRaisesRegex(ValueError, "duplicate Cargo target"):
            proof.check_roles(self.root, [selected, dict(selected, id="other"), trigger, stock],
                              self.files)

    def test_missing_ignored_assets_fail_before_external_git_and_are_not_created(self):
        self.write(proof.ASSETS[0], "fixture object, not real COFF")
        with patch.object(proof, "git") as forbidden_git:
            with self.assertRaisesRegex(ValueError, "runtime-types.*runtime-sync.*runtime-log"):
                proof.check_assets(self.root, {asset: "0" * 64 for asset in proof.ASSETS})
            forbidden_git.assert_not_called()
        self.assertFalse((self.root / proof.ASSETS[-1]).exists())

    def test_source_hash_mismatch_and_unsafe_paths(self):
        proof.pin(self.root, "Cargo.toml", self.files["Cargo.toml"])
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
            proof.pin(self.root, "Cargo.toml", "0" * 64)
        for value in ("../outside", "crates/../Cargo.toml", "C:/outside", "crates\\x"):
            with self.assertRaisesRegex(ValueError, "not a literal repository path"):
                proof.relative(value)


class LibraryCatalogPreflight(unittest.TestCase):
    def row(self, name="wang-fixture", **fields):
        return dict(name=name, path="libraries/" + name,
                    remote=f"https://github.com/neko233-com/{name}.git",
                    **fields)

    def pin(self, row, **overrides):
        pin = dict(kind="public-control", origin=row["remote"], commit="1" * 40,
                   package=row["name"], version="0.1.0", manifest_sha256="2" * 64,
                   license_file="LICENSE", license_sha256="3" * 64, lock_sha256=None)
        pin.update(overrides)
        return pin

    def test_tagged_main_only_and_local_are_distinct(self):
        tagged = self.row("wang-tagged", tag="v0.1.0")
        main = self.row("wang-main", tag=None, published_main="1" * 40, local_only=False)
        local = self.row("wang-local", tag=None, local_only=True)
        rows = libraries.catalog_rows([tagged, main, local])
        self.assertEqual([libraries.publication_kind(row) for row in rows.values()],
                         ["tagged", "published-main", "local-only"])
        libraries.validate(tagged["name"], self.pin(tagged, commit="4" * 40), tagged)
        libraries.validate(main["name"], self.pin(main), main)
        with self.assertRaisesRegex(libraries.Rejected, "no-catalog-publication"):
            libraries.validate(local["name"], self.pin(local), local)
        libraries.validate(local["name"], self.pin(local, kind="reviewed-private"), local)

    def test_public_main_requires_reviewed_exact_commit_and_origin(self):
        main = self.row(tag=None, published_main="1" * 40)
        for changes in ({"commit": "2" * 40}, {"origin": "https://github.com/other/wang-fixture.git"},
                        {"commit": "0" * 40}, {"commit": "1" * 39}):
            with self.subTest(changes=changes), self.assertRaises(libraries.Rejected):
                libraries.validate(main["name"], self.pin(main, **changes), main)
        with self.assertRaisesRegex(libraries.Rejected, "catalog-commit-mismatch"):
            libraries.validate(main["name"], self.pin(main, commit="2" * 40), main)

    def test_ambiguous_or_malformed_publication_rejected(self):
        for fields in ({"tag": None}, {"tag": ""},
                       {"tag": None, "published_main": "0" * 40},
                       {"tag": None, "published_main": "A" * 40},
                       {"tag": None, "published_main": None},
                       {"tag": None, "published_main": "1" * 39},
                       {"tag": "v0.1.0", "published_main": "1" * 40},
                       {"tag": "v0.1.0", "local_only": True},
                       {"tag": None, "published_main": "1" * 40, "local_only": True},
                       {"tag": None, "local_only": "true"}):
            with self.subTest(fields=fields), self.assertRaises(libraries.Rejected):
                libraries.catalog_rows([self.row(**fields)])

    def test_catalog_is_dynamic_and_rejects_bad_identity(self):
        rows = [self.row(f"wang-fixture-{i}", tag="v0.1.0") for i in range(43)]
        self.assertEqual(len(libraries.catalog_rows(rows)), len(rows))
        for bad in ([], [rows[0], rows[0]], [dict(rows[0], path="../outside")],
                    [dict(rows[0], name="Wang-name")]):
            with self.subTest(bad=bad), self.assertRaises(libraries.Rejected):
                libraries.catalog_rows(bad)

    def test_checked_in_catalog_exposes_seven_exact_main_only_rows(self):
        catalog_path = Path(__file__).resolve().parents[2] / "libraries/libraries.json"
        catalog = json.loads(catalog_path.read_text(encoding="utf-8"),
                             object_pairs_hook=libraries.unique)
        rows = libraries.catalog_rows(catalog["libraries"])
        self.assertGreater(len(rows), 27)
        names = {"wang-nats", "wang-elasticsearch", "wang-config", "wang-jobs",
                 "wang-ai", "wang-openapi", "wang-clickhouse"}
        for name in names:
            row = rows[name]
            self.assertEqual(libraries.publication_kind(row), "published-main")
            libraries.validate(name, self.pin(row, commit=row["published_main"]), row)
        self.assertNotIn("proxysss-wang", rows)

if __name__ == "__main__":
    unittest.main()
