#!/usr/bin/env python3
"""Maintainer-only release asset generation. Never invoked by Wang itself.

Use explicitly selected, already installed release tools and target archives.
No downloads or implicit tool discovery. Output must be a new directory.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
SRC=ROOT/"crates/wang-aot/src"
NAMES=("runtime.c","runtime_types.c","log_runtime.c","linux_stock_start.c","linux_stock_slots.S","linux_stock_seal.c")
INCLUDE=re.compile(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"')
STEM="runtime-x64-linux-musl"
def sha(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""): h.update(b)
    return h.hexdigest()
def file(p):
    p=Path(p)
    if not p.is_absolute() or not p.is_file():raise ValueError("release inputs must be existing absolute files")
    return p.resolve(strict=True)
def source_closure():
    pending=list(NAMES); result={}
    while pending:
        name=pending.pop()
        if name in result:continue
        if name in (".","..") or not re.fullmatch(r"[A-Za-z0-9_.-]+",name):raise ValueError("unsupported include name")
        b=(SRC/name).read_bytes();result[name]=b
        pending.extend(x.decode() for x in INCLUDE.findall(b))
    return result
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("zig","lld","crt","libc","compiler-rt","zig-license","musl-license"):
        p.add_argument("--"+n,required=True,type=file)
    p.add_argument("--lld-support",action="append",default=[],type=file,help="explicit dependent release tool binary (if any)")
    p.add_argument("--output",required=True,type=Path)
    a=p.parse_args()
    a.output.mkdir(parents=False,exist_ok=False)
    placed=[]
    try:
        with tempfile.TemporaryDirectory(prefix=".build-",dir=a.output) as raw:
            w=Path(raw)
            source=source_closure()
            for n,b in source.items(): (w/n).write_bytes(b)
            (w/"base.c").write_bytes(source["runtime.c"]+b"\n"+source["log_runtime.c"])
            (w/"types.c").write_bytes(source["runtime_types.c"])
            env=os.environ.copy()
            env.pop("ZIG_GLOBAL_CACHE_DIR",None);env.pop("ZIG_LOCAL_CACHE_DIR",None)
            env["ZIG_GLOBAL_CACHE_DIR"]=str(w/"global-cache")
            env["ZIG_LOCAL_CACHE_DIR"]=str(w/"local-cache")
            env["SOURCE_DATE_EPOCH"]="0"
            def run(args): subprocess.run([str(x) for x in args],cwd=w,env=env,check=True)
            def version(args):return subprocess.check_output([str(x) for x in args],cwd=w,env=env,text=True).strip()
            zv=version([a.zig,"version"])
            lv=version([a.lld,"-flavor","gnu","--version"])
            for orig,dest in (("base.c","base.o"),("types.c","types.o")):
                run([a.zig,"cc","-target","x86_64-linux-musl","-O2","-DNDEBUG","-fPIE","-c",orig,"-o",dest])
            run([a.zig,"cc","-target","x86_64-linux-musl","-O2","-fPIE","-c","linux_stock_start.c","-o","start.o"])
            run([a.zig,"cc","-target","x86_64-linux-musl","-c","linux_stock_slots.S","-o","slots.o"])
            run([a.zig,"cc","-target","x86_64-linux-musl","-O2","-fPIE","-ffreestanding","-fno-stack-protector","-fno-builtin","-c","linux_stock_seal.c","-o","seal.o"])
            # Link only explicit target startup and static archives. The
            # resulting ELF is an asset, not an end-user linker invocation.
            common=[a.lld,"-flavor","gnu","-m","elf_x86_64","-static","-pie","--image-base=0","-e","_start","--wrap=__libc_start_main","-z","now","-z","relro","--no-gc-sections","--strip-debug","-z","noexecstack","-z","separate-loadable-segments",
                    "--section-start=.wang_user_got=0x1000000","--section-start=.wang_user_rx=0x2000000","--section-start=.wang_user_r=0x4000000","--section-start=.wang_user_rw=0x6000000",
                    a.crt,"start.o","slots.o","seal.o","base.o","types.o","--start-group",a.libc,a.compiler_rt,"--end-group"]
            run(common+["--why-extract=why.tsv","-o","template"])
            run(common+["-o","template-repeat"])
            if (w/"template").read_bytes()!=(w/"template-repeat").read_bytes():raise ValueError("non-reproducible release link")
            if (w/"template").stat().st_size>2*1024*1024:raise ValueError("unexpected release asset size")
            if source_closure()!=source:raise ValueError("source changed during release build")
            image=(w/"template").read_bytes()
            if any(str(x).encode() in image for x in (Path.home(),w,ROOT)):raise ValueError("private maintainer path retained in template")
            digest=sha(w/"template")
            notices=(b"Stock Wang Linux executable runtime third-party notices\n\n"
                     b"Zig compiler-rt code (Zig distribution license):\n"+a.zig_license.read_bytes()
                     +b"\n\nmusl libc and startup code (same Zig distribution):\n"+a.musl_license.read_bytes())
            if notices!=(ROOT/"crates/wang-aot/assets/stock-linux-NOTICES.txt").read_bytes():raise ValueError("ordinary release notices differ from verified input")
            (w/"notices").write_bytes(notices)
            (w/"sources").write_text("".join(f"{hashlib.sha256(b).hexdigest()}  {n}\n" for n,b in sorted(source.items())),encoding="ascii")
            (w/"sha").write_text(digest+"\n",encoding="ascii")
            inputs={"zig":sha(a.zig),"lld":sha(a.lld),"rcrt1.o":sha(a.crt),"libc.a":sha(a.libc),"libcompiler_rt.a":sha(a.compiler_rt),
                    "zig-license":sha(a.zig_license),"musl-license":sha(a.musl_license)}
            for i,x in enumerate(a.lld_support):inputs[f"lld-support-{i}:{x.name}"]=sha(x)
            counts={"libc.a":0,"libcompiler_rt.a":0}
            for row in (w/"why.tsv").read_text().splitlines()[1:]:
                fields=row.split("\t")
                if len(fields)>=2:
                    for k in counts:
                        if k+"(" in fields[1]:counts[k]+=1
            receipt={"format":"wang-stock-linux-release/1","target":"x86_64-unknown-linux-musl","kind":"static-pie-relro-qualification",
                     "zig_version":zv,"lld_version":lv,"inputs_sha256":inputs,
                     "source_manifest_sha256":sha(w/"sources"),"renderer_sha256":sha(Path(__file__)),"notices_sha256":sha(w/"notices"),
                     "asset_sha256":digest,"asset_bytes":(w/"template").stat().st_size,
                     "archive_members_extracted":counts,"repeat_link_equal":True}
            (w/"receipt").write_text(json.dumps(receipt,sort_keys=True,indent=2)+"\n",encoding="utf-8")
            for orig,dest in (("template",STEM+".elf"),("sha",STEM+".sha256"),("sources",STEM+".sources"),("notices","stock-linux-NOTICES.txt"),("receipt",STEM+".release.json")):
                dest=a.output/dest
                shutil.copyfile(w/orig,dest);placed.append(dest)
            print(json.dumps(receipt,sort_keys=True))
    except Exception:
        for x in placed:x.unlink()
        try:a.output.rmdir()
        except OSError:pass
        raise
if __name__=="__main__":main()
