#!/usr/bin/env python3
"""Review/generate repo-local agent skills from explicit library profiles.

Default is read-only audit. --write is intentionally local-only, no Git
commit/fetch/push. It reads committed source, never an uncommitted diff.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

CORE = Path(__file__).resolve().parents[1]
MARKER = "<!-- wang-library-agent-skill:v1 -->"
SHA = re.compile(r"[0-9a-f]{40}")
NAME = re.compile(r"[a-z0-9][a-z0-9-]{0,63}")


CWANG_START_V1 = "<!-- wang-cwang-policy:v1 -->"
CWANG_END_V1 = "<!-- /wang-cwang-policy:v1 -->"
CWANG_POLICY_V1 = """## Native dependency policy

- Default validation is explicit `CWANG=0`. Prefer `CWANG=0 wang check .` and only the affected VM/WBC or supported stock native tests. Keep normal Wang packages free of unnecessary system toolchain/library dependencies.
- Never silently set `CWANG=1` or retry using a hosted toolchain after a stock failure. Unset transitional behavior or a link-only artifact is not proof of stock native execution. Report unsupported targets and actual gaps honestly.
- `CWANG=1` is restricted to an explicitly selected, separately documented external C/native-adapter build (such as a reviewed TLS archive or FFI); it is not the normal/default validation gate. Preserve exact dependency pins and do not broaden runtime/platform claims."""
CWANG_NATIVE_V1 = "- This optional native adapter requires explicit `CWANG=1` and the exact reviewed external archive for its targeted native gate. Keep pure/source checks at `CWANG=0` where supported; do not claim stock native, VM/WBC TLS or unstaged platforms."
CWANG_HISTORICAL = "- This repository is a frozen historical mirror. Apply current stock validation to the compiler's built-in package, not this mirror; never migrate or re-verify its historical runtime as current production evidence."

# The universal official-feature requirement also includes compiler-owned
# cross-platform GUI providers and self-drawn controls; no user runtime/toolchain.
CWANG_START = "<!-- wang-cwang-policy:v2 -->"
CWANG_END = "<!-- /wang-cwang-policy:v2 -->"
CWANG_POLICY = """## Native dependency policy

- Default validation and final acceptance for every official Wang library/feature, including optional TLS, H2, H3 and QUIC, require explicit `CWANG=0` with compiler-shipped verified target providers. No user-installed external archive, native library or C toolchain for official features. Prefer only affected VM/WBC or supported stock native tests.
- Never silently set `CWANG=1` or retry using a hosted toolchain after a stock failure. Unset transitional behavior or a link-only artifact is not proof of stock native execution. Report unsupported targets and actual gaps honestly.
- `CWANG=1` is restricted to an explicitly selected user-supplied foreign C ABI, dynamic library or external provider. Current official adapters that still need a separately supplied archive may have explicitly selected `CWANG=1` transitional compatibility receipts only; this is not final/default acceptance. Keep exact pins and do not broaden runtime/platform claims."""
CWANG_NATIVE = "- This official optional native adapter must ultimately work in stock `CWANG=0` with compiler-owned target providers. Its current external-archive `CWANG=1` gate, if any, is transitional only; do not claim stock native, VM/WBC TLS or unstaged platforms until actually verified."


def cwang_policy_block(*, external_native: bool = False, historical: bool = False,
                       version: int = 2) -> str:
    if version == 1:
        start, policy, native, end = CWANG_START_V1, CWANG_POLICY_V1, CWANG_NATIVE_V1, CWANG_END_V1
    elif version == 2:
        start, policy, native, end = CWANG_START, CWANG_POLICY, CWANG_NATIVE, CWANG_END
    else:
        raise ValueError("unknown CWANG policy version")
    lines = [start, policy]
    if external_native:
        lines.append(native)
    if historical:
        lines.append(CWANG_HISTORICAL)
    return "\n".join([*lines, end]) + "\n"


def append_cwang_policy(original: bytes, *, external_native: bool = False,
                        historical: bool = False) -> bytes:
    """Append v2 or migrate only an exact previous managed v1 block.

    Preserve every unrelated byte. Never replace conflicting, malformed or
    user-edited policy. Normalize only the managed block's newline style.
    """
    newline = b"\r\n" if b"\r\n" in original and b"\n" not in original.replace(b"\r\n", b"") else b"\n"
    def encoded(version: int) -> bytes:
        return cwang_policy_block(external_native=external_native,historical=historical,version=version).encode().replace(b"\n",newline)
    block, previous=encoded(2),encoded(1)
    start,end=CWANG_START.encode(),CWANG_END.encode()
    old_start,old_end=CWANG_START_V1.encode(),CWANG_END_V1.encode()
    if start in original or end in original:
        if original.count(start)!=1 or original.count(end)!=1 or block not in original or old_start in original or old_end in original:
            raise ValueError("conflicting or malformed existing CWANG policy marker")
        return original
    if old_start in original or old_end in original:
        if original.count(old_start)!=1 or original.count(old_end)!=1 or previous not in original:
            raise ValueError("conflicting or malformed previous CWANG policy marker")
        return original.replace(previous,block,1)
    separator=b"" if not original or original.endswith(newline*2) else (newline if original.endswith(newline) else newline*2)
    return original+separator+block


def git(repo: Path, *args: str) -> str:
    run = subprocess.run(["git", "-C", str(repo), *args], text=True,
                         capture_output=True, check=False)
    if run.returncode != 0:
        raise ValueError(f"git {' '.join(args)}: {run.stderr.strip()}")
    return run.stdout.strip()


def read_tree(repo: Path, revision: str, path: str) -> str:
    if Path(path).is_absolute() or ".." in Path(path).parts:
        raise ValueError(f"unsafe source path {path!r}")
    return git(repo, "show", f"{revision}:{path}")


def repository(workspace: Path, row: dict) -> Path:
    for candidate in [workspace / row["name"], workspace / "wang" / row["path"]]:
        if (candidate / ".git").exists():
            expected = row["remote"].removesuffix(".git")
            actual = git(candidate, "remote", "get-url", "origin").removesuffix(".git")
            if actual != expected:
                raise ValueError(f"unexpected remote: {actual}")
            return candidate
    raise ValueError("checkout unavailable")


def render(repo: Path, row: dict, profile: dict, revision: str) -> tuple[str, str]:
    name = row["name"]
    if not NAME.fullmatch(name) or not SHA.fullmatch(revision):
        raise ValueError("invalid name/revision")
    manifest = tomllib.loads(read_tree(repo, revision, "wang.toml"))
    package = manifest["package"]
    if package["name"].lower() != name:
        raise ValueError(f"manifest name mismatch: {package['name']}")
    entry = package["entry"]
    source = read_tree(repo, revision, entry)
    for api in profile["api"]:
        if not re.search(r"(?m)^\s*pub\s+(?:fn|class)\s+" + re.escape(api) + r"\b", source):
            raise ValueError(f"unverified API {api} in {entry}")
    files = git(repo, "ls-tree", "-r", "--name-only", revision).splitlines()
    tests = sorted(p for p in files if p.startswith("tests/") and p.endswith(".test.wang"))
    if not tests:
        raise ValueError("no committed targeted tests")
    alias = name.removeprefix("wang-").replace("-", "_")
    reviewed = row.get("published_main") or row.get("tag") or "not catalogued (not a runtime proof)"
    profile_api = ", ".join(f"`{api}`" for api in profile["api"])
    deps = ", ".join(manifest.get("dependencies", {}).keys()) or "none"
    remote = row["remote"].removesuffix(".git")
    workflow = "\n".join("- " + line for line in profile["workflow"])
    boundaries = "\n".join("- " + line for line in profile["boundaries"])
    test_paths = ", ".join(f"`{path}`" for path in tests)
    if profile.get("historical"):
        return (f"""---
name: {name}
description: {json.dumps(profile['description'], ensure_ascii=False)}
---

{MARKER}
# Historical frozen mirror

- Source revision: `{revision}` (historical source, not current runtime proof).
- Use the current compiler's built-in `import cron;` for new Wang projects.
  Do not add this frozen mirror as a new external dependency.
- Historical entry `{entry}` preserves `Parse`, `Matches`, and `Valid`;
  read only to understand earlier behavior. Historical tests: {test_paths}.
- Do not edit or migrate the mirror runtime, change historical tags, or claim
  current compiler or production acceptance from this source.
""", f"""# Historical frozen mirror

- Read [the historical repository skill](.agents/skills/{name}/SKILL.md).
- Do not modify runtime code or historical tags. Use the current built-in cron
  package for new implementation work. Documentation may clarify this boundary.
""")
    skill = f"""---
name: {name}
description: {json.dumps(profile['description'], ensure_ascii=False)}
---

{MARKER}
# {name}

Use the exact package API, not a guessed standard-library equivalent.

- Package: `{package['name']}`, manifest version `{package['version']}`, entry `{entry}`.
- Source revision: `{revision}` (reviewed source, not a release tag).
- Catalog source evidence: `{reviewed}` (historical proof may differ from the source revision).
- Declared dependency aliases: {deps}. Preserve a checked lock and the configured shared cache.
- Read `wang.toml`, `{entry}`, and `README.md` before implementing a consumer; exact signatures and limitations live there. Relative imports are case-sensitive.
- For a new consumer, the named-ref descriptor is `{alias} = {{ git = "{remote}", branch = "main" }}` under `[dependencies]`. Verify the resolved commit against the source you reviewed and retain its exact lock. Import with `import {alias};`. Do not silently update an existing lock.

## Choose the API

{profile_api}

{workflow}

## Boundaries

{boundaries}

## Local validation

- Start with `wang check .`; run only the affected existing test group(s): {test_paths}.
- Example from repo root: `wang test {tests[0]} --strict -j 1` and `wang test {tests[0]} --strict --native -j 1`. These are commands, not new verification receipts. Use only the changed test group during development; use explicit synthetic/local service fixtures and remove only owned scratch processes/files.
- If the checked compiler or dependency rejects older syntax, migrate intentionally with tests; never disable ownership to hide a diagnostic. Do not claim TLS, live service, platform or production acceptance beyond actual evidence.
"""
    agent = f"""# {name} agent guidance

- Load [the repository skill](.agents/skills/{name}/SKILL.md) before changing or consuming this library. It contains exact API routing, known bounds, source pin and targeted validation.
- Follow Wang canonical `const` / `var`, `@Test`, PascalCase names and exact import paths where the current compiler supports them.
- Prefer local incremental checks; reuse the configured shared dependency cache. Keep logs, temporary fixtures and generated build data out of commits. Do not assume authority to contact an external service or push unrelated files.
- Update the skill when public APIs, failure semantics, dependencies, or verification commands change.
"""
    return skill, agent


def safe_paths(repo: Path, name: str) -> tuple[Path, Path]:
    if not NAME.fullmatch(name):
        raise ValueError("invalid skill name")
    skill = repo / ".agents" / "skills" / name / "SKILL.md"
    agents = repo / "AGENTS.md"
    for part in [repo / ".agents", repo / ".agents" / "skills", skill.parent, skill, agents]:
        if part.is_symlink():
            raise ValueError(f"refuse symlink: {part.relative_to(repo)}")
    return skill, agents


def validate_manual(repo: Path, row: dict, profile: dict) -> str:
    """Audit only an explicitly reviewed immutable hand-written skill; never regenerate it."""
    name = row["name"]
    review = profile["manual_review"]
    source_revision = review["source_revision"]
    skill_revision = review["skill_revision"]
    if (not SHA.fullmatch(source_revision) or not SHA.fullmatch(skill_revision)
            or row.get("published_main") != source_revision):
        return "invalid-manual-review"
    skill_path, agents_path = safe_paths(repo, name)
    scope = [str(skill_path.relative_to(repo)), str(agents_path.relative_to(repo))]
    if not skill_path.is_file() or not agents_path.is_file():
        return "missing"
    # The immutable source must be an ancestor of the reviewed skill publication,
    # and that publication must remain an ancestor of the checkout.
    git(repo, "merge-base", "--is-ancestor", source_revision, skill_revision)
    git(repo, "merge-base", "--is-ancestor", skill_revision, "HEAD")
    manifest = tomllib.loads(read_tree(repo, source_revision, "wang.toml"))["package"]
    if manifest["name"] != review.get("package_name", name):
        return "invalid-manual-review"
    entry = manifest["entry"]
    source = read_tree(repo, source_revision, entry)
    expected_skill = read_tree(repo, skill_revision, scope[0])
    expected_agent = read_tree(repo, skill_revision, scope[1])
    if (MARKER in expected_skill or not re.search(r"(?m)^name: " + re.escape(name) + r"$", expected_skill)
            or not re.search(r"(?m)^description: .+", expected_skill)
            or scope[0] not in expected_agent):
        return "invalid-manual-review"
    if not profile["api"]:
        return "invalid-manual-review"
    for api in profile["api"]:
        if (not re.search(r"(?m)^\s*pub\s+(?:fn|class)\s+" + re.escape(api) + r"\b", source)
                or not re.search(r"\b" + re.escape(api) + r"\b", expected_skill)):
            return "invalid-manual-api"
    source_paths = ["src", "wang.toml", "wang.lock", "tests"]
    if not any(path.startswith("tests/") and path.endswith(".test.wang") for path in git(repo, "ls-tree", "-r", "--name-only", source_revision).splitlines()):
        return "invalid-manual-review"
    if git(repo, "diff", "--name-only", source_revision, "HEAD", "--", *source_paths):
        return "stale-source"
    if (git(repo, "diff", "--name-only", skill_revision, "HEAD", "--", *scope)
            or skill_path.read_text().strip() != expected_skill or agents_path.read_text().strip() != expected_agent):
        return "stale-manual-skill"
    if git(repo, "status", "--porcelain", "--untracked-files=all", "--", *source_paths, *scope):
        return "dirty-manual-scope"
    return "reviewed-manual"


def validate(repo: Path, row: dict, profile: dict) -> str:
    name = row["name"]
    if row.get("disposition", "").startswith(("deferred","remote-published")):
        return row["disposition"]
    if "manual_review" in profile:
        return validate_manual(repo, row, profile)
    skill_path, agents_path = safe_paths(repo, name)
    if not skill_path.is_file() or not agents_path.is_file():
        return "missing"
    skill = skill_path.read_text()
    match = re.search(r"(?m)^- Source revision: `([0-9a-f]{40})`", skill)
    if MARKER not in skill:
        return "existing-review"
    if not match or f"name: {name}\n" not in skill or "description: " not in skill:
        return "invalid"
    revision = match.group(1)
    try:
        expected, _ = render(repo, row, profile, revision)
    except (ValueError, KeyError, tomllib.TOMLDecodeError):
        # A newly verified API can be absent from the older reviewed source.
        # Report drift so explicit write can regenerate from current HEAD.
        return "stale-profile"
    if expected != skill:
        # The exact managed rule may also be appended to a generated skill by
        # a package owner. Accept only that deterministic append, not drift.
        if append_cwang_policy(expected.encode(), historical=bool(profile.get("historical"))).decode()!=skill:
            return "stale-profile"
    if f".agents/skills/{name}/SKILL.md" not in agents_path.read_text():
        return "stale-profile"
    if git(repo, "diff", "--name-only", revision, "HEAD", "--", "src", "wang.toml", "wang.lock", "tests"):
        return "stale-source"
    return "checked"


def write(repo: Path, row: dict, profile: dict) -> str:
    name = row["name"]
    if row.get("disposition", "").startswith(("deferred","remote-published")):
        raise ValueError(row["disposition"])
    if "manual_review" in profile:
        status = validate(repo, row, profile)
        if status != "reviewed-manual":
            raise ValueError(f"hand-written skill requires exact manual review: {status}")
        return status
    skill_path, agents_path = safe_paths(repo, name)
    if validate(repo, row, profile) == "checked":
        old_agent = agents_path.read_bytes()
        updated = append_cwang_policy(old_agent, historical=bool(profile.get("historical")))
        if updated != old_agent:
            agents_path.write_bytes(updated)
        return "checked"
    if skill_path.exists() and MARKER not in skill_path.read_text():
        raise ValueError("existing hand-written skill: review rather than overwrite")
    revision = git(repo, "rev-parse", "HEAD")
    skill, agent = render(repo, row, profile, revision)
    if skill_path.exists():
        previous=skill_path.read_bytes()
        if any(marker.encode() in previous for marker in (CWANG_START,CWANG_START_V1,CWANG_END,CWANG_END_V1)):
            # Preserve an exact owner-managed policy attached to generated
            # skill docs, refuse conflicting marker rather than erase it.
            append_cwang_policy(previous,historical=bool(profile.get("historical")))
            skill=append_cwang_policy(skill.encode(),historical=bool(profile.get("historical"))).decode()
    skill_path.parent.mkdir(parents=True, exist_ok=True)
    skill_path.write_text(skill)
    if agents_path.exists():
        old = agents_path.read_text()
        if f".agents/skills/{name}/SKILL.md" not in old:
            agents_path.write_text(old.rstrip() + f"\n\n## Repository agent skill\n\n- Load [the repository skill](.agents/skills/{name}/SKILL.md) for API routing and validation; preserve the existing rules above.\n")
    else:
        agents_path.write_text(agent)
    old_agent = agents_path.read_bytes()
    updated = append_cwang_policy(old_agent, historical=bool(profile.get("historical")))
    if updated != old_agent:
        agents_path.write_bytes(updated)
    return validate(repo, row, profile)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", type=Path, default=CORE.parent)
    parser.add_argument("--name", action="append", help="exact catalog library; repeat to select")
    parser.add_argument("--write", action="store_true", help="write local skill/docs only")
    parser.add_argument("--catalog-only", action="store_true", help="exclude supplemental existing repositories")
    args = parser.parse_args()
    catalog = json.loads((CORE / "libraries/libraries.json").read_text())["libraries"]
    extras = CORE / "scripts/library_agent_skill_extras.json"
    if not args.catalog_only and extras.is_file():
        catalog += json.loads(extras.read_text())
    profiles = json.loads((CORE / "scripts/library_agent_skill_profiles.json").read_text())
    selected = set(args.name or [r["name"] for r in catalog])
    if args.write and not args.name:
        parser.error("--write requires exact --name selection")
    unknown = selected - {r["name"] for r in catalog}
    if unknown:
        parser.error(f"unknown library: {sorted(unknown)}")
    bad = 0
    remote_only = 0
    manual_checked = 0
    for row in catalog:
        name = row["name"]
        if name not in selected:
            continue
        try:
            if name not in profiles:
                raise ValueError("reviewed profile unavailable")
            disposition = row.get("disposition", "")
            if disposition.startswith("remote-published"):
                if args.write:
                    raise ValueError(disposition)
                # The remote-only publication receipt is not a local checkout
                # check; preserve the divergent working copy without reading it.
                status = disposition
            else:
                repo = repository(args.workspace, row)
                status = write(repo, row, profiles[name]) if args.write else validate(repo, row, profiles[name])
            print(f"{name}\t{status}")
            if status.startswith("remote-published"):
                remote_only += 1
            elif status == "reviewed-manual":
                manual_checked += 1
            else:
                bad += status != "checked"
        except (OSError, ValueError, KeyError, tomllib.TOMLDecodeError) as exc:
            print(f"{name}\terror: {exc}")
            bad += 1
    print(f"checked={len(selected)-bad-remote_only} selected={len(selected)} reviewed_manual={manual_checked} remote_only_recorded={remote_only} pending={bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
