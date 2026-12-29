#!/usr/bin/env python3
"""Portable checked SIMD entry corpus, without running the root test suite."""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import tempfile

ROOT=Path(__file__).resolve().parents[1]
FIXTURES=["SimdFloat32Canonical","SimdFloat32RawBits","SimdFloat32TailWindows",
          "SimdInt32TailPackets","SimdLanePermutation"]
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,check_bytes,digest_file,digest=(H[k] for k in ("require","run","check_bytes","digest_file","digest"))


def selected_result(result,label,fixtures):
    require(result["format"]=="wang-tests-result/1","unexpected result format")
    expected={name+".test.wang":"Exact"+name for name in fixtures}
    selected={}
    for row in result["files"]:
        file=Path(row["file"]).name
        require(file in expected and file not in selected and len(row["cases"])==1,"unexpected file or count: "+file)
        case=row["cases"][0]
        require(case["name"]==expected[file],"wrong case: "+case["name"])
        require(case["status"]=="pass",f"{label} {file}: {case['status']} {case['diagnostics']}")
        selected[file]={"module":case["module"],"name":case["name"],"output":case["output"].encode("utf-8")}
    require(set(selected)==set(expected),"missing SIMD entry")
    require(result["counts"]=={"files":len(expected),"passed":len(expected),"failed":0,"skipped":0,"unsupported":0,"total":len(expected)},
            f"{label}: unexpected result {result['counts']}")
    return selected


def validate_native(output,source):
    # Native verbose prints one file header, actual case stdout, then an
    # independent result row. Match exact file/case and its whole stdout.
    pattern=rb"^== ([^\n]+) ==\n(.*?)^test (Exact[A-Za-z0-9_]+) \.\.\. ok\n"
    seen=set()
    for match in re.finditer(pattern,output,re.MULTILINE|re.DOTALL):
        file=Path(match[1].decode()).name
        require(file in source and file not in seen,"unexpected native fixture "+file)
        require(match[3].decode()==source[file]["name"],"unexpected native identity "+file)
        check_bytes("native "+file,match[2],source[file]["output"])
        seen.add(file)
    require(seen==set(source),f"missing native corpus output: {set(source)-seen}")
    require(f"native: {len(source)} passed, 0 failed, 0 unsupported, {len(source)} file(s)".encode() in output,
            "native test summary mismatch")


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    p.add_argument("--expect-limited-hosted",action="store_true",help="verify known explicit hosted refusal; not native acceptance")
    a=p.parse_args(); cli=a.compiler.resolve(strict=True)
    require(os.name=="posix","Windows uses the existing native entry probes")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    fixtures=FIXTURES if a.expect_limited_hosted else FIXTURES+["SimdInt32Words","SimdHostedCanonicalSpecials"]
    with tempfile.TemporaryDirectory(prefix="wang-simd-corpus-") as tmp:
        work=Path(tmp).resolve()
        for fixture in fixtures:
            name=fixture+".test.wang"
            source=(ROOT/"tests"/name).read_text()
            marker="fn main() {"
            require(source.count(marker)==1 and not re.search(r"(?m)^\s*@Test\b",source),
                    "expected the original standalone assertion corpus "+name)
            # Only the entry name/annotation changes, not any SIMD operation,
            # assertion, operands or built-in literal expected values.
            (work/name).write_text(source.replace(marker,"@Test\nfn Exact"+fixture+"() {"),encoding="utf-8")
        env=os.environ.copy(); env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        for fixture in fixtures:
            code,out,err=run([str(cli),"check",fixture+".test.wang"],work,env)
            require(code==0,f"strict check {fixture}: {err[:400]!r}")
        code,out,err=run([str(cli),"test",".","--strict","--result-json","-j","1"],work,env,90)
        source=selected_result(json.loads(out),"source VM",fixtures)
        require(code==0,f"source VM exit {code}: {err[:400]!r}")
        print(f"source VM: {len(source)}/{len(source)} checked SIMD entries PASS",flush=True)
        code,out,err=run([str(cli),"test",".","--strict","--wbc","--wbc-timeout-ms","5000","--result-json","-j","1"],work,env,90)
        wbc=selected_result(json.loads(out),"WBC",fixtures)
        require(code==0,f"WBC exit {code}: {err[:400]!r}")
        for name,row in source.items():
            require((row["module"],row["name"])==(wbc[name]["module"],wbc[name]["name"]),"WBC identity mismatch "+name)
            check_bytes("WBC "+name,wbc[name]["output"],row["output"])
        print(f"WBC: {len(wbc)}/{len(wbc)} exact identities/output PASS",flush=True)
        code,out,err=run([str(cli),"test",".","--strict","--native","--verbose","-j","1"],work,env,90)
        if a.expect_limited_hosted:
            wanted={name+".test.wang" for name in fixtures}
            actual={Path(name.decode()).name for name in re.findall(
                rb"^native: ([^\n]+?) unsupported: AOT [^\n]+ requires the ordinary default Win64 backend$",out,re.MULTILINE)}
            require(code==1 and actual==wanted and
                    f"native: 0 passed, 0 failed, {len(source)} unsupported, {len(source)} file(s)".encode() in out,
                    f"unexpected hosted outcome: {out[-1200:]!r} / {err[-400:]!r}")
            print(f"hosted native: 0 passed, {len(source)} explicit unsupported (NOT acceptance)",flush=True)
        else:
            require(code==0,f"native exit {code}: {out[-500:]!r} / {err[-500:]!r}")
            validate_native(out,source)
            print(f"native: {len(source)}/{len(source)} exact identities/output PASS",flush=True)
        for name,row in sorted(source.items()):
            print(f"{name}: {len(row['output'])} bytes SHA-256 {digest(row['output'])}")
    require(digest_file(cli)==a.compiler_sha256,"compiler changed during proof")


if __name__=="__main__":
    main()
