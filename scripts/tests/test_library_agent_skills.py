import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import library_agent_skills as skills


class LibraryAgentSkillFixture(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="wang-skill-fixture-")
        self.repo = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Synthetic Test")
        self.git("config", "user.email", "fixture@example.invalid")
        (self.repo / "src").mkdir()
        (self.repo / "tests").mkdir()
        (self.repo / "src/Lib.wang").write_text("pub fn Ping() -> bool { return true; }\n")
        (self.repo / "tests/Ping.test.wang").write_text("@Test\nfn TestPing() {}\n")
        (self.repo / "wang.toml").write_text('[package]\nname="wang-fixture"\nversion="1.0.0"\nentry="src/Lib.wang"\n[dependencies]\n')
        self.git("add", "src", "tests", "wang.toml")
        self.git("commit", "-qm", "fixture")
        self.row = {"name": "wang-fixture", "remote": "https://example.invalid/wang-fixture.git", "tag": "v1"}
        self.profile = {"description": "Verify synthetic Ping.", "api": ["Ping"],
                        "workflow": ["Call Ping."], "boundaries": ["Synthetic fixture only."]}

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.repo), *args], check=True, capture_output=True)

    def tearDown(self):
        self.temp.cleanup()

    def test_write_checked_and_source_drift(self):
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "missing")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        path = self.repo / ".agents/skills/wang-fixture/SKILL.md"
        old = path.read_text()
        self.git("add", "AGENTS.md", ".agents")
        self.git("commit", "-qm", "docs only")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        self.assertEqual(path.read_text(), old)
        (self.repo / "src/Lib.wang").write_text("pub fn Ping() -> bool { return false; }\n")
        self.git("add", "src")
        self.git("commit", "-qm", "source changes")
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "stale-source")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")

    def test_new_api_profile_regenerates_from_current_commit(self):
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        (self.repo / "src/Lib.wang").write_text("pub fn Ping() -> bool { return true; }\npub fn Pong() -> bool { return true; }\n")
        self.git("add", "src")
        self.git("commit", "-qm", "new API")
        self.profile["api"] = ["Ping", "Pong"]
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "stale-profile")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")

    def test_unverified_api_rejected(self):
        self.profile["api"] = ["Missing"]
        with self.assertRaisesRegex(ValueError, "unverified API"):
            skills.write(self.repo, self.row, self.profile)
        self.assertFalse((self.repo / ".agents").exists())

    def test_preserve_handwritten_and_no_symlink(self):
        path = self.repo / ".agents/skills/wang-fixture/SKILL.md"
        path.parent.mkdir(parents=True)
        path.write_text("hand-written")
        with self.assertRaisesRegex(ValueError, "hand-written"):
            skills.write(self.repo, self.row, self.profile)
        self.assertEqual(path.read_text(), "hand-written")
        (self.repo / "AGENTS.md").symlink_to(self.repo / "wang.toml")
        with self.assertRaisesRegex(ValueError, "symlink"):
            skills.write(self.repo, self.row, self.profile)

    def test_reviewed_manual_skill_immutable_and_drift(self):
        source = skills.git(self.repo, "rev-parse", "HEAD")
        skill = self.repo / ".agents/skills/wang-fixture/SKILL.md"
        skill.parent.mkdir(parents=True)
        original = "---\nname: wang-fixture\ndescription: Hand-written Ping guide.\n---\nCall Ping only on the synthetic fixture.\n"
        skill.write_text(original)
        (self.repo / "AGENTS.md").write_text("Read .agents/skills/wang-fixture/SKILL.md.\n")
        self.git("add", ".agents", "AGENTS.md")
        self.git("commit", "-qm", "manual reviewed docs")
        sha = skills.git(self.repo, "rev-parse", "HEAD")
        self.row["published_main"] = source
        self.profile["manual_review"] = {"source_revision": source, "skill_revision": sha}
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "reviewed-manual")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "reviewed-manual")
        self.assertEqual(skill.read_text(), original)
        self.profile["api"] = ["Missing"]
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "invalid-manual-api")
        self.profile["api"] = ["Ping"]
        skill.write_text(original + "Unreviewed change.\n")
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "stale-manual-skill")
        with self.assertRaisesRegex(ValueError, "requires exact manual review"):
            skills.write(self.repo, self.row, self.profile)
        skill.write_text(original)
        (self.repo / "src/Lib.wang").write_text("pub fn Ping() -> bool { return false; }\n")
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "dirty-manual-scope")
        self.git("add", "src"); self.git("commit", "-qm", "source drift")
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "stale-source")

    def test_deferred_repository_does_not_write(self):
        self.row["disposition"] = "deferred-source-reconciliation"
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "deferred-source-reconciliation")
        with self.assertRaisesRegex(ValueError, "deferred-source-reconciliation"):
            skills.write(self.repo, self.row, self.profile)
        self.assertFalse((self.repo / ".agents").exists())

    def test_remote_published_repository_refuses_local_writes(self):
        self.row["disposition"] = "remote-published-local-reconciliation"
        self.assertEqual(skills.validate(self.repo, self.row, self.profile), "remote-published-local-reconciliation")
        with self.assertRaisesRegex(ValueError, "remote-published-local-reconciliation"):
            skills.write(self.repo, self.row, self.profile)
        self.assertFalse((self.repo / ".agents").exists())

    def test_preserve_existing_agent_guidance(self):
        agent = self.repo / "AGENTS.md"
        agent.write_text("# Existing\nKeep this.\n")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        self.assertTrue(agent.read_text().startswith("# Existing\nKeep this."))
        self.assertEqual(agent.read_text().count(".agents/skills/wang-fixture/SKILL.md"), 1)


    def test_cwang_policy_idempotent_preserves_original_bytes(self):
        original = b"# Existing\r\nKeep trailing spaces.  \r\n"
        updated = skills.append_cwang_policy(original)
        self.assertTrue(updated.startswith(original))
        self.assertIn(b"CWANG=0", updated)
        self.assertNotIn(b"\n", updated.replace(b"\r\n", b""))
        self.assertEqual(skills.append_cwang_policy(updated), updated)
        native = skills.append_cwang_policy(b"existing", external_native=True)
        self.assertIn(skills.CWANG_NATIVE.encode(), native)
        self.assertEqual(skills.append_cwang_policy(native, external_native=True), native)
        with self.assertRaisesRegex(ValueError, "conflicting"):
            skills.append_cwang_policy(native)
        with self.assertRaisesRegex(ValueError, "conflicting"):
            skills.append_cwang_policy(b"existing\n" + skills.CWANG_START.encode())

    def test_generator_preserves_and_adds_rule_to_existing_checked_agent(self):
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        path = self.repo / "AGENTS.md"
        data = path.read_bytes()
        self.assertIn(skills.CWANG_START.encode(), data)
        self.assertEqual(data.count(skills.CWANG_START.encode()), 1)
        self.git("add", "AGENTS.md", ".agents")
        self.git("commit", "-qm", "docs")
        self.assertEqual(skills.write(self.repo, self.row, self.profile), "checked")
        self.assertEqual(path.read_bytes(), data)


    def test_v1_managed_policy_migration_preserves_unrelated_content(self):
        original = b"# Existing\nKeep precisely.  \n\n"
        old = skills.cwang_policy_block(external_native=True,version=1).encode()
        tail = b"\n# Unrelated user note\nNever replace this.\n"
        updated = skills.append_cwang_policy(original+old+tail,external_native=True)
        expected = original+skills.cwang_policy_block(external_native=True).encode()+tail
        self.assertEqual(updated,expected)
        self.assertIn(b"compiler-shipped verified target providers",updated)
        self.assertIn(b"transitional only",updated)
        self.assertNotIn(skills.CWANG_START_V1.encode(),updated)
        self.assertEqual(skills.append_cwang_policy(updated,external_native=True),updated)
        with self.assertRaisesRegex(ValueError,"malformed previous"):
            skills.append_cwang_policy(original+old.replace(b"exact reviewed",b"modified")+tail,external_native=True)


    def test_generated_skill_accepts_exact_owner_appended_policy(self):
        self.assertEqual(skills.write(self.repo,self.row,self.profile),"checked")
        path=self.repo/".agents/skills/wang-fixture/SKILL.md"
        path.write_bytes(skills.append_cwang_policy(path.read_bytes()))
        self.git("add","AGENTS.md",".agents");self.git("commit","-qm","owner policy")
        self.assertEqual(skills.validate(self.repo,self.row,self.profile),"checked")
        self.assertIn(skills.CWANG_START.encode(),path.read_bytes())
        self.profile["workflow"].append("New reviewed workflow.")
        self.assertEqual(skills.write(self.repo,self.row,self.profile),"checked")
        self.assertIn(skills.CWANG_START.encode(),path.read_bytes())


if __name__ == "__main__":
    unittest.main()
