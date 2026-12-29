#!/usr/bin/env python3
"""Measure exact VM, WBC or native TestFile worker-local syntax reuse with real shared imports."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import statistics
import tempfile
import time

ROOT=Path(__file__).resolve().parents[1]
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,digest_file=(H[k] for k in ("require","run","digest_file"))
FILES=8
LEAFS=3
FUNCS=240

def fixture(root):
    sources={}
    for j in range(LEAFS):
        source=f"pub fn Entry(seed:int)->int {{ return work000(seed); }}\n"
        for i in range(FUNCS):
            v=i%31+1
            source+=f"fn work{i:03}(seed:int)->int {{ const a=seed+{v}; const b=a*2; const c=b-a; const d=c+{j}; return d-{v}; }}\n"
        sources[f"Leaf{j}.wang"]=source
    sources["Shared.wang"]="".join(f'import "Leaf{j}.wang" as Leaf{j};\n' for j in range(LEAFS))+"pub fn Read(seed:int)->int { return Leaf0.Entry(seed)+Leaf1.Entry(seed)+Leaf2.Entry(seed); }\n"
    for n in range(1,FILES+1):
        sources[f"Case{n}.test.wang"]=f'import "Shared.wang" as Shared;\n@Test fn TestSyntax{n}() {{ AssertEq(Shared.Read({n}),{3*n+3}); Io.Println("syntax case {n}"); }}\n'
    for name,content in sources.items():(root/name).write_text(content)
    return hashlib.sha256("".join(sources[k] for k in sorted(sources)).encode()).hexdigest(),sum(len(v.encode()) for v in sources.values())

def experiment(cli,root,env,jobs,backend):
    args=[str(cli),"test",".","--strict","-j",str(jobs)]
    if backend=="native":args+=["--native","--verbose"]
    elif backend=="vm":args+=["--verbose"]
    elif backend=="vm-json":args+=["--result-json"]
    elif backend=="wbc":args+=["--wbc","--result-json","--wbc-timeout-ms","15000"]
    start=time.perf_counter_ns()
    code,out,err=run(args,root,env,90)
    wall=(time.perf_counter_ns()-start)/1e6
    require(code==0,f"actual {backend} suite failed {out[-1000:]!r}/{err[-1000:]!r}")
    if backend in ("vm-json","wbc"):
        doc=json.loads(out)
        require(doc["format"]=="wang-tests-result/1" and doc["ok"] and doc["counts"]["passed"]==FILES
            and doc["counts"]["failed"]==0 and doc["counts"]["unsupported"]==0,"wrong structured test summary")
        require(len(doc["files"])==FILES,"wrong result file count")
        for n,file in enumerate(doc["files"],1):
            cases=file["cases"];require(len(cases)==1,"one exact case per file")
            case=cases[0];require(case["name"]==f"TestSyntax{n}" and case["status"]=="pass"
                and case["output"]==f"syntax case {n}\n","wrong structured case identity/output")
            # Timing is explicitly non-semantic; preserve every other field.
            require(isinstance(case.pop("elapsed_ms"),int),"missing timing field")
        comparable=json.dumps(doc,sort_keys=True,separators=(",",":")).encode()
    else:
        pattern=rb"^test (TestSyntax[1-8]) \.\.\. ok$" if backend=="native" else rb"^test [^\n]*::(TestSyntax[1-8]) \.\.\. ok \(\d+ ms\)$"
        ids=re.findall(pattern,out,re.M)
        require(sorted(ids)==[f"TestSyntax{n}".encode() for n in range(1,FILES+1)],f"wrong case IDs {out!r}")
        require(re.findall(rb"^syntax case [1-8]$",out,re.M)==[f"syntax case {n}".encode() for n in range(1,FILES+1)],f"wrong case outputs {out!r}")
        if backend=="native":
            require(b"native: 8 passed, 0 failed, 0 unsupported, 8 file(s)" in out,"wrong native summary")
            comparable=out
        else:
            require(b"result: 8 passed, 0 skipped, 0 failed, 8 total" in out,"wrong VM summary")
            comparable=re.sub(rb"(^test [^\n]* \.\.\. ok) \(\d+ ms\)$",rb"\1",out,flags=re.M)
    trace=err.decode("utf-8",errors="replace")
    rows=[dict((k,int(v)) for k,v in re.findall(r"([a-z-]+)=(\d+)",line)) for line in trace.splitlines() if line.startswith("[timing] test-syntax ")]
    stages=[int(v) for v in re.findall(r"^\[timing\] native-test-frontend-us=(\d+)$",trace,re.M)]
    result={"wallMs":round(wall,3),"frontendUs":stages,"syntax":rows}
    if rows:
        require(len(rows)==FILES and all(row["checked"]==1 for row in rows),"each graph must check")
        result.update({"totalHits":sum(row["hits"] for row in rows),"totalMisses":sum(row["misses"] for row in rows),
            "loaderUs":sum(row["loader-us"] for row in rows),"checkUs":sum(row["check-us"] for row in rows),
            "frontendMedianUs":statistics.median(stages or [row["loader-us"]+row["check-us"] for row in rows])})
    return result,comparable

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    p.add_argument("--compare",action="store_true")
    p.add_argument("--reverse",action="store_true")
    p.add_argument("--jobs",type=int,choices=(1,2),default=1)
    p.add_argument("--backend",choices=("native","vm","vm-json","wbc"),default="native")
    a=p.parse_args();cli=a.compiler.resolve(strict=True)
    require(digest_file(cli)==a.compiler_sha256,"compiler mismatch")
    require(a.backend!="vm-json" or a.jobs==1,"VM JSON remains sequential")
    with tempfile.TemporaryDirectory(prefix="wang-test-syntax-") as tmp:
        root=Path(tmp).resolve()
        digest,size=fixture(root)
        env=dict(os.environ,WANG_HOME=str(root/"home"),WANG_SANDBOX=str(root),TMPDIR=str(root),WANG_AOT_TIMING="1")
        env.pop("WANG_TEST_SYNTAX_REUSE",None)
        result={"format":"wang-test-syntax-speed/1","compiler":a.compiler_sha256,"fixture":{"files":FILES,"sharedModules":LEAFS+1,"sourceBytes":size,"sha256":digest,"jobs":a.jobs,"backend":a.backend}}
        modes=(["default","disabled"] if a.reverse else ["disabled","default"]) if a.compare else ["baseline"]
        outputs=[]
        for mode in modes:
            selected=dict(env)
            if mode=="disabled":selected["WANG_TEST_SYNTAX_REUSE"]="0"
            result[mode],out=experiment(cli,root,selected,a.jobs,a.backend);outputs.append(out)
        if a.compare:
            require(outputs[0]==outputs[1],"same compiler actual test outputs differ")
            cold=result["disabled"];warm=result["default"]
            require(cold["totalHits"]==0 and cold["totalMisses"]==FILES*(LEAFS+2),"disabled must freshly parse every module")
            require(warm["totalHits"]==(FILES-a.jobs)*(LEAFS+1) and warm["totalMisses"]==FILES+a.jobs*(LEAFS+1),"expected exact shared module syntax hits per worker")
        require(digest_file(cli)==a.compiler_sha256,"compiler changed")
    print(json.dumps(result,separators=(",",":")))

if __name__=="__main__":main()
