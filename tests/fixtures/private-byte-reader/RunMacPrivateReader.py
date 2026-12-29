#!/usr/bin/env python3
"""Own synthetic Mac ARM64 private-reader exact VM/WBC/native and live mode gate."""
import argparse,getpass,os,pathlib,select,shutil,subprocess,tempfile
def setup(root):
    raw=bytes([0,255,17,128])
    files={"good.bin":(raw,0o600),"readonly.bin":(raw,0o400),"unsafe.bin":(raw,0o644),
           "special.bin":(raw,0o4600),"acl.bin":(raw,0o600),"empty.bin":(b"",0o600),
           "large.bin":(b"A"*16385,0o600),"edge.bin":(b"G"*16384,0o600),
           "held.bin":(raw,0o600),"replacement.bin":(b"unsafe",0o644)}
    for name,(content,mode) in files.items():
        path=root/name;path.write_bytes(content);path.chmod(mode)
    assert (root/"special.bin").stat().st_mode&0o7000
    subprocess.run(["chmod","+a",getpass.getuser()+" allow read",str(root/"acl.bin")],check=True)
    assert (root/"acl.bin").stat().st_mode&0o077==0
    (root/"link.bin").symlink_to("good.bin")
    (root/"child").mkdir();inside=root/"child/inside.bin";inside.write_bytes(b"Z");inside.chmod(0o600)
def live(command,root):
    for filename in ("mode.bin","grow.bin"):
        p=root/filename;p.write_bytes(b"fake");p.chmod(0o600)
    proc=subprocess.Popen(command,cwd=root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        assert select.select([proc.stdout],[],[],5)[0] and proc.stdout.readline()=="held ready\n"
        (root/"mode.bin").chmod(0o644);(root/"grow.bin").write_bytes(b"Z"*16385)
        (root/"changed.marker").write_text("operator fixture")
        out,err=proc.communicate(timeout=5)
        assert proc.returncode==0 and "mode/growth observed after open PASS" in out and not err,(proc.returncode,out,err)
        print(out.strip())
    finally:
        if proc.poll() is None:proc.kill();proc.wait()
def main():
    p=argparse.ArgumentParser();p.add_argument("wang",type=pathlib.Path);p.add_argument("--artifacts",type=pathlib.Path,required=True);p.add_argument("--resume-native",action="store_true")
    args=p.parse_args();wang=str(args.wang.resolve());art=args.artifacts.resolve()
    files=pathlib.Path(__file__).resolve().parent
    assert art.is_dir()
    main=art/"PrivateReader.test.wang";main.write_text((files/"PrivateReader.test.wang.txt").read_text())
    live_src=art/"PrivateReaderLive.wang";live_src.write_text((files/"PrivateReaderLive.wang.txt").read_text())
    if not args.resume_native:
        subprocess.run([wang,"check",str(main)],check=True)
        subprocess.run([wang,"build",str(main),"-o",str(art/"native-main")],check=True)
        subprocess.run([wang,"build",str(live_src),"-o",str(art/"native-live")],check=True)
    for mode in (("native",) if args.resume_native else ("VM","WBC","native")):
        with tempfile.TemporaryDirectory(prefix="wang-private-fixture-") as td:
            root=pathlib.Path(td);setup(root)
            if mode=="native":command=[str(art/"native-main/PrivateReader_test")]
            else:
                test=root/"PrivateReader.test.wang";shutil.copyfile(main,test)
                command=[wang,"test",str(test),"--strict","-j","1"]
                if mode=="WBC":command.append("--wbc")
            print("private reader",mode,flush=True)
            subprocess.run(command,cwd=root,check=True,timeout=20)
    for mode in ("VM","native"):
        with tempfile.TemporaryDirectory(prefix="wang-private-live-") as td:
            root=pathlib.Path(td)
            command=[wang,"run",str(live_src)] if mode=="VM" else [str(art/"native-live/PrivateReaderLive")]
            live(command,root)
if __name__=="__main__":main()
