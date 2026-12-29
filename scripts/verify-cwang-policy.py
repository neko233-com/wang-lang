#!/usr/bin/env python3
"""Bounded CWANG policy smoke; no native external tool unless --hosted-control."""
import argparse, hashlib, json, os, platform, subprocess, tempfile
from pathlib import Path

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("--wang",required=True,type=Path)
    ap.add_argument("--sha256",required=True)
    ap.add_argument("--expect-macos-unsupported",action="store_true")
    ap.add_argument("--hosted-control",action="store_true")
    a=ap.parse_args()
    wang=a.wang.resolve(strict=True)
    digest=hashlib.sha256(wang.read_bytes()).hexdigest()
    if digest!=a.sha256:raise SystemExit("compiler digest mismatch")
    if a.hosted_control and platform.system()!="Darwin":raise SystemExit("hosted control currently Mac-only")
    results=[]
    with tempfile.TemporaryDirectory(prefix="wang-cwang-policy-") as temp:
        root=Path(temp)
        pure=root/"Pure.wang";pure.write_text('fn main(){const p=Ptr.Alloc(8);Ptr.StoreI32(p,73);AssertEq(Ptr.LoadI32(p),73);Ptr.Free(p);Io.Println("pure pointer PASS");}')
        lib="/usr/lib/libSystem.B.dylib" if platform.system()=="Darwin" else "wang-stock-must-not-load-this-library"
        ptr=root/"ExternalPtr.wang";ptr.write_text(f'fn main(){{const p=Ptr.Resolve("{lib}","getpid");Assert(!Ptr.IsNull(p));Assert(Ptr.CallI32(p)>0);Io.Println("explicit ffi PASS");}}')
        ext=root/"ExternalLib.wang";ext.write_text(f'fn main(){{const p=Lib.Open("{lib}");const f=Lib.Sym(p,"getpid");Assert(Ptr.CallI32(f)>0);Lib.Close(p);Io.Println("explicit lib PASS");}}')
        pkg=root/"Hooks";pkg.mkdir()
        (pkg/"wang.toml").write_text('[package]\nname="stock-hooks"\nentry="Main.wang"\n[build]\nbefore="Hook.wang"\nafter="Hook.wang"\non_fail="Hook.wang"\n')
        (pkg/"Main.wang").write_text('pub fn Answer()->int64{return 73;} fn main(){Io.Println("main");}')
        marker="stock-hook-marker"
        (pkg/"Hook.wang").write_text(f'fn main(){{Io.Println("{marker}");}}')
        (pkg/"Only.test.wang").write_text('@Test fn TestOnly(){AssertEq(1,1);}')
        def run(name,mode,args,success,contains,out=None,extra=None,forbid_marker=False):
            env=os.environ.copy()
            if mode is None:env.pop("CWANG",None)
            else:env["CWANG"]=mode
            if extra:env.update(extra)
            q=subprocess.run([str(wang),*[str(x) for x in args]],env=env,capture_output=True,text=True,timeout=30)
            log=q.stdout+"\n"+q.stderr
            if (q.returncode==0)!=success or contains not in log or (forbid_marker and marker in log) or (out and not success and out.exists()):
                raise RuntimeError(f"{name} unexpected result {q.returncode}: {log[-1600:]}")
            results.append({"name":name,"mode":mode,"exit":q.returncode,"ok":True})
        run("pure-pointer-vm","0",["run",pure],True,"pure pointer PASS")
        run("ptr-resolve-vm-deny","0",["run",ptr],False,"CWANG=1")
        run("lib-open-vm-deny","0",["run",ext],False,"CWANG=1")
        run("default-pure-pointer-vm",None,["run",pure],True,"pure pointer PASS")
        run("default-external-ptr-deny",None,["run",ptr],False,"CWANG=1")
        run("default-external-lib-deny",None,["run",ext],False,"CWANG=1")
        for t in ("linux","windows"):
            out=root/("ffi-"+t)
            run("ptr-native-deny-"+t,"0",["build-bin",ptr,"--target",t,"--out",out],False,"CWANG=1",out)
            default_out=root/("default-ffi-"+t)
            run("default-ptr-native-deny-"+t,None,["build-bin",ptr,"--target",t,"--out",default_out],False,"CWANG=1",default_out)
        for command in ("build-bin","build"):
            out=root/("hook-"+command)
            run("native-hook-deny-"+command,"0",[command,pkg,"--target","linux","--out",out],False,"lifecycle hooks",out,forbid_marker=True)
        for option in ("--session","--publish-new"):
            out=root/option[2:]
            run("generation-deny-"+option[2:],"0",["build-bin",pkg,option,"--out",out],False,"generation sessions/publication",out,forbid_marker=True)
        out=root/"invalid"
        run("invalid-session-deny","invalid",["build-bin",pkg,"--session","--out",out],False,"exactly 0 or 1",out,forbid_marker=True)
        if a.expect_macos_unsupported:
            out=root/"mac"
            run("mac-stock-unsupported","0",["build-bin",pure,"--target","macos","--out",out],False,"not implemented",out)
            run("native-test-before-hooks","0",["test",pkg,"--native","--strict"],False,"not implemented",forbid_marker=True)
        out=root/"ordinary"
        run("ordinary-build-stock","0",["build",pure,"--target","linux","--out",out],True,"wang-aot: wrote")
        artifact=root/"hook.wanglib"
        run("pure-wbc-lifecycle-unchanged","0",["build-lib",pkg,"--out",artifact],True,marker)
        if not artifact.is_file():raise RuntimeError("missing WBC artifact")
        if a.hosted_control:
            run("ptr-vm-hosted","1",["run",ptr],True,"explicit ffi PASS")
            run("lib-vm-hosted","1",["run",ext],True,"explicit lib PASS")
            wrapper=root/"cc.sh";cc_log=root/"cc.log"
            wrapper.write_text('#!/bin/sh\nprintf "hosted-driver\\n" >> "$WANG_PROOF_CC_LOG"\nexec /usr/bin/clang "$@"\n')
            wrapper.chmod(0o700)
            out=root/"hosted"
            run("native-hosted-build","1",["build-bin",ptr,"--target","macos","--out",out],True,"wang-aot: wrote",extra={"CC":str(wrapper),"WANG_PROOF_CC_LOG":str(cc_log)})
            q=subprocess.run([str(out/"ExternalPtr")],capture_output=True,text=True,timeout=10)
            if q.returncode or "explicit ffi PASS" not in q.stdout or not cc_log.exists():raise RuntimeError("hosted FFI run failed")
            results.append({"name":"native-hosted-ffi","mode":"1","exit":q.returncode,"driver_calls":len(cc_log.read_text().splitlines()),"ok":True})
    print(json.dumps({"format":"wang-cwang-policy/1","compiler_sha256":digest,"passed":len(results),"results":results},sort_keys=True))
if __name__=="__main__":main()
