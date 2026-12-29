#!/usr/bin/env python3
"""Crossbuild an exact five-PE SIMD receipt bundle; execution is separate."""
import argparse
import json
import os
from pathlib import Path
import runpy
import tempfile

ROOT=Path(__file__).resolve().parents[1]
FIXTURES=["SimdFloat32Canonical","SimdFloat32RawBits","SimdFloat32TailWindows",
          "SimdInt32TailPackets","SimdLanePermutation"]
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
run,require,digest,digest_file=(H[k] for k in ("run","require","digest","digest_file"))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True)
    p.add_argument("--compiler-sha256",required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args(); cli=a.compiler.resolve(strict=True); target=a.output.absolute()
    require(os.name=="posix","Use the POSIX crossbuild preparer and the actual Win runner separately")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    require(not target.exists(),"output must be a new directory")
    with tempfile.TemporaryDirectory(prefix="wang-simd-win-proof-") as tmp:
        work=Path(tmp).resolve()
        env=os.environ.copy()
        env.update({"WANG_SANDBOX":str(work),"TMPDIR":str(work),"WANG_HOME":str(work/"home")})
        bundle=work/"bundle"; bundle.mkdir(); rows=[]
        for name in FIXTURES:
            source=ROOT/"tests"/(name+".test.wang")
            local=work/(name+".wang"); local.write_bytes(source.read_bytes())
            code,out,err=run([str(cli),"run",str(local)],work,env)
            require(code==0 and not err and len(out)<=4096,f"source {name}: {err[:300]!r}")
            dst=work/(name+"-out")
            code,stdout,stderr=run([str(cli),"build",str(local),"--target","x86_64-pc-windows-msvc","--no-plugins","-o",str(dst)],work,env,60)
            require(code==0,f"Win PE {name}: {stdout[-300:]!r} / {stderr[-300:]!r}")
            pack=json.loads((dst/"wang.pack.json").read_text())
            exe=(dst/pack["retention"]["image"]["file"]).resolve()
            require(pack["target"]=="bin-aot" and exe.parent==dst and exe.is_file(),"invalid PE package")
            b=exe.read_bytes(); at=int.from_bytes(b[0x3c:0x40],"little")
            require(len(b)<=1048576 and b[:2]==b"MZ" and b[at:at+6]==b"PE\0\0\x64\x86","wrong PE architecture")
            (bundle/(name+".exe")).write_bytes(b); (bundle/(name+".expected")).write_bytes(out)
            rows.append({"name":name,"sourceSha256":digest_file(local),"exeSha256":digest(b),"stdoutSha256":digest(out),
                         "stdoutBytes":len(out),"exeBytes":len(b)})
        require(digest_file(cli)==a.compiler_sha256,"compiler changed during crossbuild")
        (bundle/"simd-receipt.json").write_text(json.dumps({"compilerSha256":a.compiler_sha256,"cases":rows},indent=2)+"\n")
        # Only allocate the bounded, deliberately new output after all five successful crosslinks.
        target.mkdir()
        for file in bundle.iterdir():
            (target/file.name).write_bytes(file.read_bytes())
    print(f"Prepared {len(rows)} Win64 PE artifacts, crosslink only; run the actual host verifier separately")


if __name__=="__main__":
    main()
