"""Inert target handoff planner tests; no package bytes, real build, or dispatch."""
import unittest
from TargetHandoff import plan_target, VERSION

LINUX = "x86_64-unknown-linux-musl"
ARM = "aarch64-pc-windows-msvc"
SOURCE = "1" * 40
TREE = "2" * 40
IDENTITY = {
    "source_commit": SOURCE, "source_tree": TREE, "freeze_sha256": "3" * 64,
    "run_id": "123", "run_attempt": 2,
}
WASM = {"bytes": 8, "sha256": "4" * 64}
FREEZE = {**IDENTITY, "version": VERSION, "selected_targets": [LINUX, ARM]}
PACKAGE = f"package-{LINUX}-attempt-2"
STATUS = f"status-{LINUX}-attempt-2"
ARCHIVE = f"wang-{VERSION}-{LINUX}.tar.gz"
FILES = {ARCHIVE: {"bytes": 16, "sha256": "5" * 64}}
SUCCESS = {
    "format": "wang-package-target-status/1", "source_commit": SOURCE,
    "target": LINUX, "run_id": "123", "run_attempt": 2, "package_outcome": "success",
    "upload_outcome": "success", "job_status": "success",
}
RECEIPT = {
    "format": "wang-desktop-package/1", **IDENTITY, "version": VERSION,
    "target": LINUX, "selected_targets": [LINUX, ARM], "cwang": "0", "wasm": WASM,
    "build_exit": 0, "package_exit": 0, "functional_validation": "not_run_in_packaging",
    "installed_validation": "not_run_in_packaging", "archive": {"name": ARCHIVE, **FILES[ARCHIVE]},
}


class TargetHandoffTests(unittest.TestCase):
    def call(self, packages=(PACKAGE,), statuses=(STATUS,), observed=SUCCESS, receipt=RECEIPT, files=FILES):
        calls = []

        def read_status(name, target):
            calls.append(("status", name, target))
            return observed

        def verify_package(name, target):
            calls.append(("verify", name, target))
            return receipt, files

        result = plan_target(FREEZE, IDENTITY, WASM, LINUX, packages, statuses, read_status, verify_package)
        return result, calls

    def test_ready_one_target_without_waiting_for_other(self):
        result, calls = self.call()
        self.assertEqual(calls, [("status", STATUS, LINUX), ("verify", PACKAGE, LINUX)])
        self.assertEqual(result["state"], "ready")
        self.assertEqual(result["handoff"]["package_state"], "package_custody_verified")
        self.assertEqual(result["handoff"]["functional_validation"], "separate_receipt_required")
        self.assertEqual(result["handoff"]["assets"], FILES)
        self.assertEqual(result, self.call()[0])

    def test_pending_status_or_package_does_not_verify(self):
        result, calls = self.call(statuses=())
        self.assertEqual((result, calls), ({"state": "pending_status", "target": LINUX}, []))
        result, calls = self.call(packages=())
        self.assertEqual(result, {"state": "pending_artifact", "target": LINUX})
        self.assertEqual(calls, [("status", STATUS, LINUX)])

    def test_failed_or_incomplete_status_blocks_even_if_package_present(self):
        for key in ("package_outcome", "upload_outcome", "job_status"):
            with self.subTest(key=key):
                result, calls = self.call(observed={**SUCCESS, key: "failure"})
                self.assertEqual(result, {"state": "blocked_status", "target": LINUX})
                self.assertEqual(calls, [("status", STATUS, LINUX)])

    def test_wrong_attempt_or_source_is_not_pending_or_ready(self):
        with self.assertRaisesRegex(ValueError, "unexpected artifact name/attempt"):
            self.call(statuses=(f"status-{LINUX}-attempt-1",))
        for field, wrong in (("run_attempt", 1), ("run_id", "456"), ("source_commit", "6" * 40)):
            with self.subTest(field=field):
                with self.assertRaisesRegex(ValueError, "status source/run/attempt mismatch"):
                    self.call(observed={**SUCCESS, field: wrong})
                with self.assertRaisesRegex(ValueError, "package handoff identity"):
                    self.call(receipt={**RECEIPT, field: wrong})

    def test_archive_identity_and_qualification_status(self):
        with self.assertRaisesRegex(ValueError, "verified row archive/file identity"):
            self.call(files={ARCHIVE: {"bytes": 16, "sha256": "6" * 64}})
        with self.assertRaisesRegex(ValueError, "package handoff identity"):
            self.call(receipt={**RECEIPT, "functional_validation": "passed"})
        changed_files = {ARCHIVE: {"bytes": 17, "sha256": "6" * 64}}
        changed_receipt = {**RECEIPT, "archive": {"name": ARCHIVE, **changed_files[ARCHIVE]}}
        changed, _ = self.call(receipt=changed_receipt, files=changed_files)
        self.assertNotEqual(changed["handoff_key"], self.call()[0]["handoff_key"])


if __name__ == "__main__":
    unittest.main()
