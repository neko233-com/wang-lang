#!/usr/bin/env python3
"""Focused ordered scalar atomics, channel and Once publication parity."""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CAS = ROOT / "tests/fixtures/CheckedAtomicCasPublication.wang"
CASES = ["CheckedAtomicOrders.test.wang", "F2MemoryOrderDefaultSeqCst.test.wang",
         "ChannelCheckedIngress.test.wang", "OnceCompletion.test.wang"]
EXPECTED = b"10\n20\n30\n40\ntrue\n37\ntrue\n"
H = runpy.run_path(str(ROOT / "scripts/verify-utf8-corpus.py"))
require, run, check_bytes, digest_file = (H[k] for k in
    ("require", "run", "check_bytes", "digest_file"))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler", type=Path, required=True)
    p.add_argument("--compiler-sha256", required=True)
    a = p.parse_args()
    cli = a.compiler.resolve(strict=True)
    require(os.name == "posix", "Use existing Windows actual native fixture on Windows")
    require(digest_file(cli) == a.compiler_sha256, "compiler SHA mismatch")
    with tempfile.TemporaryDirectory(prefix="wang-memory-order-") as tmp:
        work = Path(tmp).resolve()
        expected = {"CheckedAtomicCasPublication.test.wang": {"ExactCasPublication"}}
        source = CAS.read_text()
        require(source.count("fn main() {") == 1, "CAS entry changed")
        (work/"CheckedAtomicCasPublication.test.wang").write_text(
            source.replace("fn main() {", "@Test\nfn ExactCasPublication() {"), encoding="utf-8")
        for name in CASES:
            data = (ROOT/"tests"/name).read_bytes()
            (work/name).write_bytes(data)
            names = re.findall(r"@Test\s+fn\s+([A-Za-z0-9_]+)\s*\(", data.decode("utf-8"))
            require(names and len(names) == len(set(names)), "unexpected fixture cases " + name)
            expected[name] = set(names)
        count = sum(len(x) for x in expected.values())
        require(count == 11, f"fixture case count changed: {count}")
        env = os.environ.copy()
        env.update({"WANG_HOME": str(work/"home"), "WANG_SANDBOX": str(work), "TMPDIR": str(work)})
        for name in expected:
            code, out, err = run([str(cli), "check", name], work, env)
            require(code == 0, f"strict {name}: {err[:600]!r}")
        baseline = None
        for label, flags in [("source VM", []), ("WBC", ["--wbc","--wbc-timeout-ms","10000"])]:
            code, out, err = run([str(cli),"test",".","--strict","--result-json","-j","1"]+flags, work, env, 90)
            result = json.loads(out)
            found = {}
            for f in result["files"]:
                name = Path(f["file"]).name
                require(name in expected and name not in found, f"{label} unexpected file {name}")
                found[name] = set()
                for row in f["cases"]:
                    ident = row["name"]
                    require(ident in expected[name] and ident not in found[name], f"{label} unexpected case {ident}")
                    require(row["status"] == "pass", f"{label} {name}::{ident}: {row['diagnostics']}")
                    found[name].add(ident)
                    if ident == "ExactCasPublication":
                        check_bytes(label+" CAS", row["output"].encode("utf-8"), EXPECTED)
            require(found == expected, f"{label} missing exact cases")
            require(code == 0 and result["counts"] == {"files":len(expected),"passed":count,"failed":0,"skipped":0,"unsupported":0,"total":count}, f"{label} bad summary {result['counts']}, {err[:600]!r}")
            if baseline is not None:
                require(found == baseline, "VM/WBC identities differ")
            baseline = found
            print(f"{label}: {count}/{count} exact publication tests PASS", flush=True)
        code, out, err = run([str(cli),"test",".","--strict","--native","--verbose","-j","1"],work,env,90)
        require(code == 0, f"native: {out[-1200:]!r} / {err[-800:]!r}")
        require(EXPECTED in out, f"native exact CAS marker/order missing: {out[-1800:]!r}")
        seen = re.findall(rb"^test ([A-Za-z0-9_]+) \.\.\. ok$", out, re.MULTILINE)
        require(len(seen) == count and set(x.decode() for x in seen) == set().union(*expected.values()),f"native case identities: {seen}")
        require(f"native: {count} passed, 0 failed, 0 unsupported, {len(expected)} file(s)".encode() in out,"native summary mismatch")
        print(f"native: {count}/{count} exact publication tests PASS",flush=True)
    require(digest_file(cli)==a.compiler_sha256,"compiler changed during proof")


if __name__ == "__main__":
    main()
