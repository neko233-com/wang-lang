"""Owner-run detached package custody for one Wang 1.1.1 target.

Probe uses read-only GitHub metadata through the existing authenticated gh
CLI. Verify requires four already-obtained exact raw artifact ZIPs; no
download, execution, installation, publication or release occurs here.
No GITHUB_* identity is synthesized. Run this trusted source with -I -B.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import struct
import subprocess
import sys
import tempfile
import threading
import types
import zipfile

REPO = "neko233-com/wang-lang"
REPO_ID = 1485867597
VERSION = "1.1.1"
BASE = "scripts/package-1.1.1"
WORKFLOW = ".github/workflows/package-1.1.1.yml"
TARGETS = frozenset(("aarch64-apple-darwin","aarch64-pc-windows-msvc",
                    "aarch64-unknown-linux-musl","x86_64-pc-windows-msvc",
                    "x86_64-unknown-linux-musl"))
MAX_METADATA = 8 * 1024 * 1024
MAX_ZIP = 2 * 1024**3
MAX_MEMBER = 512 * 1024**2
MAX_TOTAL = 2 * 1024**3
MAX_CENTRAL = 64 * 1024
CHUNK = 1024 * 1024

def need(ok, message):
    if not ok:
        raise ValueError(message)

def exact(value, width=64):
    return isinstance(value,str) and re.fullmatch("[0-9a-f]{"+str(width)+"}",value) is not None

def positive(value):
    return type(value) is int and 0 < value < 10**16

def canonical(value):
    return (json.dumps(value,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode("ascii")

def key(value):
    return hashlib.sha256(canonical(value)).hexdigest()

def bounded(args, maximum=MAX_METADATA, env=None):
    # Read-only local Git/public repository metadata only; no shell.
    with subprocess.Popen(args,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL,env=env) as p:
        timer=threading.Timer(30,lambda:p.kill() if p.poll() is None else None)
        timer.daemon=True;timer.start()
        try:
            out=p.stdout.read(maximum+1)
            need(len(out)<=maximum and p.wait(timeout=5)==0,"bounded metadata command failed")
            return out
        finally:
            timer.cancel()
            if p.poll() is None:p.kill()
            p.wait(timeout=5)

def api(path):
    return json.loads(bounded(["gh","api","repos/"+REPO+path]).decode("utf-8"))

def authority(commit, tree, run_id, attempt, target, helper, workflow):
    need(exact(commit,40) and exact(tree,40) and positive(run_id)
         and type(attempt) is int and 1<=attempt<=100 and target in TARGETS
         and exact(helper) and exact(workflow),"exact reviewed target authority required")
    return dict(source_commit=commit,source_tree=tree,run_id=run_id,
                run_attempt=attempt,target=target,helper_sha256=helper,workflow_sha256=workflow)

def names(a):
    n=a["run_attempt"];t=a["target"]
    return {"freeze":f"freeze-attempt-{n}","wasm":f"wasm-attempt-{n}",
            "package":f"package-{t}-attempt-{n}","status":f"status-{t}-attempt-{n}"}

def bounded_rows(value, field):
    rows=value.get(field)
    need(isinstance(rows,list) and type(value.get("total_count")) is int and
         value["total_count"]==len(rows)<=100,"missing or truncated run metadata")
    return rows

def inspect(a, repo, commit, run, jobs, artifacts):
    """Pure admission over genuine API field shapes; no unrelated target gate."""
    need(repo.get("id")==REPO_ID and repo.get("full_name")==REPO and
         repo.get("private") is False and repo.get("default_branch")=="main",
         "wrong public repository")
    need(commit.get("sha")==a["source_commit"] and
         commit.get("tree",{}).get("sha")==a["source_tree"],"source tree mismatch")
    need(run.get("id")==a["run_id"] and run.get("run_attempt")==a["run_attempt"]
         and run.get("head_sha")==a["source_commit"] and run.get("head_branch")=="main"
         and run.get("event")=="workflow_dispatch" and run.get("path")==WORKFLOW
         and run.get("repository",{}).get("id")==REPO_ID
         and run.get("repository",{}).get("full_name")==REPO
         and run.get("repository",{}).get("private") is False
         and run.get("head_repository",{}).get("id")==REPO_ID
         and run.get("head_repository",{}).get("full_name")==REPO,"wrong workflow run/attempt")
    expected_jobs={"freeze","wasm","package-"+a["target"]}
    rows={};ids=set()
    for j in bounded_rows(jobs,"jobs"):
        need(isinstance(j,dict) and positive(j.get("id")) and j["id"] not in ids
             and isinstance(j.get("name"),str) and j["name"] not in rows
             and j.get("run_id")==a["run_id"] and j.get("run_attempt")==a["run_attempt"]
             and j.get("head_sha")==a["source_commit"],"job run/attempt/identity mismatch")
        ids.add(j["id"]);rows[j["name"]]=j
    target_jobs={n:{"id":rows[n]["id"],"status":rows[n].get("status"),
                    "conclusion":rows[n].get("conclusion")} for n in sorted(expected_jobs&set(rows))}
    if any(j["status"]=="completed" and j["conclusion"]!="success" for j in target_jobs.values()):
        return {"state":"blocked_job","authority":a,"jobs":target_jobs}
    if set(target_jobs)!=expected_jobs or any(j["status"]!="completed" or j["conclusion"]!="success" for j in target_jobs.values()):
        return {"state":"pending_job","authority":a,"jobs":target_jobs}
    expected=names(a);observed={};artifact_ids=set()
    for row in bounded_rows(artifacts,"artifacts"):
        name=row.get("name")
        need(isinstance(name,str) and positive(row.get("id")) and row["id"] not in artifact_ids,
             "invalid or duplicate artifact id")
        artifact_ids.add(row["id"])
        if name not in expected.values():continue
        role=next(k for k,v in expected.items() if v==name)
        wr=row.get("workflow_run",{})
        digest=row.get("digest")
        need(role not in observed and row.get("expired") is False
             and type(row.get("size_in_bytes")) is int and 0<row["size_in_bytes"]<=MAX_ZIP
             and isinstance(digest,str) and digest.startswith("sha256:") and exact(digest[7:])
             and wr.get("id")==a["run_id"] and wr.get("repository_id")==REPO_ID
             and wr.get("head_repository_id")==REPO_ID and wr.get("head_sha")==a["source_commit"]
             and wr.get("head_branch")=="main","artifact source/expiry/digest mismatch")
        observed[role]={"id":row["id"],"name":name,"bytes":row["size_in_bytes"],"sha256":digest[7:]}
    if set(observed)!=set(expected):
        return {"state":"pending_artifact","authority":a,"jobs":target_jobs,"artifacts":observed}
    body={"format":"wang-111-detached-target-probe/1","authority":a,
          "jobs":target_jobs,"artifacts":observed}
    return {"state":"ready_custody_verification","probe_key":key(body),**body}

def probe(a):
    # Attempt-local jobs, run-level artifacts with explicit attempt names.
    run_id=a["run_id"];attempt=a["run_attempt"]
    return inspect(a,api(""),api("/git/commits/"+a["source_commit"]),
        api(f"/actions/runs/{run_id}/attempts/{attempt}"),
        api(f"/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100"),
        api(f"/actions/runs/{run_id}/artifacts?per_page=100"))

def ordinary(path, predicate):
    st=path.lstat()
    need(predicate(st.st_mode) and not (
        getattr(st,"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0)),
        "ordinary owned path required")
    return st

def open_regular(path, limit):
    before=ordinary(path,stat.S_ISREG)
    need(0<before.st_size<=limit,"artifact extent")
    fd=os.open(path,os.O_RDONLY|getattr(os,"O_BINARY",0)|getattr(os,"O_NOFOLLOW",0))
    f=os.fdopen(fd,"rb")
    try:
        opened=os.fstat(f.fileno())
        need(stat.S_ISREG(opened.st_mode) and not (
            getattr(opened,"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0))
            and os.path.samestat(before,opened) and before.st_size==opened.st_size,
            "artifact identity changed")
        return f,opened
    except BaseException:
        f.close();raise

def held_digest(f, opened):
    f.seek(0);h=hashlib.sha256();n=0
    for chunk in iter(lambda:f.read(CHUNK),b""):
        n+=len(chunk);need(n<=opened.st_size,"artifact grew");h.update(chunk)
    after=os.fstat(f.fileno())
    need(n==opened.st_size==after.st_size and os.path.samestat(opened,after),
         "artifact changed extent/identity")
    return {"bytes":n,"sha256":h.hexdigest()}

def file_digest(path, limit):
    f,opened=open_regular(path,limit)
    with f:return held_digest(f,opened)

def zip_extra(raw):
    # Classic records only. Parse the bounded TLV region and refuse ZIP64
    # fields rather than letting the general-purpose ZIP reader interpret them.
    pos=0
    while pos<len(raw):
        need(len(raw)-pos>=4,"malformed ZIP extra")
        field,size=struct.unpack_from("<HH",raw,pos);pos+=4
        need(size<=len(raw)-pos,"malformed ZIP extra extent")
        need(field!=1,"ZIP64 is not admitted")
        pos+=size

def exact_read(f, offset, count):
    f.seek(offset);raw=f.read(count)
    need(len(raw)==count,"short ZIP metadata read")
    return raw

def precheck_zip(f, size, expected):
    # Bound classic single-disk central metadata before ZipFile can allocate
    # its directory objects. Archive comments are permitted, but no appended
    # data, central signature, split archive or ZIP64 substitute.
    end=min(size,65535+22);tail=exact_read(f,size-end,end)
    at=tail.rfind(b"PK\x05\x06")
    need(at>=0 and len(tail)-at>=22,"missing classic ZIP end record")
    _,disk,start_disk,entries,total,central_size,central_offset,comment=struct.unpack_from("<4s4H2LH",tail,at)
    eocd=size-end+at
    need(at+22+comment==len(tail),"classic ZIP end record extent")
    if eocd>=20:
        need(exact_read(f,eocd-20,4)!=b"PK\x06\x07","ZIP64 locator is not admitted")
    need(entries!=65535 and total!=65535 and central_size!=0xffffffff and central_offset!=0xffffffff,
         "ZIP64 end record is not admitted")
    need(disk==start_disk==0 and entries==total==len(expected) and 0<total<=16,
         "ZIP declared entry count/disk mismatch")
    need(0<central_size<=MAX_CENTRAL and central_offset+central_size==eocd,
         "ZIP central directory extent")
    data=exact_read(f,central_offset,central_size);pos=0;intervals=[];names=set()
    for _ in range(total):
        need(len(data)-pos>=46 and data[pos:pos+4]==b"PK\x01\x02","ZIP central row framing")
        compressed,uncompressed=struct.unpack_from("<LL",data,pos+20)
        name_len,extra_len,comment_len,disk_no=struct.unpack_from("<4H",data,pos+28)
        local=struct.unpack_from("<L",data,pos+42)[0]
        need(compressed!=0xffffffff and uncompressed!=0xffffffff and local!=0xffffffff
             and disk_no==0,"ZIP64/split central row is not admitted")
        extent=46+name_len+extra_len+comment_len
        need(0<name_len and extent<=len(data)-pos,"ZIP central row extent")
        name=data[pos+46:pos+46+name_len]
        need(b"\0" not in name and name not in names,"NUL or duplicate ZIP name")
        names.add(name)
        zip_extra(data[pos+46+name_len:pos+46+name_len+extra_len])
        need(local+30<=central_offset,"ZIP local header extent")
        lh=exact_read(f,local,30)
        need(lh[:4]==b"PK\x03\x04","ZIP local row framing")
        lc,lu,ln,le=struct.unpack_from("<LLHH",lh,18)
        need(lc!=0xffffffff and lu!=0xffffffff,"ZIP64 local row is not admitted")
        data_at=local+30+ln+le
        need(data_at+compressed<=central_offset,"ZIP local payload extent")
        need(exact_read(f,local+30,ln)==name,"ZIP local/central name mismatch")
        zip_extra(exact_read(f,local+30+ln,le))
        intervals.append((local,data_at+compressed))
        pos+=extent
    need(pos==len(data),"ZIP central entry count mismatch")
    intervals.sort()
    need(all(a[1]<=b[0] for a,b in zip(intervals,intervals[1:])),"ZIP local rows overlap")

def archive_members(z, expected, budget):
    rows=z.infolist();seen=set();total=0
    need(len(rows)==len(expected),"ZIP member count")
    for x in rows:
        name=x.filename;mode=(x.external_attr>>16)&0o170000
        need(x.orig_filename==name and "\0" not in x.orig_filename
             and name in expected and name not in seen and not x.is_dir()
             and mode in (0,stat.S_IFREG) and not x.flag_bits&1
             and 0<x.file_size<=min(MAX_MEMBER,expected[name]),"unexpected ZIP member")
        seen.add(name);total+=x.file_size
    need(seen==set(expected) and total<=min(MAX_TOTAL,budget),"ZIP inventory/extent")
    return rows,total

def unpack(path, descriptor, expected, out, budget):
    # Authenticate, parse and recheck the same held ordinary file. Pathname
    # substitution cannot select a different ZIP after its SHA is checked.
    want={k:descriptor[k] for k in ("bytes","sha256")}
    f,opened=open_regular(path,MAX_ZIP)
    with f:
        need(held_digest(f,opened)==want,"raw GitHub artifact digest/size mismatch")
        precheck_zip(f,opened.st_size,expected)
        with zipfile.ZipFile(f) as z:
            rows,total=archive_members(z,expected,budget)
            need(shutil.disk_usage(out.parent).free>=total+64*1024**2,"insufficient owned scratch space")
            out.mkdir()
            for x in rows:
                n=0
                with z.open(x) as src,(out/x.filename).open("xb") as dst:
                    for chunk in iter(lambda:src.read(CHUNK),b""):
                        n+=len(chunk);need(n<=x.file_size,"ZIP extraction extent");dst.write(chunk)
                need(n==x.file_size,"ZIP extraction length")
        need(held_digest(f,opened)==want,"raw artifact changed during extraction")
        need(os.path.samestat(opened,ordinary(path,stat.S_ISREG)),"artifact pathname replaced")
    return total

def local_git_env(env):
    out={k:v for k,v in env.items() if not k.startswith("GIT_")}
    out.update(GIT_CONFIG_NOSYSTEM="1",GIT_CONFIG_GLOBAL=os.devnull,
               GIT_CONFIG_SYSTEM=os.devnull,GIT_CONFIG_COUNT="2",
               GIT_CONFIG_KEY_0="core.fsmonitor",GIT_CONFIG_VALUE_0="false",
               GIT_CONFIG_KEY_1="core.hooksPath",GIT_CONFIG_VALUE_1=os.devnull,
               GIT_NO_REPLACE_OBJECTS="1",GIT_NO_LAZY_FETCH="1",
               GIT_OPTIONAL_LOCKS="0",GIT_TERMINAL_PROMPT="0",GIT_ALLOW_PROTOCOL="")
    return out

def git(root,*args):
    return bounded(["git","--no-replace-objects","-C",str(root),*args],MAX_METADATA,
                   local_git_env(os.environ)).decode("utf-8").strip()

def module(root,name):
    path=root/BASE/(name+".py")
    n=ordinary(path,stat.S_ISREG).st_size;need(0<n<=128*1024,"tooling source extent")
    with path.open("rb") as f:raw=f.read(128*1024+1)
    oid=hashlib.sha1(("blob "+str(n)+"\0").encode("ascii")+raw).hexdigest()
    need(len(raw)==n and oid==git(root,"rev-parse","HEAD:"+BASE+"/"+name+".py"),
         "detached tooling differs from selected source object")
    m=types.ModuleType(name);m.__file__=str(path);sys.modules[name]=m
    exec(compile(raw,str(path),"exec"),m.__dict__)
    return m

def verified_checkout(root,a):
    need(root.resolve()==root,"ordinary selected checkout")
    ordinary(root,stat.S_ISDIR);ordinary(root/".git",stat.S_ISDIR)
    ordinary(root/".git"/"objects",stat.S_ISDIR)
    info=root/".git"/"objects"/"info"
    if info.exists() or info.is_symlink():ordinary(info,stat.S_ISDIR)
    alternate=info/"alternates"
    need(not alternate.exists() and not alternate.is_symlink(),"external object alternates refused")
    need(git(root,"rev-parse","HEAD")==a["source_commit"]
         and git(root,"rev-parse","HEAD^{tree}")==a["source_tree"]
         and not git(root,"status","--porcelain=v1","--untracked-files=all"),
         "detached checkout does not match reviewed source")
    for path,pin in ((WORKFLOW,a["workflow_sha256"]),(BASE+"/SourceProof.py",a["helper_sha256"])):
        need(file_digest(root/path,128*1024)["sha256"]==pin,"reviewed source pin mismatch")

def verify(a, observed, root, zips):
    need(observed.get("state")=="ready_custody_verification","target artifacts not ready")
    verified_checkout(root,a);F=module(root,"Freeze");G=module(root,"SourceGate")
    C=module(root,"Collect");H=module(root,"TargetHandoff")
    need(F.VERSION==C.VERSION==H.VERSION==VERSION,"wrong versioned verifier")
    target=a["target"]
    expected={"freeze":{"freeze.json":MAX_METADATA},
              "wasm":{"wang_wasm.wasm":16*1024**2,"wang-wasm-input.json":1024**2,"custody.json":MAX_METADATA},
              "status":{"target-status.json":64*1024},
              "package":{F.archive_name(target):MAX_MEMBER,F.receipt_name(target):MAX_METADATA,
                         F.sums_name(target):8192,**{Path(x).name:MAX_METADATA for x in F.EXTRAS}}}
    if target=="x86_64-pc-windows-msvc":expected["package"][F.SDK_NAME]=MAX_MEMBER
    original=Path.cwd();original_env=dict(os.environ)
    with tempfile.TemporaryDirectory(prefix="wang-111-target-custody-") as tmp:
        scratch=Path(tmp);total=0
        for role in ("freeze","wasm","status","package"):
            total+=unpack(zips/(role+".zip"),observed["artifacts"][role],expected[role],scratch/role,MAX_TOTAL-total)
            need(total<=MAX_TOTAL,"per-target total extraction extent")
        try:
            os.chdir(root)
            os.environ.clear();os.environ.update(local_git_env(original_env))
            fpath=scratch/"freeze"/"freeze.json";f=F.read(fpath)
            need(F.keys(f,"format","version","source_commit","source_tree","workflow_commit",
                        "run_id","run_attempt","policy","files","selected_targets","source_proof")
                 and f["format"]=="wang-desktop-package-freeze/1" and f["version"]==VERSION
                 and f["source_commit"]==f["workflow_commit"]==a["source_commit"]
                 and f["source_tree"]==a["source_tree"] and f["run_id"]==str(a["run_id"])
                 and f["run_attempt"]==a["run_attempt"],"detached freeze identity")
            selected=f["selected_targets"]
            need(target in selected and F.policy(selected)==f["policy"] and F.exact_inputs(f["policy"])==f["files"],
                 "detached checkout policy/input mismatch")
            proof=f["source_proof"];G.bind(proof,a["source_commit"],a["source_tree"],selected,a["helper_sha256"])
            need(set(proof["static"])==set(F.STATIC) and proof["provider_closure"]==f["policy"]["provider_closure"]
                 and set(f["files"])==set(proof["static"])|set(proof["providers"]),"detached source proof closure mismatch")
            w=F.check_wasm(f,fpath,scratch/"wasm");identity=F.run_identity(f,fpath)
            n=names(a)
            h=H.plan_target(f,identity,w,target,{n["package"]},{n["status"]},
                lambda _,t:C.status_row(f,scratch/"status",t),
                lambda _,t:C.verify_row(f,fpath,w,scratch/"package",t))
            need(h["state"]=="ready","target custody not ready")
            verified_checkout(root,a)
            body={"format":"wang-111-detached-target-custody/1","scope":"package_custody_only",
                  "authority":a,"probe_key":observed["probe_key"],"artifacts":observed["artifacts"],
                  "source_proof_key":proof["source_proof_key"],"handoff_key":h["handoff_key"],
                  "handoff":h["handoff"],"qualification":"separate_actual_receipt_required"}
        finally:
            os.environ.clear();os.environ.update(original_env);os.chdir(original)
    need(not scratch.exists(),"owned custody scratch cleanup")
    return {**body,"custody_key":key(body)}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode",choices=("probe","verify"));p.add_argument("commit");p.add_argument("tree")
    p.add_argument("run_id",type=int);p.add_argument("attempt",type=int);p.add_argument("target",choices=sorted(TARGETS))
    p.add_argument("helper_sha256");p.add_argument("workflow_sha256");p.add_argument("--zips",type=Path)
    q=p.parse_args();a=authority(q.commit,q.tree,q.run_id,q.attempt,q.target,q.helper_sha256,q.workflow_sha256)
    observed=probe(a)
    if q.mode=="verify":
        need(q.zips is not None,"owned four raw artifact ZIP files required")
        zips=q.zips.resolve(strict=True);ordinary(zips,stat.S_ISDIR)
        need({x.name for x in zips.iterdir()}=={"freeze.zip","wasm.zip","package.zip","status.zip"},"owned raw ZIP inventory")
        root=Path(__file__).resolve().parents[2]
        observed=verify(a,observed,root,zips)
    else:need(q.zips is None,"probe does not need artifact files")
    print(canonical(observed).decode("ascii"),end="")

if __name__=="__main__":main()
