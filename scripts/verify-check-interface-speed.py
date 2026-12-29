#!/usr/bin/env python3
"""Same exact compiler: imported scalar interface replay on/off, strict actual checks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import statistics
import tempfile
import time
import subprocess

ROOT=Path(__file__).resolve().parents[1]
H=runpy.run_path(str(ROOT/"scripts/verify-check-session-speed.py"))
require,digest,one_line,kill_owned,cold,apply,CHECK,QUIT=(H[k] for k in
    ("require","digest","one_line","kill_owned","cold","apply","CHECK","QUIT"))
WRAPPERS=60


def corpus(work):
    (work/"wang.toml").write_text("[package]\nname='interface-speed'\nentry='Main.wang'\n",encoding="utf-8")
    sources={"Leaf.wang":"pub fn Read(seed: int) -> int { return seed + 1; }\n"}
    main=""
    for j in range(3):
        name=f"Forward{j}"
        main+=f'import "{name}.wang" as {name};\n'
        src='import "Leaf.wang" as Leaf;\n'
        for i in range(WRAPPERS):
            src+=f"fn query{i}(seed: int) -> int {{ return Leaf.Read(seed) + {i}; }}\n"
        src+="pub fn Entry(seed: int) -> int { return query0(seed); }\n"
        sources[name+".wang"]=src
    sources["Main.wang"]=main+"fn main(){ Io.Println(Forward0.Entry(1)+Forward1.Entry(1)+Forward2.Entry(1)); }\n"
    return sources


def experiment(cli,work,base,env):
    apply(work,base); current=dict(base)
    phases=[("initial",{},True)]
    for n in range(2,10):
        phases.append(("leaf",{"Leaf.wang":base["Leaf.wang"].replace("+ 1",f"+ {n}")},True))
    phases += [("signature",{"Leaf.wang":base["Leaf.wang"].replace("seed: int","seed: int, extra: int")},False),
               ("restore",base,True)]
    rows=[];r=[];snapshots=[]
    log=work/"stderr"
    with log.open("wb") as errors:
        proc=subprocess.Popen([str(cli),"check","--ownership","--session","--json","."],cwd=work,env=env,
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=errors,bufsize=0,start_new_session=True)
        try:
            for name,patch,ok in phases:
                apply(work,patch);current.update(patch)
                t=time.perf_counter_ns();proc.stdin.write(CHECK);proc.stdin.flush();reply=one_line(proc)
                ms=(time.perf_counter_ns()-t)/1e6
                require(json.loads(reply)["ok"]==ok,name+" check outcome mismatch")
                rows.append({"phase":name,"ms":round(ms,3)});r.append(reply);snapshots.append(dict(current))
            proc.stdin.write(QUIT);proc.stdin.flush();proc.stdin.close()
            require(proc.wait(timeout=10)==1,"intentional signature rejection exit mismatch")
            require(not proc.stdout.read(),"trailing protocol output")
        finally:kill_owned(proc)
    traces=log.read_text().splitlines();log.unlink()
    require(len(traces)==len(rows),"trace count mismatch")
    for row,line in zip(rows,traces):
        row["stats"]={k:int(v) for f in line.split()[3:] if "=" in f for k,v in [f.split("=",1)] if v.isdigit()}
    for reply,snapshot in zip(r,snapshots):
        apply(work,snapshot);actual,_=cold(cli,work,env)
        require(reply==actual,"warm/cold actual response bytes differ")
    leaf=[x["ms"] for x in rows if x["phase"]=="leaf"]
    return {"leafP50Ms":round(statistics.median(leaf),3),"leafMaxMs":max(leaf),
        "coldComparisons":len(rows),"frames":rows},r


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True);p.add_argument("--compiler-sha256",required=True)
    a=p.parse_args();cli=a.compiler.resolve(strict=True)
    require(os.name=="posix" and digest(cli)==a.compiler_sha256,"exact POSIX compiler required")
    with tempfile.TemporaryDirectory(prefix="wang-check-interface-") as tmp:
        work=Path(tmp).resolve()
        env=os.environ.copy();env.update({"WANG_HOME":str(work/"home"),"WANG_SANDBOX":str(work),
            "TMPDIR":str(work),"WANG_WATCH_STATS":"1"})
        env.pop("WANG_CHECK_BODY_REPLAY",None);env.pop("WANG_CHECK_OWNERSHIP_MEMO",None)
        base=corpus(work)
        disabled,b=experiment(cli,work,base,dict(env,WANG_CHECK_BODY_REPLAY="0"))
        enabled,e=experiment(cli,work,base,env)
        require(b==e,"same-compiler on/off responses differ")
        for x,y in zip(disabled["frames"],enabled["frames"]):
            if x["phase"]=="leaf":
                require(x["stats"].get("body_replays")==0 and y["stats"].get("body_replays")==WRAPPERS*3,"expected exact downstream replay count")
                require(x["stats"].get("body_checks")==185 and y["stats"].get("body_checks")==5,"expected changed-leaf plus fixed entry body checks")
                require(x["stats"].get("ownership_checks")==1 and y["stats"].get("ownership_checks")==1,"changed graph must run ownership")
            elif x["phase"]=="signature":
                require(y["stats"].get("body_replays")==0,"signature change must not replay")
        require(digest(cli)==a.compiler_sha256,"compiler changed")
        print(json.dumps({"format":"wang-check-interface-speed/1","compiler":a.compiler_sha256,
            "fixture":{"modules":5,"functions":185,"leafFrames":8,
            "sha256":hashlib.sha256("".join(base[k] for k in sorted(base)).encode()).hexdigest()},
            "disabled":disabled,"default":enabled},separators=(",",":")))


if __name__=="__main__":main()
