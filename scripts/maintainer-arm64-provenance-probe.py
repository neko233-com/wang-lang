#!/usr/bin/env python3
"""PRIVATE draft, unexecuted. First provenance probe only; never creates provider/release assets.
Run only after exact root/peer/CPU approval on a free public runner.
"""
import hashlib
import json
import os
import pathlib
import platform
import re
import selectors
import signal
import struct
import time
import shlex
import subprocess
import sys
import tarfile

P = pathlib.Path
ARCHIVES = {
    ("Linux", "x86_64"): ("zig-x86_64-linux-0.14.1", 49086504,
                          "24aeeec8af16c381934a6cd7d95c807a8cb2cf7df9fa40d359aa884195c4716c"),
    ("Linux", "aarch64"): ("zig-aarch64-linux-0.14.1", 44954692,
                           "f7a654acc967864f7a050ddacfaa778c7504a0eca8d2b678839c21eea47c992b"),
    ("Darwin", "arm64"): ("zig-aarch64-macos-0.14.1", 45903552,
                          "39f3dc5e79c22088ce878edc821dedb4ca5a1cd9f5ef915e9b3cc3053e8faefa"),
}
ZIG_SOURCE = "d03a147ea0a590ca711b3db07106effc559b0fc6"
# The probe is compiled/linked only, never executes or opens a socket.
PROBE = b"#include <winsock2.h>\nint main(void){WSADATA d; return WSAStartup(MAKEWORD(2,2),&d);}\n"
MAX_INPUT = 64 * 1024 * 1024
MAX_TRANSCRIPT = 4 * 1024 * 1024
MAX_ARCHIVE = 512 * 1024 * 1024
MAX_MEMBERS = 30000
MAX_AR_MEMBERS = 20000
SOURCE_BLOBS = {
    'LICENSE':'9ce01373c89082fd81e8ea0793aab0978140526b',
    'lib/libc/mingw/COPYING':'28fa9514c036c2ae6a545fc9fe75c37baecf596d',
    'lib/libc/mingw/lib-common/ws2_32.def.in':'b49c4b87d3b2b83d0fe164f54fec23316df02925',
    'lib/libc/mingw/crt/crtexe.c':'328cc305b9b805f84930f59c2ad8e1f25f532ee1',
    'lib/libc/mingw/lib-common/kernel32.def.in':'2b7fffc7a159d3ffe0a7514ea56141bcd8d95f00',
    'lib/libc/mingw/lib-common/bcrypt.def':'6d158f492d769c45ba016373b6f094e69040701b',
    'lib/libc/mingw/lib-common/ucrtbase-common.def.in':'69052d68675bc4f1169da78a222c6ed538e6bb51',
    'lib/libc/mingw/lib-common/api-ms-win-crt-private-l1-1-0.def.in':'2f6df079350d0be476860e65585e3a980aa8146b',
    'lib/compiler_rt.zig':'c8da59eb5f0caca3bafc9f54ad93535bcede2bc2',
}

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def sha(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for b in iter(lambda: f.read(1024 * 1024), b""):
            h.update(b)
    return h.hexdigest()

def evidence(path, cap=MAX_INPUT):
    require(path.is_file() and not path.is_symlink() and 0 < path.stat().st_size <= cap,
            "unexpected bootstrap input size/type: " + path.name)
    return {"bytes": path.stat().st_size, "sha256": sha(path)}

def put(path, data):
    with path.open("xb") as f:
        f.write(data)

def serialize(path, value):
    put(path, (json.dumps(value, indent=2, sort_keys=True) + "\n").encode())

def raw_log_copy(log, evidence_dir, label):
    data = log.read_bytes()
    require(len(data) <= MAX_TRANSCRIPT, "unexpected transcript bound")
    put(evidence_dir / (label + ".log"), data)

def run(args, cwd, env, log, timeout, evidence_dir, label):
    deadline=time.monotonic()+timeout
    count=0;overflow=False
    with log.open("xb") as fd:
        p=subprocess.Popen(list(map(str,args)),cwd=cwd,env=env,stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT,start_new_session=True)
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(p.stdout,selectors.EVENT_READ)
                while True:
                    left=deadline-time.monotonic()
                    require(left>0,"probe deadline")
                    require(selector.select(left),"probe deadline")
                    data=os.read(p.stdout.fileno(),65536)
                    if not data:break
                    room=MAX_TRANSCRIPT-count
                    fd.write(data[:room]);count+=min(room,len(data))
                    if len(data)>room:
                        overflow=True;raise RuntimeError("probe transcript truncated at explicit bound")
            require(p.wait(timeout=max(1,deadline-time.monotonic()))==0,"probe command failed")
        except BaseException:
            # The owned group can still hold the pipe after its leader exits.
            try:os.killpg(p.pid,signal.SIGKILL)
            except ProcessLookupError:pass
            p.wait(timeout=10)
            raise
        finally:
            p.stdout.close();fd.flush()
            raw_log_copy(log,evidence_dir,label)
            if overflow:serialize(evidence_dir/(label+".truncated.json"),{"prefix_bytes":count,"complete":False})
    return log.read_text(encoding="utf-8",errors="strict")

def git_blob(b):
    return hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()

def object_role(b):
    if len(b)>=20 and b[:2]==b"\x64\xaa":
        require(int.from_bytes(b[2:4],"little")>0,"empty AA64 COFF object")
        return "coff"
    require(len(b)>=20 and b[:4]==b"\0\0\xff\xff" and b[6:8]==b"\x64\xaa",
            "non-AA64 native/import member")
    version=int.from_bytes(b[4:6],"little")
    if version==0:
        require(int.from_bytes(b[12:16],"little")<=len(b)-20,"short import extent")
        return "short-import"
    require(version==2 and len(b)>=56,"unsupported AA64 big object")
    return "bigobj"

def coff_diagnostic(b, role):
    # Bounded metadata only, not a full COFF verifier; never return member bytes.
    stamp=int.from_bytes(b[4:8] if role=="coff" else b[8:12],"little")
    if role=="coff":
        count=int.from_bytes(b[2:4],"little")
        start=20+int.from_bytes(b[16:18],"little")
    elif role=="bigobj":
        count=int.from_bytes(b[44:48],"little")
        start=56
    else:
        count=0;start=0
    section_hash=hashlib.sha256();debug=0;hashed=0
    bounded=count<=4096 and start+count*40<=len(b)
    if bounded:
        for i in range(count):
            row=b[start+i*40:start+(i+1)*40]
            name=row[:8].rstrip(b"\0")
            size=int.from_bytes(row[16:20],"little");off=int.from_bytes(row[20:24],"little")
            debug+=int(name.startswith(b".debug"))
            section_hash.update(row)
            if size and off and off<=len(b) and size<=len(b)-off and size<=len(b)-hashed:
                section_hash.update(hashlib.sha256(b[off:off+size]).digest());hashed+=size
            elif size and off:
                bounded=False
    tokens=(b"/rebuild/global/tmp/",b"/rebuild/local/tmp/",b"\\rebuild\\global\\tmp\\",b"\\rebuild\\local\\tmp\\")
    return {"timestamp":stamp,"section_count":count,"bounded_sections":bounded,
            "ordered_section_sha256":section_hash.hexdigest(),"named_debug_sections":debug,
            "temporary_path_tokens":sum(b.count(token) for token in tokens)}

def native_graph(path):
    data=path.read_bytes();require(len(data)<=MAX_INPUT,"native archive bound")
    counts={"coff":0,"short-import":0,"bigobj":0};h=hashlib.sha256()
    if not data.startswith(b"!<arch>\n"):
        role=object_role(data);counts[role]=1;h.update(data)
        return {"container":"object","members":counts,"member_digest":h.hexdigest(),
                "object_diagnostic":coff_diagnostic(data,role)}
    pos=8;index=0
    headers=hashlib.sha256();special=hashlib.sha256();content=hashlib.sha256()
    object_meta=hashlib.sha256();named_debug=0;temp_paths=0;nonzero_stamps=0;unbounded=0
    while pos<len(data):
        require(index<MAX_AR_MEMBERS and pos+60<=len(data),"archive member bound")
        header=data[pos:pos+60]
        require(header[58:60]==b"`\n","archive member header")
        rawname=header[:16].rstrip(b" ")
        rawsize=header[48:58].strip()
        require(rawsize.isdigit(),"archive member size")
        size=int(rawsize);start=pos+60;end=start+size
        require(end<=len(data),"archive member extent")
        body=data[start:end]
        headers.update(header)
        if rawname in (b"/",b"//"):
            special.update(rawname+b"\0"+str(size).encode()+b"\0"+hashlib.sha256(body).digest())
        else:
            require(not rawname.startswith(b"#1/"),"unsupported BSD archive name")
            if rawname.startswith(b"/"):require(rawname[1:].isdigit(),"unsupported archive metadata")
            role=object_role(body);counts[role]+=1
            h.update((str(index)+":"+str(start)+":"+str(size)+":"+role+":").encode())
            h.update(hashlib.sha256(body).hexdigest().encode()+b"\n")
            content.update((str(index)+":"+str(size)+":"+role+":").encode())
            content.update(hashlib.sha256(body).hexdigest().encode()+b"\n")
            diagnostic=coff_diagnostic(body,role)
            object_meta.update(json.dumps(diagnostic,sort_keys=True,separators=(",",":")).encode()+b"\n")
            named_debug+=diagnostic["named_debug_sections"]
            temp_paths+=diagnostic["temporary_path_tokens"]
            nonzero_stamps+=int(diagnostic["timestamp"]!=0)
            unbounded+=int(not diagnostic["bounded_sections"])
        pos=end+(size&1);index+=1
    require(pos==len(data) and sum(counts.values())>0,"empty or malformed native archive")
    return {"container":"ar","members":counts,"member_digest":h.hexdigest(),
            "ordered_headers_sha256":headers.hexdigest(),"ordered_special_sha256":special.hexdigest(),
            "ordered_content_sha256":content.hexdigest(),
            "ordered_object_diagnostic_sha256":object_meta.hexdigest(),"named_debug_sections":named_debug,
            "temporary_path_tokens":temp_paths,"nonzero_object_timestamps":nonzero_stamps,
            "unbounded_object_section_diagnostics":unbounded}

def pe_identity(b):
    require(64<=len(b)<=MAX_INPUT and b[:2]==b"MZ","bounded DOS header")
    pe=int.from_bytes(b[60:64],"little")
    require(pe+24<=len(b) and b[pe:pe+6]==b"PE\0\0\x64\xaa","AA64 PE")
    _,sections,_,_,_,opt,flags=struct.unpack_from("<HHIIIHH",b,pe+4)
    require(1<=sections<=96 and opt>=112 and pe+24+opt+40*sections<=len(b)
            and b[pe+24:pe+26]==b"\x0b\x02" and flags&2 and not flags&0x2000,"PE32+ executable role")
    entry=int.from_bytes(b[pe+40:pe+44],"little");mapped=False
    table=pe+24+opt
    for i in range(sections):
        at=table+40*i;virtual,rva,raw,off=struct.unpack_from("<IIII",b,at+8)
        flags=int.from_bytes(b[at+36:at+40],"little")
        require(off<=len(b) and raw<=len(b)-off,"PE section raw extent")
        if entry and rva<=entry<rva+min(virtual,raw) and flags&0x20000000:mapped=True
    require(mapped,"PE entry not in executable file-backed section")
    return {"machine":"AA64","format":"PE32+","role":"executable","sections":sections,"entry_rva":entry}

def linked_inputs(trace, rebuild_root, official_tool_root):
    """Read only, never execute transcript strings. New grammar must be reviewed on refusal."""
    found = []
    for line in trace.splitlines():
        if "lld-link" not in line:
            continue
        try:
            args = shlex.split(line)
        except ValueError:
            continue
        if args and (args[0] == "lld-link" or (len(args) > 1 and args[1] == "lld-link")):
            found.append(args)
    require(len(found) == 1, "expected one unambiguous actual lld-link transcript")
    args = found[0]
    require(len(args)<=1024 and all(len(a)<=4096 for a in args),"selected linker argv bound")
    require(sum(a.upper()=="-BREPRO" for a in args)==1,"expected actual deterministic COFF linker flag")
    require(not any(a.upper()=="-DEBUG" or a.upper().startswith(("-DEBUG:","-PDB:","-PDBALTPATH:")) for a in args),
            "actual COFF driver did not select the stripped producer profile")
    files = [];total=0
    for arg in args[args.index("lld-link") + 1:]:
        require(not arg.startswith("@"), "response file requires explicit reviewed producer")
        if arg.upper().startswith("-IMPLIB:"):continue
        if not arg.lower().endswith((".obj", ".o", ".lib", ".a")):
            continue
        p = P(arg)
        require(p.is_absolute() and p.is_file() and not p.is_symlink()
                and (p.resolve().is_relative_to(rebuild_root) or p.resolve().is_relative_to(official_tool_root)),
                "selected input outside current fresh rebuild or official tool tree")
        require(str(p) not in [x["path"] for x in files], "duplicate selected native input")
        info=evidence(p);total+=info["bytes"]
        require(len(files)<128 and total<=256*1024*1024,"selected native input graph bound")
        files.append({"path": str(p), "name": p.name, **info, "native": native_graph(p)})
    names={x["name"].lower() for x in files}
    require({"crt2.obj","libmingw32.lib"} <= names and names.intersection({"compiler_rt.lib","compiler_rt.obj"})
            and names.intersection({"ws2_32.lib","libws2_32.a","libws2_32.dll.a"})
            and names.intersection({"probe.obj","probe.o"}),"missing exact selected probe/CRT/compiler_rt/Winsock input roles")
    return args, files

def main():
    require(sys.version_info >= (3, 12), "Python 3.12+ data-filter tar extraction required")
    require(len(sys.argv) == 4, "usage: probe.py <official-zig-archive> <new-owned-work-root> <owned-evidence>")
    archive, work, evidence_dir = map(P, sys.argv[1:])
    require(evidence_dir.is_absolute() and evidence_dir.is_dir() and not evidence_dir.is_symlink(),"ordinary evidence directory")
    label = (platform.system(), platform.machine())
    require(label in ARCHIVES, "approved cross-authoring host only (no Intel Mac)")
    stem, size, digest = ARCHIVES[label]
    require(archive.name == stem + ".tar.xz" and archive.is_file() and not archive.is_symlink()
            and archive.stat().st_size == size and sha(archive) == digest, "official Zig archive mismatch")
    require(work.is_absolute() and not work.exists() and not work.is_symlink()
            and re.fullmatch(r"[A-Za-z0-9_./-]+", str(work)), "new unambiguous owned root")
    work.mkdir(mode=0o700)
    work = work.resolve(strict=True)
    with tarfile.open(archive, "r:xz") as t:
        rows = t.getmembers()
        require(0 < len(rows) <= MAX_MEMBERS and sum(x.size for x in rows) <= MAX_ARCHIVE,
                "archive expansion bound")
        require(all(P(x.name).parts and P(x.name).parts[0] == stem for x in rows), "archive top root")
        t.extractall(work, filter="data")
    tool = work / stem
    zig = tool / "zig"
    labels = {}
    labels["zig"]=evidence(zig,256*1024*1024)
    for rel,blob in SOURCE_BLOBS.items():
        source=tool/rel;labels[rel]=evidence(source)
        require(git_blob(source.read_bytes())==blob,"official Zig source blob mismatch "+rel)
        labels[rel]["git_blob"]=blob
    reports = []
    for n in (1, 2):
        # Fresh independent physical cache trees at the same logical absolute path.
        # No bytes are edited or reused; the prior complete tree is retained under a new name.
        root = work / "rebuild"
        retained = work / ("probe" + str(n))
        require(not os.path.lexists(root) and not os.path.lexists(retained),"fresh same-path rebuild required")
        root.mkdir(mode=0o700)
        for part in ("home", "tmp", "local", "global"):
            (root / part).mkdir(mode=0o700)
        env = {"PATH": "/usr/bin:/bin", "HOME": str(root / "home"), "TMPDIR": str(root / "tmp"),
               "LANG": "C", "LC_ALL": "C", "ZIG_LOCAL_CACHE_DIR": str(root / "local"),
               "ZIG_GLOBAL_CACHE_DIR": str(root / "global"), "SOURCE_DATE_EPOCH": "0"}
        version = run([zig, "version"], root, env, root / "version.log", 20, evidence_dir, f"probe{n}-version")
        require(version.strip() == "0.14.1", "Zig version drift")
        put(root / "probe.c", PROBE)
        # Driver and selected target verified in public Zig source. No SDK path or C host tools.
        # Capture selected actual driver/linker invocation rather than inventing CRT archive order.
        out = root / "probe.exe"
        trace = run([zig, "cc", "-target", "aarch64-windows-gnu", "-O2", "-g0", "-v",
                     "-Wl,-s", "-ffile-prefix-map=" + str(root) + "=/wang/bootstrap", str(root / "probe.c"),
                     "-lws2_32", "-o", str(out)], root, env, root / "driver.log", 240, evidence_dir, f"probe{n}-driver")
        args, files = linked_inputs(trace, root, tool)
        image=evidence(out)
        b=out.read_bytes();require(len(b)==image["bytes"] and hashlib.sha256(b).hexdigest()==image["sha256"],"probe image changed")
        role=pe_identity(b)
        report={"build_root":str(root),"retained_root":str(retained),
                "raw_driver_log":evidence(root/"driver.log"),"probe_source":evidence(root/"probe.c"),
                "probe_image":image,"pe":role,"selected_link":args,"selected_inputs":files}
        serialize(evidence_dir/f"probe{n}-inspection.json",report)
        put(evidence_dir/f"probe{n}.exe",b)
        reports.append(report)
        root.rename(retained)
        require(not os.path.lexists(root) and retained.is_dir() and not retained.is_symlink(),"owned rebuild retirement failed")
    # A bootstrap difference is a diagnostic refusal, not a license to normalize away bytes.
    require(reports[0]["probe_image"] == reports[1]["probe_image"], "independent bootstrap images differ")
    def identity(r):
        return [(x["path"], x["name"], x["bytes"], x["sha256"], x["native"]) for x in r["selected_inputs"]]
    require(identity(reports[0]) == identity(reports[1]), "independent selected input graphs differ")
    serialize(evidence_dir / "BootstrapInspection.json", {
        "scope": "new explicitly stripped same-absolute-path independent rebuild provenance only; no cross-path/host reproducibility, provider/license completeness/asset or Windows execution claim",
        "author_host": list(label), "zig_archive": {"name": archive.name, "bytes": size, "sha256": digest},
        "zig_source_commit": ZIG_SOURCE, "tool_and_source": labels, "probe": reports,
    })

if __name__ == "__main__":
    try:main()
    except Exception as e:
        if len(sys.argv)==4:
            d=P(sys.argv[3]);
            if d.is_dir() and not d.is_symlink():serialize(d/"Failure.json",{"scope":"incomplete probe only; no provider or execution proof","error":str(e)[:1000]})
        raise
