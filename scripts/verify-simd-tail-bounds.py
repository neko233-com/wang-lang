#!/usr/bin/env python3
"""Exact positive/negative portable SIMD prefix boundary proof."""
import argparse
import json
import os
from pathlib import Path
import runpy
import tempfile

ROOT=Path(__file__).resolve().parents[1]
SOURCE=ROOT/"tests/fixtures/SimdTailBoundsProbe.wang"
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,check_bytes,digest_file,make_wbc_suite=(H[k] for k in
    ("require","run","check_bytes","digest_file","make_wbc_suite"))
MODES=[("negative-offset","LoadInt32Tail"),("zero-past-end","LoadInt32Tail"),
       ("negative-count","LoadFloat32Tail"),("count-five","LoadFloat32Tail"),
       ("short-int-store","StoreInt32Tail"),("short-float-store","StoreFloat32Tail"),
       ("high-offset","LoadInt32Tail")]
CASES=[([mode],"Simd."+op+": byte range out of bounds") for mode,op in MODES]
GOOD=b"tail bounds positive\n"


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    a=p.parse_args(); cli=a.compiler.resolve(strict=True)
    require(os.name=="posix","This small portable hosted proof requires POSIX")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    with tempfile.TemporaryDirectory(prefix="wang-simd-bounds-") as tmp:
        work=Path(tmp).resolve()
        source=SOURCE.read_text()
        (work/"Main.wang").write_text(source,encoding="utf-8")
        env=os.environ.copy(); env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        code,out,err=run([str(cli),"check","Main.wang"],work,env)
        require(code==0,f"strict check: {err[:400]!r}")
        (work/"Bounds.test.wang").write_text(make_wbc_suite(source,CASES),encoding="utf-8")
        code,out,err=run([str(cli),"test","Bounds.test.wang","--strict","--wbc","--wbc-timeout-ms","5000","--result-json","-j","1"],work,env,90)
        require(code==1,f"WBC intended failure exit mismatch: {code} / {err[:400]!r}")
        doc=json.loads(out)
        require(doc["counts"]=={"files":1,"passed":1,"failed":len(CASES),"skipped":0,"unsupported":0,"total":len(CASES)+1},
                f"WBC exact gate counts mismatch: {doc['counts']}")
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
        print(f"WBC: positive plus {len(CASES)} exact intended bounds refusals PASS",flush=True)
        code,out,err=run([str(cli),"build","Main.wang","--no-plugins","-o","native"],work,env,60)
        require(code==0,f"native build: {out[-400:]!r} / {err[-400:]!r}")
        pack=json.loads((work/"native/wang.pack.json").read_text())
        exe=(work/"native"/pack["retention"]["image"]["file"]).resolve(strict=True)
        require(pack["target"]=="bin-aot" and exe.parent==work/"native","not an ordinary native package")
        for label,prefix in [("source VM",[str(cli),"run","Main.wang","--"]),("native",[str(exe)])]:
            code,out,err=run(prefix,work,env)
            require(code==0 and not err,f"{label} positive exit {code}: {err[:500]!r}")
            check_bytes(label,out,GOOD)
            for arguments,message in CASES:
                code,out,err=run(prefix+arguments,work,env)
                require(code==1 and not out and message in err.decode("utf-8"),
                        f"{label} {arguments}: exit={code}, out={out!r}, err={err[:500]!r}")
            print(f"{label}: positive plus {len(CASES)} exact intended bounds refusals PASS",flush=True)
    require(digest_file(cli)==a.compiler_sha256,"compiler changed during proof")


if __name__=="__main__":
    main()
