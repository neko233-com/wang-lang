#!/usr/bin/env python3
"""Read-only final candidate evidence planner; deliberately never runs test suites."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[1]
MATRIX=ROOT/"scripts/final-candidate-matrix.json"


def git(*args):
    return subprocess.check_output(["git","-C",str(ROOT),*args],text=True).strip()


def sha(path):
    h=hashlib.sha256()
    with path.open("rb") as f:
        for part in iter(lambda:f.read(1<<20),b""):
            h.update(part)
    return h.hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def load_matrix():
    data=json.loads(MATRIX.read_text())
    require(data['format'] == 'wang-final-candidate-matrix/1', "validation failed: data['format'] == 'wang-final-candidate-matrix/1'")
    foundation=(ROOT/data["domainSource"]).read_text()
    expected=[]
    for line in foundation.splitlines():
        if line.startswith("| P0 ·"):
            field=line.split("|")[1]
            expected.append(re.findall(r"`([^`]+)`",field)[-1])
    ids=[row["id"] for row in data["domains"]]
    require(len(expected) == len(ids) == data['denominator'] == 21 and expected == ids, "validation failed: len(expected) == len(ids) == data['denominator'] == 21 and expected == ids")
    require(len(set(ids)) == 21, 'validation failed: len(set(ids)) == 21')
    tracked=set(git("ls-files").splitlines())
    for row in data["domains"]:
        require(row['status'] in ('implementation-gap', 'ready-for-domain-recheck'), "validation failed: row['status'] in ('implementation-gap', 'ready-for-domain-recheck')")
        require(row['evidence'] and row['gap'] and row['paths'], "validation failed: row['evidence'] and row['gap'] and row['paths']")
        for path in row["paths"]:
            require(path in tracked and (ROOT / path).is_file(), (row['id'], path))
    for gate in data["gates"]:
        for path in gate.get("paths",[]):
            require(path in tracked and (ROOT / path).is_file(), (gate['id'], path))
        for part in gate.get("command",[]):
            if part.startswith("scripts/"):
                require(part in tracked and (ROOT / part).is_file(), (gate['id'], part))
    return data


def grouped_recheck(data, selection):
    """Deduplicate planning-only targets; expose broad and platform gates."""
    selected=[r for r in data["domains"] if selection == "all" or r["status"] == "ready-for-domain-recheck"]
    coverage={}
    for row in selected:
        for path in row["paths"]:
            coverage.setdefault(path, []).append(row["id"])
    cargo={}
    wang=[]
    entry_fixtures=[]
    scripts=[]
    deferred=[]
    c_abi=[]
    materialized=[]
    # These exact source fixtures are consumed by explicit maintainer
    # drivers, not standalone executable suites or implicit skipped tests.
    manual_c_abi={
        "tests/embed-private-callable-abi.c",
        "tests/embed-checked-wbc-call.c",
        "tests/embed-checked-list-abi.c",
        "tests/embed-checked-collections-abi.c",
        "tests/embed-checked-source-call.c",
    }
    materialized_wang={
        "tests/fixtures/UsingHeldReaders.test.wang.txt":
            "crates/wang-cli/tests/using_resources.rs",
        "tests/fixtures/UsingCancellation.test.wang.txt":
            "Explicit owned scratch, copy to .test.wang, one-byte asset.bin, WANG_SANDBOX; strict source/WBC/native named case",
    }
    for path, domains in sorted(coverage.items()):
        entry={"path":path,"domains":domains}
        # Broad targets belong to the final whole-workspace gate.
        if path in ("crates/wang-core/tests/wbc_builtin_suites.rs",
                    "crates/wang-cli/tests/wbc_examples_corpus.rs"):
            deferred.append({**entry,"gate":"windows-stable / wbc-root-parity"})
            continue
        match=re.fullmatch(r"crates/(wang-[a-z0-9-]+)/tests/([A-Za-z0-9_]+)\.rs",path)
        if match:
            cargo.setdefault(match[1], []).append({**entry,"target":match[2]})
        elif path.endswith(".wang"):
            # Filename suffix alone is not discovery: old main-only
            # .test.wang probes require their explicit entry/receipt driver.
            if re.search(r"(?m)^\s*@Test\b",(ROOT/path).read_text()):
                wang.append(entry)
            else:
                entry_fixtures.append(entry)
        elif path in manual_c_abi:
            c_abi.append({**entry,"driver":"scripts/verify-embed-abi-candidate.py"})
        elif path in materialized_wang:
            materialized.append({**entry,"driver":materialized_wang[path]})
        elif path.endswith((".ps1",".py")):
            scripts.append(entry)
        else:
            raise ValueError("unclassified recheck path: "+path)
    commands=[]
    for package, targets in sorted(cargo.items()):
        args=["cargo","test","--locked","--offline","-j","1","-p",package]
        for target in targets:
            args.extend(("--test",target["target"]))
        args.extend(("--","--test-threads=1"))
        commands.append({"package":package,"argv":args,"targets":targets})
    return {"selection":selection,"domains":[r["id"] for r in selected],
            "uniqueEntryPoints":len(coverage),"cargoGroups":commands,
            "wangSuites":wang,"entryFixtures":entry_fixtures,"manualPlatformScripts":scripts,"deferredBroadTargets":deferred,
            "manualCAbiFixtures":c_abi,"materializedWangFixtures":materialized,
            "wangInvocation":"Use the exact verified compiler: test PATH --strict -j 1; add --wbc or --native for independent backends. No fallback or unsupported result counts as pass.",
            "entryInvocation":"Standalone main probes require their explicit entry/receipt driver and known arguments. Never run an empty wang test on a main-only fixture.",
            "executionPolicy":"Planning only. This deduplicated review is a targeted batch, not another full gate. Do not repeat it after the one-shot stable gate; cfg/host exclusions and zero-test outcomes are not passes. No script is auto-run.",
            "signedOffCurrentCandidate":None}

def markdown(data):
    out=["# Final frozen candidate gate map","",
         "Generated by `python3 scripts/final-candidate-plan.py --markdown` from the machine-readable [matrix](../scripts/final-candidate-matrix.json). It is a read-only plan, not a result; no test suites are run by this tool. The 21 P0 IDs follow [foundation.md](foundation.md), not the 24 capability inventory entries or retired 25-row progress denominator.",
         "", "## Domain evidence and residual boundary","",
         "The statuses **ready-for-domain-recheck** and **implementation-gap** describe eligibility/work, never domain completion. Earlier platform or focused receipts do not sign a common frozen candidate. A current domain can be signed only after its entire exit condition is met on the intended common candidate.",
         "", "| P0 | State | Existing scoped evidence | Remaining acceptance | Selected exact test entrypoints |",
         "|---|---|---|---|---|"]
    for row in data["domains"]:
        paths=", ".join("["+Path(p).stem+"](../"+p+")" for p in row["paths"])
        out.append("| "+row["id"]+" | "+row["status"]+" | "+row["evidence"]+" | "+row["gap"]+" | "+paths+" |")
    out += ["","## One-time frozen gate sequence",""]
    for gate in data["gates"]:
        out += ["### "+gate["id"],"",gate["status"]+". "+gate["notes"],""]
        if gate.get("env"):
            out += ["Environment: `"+", ".join(k+"="+v for k,v in gate["env"].items())+"`",""]
        if gate.get("command"):
            out += ["Command: `"+" ".join(gate["command"])+"`",""]
        if gate.get("paths"):
            out += ["Evidence: "+", ".join("["+p+"](../"+p+")" for p in gate["paths"]),""]

    out += ["## Usage","",
            "```sh",
            "python3 scripts/final-candidate-plan.py",
            "python3 scripts/final-candidate-plan.py --check-markdown",
            "python3 scripts/final-candidate-plan.py --recheck-plan ready",
            "python3 scripts/final-candidate-plan.py --candidate EXACT_COMMIT --compiler /path/to/wang --compiler-sha256 EXACT_SHA256",
            "```","",
            "Without explicit candidate inputs, only validate the 21-domain map, exact tracked test paths and readiness counts. --recheck-plan ready (or all) emits a deduplicated targeted review selection grouped by Cargo package, annotated Wang suite, standalone main probe, manual platform script and deferred broad target. It does not execute or replace the frozen full gate; zero-test/cfg exclusions are not passes. With all three inputs, fail closed unless the checkout is clean and HEAD/compiler bytes exactly match; this preflight does not prove the compiler was built from the commit. A separately generated Windows stable result may be supplied via `--windows-receipt`, validating receipt identity and matched cases only. Never counts any domain as signed or runs a suite, GitHub Action, remote deployment, new download, or cleanup; the caller separately schedules the single frozen gate sequence after features close.",
            ""]
    return "\n".join(out)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--markdown",action="store_true")
    p.add_argument("--check-markdown",action="store_true")
    p.add_argument("--recheck-plan",choices=("ready","all"),help="include deduplicated targeted recheck groups without execution")
    p.add_argument("--candidate")
    p.add_argument("--compiler",type=Path)
    p.add_argument("--compiler-sha256")
    p.add_argument("--windows-receipt",type=Path)
    args=p.parse_args()
    try:
        data=load_matrix()
        if args.markdown:
            sys.stdout.write(markdown(data))
            return 0
        if args.check_markdown:
            require((ROOT / 'docs/final-candidate-matrix.md').read_text() == markdown(data), 'generated matrix stale')
        head=git("rev-parse","HEAD")
        dirty=bool(git("status","--porcelain=v1","--untracked-files=normal"))
        out={"format":"wang-final-candidate-plan/1","ok":True,"head":head,"checkoutDirty":dirty,
             "p0Count":21,"readyForDomainRecheck":sum(r["status"]=="ready-for-domain-recheck" for r in data["domains"]),
             "implementationGap":sum(r["status"]=="implementation-gap" for r in data["domains"]),
             "signedOffCurrentCandidate":None,"classification":data["classification"],
             "matrixSha256":sha(MATRIX),"gates":data["gates"],"domains":[{"id":r["id"],"status":r["status"]} for r in data["domains"]],
             "freezePreflight":False,"windowsReceiptIdentityMatches":None}
        if any((args.candidate,args.compiler,args.compiler_sha256,args.windows_receipt)):
            require(args.candidate and args.compiler and args.compiler_sha256, 'complete frozen candidate inputs required')
            require(re.fullmatch('[0-9a-f]{40}|[0-9a-f]{64}', args.candidate) and args.candidate == head, 'candidate HEAD mismatch')
            require(not dirty, 'candidate is not a clean checkout')
            require(re.fullmatch('[0-9a-f]{64}', args.compiler_sha256), 'invalid compiler SHA-256')
            compiler=args.compiler.resolve(strict=True)
            require(compiler.is_file() and compiler.stat().st_size <= 512 * (1 << 20), 'expected bounded compiler file')
            require(sha(compiler) == args.compiler_sha256, 'compiler SHA mismatch')
            out["freezePreflight"]=True
            out["compilerSha256"]=args.compiler_sha256
            if args.windows_receipt:
                require(args.windows_receipt.is_file() and args.windows_receipt.stat().st_size < 1 << 20, 'invalid receipt file')
                receipt=json.loads(args.windows_receipt.read_text(encoding="utf-8-sig"))
                require(receipt['format'] == 'wang-local-ci/1' and receipt['commit'] == head and (receipt['platform'] == 'windows-amd64-msvc'), "validation failed: receipt['format'] == 'wang-local-ci/1' and receipt['commit'] == head and (receipt['platform'] == 'windows-amd64-msvc')")
                require(receipt['scope'] == 'Stable' and receipt['cli_sha256'].lower() == args.compiler_sha256, "validation failed: receipt['scope'] == 'Stable' and receipt['cli_sha256'].lower() == args.compiler_sha256")
                require(receipt.get('cwang') == '0' and receipt.get('native_provider') == 'in-tree-pe', 'receipt is not the explicit stock CWANG=0 Win64 gate')
                require(receipt['cases']['matched'] is True and receipt['cases']['passed_per_backend'] > 0, "validation failed: receipt['cases']['matched'] is True and receipt['cases']['passed_per_backend'] > 0")
                out["windowsReceiptIdentityMatches"]=True
        if args.recheck_plan:
            out["recheckPlan"]=grouped_recheck(data,args.recheck_plan)
        print(json.dumps(out,ensure_ascii=False,separators=(",",":")))
        return 0
    except (AssertionError,OSError,ValueError,KeyError,subprocess.SubprocessError) as exc:
        print(json.dumps({"format":"wang-final-candidate-plan/1","ok":False,"message":str(exc)},ensure_ascii=False))
        return 1


if __name__=="__main__":
    raise SystemExit(main())
