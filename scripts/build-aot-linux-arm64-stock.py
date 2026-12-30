#!/usr/bin/env python3
"""Maintainer-only release asset generation. Never invoked by Wang itself.

Use explicitly selected, already installed release tools and target archives.
No downloads or implicit tool discovery. Output must be a new directory.
Private AArch64 candidate: explicit verified source/input receipts required.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, tempfile
from pathlib import Path

NAMES=("runtime.c","runtime_types.c","log_runtime.c","linux_stock_start.c","linux_stock_slots_aarch64.S","linux_stock_seal_aarch64.c")
INCLUDE=re.compile(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"')
STEM="runtime-arm64-linux-musl"
def sha(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""): h.update(b)
    return h.hexdigest()
def file(p):
    p=Path(p)
    if not p.is_absolute() or not p.is_file():raise ValueError("release inputs must be existing absolute files")
    return p.resolve(strict=True)
def source_closure(src):
    pending=list(NAMES); result={}
    while pending:
        name=pending.pop()
        if name in result:continue
        if name in (".","..") or not re.fullmatch(r"[A-Za-z0-9_.-]+",name):raise ValueError("unsupported include name")
        b=(src/name).read_bytes();result[name]=b
        pending.extend(x.decode() for x in INCLUDE.findall(b))
    return result
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("zig","lld","crt","libc","compiler-rt","zig-license","musl-license"):
        p.add_argument("--"+n,required=True,type=file)
    p.add_argument("--lld-support",action="append",default=[],type=file,help="explicit dependent release tool binary (if any)")
    p.add_argument("--source-root",required=True,type=Path)
    p.add_argument("--expected-source-hashes",required=True,type=file)
    p.add_argument("--expected-input-hashes",required=True,type=file)
    p.add_argument("--output",required=True,type=Path)
    a=p.parse_args()
    expected=json.loads(a.expected_input_hashes.read_text())
    measured={n:sha(getattr(a,n.replace("-","_"))) for n in ("zig","lld","crt","libc","compiler-rt","zig-license","musl-license")}
    for i,x in enumerate(a.lld_support):measured[f"lld-support-{i}:{x.name}"]=sha(x)
    if expected!=measured:raise ValueError("exact independently approved tool/archive input hashes required")
    if a.crt.read_bytes()[:7]!=b"\x7fELF\x02\x01\x01" or int.from_bytes(a.crt.read_bytes()[18:20],"little")!=183:raise ValueError("CRT not AArch64 ELF64")
    a.output.mkdir(parents=False,exist_ok=False)
    placed=[]
    try:
        with tempfile.TemporaryDirectory(prefix=".build-",dir=a.output) as raw:
            w=Path(raw)
            source=source_closure(a.source_root.resolve(strict=True))
            if {n:hashlib.sha256(b).hexdigest() for n,b in source.items()}!=json.loads(a.expected_source_hashes.read_text()):raise ValueError("frozen source closure differs")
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
                run([a.zig,"cc","-target","aarch64-linux-musl","-O2","-DNDEBUG","-fPIE","-c",orig,"-o",dest])
            run([a.zig,"cc","-target","aarch64-linux-musl","-O2","-fPIE","-c","linux_stock_start.c","-o","start.o"])
            run([a.zig,"cc","-target","aarch64-linux-musl","-c","linux_stock_slots_aarch64.S","-o","slots.o"])
            run([a.zig,"cc","-target","aarch64-linux-musl","-O2","-fPIE","-ffreestanding","-fno-stack-protector","-fno-builtin","-c","linux_stock_seal_aarch64.c","-o","seal.o"])
            # Link only explicit target startup and static archives. The
            # resulting ELF is an asset, not an end-user linker invocation.
            common=[a.lld,"-flavor","gnu","-m","aarch64linux","-static","-pie","--image-base=0","-e","_start","--wrap=__libc_start_main","-z","now","-z","relro","--no-gc-sections","--strip-debug","-z","noexecstack","-z","separate-loadable-segments","-z","max-page-size=65536","-z","common-page-size=65536",
                    "--section-start=.wang_user_got=0x1000000","--section-start=.wang_user_rx=0x2000000","--section-start=.wang_user_r=0x4000000","--section-start=.wang_user_rw=0x6000000",
                    a.crt,"start.o","slots.o","seal.o","base.o","types.o","--start-group",a.libc,a.compiler_rt,"--end-group"]
            run(common+["--why-extract=why.tsv","-o","template"])
            run(common+["-o","template-repeat"])
            if (w/"template").read_bytes()!=(w/"template-repeat").read_bytes():raise ValueError("non-reproducible release link")
            if (w/"template").stat().st_size>4*1024*1024:raise ValueError("unexpected release asset size")
            template=(w/"template").read_bytes()
            if len(template)<64 or template[:7]!=b"\x7fELF\x02\x01\x01" or int.from_bytes(template[16:18],"little")!=3 or int.from_bytes(template[18:20],"little")!=183:raise ValueError("output not AArch64 static PIE ELF")
            if {n:hashlib.sha256(b).hexdigest() for n,b in source_closure(a.source_root.resolve(strict=True)).items()}!=json.loads(a.expected_source_hashes.read_text()):raise ValueError("source drift during render")
            digest=sha(w/"template")
            notices=(b"Stock Wang Linux executable runtime third-party notices\n\n"
                     b"Zig compiler-rt code (Zig distribution license):\n"+a.zig_license.read_bytes()
                     +b"\n\nmusl libc and startup code (same Zig distribution):\n"+a.musl_license.read_bytes())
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
            receipt={"format":"wang-stock-linux-release/1","target":"aarch64-unknown-linux-musl","kind":"static-pie-relro-qualification","maximum_kernel_page":65536,
                     "zig_version":zv,"lld_version":lv,"inputs_sha256":inputs,
                     "source_manifest_sha256":sha(w/"sources"),"renderer_sha256":sha(Path(__file__)),"notices_sha256":sha(w/"notices"),
                     "asset_sha256":digest,"asset_bytes":(w/"template").stat().st_size,
                     "archive_members_extracted":counts,"repeat_link_equal":True}
            (w/"receipt").write_text(json.dumps(receipt,sort_keys=True,indent=2)+"\n",encoding="utf-8")
            for orig,dest in (("template",STEM+".elf"),("sha",STEM+".sha256"),("sources",STEM+".sources"),("notices","stock-linux-arm64-NOTICES.txt"),("receipt",STEM+".release.json")):
                dest=a.output/dest
                shutil.copyfile(w/orig,dest);placed.append(dest)
            print(json.dumps(receipt,sort_keys=True))
    except Exception:
        for x in placed:x.unlink()
        try:a.output.rmdir()
        except OSError:pass
        raise
if __name__=="__main__":main()
