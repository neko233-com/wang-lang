#!/usr/bin/env python3
"""Small native test build A/B: shared Apple Clang runtime versus ordinary per-output runtime."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import tempfile
import time

ROOT=Path(__file__).resolve().parents[1]
H=runpy.run_path(str(ROOT/"scripts/verify-utf8-corpus.py"))
require,run,digest_file=(H[k] for k in ("require","run","digest_file"))
def sources(count):
    return {f"Case{n}.test.wang":
    f'@Test\nfn NativeRuntimeCase{n}() {{\n const bytes = Bytes.New(4);\n bytes[0]={n};\n AssertEq(bytes.Get(0), {n});\n Io.Println("native runtime {n}");\n}}\n'
    for n in range(1,count+1)}


def test_native(cli,root,env,jobs,count):
    start=time.perf_counter_ns()
    code,out,err=run([str(cli),"test",".","--native","--strict","--verbose","-j",str(jobs)],root,env,90)
    ms=(time.perf_counter_ns()-start)/1e6
    require(code==0,f"native suite failed {out[-1000:]!r} / {err[-1000:]!r}")
    identities=re.findall(rb"^test (NativeRuntimeCase[0-9]+) \.\.\. ok$",out,re.MULTILINE)
    require(sorted(identities)==[f"NativeRuntimeCase{n}".encode() for n in range(1,count+1)],f"native case identity mismatch: {out!r}")
    require(re.findall(rb"^native runtime [0-9]+$",out,re.MULTILINE)==[f"native runtime {n}".encode() for n in range(1,count+1)],f"native output mismatch: {out!r}")
    require(f"native: {count} passed, 0 failed, 0 unsupported, {count} file(s)".encode() in out,"native summary mismatch")
    trace=[line for line in err.decode("utf-8",errors="replace").splitlines() if line.startswith("[timing]")]
    return {"wallMs":round(ms,3),"ordinaryRuntimeCompiles":sum(line.startswith("[timing] hosted-runtime-c=compiled") for line in trace),
            "sharedRuntimeCompiles":sum(line=="[timing] macos-test-runtime=compiled" for line in trace),
            "sharedRuntimeUses":sum(line=="[timing] macos-test-runtime=hit" for line in trace),
            "trace":trace}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--compiler",type=Path,required=True);p.add_argument("--compiler-sha256",required=True)
    p.add_argument("--compare",action="store_true",help="same compiler disable sharing versus default, require actual compile counts")
    p.add_argument("--files",type=int,choices=(3,8),default=3)
    p.add_argument("--jobs",type=int,choices=(1,2,4),default=1)
    p.add_argument("--reverse",action="store_true",help="reverse on/off timing order")
    p.add_argument("--expect-fallback",action="store_true",help="prove default threshold stays on ordinary lane")
    p.add_argument("--check-custom-compiler",action="store_true",help="verify explicit CC path uses ordinary route")
    a=p.parse_args();cli=a.compiler.resolve(strict=True)
    require(not a.reverse or a.compare,"reverse requires comparison")
    require(not a.expect_fallback or a.compare,"fallback comparison requires --compare")
    require(not a.check_custom_compiler or a.compare,"custom compiler proof requires comparison")
    require(os.name=="posix" and os.uname().sysname=="Darwin" and os.uname().machine=="arm64","Mac arm64 gate only")
    require(digest_file(cli)==a.compiler_sha256,"compiler SHA mismatch")
    results={"format":"wang-native-runtime-speed/1","compiler":a.compiler_sha256,
        "fixture":{"files":a.files,"jobs":a.jobs,"sha256":hashlib.sha256("".join(sources(a.files)[k] for k in sorted(sources(a.files))).encode()).hexdigest()}}
    with tempfile.TemporaryDirectory(prefix="wang-native-runtime-speed-") as tmp:
        work=Path(tmp).resolve()
        env=os.environ.copy();env.update({"WANG_HOME":str(work/"home"),"TMPDIR":str(work),"WANG_AOT_TIMING":"1"})
        env.pop("WANG_MACOS_TEST_RUNTIME_REUSE",None)
        modes=(["default","disabled"] if a.reverse else ["disabled","default"]) if a.compare else ["baseline"]
        if a.check_custom_compiler:modes.append("custom")
        for mode in modes:
            root=work/mode;root.mkdir()
            for name,source in sources(a.files).items():(root/name).write_text(source,encoding="utf-8")
            selected=dict(env,WANG_SANDBOX=str(root))
            if mode=="disabled":selected["WANG_MACOS_TEST_RUNTIME_REUSE"]="0"
            if mode=="custom":selected["CC"]="/usr/bin/cc"
            results[mode]=test_native(cli,root,selected,a.jobs,a.files)
        if a.compare:
            disabled=results["disabled"];enabled=results["default"]
            require(disabled["ordinaryRuntimeCompiles"]==2*a.files and disabled["sharedRuntimeCompiles"]==0,"disable must retain two ordinary runtime C compilations per output")
            if a.expect_fallback:
                require(enabled["ordinaryRuntimeCompiles"]==2*a.files and enabled["sharedRuntimeCompiles"]==0 and enabled["sharedRuntimeUses"]==0,f"default threshold must preserve ordinary lane: {enabled}")
            else:
                require(enabled["ordinaryRuntimeCompiles"]==0 and enabled["sharedRuntimeCompiles"]==2 and enabled["sharedRuntimeUses"]==a.files,f"default must compile two shared C objects and use every output: {enabled}")
            if a.check_custom_compiler:
                custom=results["custom"]
                require(custom["ordinaryRuntimeCompiles"]==2*a.files and custom["sharedRuntimeCompiles"]==0 and custom["sharedRuntimeUses"]==0,"explicit custom CC must use ordinary route")
        require(digest_file(cli)==a.compiler_sha256,"compiler changed")
    print(json.dumps(results,separators=(",",":")))


if __name__=="__main__":
    main()
