#!/usr/bin/env python3
"""Portable stale memview owner-generation and write-through proof."""
import argparse
import json
import os
from pathlib import Path
import runpy
import tempfile

ROOT=Path(__file__).resolve().parents[1]
SOURCE=ROOT/"tests/fixtures/ViewLifetimeProbe.wang"
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,check_bytes,digest_file,make_wbc_suite=(H[k] for k in
    ("require","run","check_bytes","digest_file","make_wbc_suite"))
CASES=[([mode],"no longer covers backing") for mode in ("get","set","sub","text")]
GOOD=b"view lifetime positive\n"


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    a=p.parse_args(); cli=a.compiler.resolve(strict=True)
    require(os.name=="posix","This scoped portable proof requires POSIX host")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    with tempfile.TemporaryDirectory(prefix="wang-view-lifetime-") as tmp:
        work=Path(tmp).resolve()
        source=SOURCE.read_text()
        (work/"Main.wang").write_text(source,encoding="utf-8")
        env=os.environ.copy(); env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        code,out,err=run([str(cli),"check","Main.wang"],work,env)
        require(code==0,f"strict view lifetime check: {err[:400]!r}")
        # Negative compiler contract: a parameter-derived memview may not
        # escape through a returned borrowed value; no unsafe compatibility.
        (work/"BorrowEscape.wang").write_text(
            "fn Escape(b: bytes) -> memview { return b.View(); }\nfn main() {}\n",encoding="utf-8")
        code,out,err=run([str(cli),"check","BorrowEscape.wang"],work,env)
        require(code!=0 and b"E_BORROW_ESCAPE" in err,"returned borrowed memview was not refused")
        print("strict returned-borrow rejection PASS",flush=True)
        valid=ROOT/"tests/ViewsBorrowEscape.test.wang"
        (work/"ViewsBorrowEscape.test.wang").write_bytes(valid.read_bytes())
        code,out,err=run([str(cli),"check","ViewsBorrowEscape.test.wang"],work,env)
        require(code==0,f"strict same-scope view control: {err[:400]!r}")
        (work/"Lifetime.test.wang").write_text(make_wbc_suite(source,CASES),encoding="utf-8")
        code,out,err=run([str(cli),"test","Lifetime.test.wang","--strict","--wbc","--wbc-timeout-ms","5000","--result-json","-j","1"],work,env,90)
        require(code==1,f"WBC intended failure exit mismatch: {code} / {err[:400]!r}")
        doc=json.loads(out)
        require(doc["counts"]=={"files":1,"passed":1,"failed":len(CASES),"skipped":0,"unsupported":0,"total":len(CASES)+1},
                f"WBC exact case count mismatch: {doc['counts']}")
        rows=doc["files"][0]["cases"]
        for i,row in enumerate(rows):
            require(row["name"]==f"Corpus{i:02d}","WBC case identity mismatch")
            if i==0:
                require(row["status"]=="pass","WBC positive failure")
                check_bytes("WBC positive",row["output"].encode(),GOOD)
            else:
                text=row["output"]+"\n"+json.dumps(row["diagnostics"])
                require(row["status"]=="fail" and CASES[i-1][1] in text and "unexpected continuation" not in text,
                        f"WBC {CASES[i-1][0]}: {text[:600]}")
        print(f"WBC: positive plus {len(CASES)} stale-generation refusals PASS",flush=True)
        code,out,err=run([str(cli),"build","Main.wang","--no-plugins","-o","native"],work,env,60)
        require(code==0,f"native build: {out[-400:]!r} / {err[-400:]!r}")
        pack=json.loads((work/"native/wang.pack.json").read_text())
        exe=(work/"native"/pack["retention"]["image"]["file"]).resolve(strict=True)
        require(pack["target"]=="bin-aot" and exe.parent==work/"native","not an ordinary native package")
        for label,prefix in [("source VM",[str(cli),"run","Main.wang","--"]),("native",[str(exe)])]:
            code,out,err=run(prefix,work,env)
            require(code==0 and not err,f"{label} positive exit {code}: {err[:500]!r}")
            check_bytes(label,out,GOOD)
            for args,message in CASES:
                code,out,err=run(prefix+args,work,env)
                require(code==1 and not out and message in err.decode("utf-8"),
                        f"{label} {args}: exit={code}, output={out!r}, error={err[:500]!r}")
            print(f"{label}: positive plus {len(CASES)} stale-generation refusals PASS",flush=True)
        # The migrated positive keeps a stable global-owner read and a
        # parameter local view read. It is a real independent checked case.
        for label,flags in [("source VM",[]),("WBC",["--wbc"]),("native",["--native"])]:
            code,out,err=run([str(cli),"test","ViewsBorrowEscape.test.wang","--strict","-j","1"]+flags,work,env,60)
            require(code==0,f"{label} same-scope view control: {out[-600:]!r} / {err[-400:]!r}")
            if label=="native":
                require(b"native: 1 passed, 0 failed, 0 unsupported, 1 file(s)" in out,"native case count mismatch")
            elif label=="source VM":
                require(b"1 passed, 0 skipped, 0 failed, 1 total" in out,"VM case count mismatch")
            else:
                require(b'"passed":1' in out and b'"unsupported":0' in out,"WBC case count mismatch")
            print(f"{label}: migrated same-scope borrow positive PASS",flush=True)
    require(digest_file(cli)==a.compiler_sha256,"compiler changed during proof")


if __name__=="__main__":
    main()
