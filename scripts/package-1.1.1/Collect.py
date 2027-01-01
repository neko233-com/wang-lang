# scripts/package-1.1.1/Collect.py
import argparse, hashlib, shutil, tarfile, zipfile, json, re, stat, os
if __name__=="__main__":
    # Isolated CLI: only the versioned sibling at the reviewed checkout
    # path, not PYTHONPATH or a historical verifier.
    import importlib.util, sys
    from pathlib import Path
    freeze_path=Path(__file__).resolve().parent/"Freeze.py"
    if not freeze_path.is_file() or freeze_path.is_symlink():raise RuntimeError("versioned Freeze sibling required")
    spec=importlib.util.spec_from_file_location("Freeze",freeze_path)
    freeze_module=importlib.util.module_from_spec(spec)
    sys.modules["Freeze"]=freeze_module
    spec.loader.exec_module(freeze_module)
from Freeze import (P, VERSION, ROWS, EXTRAS, MAX_FILE, need, keys, exact, regular,
    digest, read, write, inventory, check_freeze, check_wasm, run_identity, archive_name, SDK_NAME, SDK_FILES, distinct_pairs, binary_identity, receipt_name, sums_name, musl_receipt_ok, payload_ok)
def info_ok(v):return keys(v,"bytes","sha256") and type(v["bytes"]) is int and 0<v["bytes"]<=MAX_FILE and exact(v["sha256"])
def tar_inventory(path,payload,target,expected):
    seen=set();roles={}
    with tarfile.open(path,"r:gz") as z:
        for member in z:
            need(member.name in payload and member.name not in seen and member.isfile() and not member.issym() and not member.islnk(),"unexpected tar member")
            seen.add(member.name);want=payload[member.name];need(member.size==want["bytes"],"tar member size mismatch")
            f=z.extractfile(member);need(f is not None,"tar member missing");h=hashlib.sha256();count=0
            with f:
                roles[member.name]=binary_identity(f,member.size,target,member.name)
                f.seek(0)
                for chunk in iter(lambda:f.read(1024*1024),b""):
                    count+=len(chunk);need(count<=member.size,"tar member exceeds bound");h.update(chunk)
            need(count==member.size and h.hexdigest()==want["sha256"],"tar member hash mismatch")
    need(seen==set(payload) and roles==expected,"tar member inventory/structural identity mismatch")
def sdk_inventory(path,receipt,f,p):
    s=receipt["sdk"];need(keys(s,"archive","inputs","build_args","build_log","link_script","input_pins","exports","abi_version","build_exit","package_exit","functional_validation"),"required SDK receipt schema")
    need(s["archive"]=={"name":SDK_NAME,**digest(path)} and s["abi_version"]==2 and s["build_exit"]==s["package_exit"]==0 and s["functional_validation"]=="not_run_in_packaging","SDK build custody")
    inputs=s["inputs"];need(isinstance(inputs,dict) and set(inputs)==set(SDK_FILES) and all(info_ok(x) for x in inputs.values()),"SDK input inventory")
    need(inputs["LICENSE"]==f["files"]["LICENSE"] and inputs["wang_embed.h"]==f["files"]["examples/embed/wang_embed.h"],"SDK source header/LICENSE mismatch")
    need(all(info_ok(s[k]) for k in ("build_log","link_script","input_pins")),"SDK build metadata hashes")
    header=P("examples/embed/wang_embed.h").read_text(encoding="utf-8");plain=re.sub(r"/\*[\s\S]*?\*/|//[^\r\n]*"," ",header)
    names=re.findall(r"\b(wang_embed_[a-z0-9_]+)\s*\(",plain)
    need(len(names)==31 and len(set(names))==31 and s["exports"]==names,"SDK exports declaration custody")
    tool=f["policy"]["rust"]["version"]+"-"+p["host"]
    need(s["build_args"]==["rustup","run",tool,"cargo","rustc","--color","never","--locked","--release","--lib","-p","wang-embed","--features","publisher-archives","--target","x86_64-pc-windows-msvc","-j2","--","--print=native-static-libs"],"SDK build arguments")
    with zipfile.ZipFile(path) as z:
        rows=z.infolist();need(len(rows)==5 and {x.filename for x in rows}==set(SDK_FILES)|{"manifest.json"},"SDK archive inventory")
        for row in rows:
            need(not row.is_dir() and (row.external_attr>>16)&0o170000 in (0,stat.S_IFREG) and 0<row.file_size<=MAX_FILE and not row.flag_bits&1,"SDK archive member shape")
            if row.filename=="manifest.json":
                need(row.file_size<=8192,"SDK manifest bound")
                m=json.loads(z.read(row).decode("utf-8"),object_pairs_hook=distinct_pairs);need(keys(m,"format","source","version","target","abi_version","license","files") and m["format"]=="wang-embed-sdk/1" and m["source"]==f["source_commit"] and m["version"]==VERSION and m["target"]=="x86_64-pc-windows-msvc" and m["abi_version"]==2 and m["license"]=="MIT","SDK manifest")
                need(isinstance(m["files"],dict) and set(m["files"])==set(inputs),"SDK manifest inventory")
                for k,v in m["files"].items():need(keys(v,"bytes","sha256") and isinstance(v["sha256"],str) and {"bytes":v["bytes"],"sha256":v["sha256"].lower()}==inputs[k],"SDK manifest input hash")
            else:
                want=inputs[row.filename];need(row.file_size==want["bytes"],"SDK member length")
                h=hashlib.sha256();n=0
                with z.open(row) as src:
                    for chunk in iter(lambda:src.read(1024*1024),b""):n+=len(chunk);need(n<=row.file_size,"SDK member overflow");h.update(chunk)
                need(n==row.file_size and h.hexdigest()==want["sha256"],"SDK member digest")
    return s["archive"]

def verify_row(f,fpath,w,d,t):
    p=f["policy"]["targets"][t];name=archive_name(t)
    names={receipt_name(t),name,*(P(x).name for x in EXTRAS)}
    if t=="x86_64-pc-windows-msvc":names.add(SDK_NAME)
    need(inventory(d)==names|{sums_name(t)},"target artifact inventory")
    r=read(d/receipt_name(t))
    need(keys(r,"format","source_commit","source_tree","freeze_sha256","run_id","run_attempt","version","target","runner","build_host","cwang","wasm","linker","build_args","build_exit","package_exit","payload","archive","functional_validation","installed_validation","sdk","binary_identity","selected_targets"),"package receipt schema")
    need(r["selected_targets"]==f["selected_targets"] and r["format"]=="wang-desktop-package/1" and all(r[k]==v for k,v in run_identity(f,fpath).items()),"package receipt source/run mismatch")
    need(r["version"]==VERSION and r["target"]==t and r["runner"]==p["runner"] and r["cwang"]=="0" and r["wasm"]==w and r["build_exit"]==0 and r["package_exit"]==0,"package build identity")
    need(r["functional_validation"]==r["installed_validation"]=="not_run_in_packaging","invalid functional status")
    b=r["build_host"];need(keys(b,"os","runner_arch","rustc") and b["os"]==p["os"] and b["runner_arch"]==p["arch"],"build host provenance")
    rust=f["policy"]["rust"];need(isinstance(b["rustc"],list) and {"host: "+p["host"],"release: "+rust["version"],"commit-hash: "+rust["commit"]}<=set(b["rustc"]),"Rust build provenance")
    tool=rust["version"]+"-"+p["host"]
    need(r["build_args"]==["rustup","run",tool,"cargo","build","--locked","--release","-p","wang-cli","-p","wang-host","--target",t,"-j2"],"build arguments mismatch")
    if p["os"]=="Linux":
        need(musl_receipt_ok(r["linker"],t,p["musl"]),"musl provenance")
    else:need(r["linker"] is None,"unexpected linker")
    payload=r["payload"];need(isinstance(payload,dict) and payload_ok(p["payload"],set(payload)) and all(info_ok(x) for x in payload.values()),"payload inventory or hashes")
    actual=digest(d/name);need(r["archive"]=={"name":name,**actual},"archive bytes mismatch")
    if not name.endswith(".msi"):tar_inventory(d/name,payload,t,r["binary_identity"])
    else:need(r["binary_identity"]=={},"MSI must use existing sealed PE packer guard")

    if t=="x86_64-pc-windows-msvc":sdk_inventory(d/SDK_NAME,r,f,p)
    else:need(r["sdk"] is None,"unexpected desktop SDK")
    for rel in EXTRAS:need(digest(d/P(rel).name)==f["files"][rel],"common file custody")
    files={leaf:digest(d/leaf) for leaf in names}
    expected="".join(files[leaf]["sha256"]+"  "+leaf+"\n" for leaf in sorted(files))
    regular(d/sums_name(t),8192);need((d/sums_name(t)).read_bytes()==expected.encode("ascii"),"target checksum custody")
    files[sums_name(t)]=digest(d/sums_name(t))
    return r,files
def status_row(f,d,t):
    need(inventory(d)=={"target-status.json"},"target status artifact inventory")
    s=read(d/"target-status.json")
    need(keys(s,"format","target","source_commit","run_id","run_attempt","package_outcome","upload_outcome","job_status") and s["format"]=="wang-package-target-status/1","target status schema")
    need(s["target"]==t and s["source_commit"]==f["source_commit"] and s["run_id"]==f["run_id"] and s["run_attempt"]==f["run_attempt"],"target status run identity")
    need(s["package_outcome"] in ("success","failure","cancelled","skipped","",None) and s["upload_outcome"] in ("success","failure","cancelled","skipped","",None) and s["job_status"] in ("success","failure","cancelled"),"target status classification")
    return s
def collect(fpath,wd,packages,statuses,out):
    f=check_freeze(fpath);w=check_wasm(f,fpath,wd);attempt=f["run_attempt"];selected=f["selected_targets"]
    em={f"package-{t}-attempt-{attempt}" for t in selected};sm={f"status-{t}-attempt-{attempt}" for t in selected}
    pm=inventory(packages);ss=inventory(statuses);need(pm<=em and ss<=sm,"unapproved target artifact directory")
    obs={k:os.environ.get(k) for k in ("MATRIX_RESULT","PACKAGE_DOWNLOAD","STATUS_DOWNLOAD")}
    need(obs["MATRIX_RESULT"] in ("success","failure","cancelled","skipped") and obs["PACKAGE_DOWNLOAD"] in ("success","failure","cancelled","skipped") and obs["STATUS_DOWNLOAD"] in ("success","failure","cancelled","skipped"),"missing workflow outcomes")
    out.mkdir();receipts=[];assets={};rows=[]
    for t in selected:
        d=packages/f"package-{t}-attempt-{attempt}";sd=statuses/f"status-{t}-attempt-{attempt}"
        s=None;st_error=None
        if sd.name in ss:
            try:s=status_row(f,sd,t)
            except (RuntimeError,ValueError,TypeError,KeyError,OSError) as e:st_error=type(e).__name__+": "+str(e)[:300]
        row={"target":t,"status_receipt":s,"status_error":st_error,"artifact":"absent","package_state":"missing_status" if s is None else "not_produced"}
        if d.name not in pm:
            if s and s["package_outcome"]=="success" and s["upload_outcome"]=="success":row["package_state"]="artifact_missing_after_success"
            elif s and s["package_outcome"]=="failure":row["package_state"]="build_or_assembly_failed"
            elif s and s["upload_outcome"]=="failure":row["package_state"]="artifact_upload_failed"
            elif s and (s["job_status"]=="cancelled" or s["package_outcome"]=="cancelled"):row["package_state"]="cancelled"
            rows.append(row);continue
        row["artifact"]="present"
        try:
            r,files=verify_row(f,fpath,w,d,t)
            if s:need(s["package_outcome"]=="success" and s["upload_outcome"]=="success","artifact contradicts failed status")
            for leaf,actual in files.items():
                if leaf in assets:need(leaf in {P(x).name for x in EXTRAS} and assets[leaf]==actual,"duplicate noncommon or differing asset")
        except (RuntimeError,ValueError,TypeError,KeyError,OSError,tarfile.TarError,zipfile.BadZipFile) as e:
            row["package_state"]="artifact_invalid";row["artifact_error"]=type(e).__name__+": "+str(e)[:300]
            rows.append(row);continue
        # Only completely verified rows are copied. Output IO failure is not swallowed.
        for leaf,actual in files.items():
            if leaf not in assets:
                shutil.copyfile(d/leaf,out/leaf);need(digest(out/leaf)==actual,"package copy changed");assets[leaf]=actual
        receipts.append(r)
        row["package_state"]="package_custody_verified" if s and s["job_status"]=="success" else "package_custody_verified_status_unknown"
        row["receipt_name"]=receipt_name(t)
        rows.append(row)
    complete=(set(selected)==set(ROWS) and len(receipts)==5 and all(x["package_state"]=="package_custody_verified" for x in rows)
        and all(v=="success" for v in obs.values()))
    # This aggregate is only packaging custody; per-target functional eligibility/publication remains separate.
    manifest={"format":"wang-desktop-packages-scoped/1","version":VERSION,**run_identity(f,fpath),"wasm":w,"selected_targets":selected,
        "package_builds":len(receipts),"required_desktop_sdk_builds":sum(r["sdk"] is not None for r in receipts),"all_five_package_custody_complete":complete,
        "functional_validation":"separate_receipts_not_run_here","workflow_outcomes":obs,"target_status":rows,"targets":receipts,"assets":assets}
    write(out/"scope-summary.json",manifest);assets["scope-summary.json"]=digest(out/"scope-summary.json")
    if complete:
        with (out/"SHA256SUMS").open("x",encoding="ascii",newline="\n") as fd:
            for leaf in sorted(assets):fd.write(assets[leaf]["sha256"]+"  "+leaf+"\n")
    need(inventory(out)==set(assets)|({"SHA256SUMS"} if complete else set()),"final output inventory")
    need(obs["PACKAGE_DOWNLOAD"]==obs["STATUS_DOWNLOAD"]=="success" and not any(x["package_state"] in ("artifact_invalid","artifact_missing_after_success") for x in rows),"collector incomplete or invalid artifact; summary retained")
def main():
    a=argparse.ArgumentParser();a.add_argument("freeze",type=P);a.add_argument("wasm",type=P);a.add_argument("packages",type=P);a.add_argument("statuses",type=P);a.add_argument("out",type=P);q=a.parse_args()
    collect(q.freeze.resolve(),q.wasm.resolve(),q.packages.resolve(),q.statuses.resolve(),q.out.resolve())
if __name__=="__main__":main()
