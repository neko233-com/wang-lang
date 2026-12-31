# scripts/package-1.1.0/Collect.py
import argparse, hashlib, shutil, tarfile, zipfile, json, re, stat
from Freeze import (P, VERSION, ROWS, EXTRAS, MAX_FILE, need, keys, exact, regular,
    digest, read, write, inventory, check_freeze, check_wasm, run_identity, archive_name, SDK_NAME, SDK_FILES, distinct_pairs, binary_identity)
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

def collect(fpath,wd,packages,out):
    f=check_freeze(fpath);w=check_wasm(f,fpath,wd);attempt=f["run_attempt"]
    expected_dirs={f"package-{t}-attempt-{attempt}" for t in ROWS}
    need(inventory(packages)==expected_dirs,"package artifact directory inventory")
    out.mkdir();receipts=[];assets={}
    for t in sorted(ROWS):
        p=f["policy"]["targets"][t];d=packages/f"package-{t}-attempt-{attempt}";name=archive_name(t)
        want_names={"receipt.json",name}
        if t=="x86_64-pc-windows-msvc":want_names.add(SDK_NAME)
        need(inventory(d)==want_names,"target artifact inventory")
        r=read(d/"receipt.json")
        need(keys(r,"format","source_commit","source_tree","freeze_sha256","run_id","run_attempt","version","target","runner","build_host","cwang","wasm","linker","build_args","build_exit","package_exit","payload","archive","functional_validation","installed_validation","sdk","binary_identity"),"package receipt schema")
        need(r["format"]=="wang-desktop-package/1" and all(r[k]==v for k,v in run_identity(f,fpath).items()),"package receipt source/run mismatch")
        need(r["version"]==VERSION and r["target"]==t and r["runner"]==p["runner"] and r["cwang"]=="0" and r["wasm"]==w and r["build_exit"]==0 and r["package_exit"]==0,"package build identity")
        need(r["functional_validation"]==r["installed_validation"]=="not_run_in_packaging","invalid functional status")
        b=r["build_host"];need(keys(b,"os","runner_arch","rustc") and b["os"]==p["os"] and b["runner_arch"]==p["arch"],"build host provenance")
        rust=f["policy"]["rust"];need(isinstance(b["rustc"],list) and {"host: "+p["host"],"release: "+rust["version"],"commit-hash: "+rust["commit"]}<=set(b["rustc"]),"Rust build provenance")
        tool=rust["version"]+"-"+p["host"]
        need(r["build_args"]==["rustup","run",tool,"cargo","build","--locked","--release","-p","wang-cli","-p","wang-host","--target",t,"-j2"],"build arguments mismatch")
        if p["os"]=="Linux":
            l=r["linker"];need(keys(l,"packages","gcc") and l["packages"]==p["musl"]["packages"] and info_ok(l["gcc"]) and l["gcc"]["sha256"]==p["musl"]["gcc_sha256"],"musl provenance")
        else:need(r["linker"] is None,"unexpected linker")
        payload=r["payload"];need(isinstance(payload,dict) and set(payload)==set(p["payload"]) and all(info_ok(x) for x in payload.values()),"payload inventory or hashes")
        actual=digest(d/name);need(r["archive"]=={"name":name,**actual},"archive bytes mismatch")
        if not name.endswith(".msi"):tar_inventory(d/name,payload,t,r["binary_identity"])
        else:need(r["binary_identity"]=={},"MSI must use existing sealed PE packer guard")
        # MSI custody consists of existing packer success and exact sealed stage manifest plus archive digest; no MSI installation/extraction.
        need(name not in assets,"duplicate output");shutil.copyfile(d/name,out/name);need(digest(out/name)==actual,"package copy changed")
        assets[name]=actual
        if t=="x86_64-pc-windows-msvc":
            sdk=sdk_inventory(d/SDK_NAME,r,f,p);shutil.copyfile(d/SDK_NAME,out/SDK_NAME);need(digest(out/SDK_NAME)=={k:sdk[k] for k in ("bytes","sha256")},"SDK archive copy changed");assets[SDK_NAME]=digest(out/SDK_NAME)
        else:need(r["sdk"] is None,"unexpected desktop SDK")
        receipts.append(r)
    for rel in EXTRAS:
        src=P(rel);leaf=src.name;need(leaf not in assets and digest(src)==f["files"][rel],"installer/LICENSE custody")
        shutil.copyfile(src,out/leaf);need(digest(out/leaf)==f["files"][rel],"extra copy changed");assets[leaf]=digest(out/leaf)
    manifest={"format":"wang-desktop-packages/1","version":VERSION,**run_identity(f,fpath),"wasm":w,"package_builds":5,"required_desktop_sdk_builds":1,
        "functional_validation":"separate_receipts_not_run_here","targets":receipts,"assets":assets}
    write(out/"package-manifest.json",manifest);assets["package-manifest.json"]=digest(out/"package-manifest.json")
    with (out/"SHA256SUMS").open("x",encoding="ascii",newline="\n") as fd:
        for leaf in sorted(assets):fd.write(assets[leaf]["sha256"]+"  "+leaf+"\n")
    need(inventory(out)==set(assets)|{"SHA256SUMS"},"final output inventory")
def main():
    a=argparse.ArgumentParser();a.add_argument("freeze",type=P);a.add_argument("wasm",type=P);a.add_argument("packages",type=P);a.add_argument("out",type=P);q=a.parse_args()
    collect(q.freeze.resolve(),q.wasm.resolve(),q.packages.resolve(),q.out.resolve())
if __name__=="__main__":main()
