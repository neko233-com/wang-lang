"""Wang 1.1.1 native POSIX qualification, separate from package custody.

Run only on the actual matching Linux guest or Mac ARM64 host. A trusted
maintainer must provide the exact detached custody key and a reviewed
source-bound fixture plan, plus the exact raw target archive. This script
proves local process/ISA, not Kiri or external runner authority by itself.
No install, downloads, publication, source checkout mutation or compiler build.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import selectors
import signal
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import time

VERSION="1.1.1"
TARGETS={"x86_64-unknown-linux-musl":("Linux",{"x86_64"},"x86_64-linux",62),
         "aarch64-unknown-linux-musl":("Linux",{"aarch64","arm64"},"aarch64-linux",183),
         "aarch64-apple-darwin":("Darwin",{"arm64","aarch64"},"aarch64-macos",0x0100000c)}
HELLO=b'fn main() {\n    const name = "wang";\n    var total: int = 0;\n    for i in 0..5 {\n        total += i;\n    }\n    Io.Println("hello {name}, total = {total}");\n}\n'
HELLO_SHA="384fd6158de36c5d5925977558d9318a8a957fd48c729d20cbbb3dc396e24b06"
MAX_JSON=8*1024**2
MAX_FILE=512*1024**2
MAX_OUTPUT=64*1024
CHUNK=1024**2

def need(value,message):
    if not value:raise ValueError(message)

def exact(v,n=64):
    return isinstance(v,str) and re.fullmatch("[0-9a-f]{"+str(n)+"}",v) is not None

def canonical(v):
    return (json.dumps(v,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode("ascii")

def sha(raw):return hashlib.sha256(raw).hexdigest()

def key(v):return sha(canonical(v))

def unique(rows):
    out={}
    for k,v in rows:
        need(k not in out,"duplicate JSON key");out[k]=v
    return out

def reject_constant(v):raise ValueError("nonfinite JSON constant")
def finite_float(v):
    out=float(v);need(math.isfinite(out),"nonfinite JSON number");return out

def parse_json(raw):
    return json.loads(raw.decode("utf-8",errors="strict"),object_pairs_hook=unique,
                      parse_constant=reject_constant,parse_float=finite_float)

def regular(path,cap):
    st=path.lstat()
    need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=cap,"ordinary bounded input required")
    return st

def open_regular(path,cap):
    before=regular(path,cap)
    f=os.fdopen(os.open(path,os.O_RDONLY|getattr(os,"O_NOFOLLOW",0)),"rb")
    try:
        st=os.fstat(f.fileno())
        need(stat.S_ISREG(st.st_mode) and os.path.samestat(before,st) and st.st_size==before.st_size,
             "input identity changed")
        return f,st
    except BaseException:f.close();raise

def read_small(path,cap):
    f,st=open_regular(path,cap)
    with f:
        raw=f.read(cap+1);need(len(raw)==st.st_size,"input extent changed")
        return raw

def digest_held(f,st):
    f.seek(0);h=hashlib.sha256();n=0
    for b in iter(lambda:f.read(CHUNK),b""):
        n+=len(b);need(n<=st.st_size,"input grew");h.update(b)
    after=os.fstat(f.fileno())
    need(n==st.st_size==after.st_size and os.path.samestat(st,after),"input changed extent/identity")
    return {"bytes":n,"sha256":h.hexdigest()}

def info(v):
    return isinstance(v,dict) and set(v)=={"bytes","sha256"} and type(v["bytes"]) is int and 0<v["bytes"]<=MAX_FILE and exact(v["sha256"])

def validate_custody(c,expected,target):
    need(exact(expected) and target in TARGETS and isinstance(c,dict) and c.get("custody_key")==expected,
         "externally trusted custody key required")
    need(key({k:v for k,v in c.items() if k!="custody_key"})==expected
         and c.get("format")=="wang-111-detached-target-custody/1"
         and c.get("scope")=="package_custody_only"
         and c.get("qualification")=="separate_actual_receipt_required",
         "detached custody key/scope mismatch")
    a=c["authority"];h=c["handoff"];r=h["package_receipt"]
    need(a["target"]==h["target"]==r["target"]==target and exact(a["source_commit"],40)
         and exact(a["source_tree"],40) and exact(c["source_proof_key"])
         and type(a["run_id"]) is int and 0<a["run_id"]<10**16
         and type(a["run_attempt"]) is int and 1<=a["run_attempt"]<=100
         and key(h)==c["handoff_key"],"custody target/source/handoff mismatch")
    need(h["format"]=="wang-desktop-package-target-handoff/1" and h["package_state"]=="package_custody_verified"
         and h["functional_validation"]==h["installed_validation"]=="separate_receipt_required"
         and r["format"]=="wang-desktop-package/1" and r["version"]==h["version"]==VERSION
         and r["cwang"]=="0" and r["build_exit"]==r["package_exit"]==0
         and r["functional_validation"]==r["installed_validation"]=="not_run_in_packaging"
         and h["freeze_sha256"]==r["freeze_sha256"] and exact(r["freeze_sha256"]),
         "nonqualifying custody")
    for field in ("source_commit","source_tree","run_attempt"):
        need(a[field]==h[field]==r[field],"custody source/attempt mismatch")
    need(str(a["run_id"])==h["run_id"]==r["run_id"],"custody run mismatch")
    name="wang-"+VERSION+"-"+target+".tar.gz"
    archive=r["archive"];payload=r["payload"]
    need(set(archive)=={"name","bytes","sha256"} and archive["name"]==name
         and info(h["assets"][name]) and h["assets"][name]=={k:archive[k] for k in ("bytes","sha256")},
         "archive custody mismatch")
    allowed={"wang","libwang_host.so"} if target.endswith("-musl") else {"wang","libwang_host.dylib"}
    need(isinstance(payload,dict) and "wang" in payload and set(payload)<=allowed
         and (target.endswith("-musl") or set(payload)==allowed)
         and all(info(x) for x in payload.values()),"payload custody mismatch")
    return a,archive,payload

def validate_plan(raw,expected,c,target):
    need(exact(expected) and sha(raw)==expected,"externally reviewed fixture plan SHA required")
    p=parse_json(raw);a=c["authority"]
    need(isinstance(p,dict) and set(p)=={"format","version","source_commit","source_tree","target","custody_key","qualifier_sha256","toolchain","cases","native_test_boundary"}
         and p["format"]=="wang-111-posix-qualification-plan/1" and p["version"]==VERSION
         and p["source_commit"]==a["source_commit"] and p["source_tree"]==a["source_tree"]
         and p["target"]==target and p["custody_key"]==c["custody_key"] and exact(p["qualifier_sha256"]),
         "qualification plan source/target/custody mismatch")
    need(p["toolchain"] in ("in-tree-elf-experimental","in-tree-macho-experimental"),"reviewed stock target toolchain required")
    need(p["toolchain"]==("in-tree-elf-experimental" if target.endswith("-musl") else "in-tree-macho-experimental"),
         "plan stock toolchain/target mismatch")
    cases=p["cases"];need(isinstance(cases,list) and 0<len(cases)<=6,"nonempty reviewed affected fixture plan required")
    names=set();ids=set()
    for row in cases:
        need(isinstance(row,dict) and set(row)=={"id","name","git","sha256","bytes","modes","tests"}
             and isinstance(row["id"],str) and re.fullmatch("[A-Za-z0-9_-]{1,64}",row["id"])
             and isinstance(row["name"],str) and re.fullmatch("[A-Za-z0-9_-]{1,96}\\.test\\.wang",row["name"])
             and row["id"] not in ids and row["name"] not in names
             and exact(row["git"],40) and exact(row["sha256"]) and type(row["bytes"]) is int and 0<row["bytes"]<=64*1024
             and type(row["tests"]) is int and 0<row["tests"]<=32,"invalid reviewed fixture row")
        modes=row["modes"]
        need(isinstance(modes,list) and 0<len(modes)<=3 and modes==[m for m in ("source","wbc","native") if m in modes],
             "fixture modes not exact ordered subset")
        ids.add(row["id"]);names.add(row["name"])
    nested=any("native" in row["modes"] for row in cases)
    need(p["native_test_boundary"]==("disposable_orchestrator_required" if nested else "not_selected"),"native test boundary declaration mismatch")
    return p

def permit_native(plan,disposable):
    nested=plan["native_test_boundary"]=="disposable_orchestrator_required"
    need(disposable is nested,"nested native test requires a trusted disposable orchestration boundary acknowledgement")
    return "separate_actual_disposable_orchestrator_receipt_required" if nested else "not_selected"

def fixture_bytes(path,row):
    raw=read_small(path,64*1024)
    oid=hashlib.sha1(("blob "+str(len(raw))+"\0").encode("ascii")+raw).hexdigest()
    need(len(raw)==row["bytes"] and sha(raw)==row["sha256"] and oid==row["git"],"fixture bytes differ from reviewed source")
    return raw

def machine(path,target):
    raw=read_small_prefix(path,64)
    expected=TARGETS[target][3]
    if target.endswith("-musl"):
        need(len(raw)>=64 and raw[:7]==b"\x7fELF\x02\x01\x01","ELF64 LE executable required")
        typ,actual=struct.unpack_from("<HH",raw,16)
        entry=struct.unpack_from("<Q",raw,24)[0]
        need(typ in (2,3) and actual==expected and entry>0,"ELF machine/entry mismatch")
        return {"format":"ELF64-LE","machine":actual,"file_type":typ}
    need(len(raw)>=32,"Mach-O header extent")
    magic,actual,sub,kind=struct.unpack_from("<4I",raw)
    need(magic==0xfeedfacf and actual==expected and kind==2,"Mach-O ARM64 executable mismatch")
    return {"format":"Mach-O-64","machine":actual,"file_type":kind}

def read_small_prefix(path,n):
    regular(path,MAX_FILE)
    with path.open("rb") as f:return f.read(n)

def extract_target(archive,expected,payload,out):
    f,st=open_regular(archive,MAX_FILE)
    want={k:expected[k] for k in ("bytes","sha256")}
    with f:
        need(digest_held(f,st)==want,"raw target archive identity mismatch")
        f.seek(0);out.mkdir();seen=set()
        # Authenticated archive from separately verified package custody.
        # No extractall, paths, symlinks, special files or sparse payload.
        with tarfile.open(fileobj=f,mode="r:gz") as t:
            for row in t:
                name=row.name
                need(name in payload and name not in seen and row.isfile() and not row.issparse()
                     and row.size==payload[name]["bytes"],"target payload inventory mismatch")
                seen.add(name);h=hashlib.sha256();n=0
                with t.extractfile(row) as src,(out/name).open("xb") as dst:
                    for b in iter(lambda:src.read(CHUNK),b""):
                        n+=len(b);need(n<=row.size,"target payload extent");h.update(b);dst.write(b)
                need(n==row.size and h.hexdigest()==payload[name]["sha256"],"target payload digest mismatch")
        need(seen==set(payload) and digest_held(f,st)==want,"target payload/archive changed")
        need(os.path.samestat(st,regular(archive,MAX_FILE)),"target archive pathname replaced")
    (out/"wang").chmod(0o500)

def actual_host(target):
    system,names,_,_=TARGETS[target]
    need(platform.system()==system and platform.machine().lower() in names,"not actual matching native host")
    return {"os":platform.system(),"machine":platform.machine(),"scope":"native process host only; separate runner/Kiri identity required"}

def env_owned(root):
    home=root/"home";tmp=root/"tmp";cache=root/"cache"
    for x in (home,tmp,cache):x.mkdir()
    return {"CWANG":"0","PATH":"","HOME":str(home),"USERPROFILE":str(home),
            "TMPDIR":str(tmp),"TEMP":str(tmp),"TMP":str(tmp),
            "XDG_CACHE_HOME":str(cache),"WANG_CACHE_DIR":str(cache),"LANG":"C","LC_ALL":"C"}

def retire_group(child, observed, signal_group=os.killpg):
    # The caller just observed the exact nonreaped child. If group signaling
    # is denied, never infer absence. An already-exited exact leader may
    # still be reaped without another signal; live child retirement is not
    # established and belongs to the disposable external orchestrator.
    group="not_proven";leader_reaped=False;error=""
    try:
        try:
            signal_group(child.pid,signal.SIGKILL);group="sigkill_sent_before_leader_reap"
        except ProcessLookupError:
            group="group_absent_before_leader_reap"
        except OSError as exc:
            error=type(exc).__name__+": "+str(exc)[:200]
            if observed is not None:
                child.wait(timeout=5);leader_reaped=True
            return group,leader_reaped,error
        child.wait(timeout=5);leader_reaped=True
    except (ChildProcessError,OSError,RuntimeError,ValueError,subprocess.TimeoutExpired) as exc:
        error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
    return group,leader_reaped,error

def observe(proc):
    # No poll()/wait() or other reaper until its owned group is retired.
    info=os.waitid(os.P_PID,proc.pid,os.WEXITED|os.WNOHANG|os.WNOWAIT)
    need(info is None or info.si_pid==proc.pid,"unexpected child identity")
    return info

class MacGroupAnchor:
    """Live trusted session-local group leader, never arbitrary PID signaling."""
    def __init__(self):
        path="/bin/cat";m=os.lstat(path)
        need(stat.S_ISREG(m.st_mode) and m.st_uid==0 and not m.st_mode&0o022
             and m.st_mode&0o111 and os.path.realpath(path)==path,
             "trusted standard Mac process anchor unavailable")
        self.proc=subprocess.Popen([path],env={},stdin=subprocess.PIPE,
                    stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,process_group=0)

    def verify_live(self):
        need(self.proc.stdin is not None and not self.proc.stdin.closed
             and observe(self.proc) is None and os.getpgid(self.proc.pid)==self.proc.pid,
             "Mac process anchor not live and owned")

    @property
    def pid(self):return self.proc.pid

    def verify_child(self,child):
        if observe(child) is not None:return
        try:same=os.getpgid(child.pid)==self.pid
        except ProcessLookupError:same=False
        need(same or observe(child) is not None,"Mac supervised child group mismatch")

    def retire(self):
        group="not_proven";reaped=False;error="";signaled=False
        try:
            self.verify_live()
            os.killpg(self.pid,signal.SIGKILL);signaled=True
        except (OSError,RuntimeError,ValueError) as exc:
            error=type(exc).__name__+": "+str(exc)[:200]
        finally:
            try:self.proc.stdin.close()  # never-written pipe; no unrelated process
            except OSError as exc:error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
        try:
            status=self.proc.wait(timeout=5);reaped=True
            if signaled and status==-signal.SIGKILL:
                group="sigkill_sent_to_live_anchor_before_reap"
            else:error=(error+"; " if error else "")+"Mac anchor retirement failed"
        except (OSError,subprocess.TimeoutExpired) as exc:
            error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
        return group,reaped,error

    def retire_child(self,child):
        enrolled=False;error="";child_reaped=False
        try:self.verify_child(child);enrolled=True
        except (OSError,RuntimeError,ValueError) as exc:
            error=type(exc).__name__+": "+str(exc)[:200]
        group,anchor_reaped,retire_error=self.retire()
        if retire_error:error=(error+"; " if error else "")+retire_error
        if not enrolled or group=="not_proven":
            # Best effort only for this still-owned direct child, never a
            # different group and never a successful outcome on this path.
            try:
                if observe(child) is None:child.kill()
            except (OSError,RuntimeError,ValueError) as exc:
                error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
        try:
            child.wait(timeout=5);child_reaped=True
        except (OSError,subprocess.TimeoutExpired) as exc:
            error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
        return group,anchor_reaped,child_reaped,error

def command(label,args,cwd,env,timeout,records):
    need(0<timeout<=90,"command deadline")
    need(signal.getsignal(signal.SIGCHLD)==signal.SIG_DFL and
         all(hasattr(os,name) for name in ("waitid","P_PID","WEXITED","WNOHANG","WNOWAIT","killpg")),
         "nonreaping own-child supervision unavailable")
    started=time.monotonic();anchor=None
    mac=platform.system()=="Darwin"
    need(mac or platform.system()=="Linux","supported POSIX supervision host required")
    if mac:
        anchor=MacGroupAnchor()
        try:
            anchor.verify_live()
            p=subprocess.Popen([str(a) for a in args],cwd=cwd,env=env,stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE,stderr=subprocess.PIPE,process_group=anchor.pid)
        except BaseException as exc:
            group,anchor_reaped,error=anchor.retire()
            records.append({"label":label,"argv":[str(a).replace(str(cwd),"<scratch>") for a in args],
                            "expected_exit":0,"exit":None,"timeout_ms":int(timeout*1000),
                            "elapsed_ms":int((time.monotonic()-started)*1000),"capture":"not_started",
                            "supervision_path":"macos_live_anchor","same_group_retirement":group,
                            "anchor_reaped":anchor_reaped,"leader_reaped":False,
                            "stdout":{"bytes":0,"sha256":sha(b"")},"stderr":{"bytes":0,"sha256":sha(b"")},
                            "error":type(exc).__name__+": "+str(exc)[:200]+(("; "+error) if error else "")})
            raise RuntimeError(label+": supervised command spawn failed") from exc
    else:
        try:
            p=subprocess.Popen([str(a) for a in args],cwd=cwd,env=env,stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
        except OSError as exc:
            records.append({"label":label,"argv":[str(a).replace(str(cwd),"<scratch>") for a in args],
                            "expected_exit":0,"exit":None,"timeout_ms":int(timeout*1000),
                            "elapsed_ms":int((time.monotonic()-started)*1000),"capture":"not_started",
                            "supervision_path":"linux_retained_leader","same_group_retirement":"not_started",
                            "anchor_reaped":None,"leader_reaped":False,
                            "stdout":{"bytes":0,"sha256":sha(b"")},"stderr":{"bytes":0,"sha256":sha(b"")},
                            "error":type(exc).__name__+": "+str(exc)[:200]})
            raise
    outputs={"stdout":bytearray(),"stderr":bytearray()};complete=False;error=""
    group="not_proven";leader_reaped=False;anchor_reaped=None
    try:
        with selectors.DefaultSelector() as sel:
            sel.register(p.stdout,selectors.EVENT_READ,"stdout")
            sel.register(p.stderr,selectors.EVENT_READ,"stderr")
            while sel.get_map():
                if anchor is not None:anchor.verify_live();anchor.verify_child(p)
                remain=timeout-(time.monotonic()-started)
                need(remain>0,label+": child deadline")
                for event,_ in sel.select(min(remain,0.1)):
                    b=os.read(event.fileobj.fileno(),4096)
                    if not b:sel.unregister(event.fileobj);continue
                    dest=outputs[event.data]
                    need(len(dest)+len(b)<=MAX_OUTPUT,label+": child output bound");dest.extend(b)
        while observe(p) is None:
            if anchor is not None:anchor.verify_live();anchor.verify_child(p)
            remain=timeout-(time.monotonic()-started)
            need(remain>0,label+": child deadline")
            time.sleep(min(remain,0.05))
        complete=True
    except BaseException as exc:
        error=type(exc).__name__+": "+str(exc)[:200]
    finally:
        try:
            # Authorize signaling only while the nonreaped child is still
            # ours. A normal leader exit can leave same-group descendants.
            if anchor is not None:
                group,anchor_reaped,leader_reaped,retire_error=anchor.retire_child(p)
            else:
                info=observe(p)
                group,leader_reaped,retire_error=retire_group(p,info)
            if retire_error:error=(error+"; " if error else "")+retire_error
        except (ChildProcessError,OSError,RuntimeError,ValueError,subprocess.TimeoutExpired) as exc:
            # Lost ownership or retirement failure: no signal to a guessed
            # PID; this command is failed, not reported as clean.
            error=(error+"; " if error else "")+type(exc).__name__+": "+str(exc)[:200]
        p.stdout.close();p.stderr.close()
        raw={k:bytes(v) for k,v in outputs.items()}
        records.append({"label":label,"argv":[str(a).replace(str(cwd),"<scratch>") for a in args],
                        "expected_exit":0,"exit":p.returncode,"timeout_ms":int(timeout*1000),
                        "elapsed_ms":int((time.monotonic()-started)*1000),
                        "capture":"complete" if complete else "bounded_prefix",
                        "same_group_retirement":group,"leader_reaped":leader_reaped,"anchor_reaped":anchor_reaped,
                        "supervision_path":"macos_live_anchor" if anchor is not None else "linux_retained_leader",
                        "stdout":{"bytes":len(raw["stdout"]),"sha256":sha(raw["stdout"])},
                        "stderr":{"bytes":len(raw["stderr"]),"sha256":sha(raw["stderr"])},
                        "error":error})
    need(complete and leader_reaped and (anchor is None or anchor_reaped and group=="sigkill_sent_to_live_anchor_before_reap")
         and not error,label+": "+error)
    need(p.returncode==0 and raw["stderr"]==b"",label+": exit/stderr mismatch")
    return raw["stdout"]

def test_count(mode,out,want):
    text=out.decode("utf-8",errors="strict")
    if mode=="source":
        rows=re.findall(r"^result: (\d+) passed, (\d+) skipped, (\d+) failed, (\d+) total$",text,re.M)
        need(rows==[(str(want),"0","0",str(want))],"source test count/refusal")
    elif mode=="wbc":
        rows=[line[len("WBC test result: "):] for line in text.splitlines() if line.startswith("WBC test result: ")]
        need(len(rows)==1,"WBC summary missing")
        r=parse_json(rows[0].encode())
        need(r=={"failed":0,"files":1,"passed":want,"skipped":0,"total":want,"unsupported":0},"WBC test count/refusal")
    else:
        rows=re.findall(r"^native: (\d+) passed, (\d+) failed, (\d+) unsupported, (\d+) file\(s\)$",text,re.M)
        need(rows==[(str(want),"0","0","1")],"native test count/refusal")

def qualify(c,custody_key,plan,plan_sha256,archive,fixtures,target,commands,disposable):
    nested_scope=permit_native(plan,disposable)
    a,expected,payload=validate_custody(c,custody_key,target);host=actual_host(target)
    need(stat.S_ISDIR(fixtures.lstat().st_mode) and {x.name for x in fixtures.iterdir()}=={r["name"] for r in plan["cases"]},"fixture directory inventory")
    approved={r["name"]:fixture_bytes(fixtures/r["name"],r) for r in plan["cases"]}
    with tempfile.TemporaryDirectory(prefix="wang-111-posix-qualification-") as tmp:
        root=Path(tmp);env=env_owned(root)
        extract_target(archive,expected,payload,root/"bin")
        wang=root/"bin"/"wang";compiler_identity=machine(wang,target)
        hello=root/"Hello.wang";need(len(HELLO)==158 and sha(HELLO)==HELLO_SHA,"common fixture identity")
        hello.write_bytes(HELLO)
        need(command("version",[wang,"version"],root,env,15,commands)==b"wang 1.1.1\n","wrong package version")
        targets=parse_json(command("targets",[wang,"targets","--json"],root,env,15,commands))
        rows=[x for x in targets["native"] if x["triple"]==target]
        need(targets["format"]=="wang-targets/1" and targets["host"]==TARGETS[target][2]
             and targets["inspection"]=="configuration-only" and len(rows)==1
             and rows[0]["toolchain"]==plan["toolchain"] and rows[0]["cwang"]=="0"
             and rows[0]["compiler_setting"] is None,"stock target configuration mismatch")
        check=parse_json(command("strict_hello",[wang,"check",hello,"--ownership","--json"],root,env,20,commands))
        need(check["format"]=="wang-check/1" and check["ok"] is True and check["ownership"]=="strict"
             and check["diagnostics"]==[],"strict Hello check failed")
        out=root/"native";command("build_native",[wang,"build",hello,"--target",target,"--out",out,"--no-plugins"],root,env,90,commands)
        entries=list(out.iterdir());need(0<len(entries)<=16,"native output extent")
        candidates=[]
        for path in entries:
            st=regular(path,MAX_FILE)
            if st.st_mode&0o111:candidates.append(path)
        need(len(candidates)==1,"exact one native executable required")
        executable=candidates[0];native_identity=machine(executable,target)
        f,st=open_regular(executable,MAX_FILE)
        with f:native_file=digest_held(f,st)
        need(command("run_native",[executable],root,env,15,commands)==b"hello wang, total = 10\n","native Hello result mismatch")
        for row in plan["cases"]:
            path=root/row["name"];path.write_bytes(approved[row["name"]])
            for mode in row["modes"]:
                flags=[] if mode=="source" else (["--wbc","--wbc-timeout-ms","10000"] if mode=="wbc" else ["--native","--native-timeout-ms","10000"])
                stdout=command(row["id"]+":"+mode,[wang,"test","--strict","-j","1",*flags,path],root,env,60,commands)
                test_count(mode,stdout,row["tests"])
        body={"format":"wang-111-posix-target-qualification/1","version":VERSION,
              "scope":"matching native package payload extraction, stock CLI and approved positive fixtures; not installed workflow",
              "authority":a,"custody_key":c["custody_key"],"package_archive":expected,
              "payload":payload,"host":host,"cwang":"0","toolchain_configuration":rows[0],
              "compiler_identity":compiler_identity,"hello_source_sha256":HELLO_SHA,
              "native_hello":{"file":native_file,"identity":native_identity},
              "fixture_plan":plan,"fixture_plan_sha256":plan_sha256,"commands":commands,"functional_validation":"passed",
              "installed_validation":"not_run","runner_or_kiri_authority":"separate_actual_receipt_required",
              "supervision":"owned_same_group_signal_and_exact_owned_reap_only; Mac live anchor/Linux retained leader",
              "nested_native_group_retirement":nested_scope}
    need(not root.exists(),"owned qualification scratch not cleaned")
    body["owned_scratch_cleanup"]=True
    return {**body,"qualification_key":key(body)}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("target",choices=sorted(TARGETS));p.add_argument("custody",type=Path)
    p.add_argument("custody_key");p.add_argument("archive",type=Path);p.add_argument("plan",type=Path)
    p.add_argument("plan_sha256");p.add_argument("fixtures",type=Path)
    p.add_argument("--disposable-boundary",action="store_true",help="trusted orchestrator acknowledgement; not self-certified cleanup")
    q=p.parse_args();c=parse_json(read_small(q.custody,MAX_JSON));validate_custody(c,q.custody_key,q.target)
    plan=validate_plan(read_small(q.plan,MAX_JSON),q.plan_sha256,c,q.target)
    # The trusted caller must verify these bytes before execution. This
    # post-load check is a consistency check, not a trust boundary.
    need(sha(read_small(Path(__file__).resolve(),128*1024))==plan["qualifier_sha256"],"reviewed qualifier bytes mismatch")
    commands=[]
    try:result=qualify(c,q.custody_key,plan,q.plan_sha256,q.archive,q.fixtures,q.target,commands,q.disposable_boundary)
    except (ValueError,OSError,RuntimeError,KeyError,TypeError,tarfile.TarError,subprocess.SubprocessError) as exc:
        failure={"format":"wang-111-posix-target-qualification-failure/1","version":VERSION,
                 "custody_key":q.custody_key,"fixture_plan_sha256":q.plan_sha256,"target":q.target,
                 "authority":c["authority"],
                 "supervision":"owned_same_group_only; nested cleanup not established",
                 "functional_validation":"failed","installed_validation":"not_run",
                 "commands":commands,"error":type(exc).__name__+": "+str(exc)[:300]}
        print(canonical(failure).decode("ascii"),end="");sys.exit(1)
    print(canonical(result).decode("ascii"),end="")

if __name__=="__main__":main()
