#!/usr/bin/env python3
"""Small deterministic check-session A/B with real body/interface edits, not full regression."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import selectors
import signal
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
CHECK = b'{"format":"wang-check-session/1","op":"check"}\n'
QUIT = b'{"format":"wang-check-session/1","op":"quit"}\n'
WARM = 12
FUNCTIONS = 60


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def require(condition, text):
    if not condition:
        raise RuntimeError(text)


def corpus(work):
    (work/"wang.toml").write_text("[package]\nname='check-speed'\nentry='Main.wang'\n", encoding="utf-8")
    main = "".join(f'import "Leaf{i}.wang" as Leaf{i};\n' for i in range(4))
    main += "fn main() {\n" + "".join(f"    const value{i}: int32 = Leaf{i}.Value0(1);\n    Io.Println(value{i});\n" for i in range(4))+"}\n"
    leaves={}
    for j in range(4):
        source="class Counter { value: int32; }\n"
        for i in range(FUNCTIONS):
            source += f"pub fn Value{i}(n: int32) -> int32 {{\n    const own = new Counter {{ value: n }};\n"
            source += "".join(f"    own.value += {k};\n" for k in range(1,9))
            source += "    return own.value;\n}\n"
        leaves[f"Leaf{j}.wang"]=source
    return {"Main.wang":main,**leaves}


def apply(work, sources):
    for name, source in sources.items():
        p=work/name
        if source is None:
            if p.exists(): p.unlink()
        else:
            p.write_text(source,encoding="utf-8")


def one_line(proc, timeout=20):
    until=time.monotonic()+timeout
    out=bytearray()
    with selectors.DefaultSelector() as select:
        select.register(proc.stdout, selectors.EVENT_READ)
        while not out.endswith(b"\n"):
            left=until-time.monotonic()
            require(left>0 and select.select(left), "session response timed out")
            part=os.read(proc.stdout.fileno(),4096)
            require(part,"session ended before response")
            out.extend(part)
            require(len(out)<=1<<20,"oversized session response")
    return bytes(out)


def kill_owned(proc):
    if proc.poll() is None:
        try: os.killpg(proc.pid,signal.SIGKILL)
        except ProcessLookupError: pass
    proc.wait(timeout=10)


def cold(cli,work,env):
    start=time.perf_counter_ns()
    p=subprocess.run([str(cli),"check","--ownership","--json","."],cwd=work,env=env,
        capture_output=True,timeout=20,check=False)
    ms=(time.perf_counter_ns()-start)/1e6
    d=json.loads(p.stdout)
    require(p.returncode==(0 if d["ok"] else 1),f"cold exit mismatch {p.stderr[:400]!r}")
    require(not p.stderr,"unexpected cold stderr")
    return p.stdout,ms


def experiment(cli,work,env,origin):
    apply(work,origin)
    # Exact strict success before any session optimization or timing claim.
    expected,cold_ms=cold(cli,work,env)
    require(json.loads(expected)["ok"],f"strict fixture refused: {expected[:1000]!r}")
    phases=[("initial",{},True)]
    phases += [("warm",{},True)]*WARM
    leaf=origin["Leaf0.wang"]
    require(leaf.count("own.value += 1;")==FUNCTIONS,"unexpected marker count")
    edited=leaf.replace("own.value += 1;","own.value += 9;",1)
    sig=edited.replace("Value0(n: int32)","Value0(n: int32, other: int32)",1)
    entry=origin["Main.wang"].replace("Leaf0.Value0(1)","Leaf0.Value0(1, 2)",1)
    phases += [("leaf_body",{"Leaf0.wang":edited},True),("leaf_warm",{},True),
        ("signature_reject",{"Leaf0.wang":sig},False),("signature_repair",{"Main.wang":entry},True),
        ("signature_warm",{},True),("delete",{"Leaf1.wang":None},False),
        ("restore",origin,True),("restore_warm",{},True)]
    rows=[]; replies=[]; snapshots=[]
    log=work/"session.stderr"
    with log.open("wb") as errors:
        proc=subprocess.Popen([str(cli),"check","--ownership","--session","--json","."],cwd=work,env=env,
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=errors,start_new_session=True,bufsize=0)
        try:
            current=dict(origin)
            for label,change,ok in phases:
                apply(work,change); current.update(change)
                start=time.perf_counter_ns()
                proc.stdin.write(CHECK);proc.stdin.flush()
                reply=one_line(proc)
                ms=(time.perf_counter_ns()-start)/1e6
                require(json.loads(reply)["ok"]==ok,f"{label}: {reply[:1000]!r}")
                rows.append({"phase":label,"ms":round(ms,3)});replies.append(reply);snapshots.append(dict(current))
            proc.stdin.write(QUIT);proc.stdin.flush();proc.stdin.close()
            require(proc.wait(timeout=10)==1,"expected session error exit after deliberate rejection")
            require(not proc.stdout.read(),"unexpected trailing protocol output")
        finally:
            kill_owned(proc)
    trace=log.read_text()
    log.unlink()
    traces=[line for line in trace.splitlines() if line.startswith("[wang] check-session n=")]
    require(len(traces)==len(rows),f"trace count mismatch {len(traces)} / {len(rows)}")
    for row,line in zip(rows,traces):
        row["stats"]={k:int(v) for field in line.split()[3:] if "=" in field
                      for k,v in [field.split("=",1)] if v.isdigit()}
    # Fresh cold recheck of every distinct input (exclude repeated warm samples).
    verified=0
    for row,reply,snapshot in zip(rows,replies,snapshots):
        if row["phase"] in {"warm","leaf_warm","signature_warm","restore_warm"}:continue
        apply(work,snapshot)
        actual,_=cold(cli,work,env)
        require(actual==reply,f"{row['phase']}: cold/session response diverges")
        verified+=1
    apply(work,origin)
    warm=[x["ms"] for x in rows if x["phase"]=="warm"]
    return {"compiler":digest(cli),"initialColdMs":round(cold_ms,3),
        "warmP50Ms":round(statistics.median(warm),3),"warmMaxMs":max(warm),"coldComparisons":verified,
        "frames":rows},replies


def historical_negative(cli, work, env):
    # The historical Windows baseline used this planner. Its current strict
    # ownership diagnostics must remain real; do NOT disable ownership merely
    # to produce a positive measurement. Copy exact tracked relevant inputs.
    historical = work / "historical"
    historical.mkdir(exist_ok=True)
    (historical / "src").mkdir(exist_ok=True)
    source_root = ROOT / "tools/test-plan"
    files = ["wang.toml","src/Main.wang","src/Inventory.wang","src/Cli.wang",
             "src/Windows.wang","src/WindowsManifest.wang"]
    hashes = {}
    for name in files:
        data=(source_root/name).read_bytes()
        (historical/name).write_bytes(data)
        hashes[name]=hashlib.sha256(data).hexdigest()
    expected,_=cold(cli,historical,env)
    info=json.loads(expected)
    require(not info["ok"] and any(x["code"]=="E_BORROW_WRITE" for x in info["diagnostics"]),
            "historical strict ownership negative changed; audit before benchmarking")
    log=historical/"stderr"
    replies=[]
    with log.open("wb") as errors:
        proc=subprocess.Popen([str(cli),"check","--ownership","--session","--json","."],cwd=historical,env=env,
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=errors,start_new_session=True,bufsize=0)
        try:
            for _ in range(2):
                proc.stdin.write(CHECK);proc.stdin.flush()
                reply=one_line(proc)
                require(reply==expected,"historical strict session/cold mismatch");replies.append(reply)
            proc.stdin.write(QUIT);proc.stdin.flush();proc.stdin.close()
            require(proc.wait(timeout=10)==1,"historical negative exit mismatch")
            require(not proc.stdout.read(),"unexpected historical trailing bytes")
        finally:
            kill_owned(proc)
    traces=log.read_text().splitlines();log.unlink()
    require(len(traces)==2,"historical trace count mismatch")
    return {"sourceSha256":hashes, "diagnosticCodes":[x["code"] for x in info["diagnostics"]],
            "coldSessionExact":2, "traces":traces}, replies


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--baseline",type=Path,required=True)
    p.add_argument("--baseline-sha256",required=True)
    p.add_argument("--candidate",type=Path)
    p.add_argument("--candidate-sha256")
    p.add_argument("--memo-control", action="store_true", help="same exact compiler with only successful ownership memo disabled versus default")
    a=p.parse_args()
    require(os.name=="posix","portable POSIX supervisor only")
    base=a.baseline.resolve(strict=True)
    require(digest(base)==a.baseline_sha256,"baseline hash mismatch")
    require((a.candidate is None)==(a.candidate_sha256 is None),"candidate requires exact hash")
    require(not a.memo_control or a.candidate is None,"choose explicit candidate or same-compiler memo control")
    with tempfile.TemporaryDirectory(prefix="wang-check-speed-") as tmp:
        work=Path(tmp).resolve()
        env=os.environ.copy();env.update({"WANG_HOME":str(work/"home"),"WANG_WATCH_STATS":"1",
            "WANG_SANDBOX":str(work),"TMPDIR":str(work)})
        env.pop("WANG_CHECK_OWNERSHIP_MEMO",None);env.pop("WANG_CHECK_BODY_REPLAY",None)
        origin=corpus(work)
        baseline_env=env if not a.memo_control else dict(env,WANG_CHECK_OWNERSHIP_MEMO="0")
        baseline,replies=experiment(base,work,baseline_env,origin)
        historical, historical_replies=historical_negative(base,work,baseline_env)
        results={"format":"wang-check-speed/1","fixture":{"modules":5,"functions":4*FUNCTIONS+1,
            "warmFrames":WARM,"sourceSha256":hashlib.sha256("".join(origin[k] for k in sorted(origin)).encode()).hexdigest()},"baseline":baseline, "historicalBaseline":historical}
        if a.candidate or a.memo_control:
            candidate=base if a.memo_control else a.candidate.resolve(strict=True)
            candidate_hash=a.baseline_sha256 if a.memo_control else a.candidate_sha256
            require(digest(candidate)==candidate_hash,"candidate hash mismatch")
            measured,actual=experiment(candidate,work,env,origin)
            require(actual==replies,"baseline/candidate exact frame bytes diverged")
            results["candidate"]=measured
            history, actual_history=historical_negative(candidate,work,env)
            require(actual_history==historical_replies,"historical baseline/candidate strict diagnostics differ")
            results["historicalCandidate"]=history
            if a.memo_control:
                disabled=[x["stats"] for x in baseline["frames"] if x["phase"]=="warm"]
                enabled=[x["stats"] for x in measured["frames"] if x["phase"]=="warm"]
                require(all(x.get("ownership_hits")==0 and x.get("ownership_checks")==1 for x in disabled),"disabled memo must perform ownership checks")
                require(all(x.get("ownership_hits")==1 and x.get("ownership_checks")==0 for x in enabled),"default memo must avoid repeated ownership checks")
                results["control"]="same-compiler WANG_CHECK_OWNERSHIP_MEMO=0 vs default; all strict checks remain"
            require(digest(candidate)==candidate_hash,"candidate changed")
        require(digest(base)==a.baseline_sha256,"baseline changed")
        print(json.dumps(results,separators=(",",":")))


if __name__=="__main__":
    main()
