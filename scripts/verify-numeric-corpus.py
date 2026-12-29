#!/usr/bin/env python3
"""Portable IEEE/scalar/FMA/reduction numeric acceptance; no full suite."""
import argparse
import json
import os
from pathlib import Path
import re
import runpy
import tempfile

ROOT=Path(__file__).resolve().parents[1]
SUPPORT=ROOT/"crates/wang-cli/tests/support/ScalarFloatOrder.wang"
RUST_GOLDEN=ROOT/"crates/wang-cli/tests/scalar_float_order.rs"
CASES=["NumbersFma32Specials.test.wang","NumbersFloat32x4Reduction.test.wang","NumbersIntegerWrap.test.wang"]
# The same bounded child execution and first-mismatch helpers as UTF-8.
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,check_bytes,digest_file,digest=(H[k] for k in ("require","run","check_bytes","digest_file","digest"))


def existing_words():
    source=RUST_GOLDEN.read_text()
    marker="let words: [u64; 28] = ["
    require(source.count(marker)==1,"numeric golden declaration changed")
    block=source.split(marker,1)[1].split("];",1)[0]
    values=re.sub(r"//[^\n]*","",block).split(",")
    words=[int(x.strip().replace("_",""),0) for x in values if x.strip()]
    require(len(words)==28 and all(0<=x<1<<64 for x in words),"invalid IEEE golden word count")
    # This signed control is from the same existing golden function.
    require(source.count('text.push_str("-128\\n");')==1,"integer golden control changed")
    return ("".join(f"{x}\n" for x in words)+"-128\n").encode()


def validate_result(result, expected, golden, label):
    count=sum(len(x) for x in expected.values())
    require(result["format"]=="wang-tests-result/1","wrong test result format")
    rows={}
    for file in result["files"]:
        name=Path(file["file"]).name
        require(name not in rows and name in expected,"unexpected fixture "+name)
        rows[name]={}
        for case in file["cases"]:
            ident=case["name"]
            require(ident not in rows[name] and ident in expected[name],"unexpected case "+name+"::"+ident)
            require(case["status"]=="pass",f"{label} {name}::{ident}: {case['status']} {case['diagnostics']}")
            if ident=="ExactScalarWords":
                check_bytes(label,case["output"].encode("utf-8"),golden)
            rows[name][ident]=(case["module"],case["status"])
        require(set(rows[name])==expected[name],"missing tests in "+name)
    require(set(rows)==set(expected),"missing file")
    require(result["counts"]=={"files":len(expected),"passed":count,"failed":0,"skipped":0,"unsupported":0,"total":count},
            f"{label}: {result['counts']}")
    return rows


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    a=p.parse_args(); cli=a.compiler.resolve(strict=True)
    require(os.name=="posix","use existing platform-native Rust tests on Windows")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    golden=existing_words()
    with tempfile.TemporaryDirectory(prefix="wang-numeric-corpus-") as tmp:
        work=Path(tmp).resolve()
        scalar=SUPPORT.read_text()
        marker="fn main() {"
        require(scalar.count(marker)==1,"scalar corpus entry changed")
        (work/"ScalarFloatOrder.test.wang").write_text(scalar.replace(marker,"@Test\nfn ExactScalarWords() {"),encoding="utf-8")
        expected={"ScalarFloatOrder.test.wang":{"ExactScalarWords"}}
        for name in CASES:
            source=(ROOT/"tests"/name).read_bytes()
            (work/name).write_bytes(source)
            names=re.findall(r"@Test\s+fn\s+([A-Za-z0-9_]+)\s*\(",source.decode("utf-8"))
            require(names and len(names)==len(set(names)),"unexpected source cases: "+name)
            expected[name]=set(names)
        count=sum(len(v) for v in expected.values())
        env=os.environ.copy(); env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        env.pop("WANG_GIT_TRANSPORT",None)
        for name in expected:
            status,out,err=run([str(cli),"check",name],work,env)
            require(status==0,f"strict check {name}: {err[:400]!r}")
        backend_rows={}
        for label, flags in [("source VM",[]),("WBC",["--wbc","--wbc-timeout-ms","5000"])]:
            code,out,err=run([str(cli),"test",".","--strict","--result-json","-j","1"]+flags,work,env,90)
            result=json.loads(out)
            backend_rows[label]=validate_result(result,expected,golden,label)
            require(code==0,f"{label} exit {code}: {err[:400]!r}")
            print(f"{label}: {count}/{count} exact grouped numeric tests PASS",flush=True)
        require(backend_rows["source VM"]==backend_rows["WBC"],"VM/WBC test identities differ")
        code,out,err=run([str(cli),"test",".","--strict","--native","--verbose","-j","1"],work,env,90)
        require(code==0,f"native exit {code}: {out[-600:]!r} / {err[-600:]!r}")
        if golden not in out:
            blocks=re.findall(rb"(?:^-?[0-9]+\n){29}",out,re.MULTILINE)
            if len(blocks)==1: check_bytes("native",blocks[0],golden)
            raise RuntimeError("native exact IEEE word block missing or incomplete")
        seen=re.findall(rb"^test ([A-Za-z0-9_]+) \.\.\. ok$",out,re.MULTILINE)
        require(len(seen)==count and set(x.decode() for x in seen)==set().union(*expected.values()),f"native exact case mismatch: {seen}")
        require(f"native: {count} passed, 0 failed, 0 unsupported, {len(expected)} file(s)".encode() in out,"native summary mismatch")
        print(f"native: {count}/{count} exact grouped numeric tests PASS",flush=True)
    require(digest_file(cli)==a.compiler_sha256,"compiler changed during proof")
    print(f"IEEE words={len(golden.splitlines())}, SHA-256 {digest(golden)}; exact scalar source {digest(SUPPORT.read_bytes())}")


if __name__=="__main__":
    main()
