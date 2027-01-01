#!/usr/bin/env python3
"""Maintainer-only authenticated Windows ARM64 Rust archive custody. Never executes PE."""
import hashlib, importlib.util, io, json, os, re, shutil, ssl, subprocess, sys, tarfile, tomllib, urllib.request, lzma, unicodedata
from pathlib import Path as P
sys.dont_write_bytecode=True
BASE="scripts/maintainer-arm64-authenticated-base214.py"
BASE_GIT="75d234f9ca1185c58a25525fbd571d18d3a59596"
TARGET="aarch64-pc-windows-gnullvm"
HOST="x86_64-unknown-linux-gnu"
VERSION="1.97.0"
COMMIT="2d8144b7880597b6e6d3dfd63a9a9efae3f533d3"
SOURCE={
  "crates/wang-h2-runtime/Cargo.lock": [
    "eed748a4f84edde28188b5d81ce481bd563132ca",
    "dcf58e7e65b2d69c8791b7cb1208e5f9605fed04dbaa8e24a50b3c2f3b3b99ee"
  ],
  "crates/wang-h2-runtime/Cargo.toml": [
    "737b7aa32ee332cc46402cd39c3788eb6ff28313",
    "236fe9e1f457e549ed263ac275e44087007b2194b34caf7864213383854d1b56"
  ],
  "crates/wang-h2-runtime/src/lib.rs": [
    "c2689cd6de248e7fae271913279c7f9d382a7bc5",
    "2d88ff0e515f1938bdceb18992897183822f06b2fe7cbcbc956b84aaf823267b"
  ],
  "crates/wang-h3-runtime/Cargo.lock": [
    "6c29a79999d4a484917e5ff6e372dda7924b4da4",
    "345ab5951a5ca6e58f76c88567671eb5b52c0d4e35aabae393e9acef33d90bbb"
  ],
  "crates/wang-h3-runtime/Cargo.toml": [
    "13b604a64f0d12d6a35700f3f20ba350cc907844",
    "c443cbb8eddace58957dc938490dcf72f3891aac92d9c2cbdce232fac7935e89"
  ],
  "crates/wang-h3-runtime/src/lib.rs": [
    "a85130d2f89d1ebdca767dc3c5d992e43dbf32e6",
    "398846b01307ac6a03b2ab133701d7c29becd5967d68597d4cfcd58bdd928179"
  ],
  "crates/wang-h3-runtime/src/main.rs": [
    "cff366247f4da00c748084e370a61922a887558a",
    "55be1d258422f3af8b898bcef264309e0c6ea807f1d12ceae7b8214bec905fd6"
  ],
  "crates/wang-h3-runtime/src/metadata.rs": [
    "67a2d5eb2bccba3b2302998ab4cee4c6f3bcc0cb",
    "17e8de68fc87327cb5d90743b546dfef86a7434261f344dc3cbb1713eda1859a"
  ],
  "crates/wang-h3-runtime/src/transport.rs": [
    "57411ae60c41b24006daba6c1a60c1562a365495",
    "d0d67cfbde32a0f23198a23129e1b25d048dc15102b29690ea445cdef3c6492e"
  ],
  "crates/wang-secure-stock-runtime/Cargo.lock": [
    "571abab2d91b560955c2e75e390efe932c1d3ac8",
    "c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67"
  ],
  "crates/wang-secure-stock-runtime/Cargo.toml": [
    "465d384ff80e34f1f9e55bb5cb62986275fffd76",
    "997bd103533e63e04bea61ce98d949428b01ccd4fc6c84d0f66c786c1263acf3"
  ],
  "crates/wang-secure-stock-runtime/src/lib.rs": [
    "003cc4bdfa1ecd01d7c6af37c7016a38c971baca",
    "4ec221e5e931694a8d8627448156aa1e29f530413e2b93eb5c8633c6a3f34096"
  ],
  "crates/wang-tls-runtime/Cargo.lock": [
    "6e5530503e30c7789825994769568b959ec2a101",
    "77241896085d6c5267079833e7448aa824d5fc27b45f08db316a5ac1ce4002cf"
  ],
  "crates/wang-tls-runtime/Cargo.toml": [
    "679d458c7d007fd794dfe0b1c0eb256b192cc61f",
    "372c28d47d5cb81a055520dcb082865c40a5a3109432c4ed0f6d742444160f49"
  ],
  "crates/wang-tls-runtime/src/lib.rs": [
    "21568e8058805f99cf58e22b63c2484c3c391e8b",
    "1cb965446d9f7fee5cb9dc4781081e5a04ad103b5877831920b0de5bf5514b88"
  ]
}
SHIMS={"crates/wang-aot/src/tls_runtime.inc":"87ab2e1b0f91c8858a1c156a277accb3871fbf37",
"crates/wang-aot/src/h2_runtime.inc":"7b6bec2c693b9074bc18a6c3431e4ba22ebedc0d",
"crates/wang-aot/src/h3_runtime.inc":"740b77c9ea7ce7b917461a54a75939796cf480ad",
"crates/wang-aot/src/crypto_runtime.inc":"7690028f5a904505006d89093083a529fee93025"}
CAP=256<<20
EXPANDED=1536<<20
NOTICE_CAP=4<<20
def need(x,m):
    if not x: raise ValueError(m)
def sha(b): return hashlib.sha256(b).hexdigest()
def git(b): return hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()
def canonical(v): return json.dumps(v,sort_keys=True,ensure_ascii=True,separators=(",",":")).encode()+b"\n"
def write(p,v):
    with p.open("xb") as f: f.write(canonical(v))
def raw(p,cap=CAP):
    need(p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=cap,"bounded regular: "+str(p))
    return p.read_bytes()
def info(p,cap=CAP):
    b=raw(p,cap);return {"bytes":len(b),"sha256":sha(b)}
def module(repo,rel,g):
    p=repo/rel;need(git(raw(p,512<<10))==g,"module raw Git guard")
    spec=importlib.util.spec_from_file_location("secure_upstream",p);need(spec and spec.loader,"module")
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def fetch_component(base,url,digest,path):
    need(re.fullmatch(r"https://static\.rust-lang\.org/dist/2026-07-09/(?:rustc|cargo|rust-std)-1\.97\.0-(?:x86_64-unknown-linux-gnu|aarch64-pc-windows-gnullvm)\.tar\.xz",url)
         and re.fullmatch("[0-9a-f]{64}",digest),"signed component exact URL/hash")
    # No credentials/proxy/redirect; only signed manifest's exact component.
    opener=urllib.request.build_opener(base.NoRedirect(),urllib.request.ProxyHandler({}),urllib.request.HTTPSHandler(context=ssl.create_default_context()))
    import time
    total=0;h=hashlib.sha256();end=time.monotonic()+180
    with opener.open(urllib.request.Request(url,headers={"User-Agent":"Wang-secure-archive-custody/1"}),timeout=45) as r,path.open("xb") as f:
        need(r.status==200 and r.geturl()==url,"component HTTP authority")
        declared=r.headers.get("Content-Length")
        need(declared is None or declared.isdigit() and 0<int(declared)<=CAP,"declared component cap")
        while True:
            need(time.monotonic()<end,"component acquisition deadline")
            b=r.read(1<<20)
            if not b:break
            total+=len(b);need(total<=CAP,"component cap");h.update(b);f.write(b)
    need(total>0 and (declared is None or total==int(declared)) and h.hexdigest()==digest,"component digest/extent")
    return {"bytes":total,"sha256":digest}
def component(base,archive,stem,comp,prefix):
    # Signed Rust installer package payload only. Do not execute install.sh.
    seen=set();rows={};aliases={};total=0;manifest=None
    with lzma.open(archive,"rb") as x:
        stream=base.Bound(x,EXPANDED+32*(1<<20))
        with tarfile.open(fileobj=stream,mode="r|") as f:
            for member in f:
                name=base.clean_name(member.name)
                need(name not in seen and len(seen)<30000 and (name==stem or name.startswith(stem+"/")),"component tree path/count")
                seen.add(name)
                if member.isdir():continue
                rel=name[len(stem)+1:]
                selected=rel.startswith(comp+"/")
                dest=rel[len(comp)+1:] if selected else ""
                if member.issym():
                    need(selected and P(dest).parent==P("lib") and base.LLVM_NAME.fullmatch(P(dest).name) and base.LLVM_NAME.fullmatch(member.linkname) and member.linkname!=P(dest).name,"only signed sibling LLVM alias")
                    aliases[dest]=member.linkname;continue
                need(member.isfile(),"unexpected component special member")
                total+=member.size;need(total<=EXPANDED,"expanded component cap")
                if dest=="manifest.in":
                    need(member.size<=512<<10,"installer manifest cap")
                    manifest=f.extractfile(member).read();need(len(manifest)==member.size,"installer manifest bytes")
                    continue
                out=prefix/dest if selected else None
                if not selected and "/" not in rel and re.match(r"(?i)^(license|copyright|notice)",rel):
                    dest="share/wang-authenticated-dist-licenses/"+stem+"/"+rel
                    out=prefix/dest
                if out is not None:
                    need(dest and dest.split("/")[0] in ("bin","lib","libexec","share","etc"),"component payload root")
                item=base.consume(f,member,out,CAP)
                if out is not None:
                    need(dest not in rows,"component payload collision")
                    out.chmod(0o700 if member.mode&0o111 else 0o600);rows[dest]=item
        base.trailing(stream)
    need(manifest is not None and rows,"signed component manifest/payload")
    declared_files=set();declared_dirs=set()
    for line in manifest.decode("utf-8").splitlines():
        kind,sep,name=line.partition(":")
        need(sep and kind in ("file","dir") and base.clean_name(name)==name,"component manifest row")
        (declared_files if kind=="file" else declared_dirs).add(name)
    actual={p for p in rows if not p.startswith("share/wang-authenticated-dist-licenses/")}|set(aliases)
    need(declared_files<=actual and all(any(p==d or p.startswith(d+"/") for p in actual) for d in declared_dirs)
         and all(p in declared_files or any(p.startswith(d+"/") for d in declared_dirs) for p in actual),"component manifest coverage")
    for rel,link in aliases.items():
        dst=prefix/rel;target=dst.parent/link
        need(target.is_file() and not target.is_symlink() and target.relative_to(prefix).as_posix() in rows,"signed LLVM alias target")
        dst.symlink_to(link)
    return {"archive":info(archive),"expanded_bytes":total,"manifest_sha256":sha(manifest),"selected_files":len(actual),"selected_map_sha256":sha(canonical({"files":rows,"aliases":aliases}))}
def source(repo):
    rows={}
    for rel,(g,h) in SOURCE.items():
        b=raw(repo/rel,1<<20);need(git(b)==g and sha(b)==h,"frozen secure Rust source "+rel)
        rows[rel]=b
    for crate in ("wang-secure-stock-runtime","wang-h2-runtime","wang-h3-runtime","wang-tls-runtime"):
        d=repo/"crates"/crate
        need(not d.is_symlink(),"source dir")
        got={p.relative_to(repo).as_posix() for p in (d/"src").rglob("*") if p.is_file() or p.is_symlink()}
        need(got=={p for p in rows if p.startswith("crates/"+crate+"/src/")},"exact source inventory "+crate)
    return rows
def exact_regular_under(p,root):
    need(root.is_dir() and not root.is_symlink() and p.is_absolute() and p.is_relative_to(root),"custody path root")
    cur=root
    for q in p.relative_to(root).parts:
        need(q not in (".",".."),"custody path segment")
        cur=cur/q
        need(not cur.is_symlink(),"custody symlink")
    need(p.resolve(strict=True)==p and p.is_file(),"exact regular custody file")
    return p
def registry(lock,home,graph):
    locked={(r["name"],r["version"]):r["checksum"] for r in lock["package"] if "source" in r and r["source"]=="registry+https://github.com/rust-lang/crates.io-index"}
    need(len(locked)==sum("source" in r for r in lock["package"]),"registry-only locked sources")
    files={};cache=home/"registry/cache"
    for p in cache.rglob("*.crate"):
        key=[k for k in locked if p.name==k[0]+"-"+k[1]+".crate"]
        need(len(key)==1 and key[0] not in files,"duplicate/unlocked registry archive")
        exact_regular_under(p,cache)
        it=info(p,32<<20);need(it["sha256"]==locked[key[0]],"crate archive locked checksum "+p.name);files[key[0]]=it
    need(len(files)<=256 and sum(x["bytes"] for x in files.values())<=256<<20,"registry bounded acquisition")
    if graph:
        for x in graph:
            need((x["name"],x["version"]) in files,"resolved registry archive absent")
    return {a+"-"+b:it for (a,b),it in sorted(files.items())}
def notice_text(b):
    t=b.decode("utf-8","strict")
    need(t and all(ch in "\t\n\r" or ord(ch)>=32 and ord(ch)!=127 and unicodedata.category(ch) not in ("Cc","Cf","Cs") for ch in t),"notice text controls/encoding")
    return b
def registry_summary(lock,files,expected_count):
    rows=[r for r in lock["package"] if "source" in r]
    need(len(rows)==expected_count and 0<expected_count<=256,"exact registry lock population")
    expected={}
    for row in rows:
        need(row["source"]=="registry+https://github.com/rust-lang/crates.io-index" and re.fullmatch("[0-9a-f]{64}",row["checksum"]),"exact registry lock identity")
        key=row["name"]+"-"+row["version"];need(re.fullmatch(r"[A-Za-z0-9_.+-]+",key) and key not in expected,"unique lock archive name")
        expected[key]=row["checksum"]
    missing=sorted(set(expected)-set(files));extra=sorted(set(files)-set(expected))
    bad=sorted(k for k in set(expected)&set(files) if files[k].get("sha256")!=expected[k] or type(files[k].get("bytes")) is not int or not 0<files[k]["bytes"]<=32<<20)
    return {"expected_count":expected_count,"verified_count":len(files),"missing":missing,"extra":extra,"bad":bad,"complete":not(missing or extra or bad),"map_sha256":sha(canonical(files))}
def require_seed(summary):
    need(summary["complete"],"incomplete exact registry seed "+str(summary["verified_count"])+"/"+str(summary["expected_count"])+" missing="+",".join(summary["missing"][:12])+" extra="+",".join(summary["extra"][:12])+" bad="+",".join(summary["bad"][:12]))
def graph_and_notices(md,home,lock,repo,prefix,packages,c):
    ids={x["id"] for x in md["resolve"]["nodes"]}
    pkgs={x["id"]:x for x in md["packages"]};need(len(ids)==69 and ids<=set(pkgs),"exact historical target graph69")
    reg=[pkgs[i] for i in ids if pkgs[i]["source"] is not None]
    need(len(reg)==65 and all(x["source"]=="registry+https://github.com/rust-lang/crates.io-index" for x in reg),"exact registry node65")
    files=registry(lock,home,reg);notices=[];ident=[]
    for p in sorted(reg,key=lambda x:(x["name"],x["version"])):
        d=P(p["manifest_path"]).parent
        source_root=home/"registry/src";identity_name=p["name"]+"-"+p["version"]
        need(d.parent.parent==source_root and d.name==identity_name and p["license"],"exact registry source identity/license")
        exact_regular_under(P(p["manifest_path"]),source_root)
        archive=exact_regular_under(home/"registry/cache"/d.parent.name/(identity_name+".crate"),home/"registry/cache")
        ab=raw(archive,32<<20);need(sha(ab)==files[identity_name]["sha256"],"exact registry notice archive checksum")
        named_license=p.get("license_file")
        if named_license is not None:
            q=P(named_license)
            if q.is_absolute():need(q.is_relative_to(d),"registry explicit license path");q=q.relative_to(d)
            named_license=q.as_posix()
            need(not q.is_absolute() and all(x not in (".","..") for x in q.parts),"registry explicit license path")
        gathered=[];seen=set();expanded=0
        # Re-read selected notices directly from checksum-verified crate archive, never trust extracted metadata alone.
        with tarfile.open(fileobj=io.BytesIO(ab),mode="r:gz") as tar:
            for member in tar:
                path=P(member.name)
                need(not path.is_absolute() and len(member.name)<=1024 and all(x not in (".","..") for x in path.parts) and path.parts[0]==identity_name and member.name not in seen and len(seen)<20000,"crate path/member bounds")
                seen.add(member.name);expanded+=member.size;need(0<=expanded<=128<<20,"crate expanded extent")
                rel=P(*path.parts[1:]).as_posix()
                selected=rel==named_license or bool(re.match(r"(?i)^(license|licence|copying|copyright|notice|unlicense)",path.name))
                if member.isdir() or not selected:continue
                need(member.isfile() and 0<member.size<=512<<10,"selected crate notice type/extent")
                f=tar.extractfile(member);need(f is not None,"crate notice data");b=f.read(member.size+1);need(len(b)==member.size,"crate notice size")
                need(b==raw(exact_regular_under(d/rel,source_root),512<<10),"cargo extracted notice differs from archive")
                b.decode("utf-8","strict");gathered.append([rel,sha(b)]);notices.append((identity_name+"/"+rel,b))
        need(gathered and (named_license is None or any(x[0]==named_license for x in gathered)),"package explicit copyright notice "+p["name"])
        gathered.sort()
        ident.append({"name":p["name"],"version":p["version"],"source":p["source"],"license":p["license"],"notices":gathered})
    need(any(n.startswith("ring-") and n.endswith("LICENSE-BoringSSL") for n,_ in notices),"ring BoringSSL notice")
    for p in sorted((prefix/"share/doc/rust/html").glob("licenses/*.txt")):
        notices.append(("Rust toolchain/"+p.name,raw(p,512<<10)))
    # Actual Rust distribution notice files are under lib/rustlib or share/doc; require at least one signed license leaf.
    for p in sorted(prefix.rglob("LICENSE*")):
        if p.is_file() and not p.is_symlink():notices.append(("Rust distribution/"+p.relative_to(prefix).as_posix(),raw(p,512<<10)))
    need(any(n.startswith("Rust distribution/") or n.startswith("Rust toolchain/") for n,_ in notices),"Rust component license custody")
    notices.append(("Wang MIT",raw(repo/"LICENSE",64<<10)))
    # Preserve original signed vendor notice text, not vendor binaries or headers.
    for role,rows in c.NOTICE_EXPECTED.items():
        for rel,h in sorted(rows.items()):
            b=raw(packages/rel,512<<10);need(sha(b)==h,"exact signed MSYS2 notice")
            notices.append(("MSYS2 "+role+"/"+rel,b))
    # No vendor header, import library or compiler/tool redistribution in this artifact.
    out=notice_text(b"".join(b"\n===== "+n.encode()+b" =====\n"+notice_text(v)+b"\n" for n,v in notices))
    need(len(out)<=NOTICE_CAP,"notice bytes cap")
    # Canonicalize only metadata graph locations, never compiler/archive output bytes.
    def identity(p):return [p["name"],p["version"],p["source"]]
    resolved=[]
    for n in md["resolve"]["nodes"]:
        deps=sorted([{"name":x["name"],"id":identity(pkgs[x["pkg"]]),"kinds":x["dep_kinds"]} for x in n["deps"]],key=canonical)
        resolved.append([identity(pkgs[n["id"]]),sorted(n["features"]),sorted([identity(pkgs[i]) for i in n["dependencies"]]),deps])
    return {"nodes":69,"registry":65,"graph_sha256":sha(canonical(sorted(resolved,key=canonical))),"registry_archives":files,"licenses":ident},out
def zig_target_argv(argv):
    # Exact cc-rs Clang spelling seen in actual R4 ring0.17.14 failure.
    # Canonical Zig target is already in the immutable wrapper prefix.
    out=[];seen=False
    for arg in argv:
        if type(arg) is not bytes:raise ValueError("target adapter expects raw argv bytes")
        if arg==b"--target=aarch64-pc-windows-gnu":
            if seen:raise ValueError("duplicate cc-rs target")
            seen=True;continue
        if arg.startswith((b"--target",b"-target",b"--triple",b"-triple")) or arg in (b"-arch",b"--arch") or arg.startswith((b"-arch=",b"--arch=")):
            raise ValueError("unreviewed target argument")
        out.append(arg)
    return out
def ring_cc_trace(args):
    # Process-local adapter, only actual locked ring C sources, never other crates/probes/assembly.
    mode=os.environ.get("WANG_SECURE_RING_MODE")
    if mode is None or os.environ.get("CARGO_PKG_NAME")!="ring":return args
    if mode not in ("original","debug-free") or os.environ.get("CARGO_PKG_VERSION")!="0.17.14":raise ValueError("ring compile authority")
    if args.count(b"-c")!=1:return args
    ci=args.index(b"-c")
    if ci+1>=len(args) or not args[ci+1].endswith(b".c"):return args
    manifest=P(os.environ["CARGO_MANIFEST_DIR"])
    source_root=P(os.environ["WANG_SECURE_RING_SOURCE_ROOT"])
    target_root=P(os.environ["WANG_SECURE_RING_TARGET_ROOT"])
    trace_root=P(os.environ["WANG_SECURE_RING_TRACE_ROOT"])
    source=P(os.fsdecode(args[ci+1]));source=source if source.is_absolute() else P.cwd()/source
    if not source.is_relative_to(manifest):return args
    if manifest.name!="ring-0.17.14" or manifest.parent.parent!=source_root or manifest.resolve(strict=True)!=manifest or source.resolve(strict=True)!=source or not source.is_file() or source.is_symlink():raise ValueError("exact ring compile source")
    if args.count(b"-o")!=1:raise ValueError("exact ring output argument")
    oi=args.index(b"-o")
    if oi+1>=len(args):raise ValueError("exact ring output argument")
    out=P(os.fsdecode(args[oi+1]));out=out if out.is_absolute() else P.cwd()/out
    if not out.is_relative_to(target_root) or out.suffix!=".o" or out.parent.resolve(strict=True)!=out.parent or out.is_symlink():raise ValueError("exact owned ring compile output")
    if args.count(b"-g3")!=1 or b"-g0" in args:raise ValueError("exact observed ring debug compile flag")
    def digest(b):return hashlib.sha256(b).hexdigest()
    def digest_argv(values):return digest(json.dumps([v.hex() for v in values],separators=(",",":")).encode())
    src=source.relative_to(manifest).as_posix();dst=out.relative_to(target_root).as_posix()
    if re.fullmatch(r"[A-Za-z0-9_./+@-]{1,512}",src) is None or re.fullmatch(r"[A-Za-z0-9_./+@-]{1,512}",dst) is None:raise ValueError("exact ring trace paths")
    if not trace_root.is_dir() or trace_root.resolve(strict=True)!=trace_root:raise ValueError("exact ring trace directory")
    data=source.read_bytes()
    if not 0<len(data)<=4<<20:raise ValueError("bounded ring source")
    stable={"source":src,"source_sha256":digest(data),"output":dst,"argv_sha256":digest_argv(args),"argv_count":len(args),"g3_index":args.index(b"-g3")}
    selected=False
    if mode=="debug-free":
        allow=P(os.environ["WANG_SECURE_RING_ALLOWLIST"])
        if allow.name!="ring-debug-allowlist.json" or not allow.is_file() or allow.is_symlink() or allow.resolve(strict=True)!=allow:raise ValueError("exact owned ring debug allowlist")
        b=allow.read_bytes()
        if not 0<len(b)<=32<<10 or digest(b)!=os.environ["WANG_SECURE_RING_ALLOWLIST_SHA"]:raise ValueError("exact ring debug allowlist identity")
        listed=json.loads(b)
        if not isinstance(listed,list) or not 0<len(listed)<=32:raise ValueError("bounded ring debug allowlist")
        hits=[x for x in listed if x["output"]==dst]
        if hits:
            if hits!=[stable]:raise ValueError("exact enrolled ring source output argv")
            selected=True
    effective=args+[b"-g0"] if selected else args
    row={**stable,"mode":"debug-free" if selected else "original","effective_argv_sha256":digest_argv(effective),"g0_index":len(args) if selected else None}
    p=trace_root/(digest(dst.encode())+".json")
    with p.open("xb") as f:f.write((json.dumps(row,sort_keys=True,separators=(",",":"))+"\n").encode())
    return effective
def write_cc_wrapper(p,zig,zigroot,packages):
    # Use exact argv bytes, not shell reparse; generated helper is the reviewed pure function itself.
    import inspect
    prefix=[os.fsencode(x) for x in (zig,"cc","-target","aarch64-windows-gnu","-nostdinc","-nostdlib","-D__MSVCRT_VERSION__=0xE00","-D_WIN32_WINNT=0x0a00","-isystem",zigroot/"lib/include","-isystem",packages/"clangarm64/include")]
    wrapper=("#!/usr/bin/python3 -I\nimport os,sys,re,json,hashlib\nfrom pathlib import Path as P\n"+inspect.getsource(zig_target_argv)+"\n"+inspect.getsource(ring_cc_trace)+
             "\ntry:\n    args=ring_cc_trace(zig_target_argv([os.fsencode(x) for x in sys.argv[1:]]))\nexcept (ValueError,OSError,KeyError):\n    raise SystemExit('unreviewed secure C compiler target or ring trace') from None\n"+
             "prefix="+repr(prefix)+"\nos.execv(prefix[0],prefix+args)\n").encode("utf-8")
    need(not p.exists() and not p.is_symlink(),"new secure C adapter")
    with p.open("xb") as f:f.write(wrapper)
    p.chmod(0o700)
    return sha(wrapper)
def signed_cc_probe(base,c,root,evidence,zig,zigroot,packages):
    # One trivial signed-tool compile only; no PE, process execution, or source admission.
    probe=root/"zig-cc-probe";base.fresh(probe);cc=probe/"cc";wrapper_sha=write_cc_wrapper(cc,zig,zigroot,packages)
    source=probe/"target-probe.c";obj=probe/"target-probe.obj"
    b=(b"#include <stdint.h>\n#include <stddef.h>\n"
       b"#if !defined(_WIN32) || !defined(__aarch64__) || __MSVCRT_VERSION__ != 0xE00 || _WIN32_WINNT != 0x0a00\n"
       b"#error target mismatch\n#endif\n"
       b"_Static_assert(sizeof(void*)==8 && sizeof(long)==4 && sizeof(uint64_t)==8, \"Windows ARM64 LLP64\");\n"
       b"uint64_t wang_secure_cc_adapter_probe(uint64_t value) { return value + 1; }\n")
    source.write_bytes(b)
    argv=[cc,"--target=aarch64-pc-windows-gnu","-O2","-g0","-v","-std=c11","-c",source,"-o",obj]
    trace=base.run(argv,probe,base.child_env(probe),probe/"compile.log",60)
    need(0<len(trace)<=65536,"secure C adapter probe transcript bound")
    roots=[str(zigroot/"lib/include"),str(packages/"clangarm64/include")]
    need(base.verify_search(trace,roots,True)==roots,"exact signed header search order")
    data=raw(obj,65536)
    need(c.object_role(data)=="AA64-coff","actual target probe AA64 COFF")
    _,external,_=base.coff_symbols(data,"AA64-coff")
    need("wang_secure_cc_adapter_probe" in external,"actual target probe definition")
    # Compact metadata only; object bytes remain in owned scratch.
    proof={"scope":"signed Zig adapter include and AA64 object compile only; no PE execution","wrapper_sha256":wrapper_sha,"source_sha256":sha(b),"argv_target":"--target=aarch64-pc-windows-gnu","canonical_zig_target":"aarch64-windows-gnu","trace_sha256":sha(trace),"trace_bytes":len(trace),"object":{"bytes":len(data),"sha256":sha(data),"machine":"aa64","format":"COFF"},"include_roots":["authenticated Zig resource","signed MSYS2 headers"],"external_definition":"wang_secure_cc_adapter_probe"}
    write(evidence/"SecureCcAdapterProbe.json",proof)
    return proof
def archive_members(blob):
    # Native GNU/COFF archive container, no extraction and no thin archives.
    need(blob.startswith(b"!<arch>\n"),"exact archive magic")
    pos=8;index=0;long=b"";rows=[]
    while pos<len(blob):
        need(index<20000 and pos+60<=len(blob),"archive member header/count")
        header=blob[pos:pos+60];name=header[:16].rstrip(b" ");n=header[48:58].strip()
        need(header[58:60]==b"\x60\n" and n.isdigit(),"archive member header")
        n=int(n);start=pos+60;end=start+n;need(end<=len(blob),"archive member extent")
        body=blob[start:end]
        if name==b"//":
            need(not long and 0<len(body)<=8<<20,"single long-name table");long=body
        elif name not in (b"/",b"/SYM64/"):
            if name.startswith(b"/"):
                need(name[1:].isdigit() and int(name[1:])<len(long),"archive long-name offset")
                k=int(name[1:]);tail=long[k:]
                ends=[tail.find(x) for x in (b"\0",b"/\n") if tail.find(x)>=0]
                need(ends,"archive long-name terminator");name=tail[:min(ends)]
            else:name=name.rstrip(b"/")
            text=name.decode("utf-8","strict");need(text and len(name)<=4096 and all(ord(x)>=32 and ord(x)!=127 for x in text),"archive member name")
            rows.append(({"index":index,"name":text,"raw_offset":start,"header_hex":header.hex(),"bytes":n,"sha256":sha(body)},body))
        pos=end+(n&1);index+=1
    need(pos==len(blob) and rows,"archive extent")
    return rows
def short_import(body):
    # Exact COFF SHORT_IMPORT_HEADER and named imports only; no ordinal acceptance.
    need(20<len(body)<=4096 and body[:4]==b"\0\0\xff\xff" and body[4:6]==b"\0\0" and body[6:8]==b"\x64\xaa","AA64 short import header")
    length=int.from_bytes(body[12:16],"little");hint=int.from_bytes(body[16:18],"little");flags=int.from_bytes(body[18:20],"little")
    typ=flags&3;name_type=(flags>>2)&7
    need(len(body)==20+length and flags&~0x1f==0 and typ<=2 and name_type in (1,2,3,4),"named short import extent/type")
    fields=body[20:].split(b"\0")
    need(len(fields)==(4 if name_type==4 else 3) and fields[-1]==b"" and all(fields[:-1]),"short import string extent")
    symbol,dll=fields[:2]
    module_class="kernel-executable-metadata-only" if dll==b"ntoskrnl.exe" else "kernel-driver-metadata-only" if dll==b"ksecdd.sys" else "dll"
    need(module_class in ("kernel-executable-metadata-only","kernel-driver-metadata-only") or re.fullmatch(rb"[A-Za-z0-9_.-]+\.[Dd][Ll][Ll]",dll) is not None,"short import module name")
    def named(x):
        need(0<len(x)<=1024 and all(33<=ch<=126 for ch in x) and b"/" not in x and b"\\" not in x,"short import named symbol")
        return x.decode("ascii")
    extern=named(symbol);d=named(dll);imp=symbol
    if name_type in (2,3) and imp[:1] in (b"?",b"@",b"_"):imp=imp[1:]
    if name_type==3:imp=imp.split(b"@",1)[0]
    if name_type==4:imp=fields[2]
    return {"object_header_hex":body[:20].hex(),"machine":"aa64","timestamp":int.from_bytes(body[8:12],"little"),"hint":hint,"type":typ,"name_type":name_type,"module_class":module_class,"dll":d,"symbol":extern,"import_name":named(imp)}
class SourceArchiveError(ValueError):
    def __init__(self,context):
        self.context=context
        super().__init__("authenticated source archive "+context["reason"]+" at "+context["source"]["path"]+" member "+str(context["index"])+" offset "+str(context["offset"]))
def source_archive_members(blob,source):
    # Source-only streaming enumeration. Every valid member consumes at least 60 bytes;
    # derive the count ceiling from exact authenticated byte length, not a guessed 20k.
    need(0<len(blob)<=CAP and source["file"]=={"bytes":len(blob),"sha256":sha(blob)},"source archive raw identity")
    limit=max(0,(len(blob)-8)//60);pos=8;index=0;long=b"";regular=0
    def fail(reason,header=None,size=None):
        safe_header=header.hex() if header is not None and len(header)==60 and header[58:60]==b"\x60\n" and all(32<=x<=126 for x in header[:58]) else None
        raise SourceArchiveError({"source":source,"reason":reason,"index":index,"offset":pos,"remaining":max(0,len(blob)-pos),"member_limit":limit,"header_hex":safe_header,"size":size})
    if not blob.startswith(b"!<arch>\n"):fail("magic")
    while pos<len(blob):
        if pos+60>len(blob):fail("truncated-header")
        if index>=limit:fail("derived-member-bound")
        header=blob[pos:pos+60];name=header[:16].rstrip(b" ");n=header[48:58].strip()
        if header[58:60]!=b"\x60\n" or not n.isdigit():fail("header-shape",header)
        n=int(n);start=pos+60;end=start+n
        if end>len(blob):fail("body-extent",header,n)
        if end+(n&1)>len(blob):fail("padding-extent",header,n)
        body=blob[start:end]
        if name==b"//":
            if long or not 0<len(body)<=8<<20:fail("long-table",header,n)
            long=body
        elif name not in (b"/",b"/SYM64/"):
            if name.startswith(b"#1/") or name.startswith(b"__.SYMDEF"):fail("unadmitted-bsd-name-format",header,n)
            if name.startswith(b"/"):
                if not name[1:].isdigit() or not int(name[1:])<len(long):fail("long-name-offset",header,n)
                k=int(name[1:])
                if k and long[k-1:k] not in (b"\0",b"\n"):fail("long-name-boundary",header,n)
                tail=long[k:];ends=[tail.find(x) for x in (b"\0",b"/\n") if tail.find(x)>=0]
                if not ends:fail("long-name-terminator",header,n)
                name=tail[:min(ends)]
            else:name=name.rstrip(b"/")
            try:text=name.decode("utf-8","strict")
            except UnicodeError:fail("name-encoding",header,n)
            if not text or len(name)>4096 or any(ord(x)<32 or ord(x)==127 for x in text):fail("name-shape",header,n)
            regular+=1
            yield {"index":index,"name":text,"raw_offset":start,"header_hex":header.hex(),"bytes":n,"sha256":sha(body)},body
        pos=end+(n&1);index+=1
    if pos!=len(blob) or not regular:fail("final-extent")
def scan_short_source(index,source_id,blob,source,wanted):
    rejected=0;accepted=0;regular=0;identity=hashlib.sha256();matched=0
    for row,body in source_archive_members(blob,source):
        regular+=1
        if body[:4]!=b"\0\0\xff\xff" or body[4:6]!=b"\0\0":
            identity.update(canonical({"row":row,"kind":"other"}));continue
        try:fields=short_import(body)
        except ValueError:
            rejected+=1;identity.update(canonical({"row":row,"kind":"unadmitted-short"}));continue
        accepted+=1;identity.update(canonical({"row":row,"kind":"named-short","fields":fields}))
        if row["sha256"] not in wanted:continue
        matched+=1
        x=index.setdefault(row["sha256"],{"body":body,"fields":fields,"candidates":[]})
        need(x["body"]==body and x["fields"]==fields,"short import exact body collision")
        candidate={"source_id":source_id,**row}
        need(candidate not in x["candidates"] and len(x["candidates"])<256,"duplicate/excess exact source member")
        x["candidates"].append(candidate)
    need(len(index)<=10000,"matched short import distinct body bound")
    return {"regular_members":regular,"named_members":accepted,"unadmitted_members":rejected,"ordered_member_map_sha256":identity.hexdigest()},matched
def match_short_output(rows,index):
    counts={};matched=[];unmatched=[]
    for row,body in rows:
        digest=row["sha256"]
        try:fields=short_import(body)
        except ValueError:
            unmatched.append({"output":row,"fields":{"object_header_hex":body[:20].hex()},"reason":"unadmitted-named-format"});continue
        counts[digest]=counts.get(digest,0)+1;x=index.get(digest)
        why=None
        if x is None:why="unknown-authenticated-source"
        elif x["body"]!=body or x["fields"]!=fields:why="body-fields-mismatch"
        elif counts[digest]>len(x["candidates"]):why="source-multiplicity-exceeded"
        item={"output":row,"fields":fields}
        if why is not None:unmatched.append({**item,"reason":why})
        else:matched.append({**item,"source_candidates":x["candidates"]})
    return matched,unmatched
def signed_std_archives(prefix,targetdir):
    out={};total=0
    for p in sorted(targetdir.rglob("*")):
        if p.suffix not in (".rlib",".a",".lib"):continue
        exact_regular_under(p,targetdir);rel=p.relative_to(prefix).as_posix()
        x=info(p);total+=x["bytes"];need(len(out)<128 and total<=768<<20,"signed target archive scan budget")
        out[rel]=x
    need(out,"signed target standard library archive inventory")
    return out
def registry_import_archives(lock,home,locked,require_extracted):
    # Only this actual locked windows target import-lib crate, not arbitrary native registry files.
    selected=[r for r in lock["package"] if r.get("name")=="windows_aarch64_gnullvm"]
    need(len(selected)==1 and selected[0]["version"]=="0.52.6" and selected[0]["checksum"]=="32a4622180e7a0ec044bb555404c800bc9fd9ec262ec147edd5989ccd0c02cd3","exact Windows ARM64 import crate")
    ident="windows_aarch64_gnullvm-0.52.6";cache=home/"registry/cache";paths=list(cache.glob("*/"+ident+".crate"))
    need(len(paths)==1,"exact locked import crate cache row")
    p=exact_regular_under(paths[0],cache);b=raw(p,32<<20)
    need(sha(b)==selected[0]["checksum"]==locked[ident]["sha256"],"registry import crate checksum")
    source_root=home/"registry/src";crate_root=source_root/p.parent.name/ident
    rows=[];seen=set();total=0
    with tarfile.open(fileobj=io.BytesIO(b),mode="r:gz") as tar:
        for m in tar:
            path=P(m.name)
            need(path.parts and path.parts[0]==ident and not path.is_absolute() and all(x not in (".","..") for x in path.parts) and m.name not in seen and len(seen)<20000,"locked import crate member path")
            seen.add(m.name);total+=m.size;need(total<=128<<20,"locked import crate extent")
            if path.suffix not in (".a",".lib"):continue
            need(m.isfile() and 0<m.size<=32<<20,"locked import library type/extent")
            f=tar.extractfile(m);need(f is not None,"locked import library bytes");data=f.read(m.size+1);need(len(data)==m.size,"locked import library size")
            rel=P(*path.parts[1:]).as_posix()
            if require_extracted:
                extracted=exact_regular_under(crate_root/rel,source_root)
                need(raw(extracted,32<<20)==data,"extracted registry import library drift")
            rows.append(({"kind":"locked-registry","package":ident,"crate_sha256":sha(b),"path":rel,"file":{"bytes":len(data),"sha256":sha(data)}},data))
    need(0<len(rows)<=32,"locked Windows ARM64 import library inventory")
    return rows
def scan_authenticated_sources(prefix,targetdir,signed_pins,lock,home,locked,wanted,require_extracted):
    need(signed_std_archives(prefix,targetdir)==signed_pins,"signed target std archive drift")
    index={};sources=[];candidate_count=0
    for rel,pin in sorted(signed_pins.items()):
        p=exact_regular_under(prefix/rel,targetdir);b=raw(p);need(info(p)==pin,"signed std exact archive")
        row={"kind":"signed-target-std","path":rel,"file":pin}
        summary,matched=scan_short_source(index,len(sources),b,row,wanted);row.update(summary);sources.append(row);candidate_count+=matched
        need(candidate_count<=65536,"matched source candidate count")
    for row,b in registry_import_archives(lock,home,locked,require_extracted):
        summary,matched=scan_short_source(index,len(sources),b,row,wanted);row.update(summary);sources.append(row);candidate_count+=matched
        need(candidate_count<=65536,"matched source candidate count")
    need(0<len(sources)<=160 and sum(x["named_members"] for x in sources)>0,"authenticated short import source inventory")
    return {"sources":sources,"source_inventory_sha256":sha(canonical(sources))},index
def short_provenance(prefix,targetdir,signed_pins,lock,home,locked,output,preflight,log,compiler,md,target,evidence,ordinal):
    # Static authenticated source inventory must remain exact and independent of generated artifacts.
    rows=[(row,body) for row,body in archive_members(output) if body[:4]==b"\0\0\xff\xff" and body[4:6]==b"\0\0"]
    need(0<len(rows)<=10000,"output named short import count")
    inventory,index=scan_authenticated_sources(prefix,targetdir,signed_pins,lock,home,locked,{row["sha256"] for row,_ in rows},True)
    need(inventory==preflight,"authenticated preflight source inventory drift")
    sources=inventory["sources"]
    def map_now():return {digest:{"fields":row["fields"],"candidates":row["candidates"]} for digest,row in index.items()}
    matched,unmatched=match_short_output(rows,index)
    static=unmatched_summary(rows,matched,unmatched,sources,map_now(),"authenticated-static")
    need(len(canonical(static))<=128<<10,"bounded static unmatched cohort")
    write(evidence/("ShortImportStaticPass"+str(ordinal)+".json"),static)
    generated=[]
    if unmatched:
        artifacts=actual_registry_rlibs(log,compiler,md,target,home,locked,{x["output"]["sha256"] for x in unmatched})
        generated=verified_generated_sources(index,sources,{x["output"]["sha256"] for x in unmatched},artifacts,home,locked,target)
        matched,unmatched=match_short_output(rows,index)
    source_map=map_now()
    proof={"format":"wang-win-arm64-short-import-provenance/1","scope":"exact authenticated and verified compiler-derived source candidate sets; no PE import admission or unique member selection","sources":sources,"source_inventory_sha256":inventory["source_inventory_sha256"],"source_index_sha256":sha(canonical(source_map)),"source_distinct_bodies":len(index),"output_count":len(rows),"matched":matched,"unmatched":unmatched}
    summary=unmatched_summary(rows,matched,unmatched,sources,source_map,"final")
    need(len(canonical(summary))<=128<<10,"bounded final unmatched cohort")
    return proof,summary,generated
def cargo_running_records(log):
    # Cargo 1.97 ProcessBuilder Display wraps the whole shell-escaped command in backticks.
    # Env values (e.g. Tokio's Cargo.toml description) may contain quoted physical newlines.
    # Preserve exact text and parse as data; never execute the recorded command.
    import shlex
    pending=[];extent=0;count=0
    for line in log.decode("utf-8","strict").split("\n"):
        if not pending and not line.lstrip().startswith("Running `"):continue
        pending.append(line);extent+=len(line.encode())+1
        need(extent<=128<<10 and len(pending)<=512,"bounded actual Cargo Running record")
        raw_record="\n".join(pending);framed=raw_record.lstrip()
        if not framed.endswith("`"):continue
        try:tokens=shlex.split(framed[len("Running `"):-1],posix=True)
        except ValueError:continue
        need(tokens and len(tokens)<=8192,"actual Cargo Running token bound")
        count+=1;need(count<=1024,"actual Cargo Running record bound")
        yield raw_record,tokens
        pending=[];extent=0
    need(not pending,"unterminated actual Cargo Running record")
def actual_rustc_invocations(log,rustc,target,pkg):
    invocations=[];final=[];owned=target.parent.parent;omissions={};signed_count=0
    for record,tokens in cargo_running_records(log):
        # Exactly the signed executable, after only environment assignments.
        at=0
        while at<len(tokens) and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=",tokens[at]):at+=1
        if at==len(tokens) or tokens[at]!=str(rustc):continue
        signed_count+=1;args=tokens[at+1:]
        def flag(name):
            found=[]
            for i,a in enumerate(args):
                if a==name and i+1<len(args):found.append(args[i+1])
                elif a.startswith(name+"="):found.append(a[len(name)+1:])
            return found
        names=flag("--crate-name");targets=flag("--target");types=flag("--crate-type");outs=flag("--out-dir")
        def omit(reason):
            if len(names)==1 and re.fullmatch(r"[A-Za-z0-9_]{1,256}",names[0]):
                rows=omissions.setdefault(names[0],[]);need(len(rows)<16 and len(omissions)<=256,"bounded actual rustc omission classification")
                rows.append(reason)
        if targets!=[TARGET] or len(names)!=1 or len(outs)!=1:
            omit("target" if targets!=[TARGET] else "out-dir");continue
        name=names[0];out=P(outs[0]);need(out.is_absolute() and out.is_relative_to(target),"actual rustc target output path")
        manifests=[x.split("=",1)[1] for x in tokens[:at] if x.startswith("CARGO_MANIFEST_DIR=")]
        if len(manifests)!=1 or not P(manifests[0]).is_absolute() or not P(manifests[0]).is_relative_to(owned):
            need(name!="wang_secure_stock_runtime","exact final Rust manifest path");omit("manifest");continue
        extra=[]
        for i,a in enumerate(args):
            if a=="-C" and i+1<len(args) and args[i+1].startswith("extra-filename="):extra.append(args[i+1].split("=",1)[1])
            elif a.startswith("-Cextra-filename="):extra.append(a.split("=",1)[1])
        manifest_dir=P(manifests[0]);source_args=[]
        for arg in args:
            if arg.startswith("-") or not arg.endswith(".rs"):continue
            p=P(arg);p=p if p.is_absolute() else manifest_dir/p
            if p.is_relative_to(manifest_dir) and p.is_file():
                exact_regular_under(p,manifest_dir);source_args.append(p.relative_to(manifest_dir).as_posix())
        need(len(source_args)==1,"exact actual rustc source entry argument")
        row={"source_entry":source_args[0],"crate":name,"target":TARGET,"manifest_dir":P(manifests[0]).relative_to(owned).as_posix(),"crate_types":types,"out_dir":out.relative_to(owned).as_posix(),"argv_sha256":sha(canonical(args)),"raw_invocation_sha256":sha(record.encode()),"rustc_sha256":info(rustc)["sha256"]}
        if any(x in ("lib","rlib") for x in types) and len(extra)==1 and re.fullmatch(r"-[0-9a-f]{16,64}",extra[0]) and re.fullmatch(r"[A-Za-z0-9_]+",name):row["derived_rlib_path"]=(out/("lib"+name+extra[0]+".rlib")).relative_to(owned).as_posix()
        invocations.append(row);need(len(invocations)<=256,"actual rustc invocation count")
        if name=="wang_secure_stock_runtime":
            need("staticlib" in types and P(manifests[0])==pkg and row["source_entry"]=="src/lib.rs","actual frozen staticlib producer")
            final.append(row)
    need(len(final)==1,"exact actual final staticlib rustc invocation")
    return {"final":final[0],"target_invocations":invocations,"omissions":omissions,"signed_count":signed_count}
def actual_registry_rlibs(log,compiler,md,target,home,locked,wanted):
    owned=target.parent.parent;root=home/"registry/src"
    packages={p["id"]:p for p in md["packages"]};nodes={n["id"]:n for n in md["resolve"]["nodes"]}
    artifacts={};scanned={};total=0
    for line in log.decode("utf-8","strict").splitlines():
        if not line.startswith("{"):continue
        try:x=json.loads(line)
        except ValueError:continue
        if not isinstance(x,dict) or x.get("reason")!="compiler-artifact":continue
        pid=x["package_id"];p=packages.get(pid)
        if p is None or pid not in nodes or p["source"]!="registry+https://github.com/rust-lang/crates.io-index":continue
        package_name=p["name"]+"-"+p["version"]
        need(re.fullmatch(r"[A-Za-z0-9_.+-]{1,256}",package_name) is not None and package_name in locked,"exact registry matching candidate lock identity")
        for name in x["filenames"]:
            f=P(name)
            if f.suffix!=".rlib" or not f.is_relative_to(target/TARGET/"release"/"deps"):continue
            exact_regular_under(f,target);relative=f.relative_to(owned).as_posix()
            need(re.fullmatch(r"[A-Za-z0-9_./+@-]{1,4096}",relative) is not None,"exact candidate relative path")
            if relative not in scanned:
                b=raw(f);total+=len(b);need(total<=768<<20 and len(scanned)<128,"generated rlib candidate scan bound")
                diagnostic_source={"kind":"compiler-generated-rlib","path":relative,"file":{"bytes":len(b),"sha256":sha(b)},"package":package_name,"crate_sha256":locked[package_name]["sha256"]}
                has=any(row["sha256"] in wanted and body[:6]==b"\0\0\xff\xff\0\0" for row,body in source_archive_members(b,diagnostic_source))
                scanned[relative]={"has":has,"file":diagnostic_source["file"]}
            if not scanned[relative]["has"]:continue
            # Only matching raw body candidates require strict producer proof. Never silently admit a
            # bad relevant candidate; identify the exact failed field without dumping raw argv/logs.
            def check(ok,field,detail=""):
                need(ok,"actual matching rlib producer "+package_name+" "+relative+" mismatch="+field+(" "+detail if detail else ""))
            def names(values):
                rows=sorted({v for v in values if isinstance(v,str) and re.fullmatch(r"[A-Za-z0-9_.+/-]{1,128}",v) is not None})
                return ",".join(rows[:12])[:512]
            manifest=P(x["manifest_path"]);check(manifest==P(p["manifest_path"]) and manifest.is_relative_to(root),"manifest")
            target_meta=x["target"];src=P(target_meta["src_path"]);check(src.is_relative_to(manifest.parent),"source-path")
            hits=[v for v in compiler["target_invocations"] if v.get("derived_rlib_path")==relative]
            related=[v for v in compiler["target_invocations"] if v["crate"]==target_meta["name"].replace("-","_") and v["manifest_dir"]==manifest.parent.relative_to(owned).as_posix()]
            evidence_detail="signed-count="+str(compiler.get("signed_count",0))+" related-count="+str(len(related))+" omitted="+names(compiler.get("omissions",{}).get(target_meta["name"].replace("-","_"),[]))
            for v in related[:2]:
                evidence_detail+=" candidate="+P(v.get("derived_rlib_path","unavailable")).name+" types="+names(v["crate_types"])+" argv-sha256="+v.get("argv_sha256","unavailable")+" raw-sha256="+v.get("raw_invocation_sha256","unavailable")
            check(len(hits)==1,"invocation-count-"+str(len(hits)),evidence_detail)
            hit=hits[0]
            check(hit["crate"]==target_meta["name"].replace("-","_"),"crate-name")
            check(hit["manifest_dir"]==manifest.parent.relative_to(owned).as_posix(),"manifest-directory")
            check(x["fresh"] is False,"fresh")
            check(sorted(hit["crate_types"])==sorted(target_meta["crate_types"]),"crate-types","rustc="+names(hit["crate_types"])+" cargo="+names(target_meta["crate_types"]))
            check(set(x["features"])<=set(nodes[pid]["features"]),"features","missing="+names(set(x["features"])-set(nodes[pid]["features"])))
            check(hit["source_entry"]==src.relative_to(manifest.parent).as_posix(),"source-entry")
            check(relative not in artifacts,"duplicate-artifact")
            artifacts[relative]={"path":f,"file":scanned[relative]["file"],"package":p,"artifact":{"package_id":pid,"package_name":p["name"],"package_version":p["version"],"target_name":target_meta["name"],"crate_types":target_meta["crate_types"],"features":sorted(x["features"]),"source":src.relative_to(manifest.parent).as_posix(),"filename":relative,"fresh":False},"invocation":hit,"artifact_raw_sha256":sha(line.encode())}
    need(0<len(scanned)<=128 and len(artifacts)<=128,"actual registry rlib candidate inventory")
    return artifacts
def verify_registry_crate(home,locked,p,source_rel):
    # Exact archive checksum and complete extracted file tree, no guessed source origin.
    name=p["name"]+"-"+p["version"];root=home/"registry/src";manifest=P(p["manifest_path"]);d=manifest.parent
    need(d.parent.parent==root and d.name==name,"registry producer source root")
    exact_regular_under(manifest,root)
    cache=home/"registry/cache";crate=exact_regular_under(cache/d.parent.name/(name+".crate"),cache)
    body=raw(crate,32<<20);need(sha(body)==locked[name]["sha256"],"registry producer exact lock archive")
    inventory={};seen=set();total=0
    with tarfile.open(fileobj=io.BytesIO(body),mode="r:gz") as tar:
        for m in tar:
            path=P(m.name)
            need(path.parts and path.parts[0]==name and not path.is_absolute() and all(x not in (".","..") for x in path.parts) and m.name not in seen and len(seen)<20000,"producer crate member path")
            seen.add(m.name);total+=m.size;need(total<=128<<20,"producer crate extent")
            if m.isdir():continue
            need(m.isfile() and 0<=m.size<=32<<20,"producer crate regular file")
            f=tar.extractfile(m);need(f is not None,"producer crate member");data=f.read(m.size+1);need(len(data)==m.size,"producer crate length")
            rel=P(*path.parts[1:]).as_posix();actual=exact_regular_under(d/rel,root)
            need(actual.stat().st_size==len(data) and actual.read_bytes()==data,"producer extracted registry source drift")
            inventory[rel]={"bytes":len(data),"sha256":sha(data)}
    actual={x.relative_to(d).as_posix() for x in d.rglob("*") if x.is_file() or x.is_symlink()}
    extras=actual-set(inventory);need(set(inventory)<=actual and extras<= {".cargo-ok",".cargo-checksum.json"},"unreviewed extra producer source")
    for rel in extras:exact_regular_under(d/rel,root)
    need("Cargo.toml" in inventory and source_rel in inventory,"actual producer source file not in authenticated crate")
    return {"crate_sha256":sha(body),"source_inventory_sha256":sha(canonical(inventory)),"source_files":len(inventory),"source_entry":source_rel,"source_entry_sha256":inventory[source_rel]["sha256"]}
def verified_generated_sources(index,sources,wanted,artifacts,home,locked,target):
    added=[];total=0;found=0
    for rel,x in sorted(artifacts.items()):
        p=x["path"];b=raw(p);total+=len(b);need(total<=768<<20 and x["file"]=={"bytes":len(b),"sha256":sha(b)},"generated rlib scan budget and exact matching snapshot")
        # Only actual known output hashes; use source-only streaming for large bundled rlibs.
        package_name=x["package"]["name"]+"-"+x["package"]["version"]
        diagnostic_source={"kind":"compiler-generated-rlib","path":rel,"file":{"bytes":len(b),"sha256":sha(b)},"package":package_name,"crate_sha256":locked[package_name]["sha256"]}
        has=any(row["sha256"] in wanted and body[:6]==b"\0\0\xff\xff\0\0" for row,body in source_archive_members(b,diagnostic_source))
        if not has:continue
        verified=verify_registry_crate(home,locked,x["package"],x["artifact"]["source"])
        invocation=x["invocation"];need(invocation["derived_rlib_path"]==rel and invocation["source_entry"]==verified["source_entry"],"exact actual producer artifact location and authenticated source entry")
        stable={k:v for k,v in invocation.items() if k!="raw_invocation_sha256"}
        row={"kind":"compiler-generated-rlib","path":rel,"file":{"bytes":len(b),"sha256":sha(b)},"artifact":x["artifact"],"producer":stable,"locked_source":verified}
        diagnostic_source={"kind":"compiler-generated-rlib","path":rel,"file":row["file"],"package":x["package"]["name"]+"-"+x["package"]["version"],"crate_sha256":verified["crate_sha256"]}
        summary,n=scan_short_source(index,len(sources),b,diagnostic_source,wanted)
        if not n:continue
        row.update(summary);sources.append(row);found+=n;need(found<=65536 and len(sources)<=256,"generated candidate bounds")
        added.append({"path":rel,"archive_sha256":row["file"]["sha256"],"artifact_raw_sha256":x["artifact_raw_sha256"],"rustc_raw_invocation_sha256":invocation["raw_invocation_sha256"]})
    return added
def unmatched_summary(rows,matched,unmatched,sources,source_map,phase):
    cohort=[]
    for x in unmatched:
        o=x["output"];f=x["fields"]
        cohort.append({"index":o["index"],"sha256":o["sha256"],"name":o["name"],"reason":x["reason"],"module":f.get("dll"),"symbol":f.get("symbol"),"type":f.get("type"),"name_type":f.get("name_type"),"module_class":f.get("module_class"),"object_header_hex":f["object_header_hex"]})
    return {"phase":phase,"output_count":len(rows),"matched_count":len(matched),"unmatched_count":len(unmatched),"source_archive_count":len(sources),"source_distinct_bodies":len(source_map),"source_index_sha256":sha(canonical(source_map)),"first_unmatched":unmatched[:16],"cohort":cohort[:256],"cohort_truncated":len(cohort)>256,"cohort_sha256":sha(canonical(cohort))}
def observed_generated_matches(target,unmatched,compiler):
    # Unproven owned intermediate candidates are metadata only, never admitted.
    wanted={x["output"]["sha256"] for x in unmatched};rows=[];total=0
    if not wanted:return rows
    build=target/TARGET/"release"
    for p in sorted(build.rglob("*")):
        if p.suffix not in (".rlib",".a",".lib") or p.name=="libwang_secure_stock_runtime.a":continue
        exact_regular_under(p,build);b=raw(p);total+=len(b);need(total<=768<<20,"owned generated archive scan budget")
        for row,body in archive_members(b):
            if row["sha256"] in wanted and body[:6]==b"\0\0\xff\xff\0\0":
                if len(rows)<8:rows.append({"path":p.relative_to(build).as_posix(),"archive_sha256":sha(b),"member":row,"producer_candidates":[x for x in compiler["target_invocations"] if x.get("derived_rlib_path")==p.relative_to(target.parent.parent).as_posix()],"status":"unadmitted-candidate-no-verified-producer-lineage"})
    return rows
CURRENT_STAGE="initial"
def stage(name):
    global CURRENT_STAGE
    CURRENT_STAGE=name
def redact(value,root,repo):
    value=value.replace(str(root),"<owned-root>").replace(str(repo),"<repo>").replace("/home/runner","<runner-home>")
    value=re.sub(r"https?://[^\s\"'<>]+","<redacted-url>",value)
    value=re.sub(r"(?i)\b(?:gh[pousr]_[A-Za-z0-9_]+|github_pat_[A-Za-z0-9_]+|bearer\s+[A-Za-z0-9._~+/=-]+)","<redacted-token>",value)
    value=re.sub(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}","<redacted-email>",value)
    clean=[]
    for line in value.splitlines():
        if re.search(r"(?i)\b(?:token|password|secret|credential|authorization|api[_-]?key)\s*[:=]",line):
            clean.append("<redacted diagnostic line>");continue
        clean.append("".join(x if x=="\t" or 32<=ord(x)<127 else "?" for x in line))
    return "\n".join(clean)
def failure_logs(root,repo):
    logmap={
        "signed-msys":[],
        "signed-rust":["tools/rust-key.log","tools/rust-sign.log"],
        "tool-identity":["tools/rustc-version.log","tools/cargo-version.log","tools/zig-version.log","tools/rustc-loader.log","tools/cargo-loader.log","tools/zig-loader.log"],
        "zig-cc-probe":["zig-cc-probe/compile.log"],
        "registry-fetch":["tools/registry-fetch.log","evidence/SecureRegistryAcquisition.json","evidence/SecureCcAdapterProbe.json"],
        "source-preflight":["evidence/SecureRegistryAcquisition.json"],
    }
    for i in (1,2):
        logmap["registry-copy-"+str(i)]=["evidence/SecureRegistryAcquisition.json"]
        logmap["cargo-build-"+str(i)]=["evidence/SecureRegistryAcquisition.json","evidence/SecureCcAdapterProbe.json","rebuild/cargo-build.log"]
        logmap["cargo-metadata-"+str(i)]=["rebuild/cargo-build.log","rebuild/metadata.json"]
        logmap["license-custody-"+str(i)]=["rebuild/metadata.json"]
        logmap["archive-scan-"+str(i)]=["rebuild/cargo-build.log"]
        logmap["short-provenance-"+str(i)]=["rebuild/cargo-build.log"]
    records=[]
    for rel in logmap.get(CURRENT_STAGE,[]):
        p=root/rel
        if not p.exists():continue
        try:
            exact_regular_under(p,root);n=p.stat().st_size;need(n<=4<<20,"failure log bound")
            b=p.read_bytes();need(len(b)==n,"failure log extent")
        except (ValueError,OSError):
            records.append({"log":rel,"status":"unadmitted log extent/path"});continue
        # Hash raw owned transcript, retain only bounded sanitized head/tail; never upload arbitrary logs.
        head=b[:1024];tail=b[-3072:] if n>4096 else b[1024:]
        records.append({"log":rel,"raw_bytes":n,"raw_sha256":sha(b),"truncated":n>4096,
                        "excerpt":redact((head+(b"\n<... truncated ...>\n" if n>4096 else b"")+tail).decode("utf-8","replace"),root,repo)[:4096]})
    return records
def inspect_coff_member(blob,m):
    offset=m["offset"];size=m["bytes"]
    need(type(offset) is int and type(size) is int and offset>=68 and size>=20 and offset+size<=len(blob),"archive member body extent")
    need(blob[offset-60:offset].hex()==m["raw_header_hex"],"archive member header identity")
    obj=blob[offset:offset+size]
    need(sha(obj)==m["sha256"] and obj[:2]==b"\x64\xaa","archive member body identity")
    nsec=int.from_bytes(obj[2:4],"little");optional=int.from_bytes(obj[16:18],"little")
    need(0<nsec<=32767 and optional==0 and 20+40*nsec<=len(obj),"native COFF section inventory")
    symoff,count=int.from_bytes(obj[8:12],"little"),int.from_bytes(obj[12:16],"little")
    stroff=symoff+18*count
    need(count==0 or 0<count<100000 and 20+40*nsec<=symoff<=len(obj)-18*count-4 and 4<=int.from_bytes(obj[stroff:stroff+4],"little")<=len(obj)-stroff,"COFF symbol table bounds")
    # An executable definition must own actual nonwritable code bytes, not alias any other raw section or the symbol/string table.
    intervals=[]
    for sec_id in range(1,nsec+1):
        q=20+40*(sec_id-1)
        length=int.from_bytes(obj[q+16:q+20],"little");rawoff=int.from_bytes(obj[q+20:q+24],"little")
        if rawoff and length:
            need(20+40*nsec<=rawoff and rawoff+length<=len(obj),"COFF raw section extent")
            intervals.append((rawoff,rawoff+length,sec_id))
    intervals.sort();isolated=set();previous_end=0
    symend=stroff+int.from_bytes(obj[stroff:stroff+4],"little") if count else 0
    for j,(start,end,sec_id) in enumerate(intervals):
        next_start=intervals[j+1][0] if j+1<len(intervals) else len(obj)
        if previous_end<=start and end<=next_start and (not count or end<=symoff or start>=symend):
            isolated.add(sec_id)
        previous_end=max(previous_end,end)
    undefined=set();code={};defined_counts={};i=0
    while i<count:
        off=symoff+18*i;row=obj[off:off+18];need(len(row)==18 and i+row[17]<count,"COFF auxiliary bounds")
        sec=int.from_bytes(row[12:14],"little",signed=True);value=int.from_bytes(row[8:12],"little")
        if row[16]==2 and (sec>0 or sec==0 and value==0):
            name=row[:8]
            if name[:4]==b"\0"*4:
                k=int.from_bytes(name[4:8],"little");extent=int.from_bytes(obj[stroff:stroff+4],"little")
                need(4<=k<extent,"COFF external symbol offset")
                end=obj.find(b"\0",stroff+k,stroff+extent);need(end>=0,"COFF external symbol terminator");name=obj[stroff+k:end]
            else:name=name.split(b"\0",1)[0]
            need(name,"COFF external symbol empty")
            name=name.decode("utf-8","strict")
            if sec==0:undefined.add(name)
            else:
                need(1<=sec<=nsec,"COFF external definition section range");defined_counts[name]=defined_counts.get(name,0)+1
                q=20+40*(sec-1);length=int.from_bytes(obj[q+16:q+20],"little")
                rawoff=int.from_bytes(obj[q+20:q+24],"little");flags=int.from_bytes(obj[q+36:q+40],"little")
                if sec in isolated and flags&0x20 and flags&0x20000000 and not flags&0x80000000 and length>=4 and value%4==0 and value<=length-4:
                    need(name not in code,"duplicate executable definition in member")
                    code[name]={"section":sec,"value":value,"raw_offset":rawoff+value,"section_flags":flags}
        i+=1+row[17]
    return {"undefined":sorted(undefined),"code_definitions":code,"defined_counts":defined_counts}
def repeat_byte_identity(a,b):
    # Raw bytes only. No rewriting, normalization, or equality inferred from metadata.
    common=min(len(a),len(b));first=None;blocks=0
    for start in range(0,common,65536):
        stop=min(start+65536,common);x=a[start:stop];y=b[start:stop]
        if x!=y:
            blocks+=1
            if first is None:first=start+next(i for i,(u,v) in enumerate(zip(x,y)) if u!=v)
    if first is None and len(a)!=len(b):first=common
    return {"equal":first is None,"pass1":{"bytes":len(a),"sha256":sha(a)},"pass2":{"bytes":len(b),"sha256":sha(b)},"first_offset":first,"common_differing_64k_blocks":blocks}
def repeat_ar_layout(blob):
    # Container headers/symbol tables included in comparison; no raw body exported.
    need(blob.startswith(b"!<arch>\n"),"repeat raw archive magic")
    rows=[];pos=8;long=b""
    while pos<len(blob):
        need(len(rows)<20000 and pos+60<=len(blob),"repeat archive header/count")
        h=blob[pos:pos+60];token=h[:16].rstrip(b" ");n=h[48:58].strip()
        need(h[58:60]==b"`\n" and n.isdigit(),"repeat archive header")
        n=int(n);start=pos+60;end=start+n;need(end+(n&1)<=len(blob),"repeat archive extent")
        role="member";name=token
        if token==b"//":role="long-name-table";need(not long,"repeat long-name table");long=blob[start:end]
        elif token in (b"/",b"/SYM64/"):role="symbol-index"
        elif token.startswith(b"/"):
            need(token[1:].isdigit() and int(token[1:])<len(long),"repeat long-name offset")
            tail=long[int(token[1:]):];ends=[tail.find(x) for x in (b"\0",b"/\n") if tail.find(x)>=0]
            need(ends,"repeat long-name terminator");name=tail[:min(ends)]
        else:name=token.rstrip(b"/")
        safe=name.decode("ascii") if re.fullmatch(rb"[A-Za-z0-9_.$@+/-]{1,256}",name) is not None and not name.startswith(b"/") and b"/" not in name else None
        rows.append({"index":len(rows),"role":role,"name":safe,"name_sha256":sha(name),"header_offset":pos,"body_offset":start,"bytes":n,"body_sha256":sha(blob[start:end]),"header_sha256":sha(h)})
        pos=end+(n&1)
    need(pos==len(blob),"repeat archive final extent");return rows
def coff_offset_region(body,off):
    if off is None:return None
    if off>=len(body):return "extent"
    if len(body)<20 or body[:2]!=b"\x64\xaa":return "non-native-coff"
    if off<4:return "coff-machine-section-count"
    if off<8:return "coff-timestamp"
    if off<16:return "coff-symbol-table-header"
    if off<20:return "coff-flags"
    def u16(o):return int.from_bytes(body[o:o+2],"little")
    def u32(o):return int.from_bytes(body[o:o+4],"little")
    nsec=u16(2);sym=u32(8);count=u32(12);head=20+u16(16)
    if head>len(body) or head+nsec*40>len(body):return "coff-unclassified"
    if off<head:return "coff-optional-header"
    if off<head+nsec*40:return "coff-section-header"
    for i in range(nsec):
        h=head+i*40;size=u32(h+16);data=u32(h+20);rel=u32(h+24);nr=u16(h+32)
        if size and data<=off<data+size<=len(body):return "coff-section-data"
        if nr and rel<=off<rel+nr*10<=len(body):return "coff-relocations"
    if sym and sym<=off<sym+count*18<=len(body):return "coff-symbol-table"
    if sym and sym+count*18<=off<len(body):return "coff-string-table-or-tail"
    return "coff-unclassified"
def repeat_archive_rows(a,b):
    x=repeat_ar_layout(a);y=repeat_ar_layout(b);first=[];different=0
    for i in range(max(len(x),len(y))):
        p=x[i] if i<len(x) else None;q=y[i] if i<len(y) else None
        if p==q:continue
        different+=1
        if len(first)>=4:continue
        entry={"index":i,"pass1":p,"pass2":q,"header_first_offset":None,"body_first_offset":None,"pass1_region":None,"pass2_region":None}
        if p is not None and q is not None:
            ah=a[p["header_offset"]:p["body_offset"]];bh=b[q["header_offset"]:q["body_offset"]]
            ab=a[p["body_offset"]:p["body_offset"]+p["bytes"]];bb=b[q["body_offset"]:q["body_offset"]+q["bytes"]]
            entry["header_first_offset"]=repeat_byte_identity(ah,bh)["first_offset"];off=repeat_byte_identity(ab,bb)["first_offset"];entry["body_first_offset"]=off
            entry["pass1_region"]=coff_offset_region(ab,off);entry["pass2_region"]=coff_offset_region(bb,off)
        first.append(entry)
    return {"pass1_count":len(x),"pass2_count":len(y),"different_count":different,"first_rows":first}
def repeat_source_rows(a,b):
    x=a["sources"];y=b["sources"];first=[];different=0
    for i in range(max(len(x),len(y))):
        p=x[i] if i<len(x) else None;q=y[i] if i<len(y) else None
        if p==q:continue
        different+=1
        if len(first)>=4:continue
        def row(v):
            if v is None:return None
            return {"kind":v["kind"],"path":v["path"],"row_sha256":sha(canonical(v)),"file":v["file"],"argv_sha256":v.get("producer",{}).get("argv_sha256")}
        first.append({"index":i,"pass1":row(p),"pass2":row(q),"changed_keys":sorted(k for k in set(p or {})|set(q or {}) if (p or {}).get(k)!=(q or {}).get(k))})
    return {"pass1_count":len(x),"pass2_count":len(y),"different_count":different,"first_rows":first}
def repeat_comparison(a,b,notices,prov,proofs):
    x,y=proofs;fields={"archive":repeat_byte_identity(a,b),"notices":repeat_byte_identity(*notices),"provenance":repeat_byte_identity(canonical(prov[0]),canonical(prov[1]))}
    for k in ("archive","graph","native_AA64_members","short_import_members","total_archive_members","short_provenance_sha256","member_map_sha256","required_definitions","build_argv"):
        fields["structural_"+k]=repeat_byte_identity(canonical(x[k]),canonical(y[k]))
    return {"format":"wang-win-arm64-archive-repeat-compare/1","fields":fields,"archive_rows":repeat_archive_rows(a,b),"source_rows":repeat_source_rows(*prov)}
def ring_trace_rows(active,home,target,locked,md,mode):
    p=[x for x in md["packages"] if x["name"]=="ring" and x["version"]=="0.17.14" and x["source"]=="registry+https://github.com/rust-lang/crates.io-index"]
    need(len(p)==1,"exact locked ring producer package")
    manifest=P(p[0]["manifest_path"]).parent
    verified=verify_registry_crate(home,locked,p[0],"build.rs")
    need(verified["crate_sha256"]=="a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7","exact locked ring source")
    directory=active/"ring-trace";rows={};files=sorted(directory.iterdir());need(0<len(files)<=128,"bounded actual ring C trace inventory")
    for f in files:
        exact_regular_under(f,directory);need(re.fullmatch(r"[0-9a-f]{64}\.json",f.name) is not None,"exact ring trace filename")
        row=json.loads(raw(f,4096));need(set(row)=={"mode","source","source_sha256","output","argv_sha256","effective_argv_sha256","argv_count","g3_index","g0_index"} and row["mode"] in (("original",) if mode=="original" else ("original","debug-free")),"exact ring trace row")
        for k in ("source","output"):
            v=row[k];need(isinstance(v,str) and re.fullmatch(r"[A-Za-z0-9_./+@-]{1,512}",v) and all(q not in ("",".","..") for q in v.split("/")),"exact ring trace relative path")
        need(f.name==sha(row["output"].encode())+".json" and all(isinstance(row[k],str) and re.fullmatch(r"[0-9a-f]{64}",row[k]) for k in ("source_sha256","argv_sha256","effective_argv_sha256")),"exact ring trace hashes")
        need(type(row["argv_count"]) is int and 0<row["argv_count"]<=8192 and type(row["g3_index"]) is int and 0<=row["g3_index"]<row["argv_count"],"actual ring debug argv bound")
        need((row["mode"]=="original" and row["g0_index"] is None and row["argv_sha256"]==row["effective_argv_sha256"]) or (row["mode"]=="debug-free" and row["g0_index"]==row["argv_count"] and row["argv_sha256"]!=row["effective_argv_sha256"]),"actual effective ring debug argv")
        source=exact_regular_under(manifest/row["source"],manifest);need(sha(raw(source,4<<20))==row["source_sha256"],"exact locked ring C source digest")
        out=exact_regular_under(target/row["output"],target);need(out.suffix==".o" and out.name not in rows,"unique actual ring output object")
        row["object"]=info(out,8<<20)
        if row["mode"]=="debug-free":need(not any(x["name"].startswith((".debug",".zdebug")) for x in coff_section_layout(raw(out,8<<20))),"actual ring debug-free producer object")
        rows[out.name]=row
    return {"locked_source":verified,"objects":rows}
def coff_section_layout(body):
    need(len(body)>=20 and body[:2]==b"\x64\xaa","ring native COFF object")
    def u16(o):return int.from_bytes(body[o:o+2],"little")
    def u32(o):return int.from_bytes(body[o:o+4],"little")
    nsec=u16(2);sym=u32(8);count=u32(12);end=20+40*nsec;strings=sym+18*count
    need(0<nsec<=32767 and u16(16)==0 and end<=sym<=len(body)-18*count-4 and 0<count<100000,"ring COFF symbol/header extent")
    extent=u32(strings);need(4<=extent<=len(body)-strings,"ring COFF string table extent")
    rows=[];intervals=[(0,end),(sym,strings+extent)]
    debug_names={".debug$S",".debug$T",".debug$P",".debug_info",".debug_abbrev",".debug_line",".debug_str",".debug_line_str",".debug_loc",".debug_loclists",".debug_ranges",".debug_rnglists",".debug_addr",".debug_str_offsets",".debug_frame",".debug_aranges",".debug_pubnames",".debug_pubtypes",".debug_macro",".debug_macinfo",".debug_names"}
    for i in range(nsec):
        q=20+40*i;name=body[q:q+8].split(b"\0",1)[0]
        if name.startswith(b"/"):
            need(name[1:].isdigit(),"exact COFF long section name offset")
            k=int(name[1:]);need(4<=k<extent,"COFF section name extent")
            term=body.find(b"\0",strings+k,strings+extent);need(term>=0,"COFF section name terminator");name=body[strings+k:term]
        need(re.fullmatch(rb"[A-Za-z0-9_.$+-]{1,256}",name) is not None,"COFF section name")
        name=name.decode("ascii");size=u32(q+16);off=u32(q+20);rel=u32(q+24);line=u32(q+28);nr=u16(q+32);nl=u16(q+34);flags=u32(q+36)
        need(not flags&0x01000000,"COFF extended relocation count outside diagnostic")
        if size and off:
            need(end<=off and off+size<=len(body),"COFF raw section bounds");intervals.append((off,off+size))
        if nr:need(rel>=end and rel+nr*10<=len(body),"COFF relocation bounds");intervals.append((rel,rel+nr*10))
        if nl:need(line>=end and line+nl*6<=len(body),"COFF line bounds");intervals.append((line,line+nl*6))
        # Discardable non-writable/non-executable recognized debug metadata only.
        debug=name in debug_names and bool(flags&0x02000000) and not flags&(0x20000000|0x80000000|0x20)
        rows.append({"section":i+1,"name":name,"offset":off,"bytes":size,"flags":flags,"raw":bool(off and size),"debug":debug})
    intervals.sort();need(all(a[1]<=b[0] for a,b in zip(intervals,intervals[1:])),"COFF section/relocation/symbol range overlap")
    return rows
def ring_roster_pair(trace):
    keys=("source","source_sha256","output","argv_sha256","argv_count","g3_index")
    full=[[{"name":name,"trace":row} for name,row in sorted(v["objects"].items())] for v in trace]
    stable=[[{"name":x["name"],**{k:x["trace"][k] for k in keys}} for x in rows] for rows in full]
    need(all(0<len(rows)<=128 for rows in full),"bounded complete ring C trace roster")
    return {"passes":full,"stable_sha256":[sha(canonical(rows)) for rows in stable],"equal":stable[0]==stable[1]}
def stable_ring_roster(pair,ordinal):
    keys=("source","source_sha256","output","argv_sha256","argv_count","g3_index")
    return [{"name":x["name"],**{k:x["trace"][k] for k in keys}} for x in pair["passes"][ordinal]]
def coff_debug_crc_outside(a,b,sections):
    # Exact LLVM19 WinCOFFWriter SectionDefinition.CheckSum metadata only.
    # Every other outside byte (including all relocation arrays and primary symbols) stays raw-equal.
    import zlib
    result={"different_count":0,"first_regions":[],"linked_equal":False,"reason":"unclassified"}
    nsec=int.from_bytes(a[2:4],"little");head=20+40*nsec
    def u16(x,o):return int.from_bytes(x[o:o+2],"little")
    def u32(x,o):return int.from_bytes(x[o:o+4],"little")
    sym=u32(a,8);count=u32(a,12);strings=sym+18*count;extent=u32(a,strings)
    regions=[{"kind":"header","offset":0,"bytes":head,"section":None,"symbol":None,"debug_crc":False}]
    debug_sections={z["section"]:z for z in sections if z["raw"] and z["debug"]}
    def add(kind,off,n,sec=None,symbol=None,debug_crc=False,extra=None):
        if n:
            need(0<=off<off+n<=len(a),"bounded COFF difference region")
            regions.append({"kind":kind,"offset":off,"bytes":n,"section":sec,"symbol":symbol,"debug_crc":debug_crc,**(extra or {})})
    for z in sections:
        sec=z["section"];q=20+40*(sec-1)
        if z["raw"]:add("debug-section" if z["debug"] else "functional-section",z["offset"],z["bytes"],sec)
        nr=u16(a,q+32);nl=u16(a,q+34)
        if nr:add("relocations",u32(a,q+24),nr*10,sec)
        if nl:add("line-numbers",u32(a,q+28),nl*6,sec)
    need(0<count<100000 and strings+extent<=len(a),"bounded COFF symbol/string layout")
    def name(row):
        n=row[:8]
        if n[:4]==b"\0"*4:
            k=u32(n,4);need(4<=k<extent,"COFF symbol name extent")
            end=a.find(b"\0",strings+k,strings+extent);need(end>=0,"COFF symbol name terminator");return a[strings+k:end]
        return n.split(b"\0",1)[0]
    symbols={};candidate={};j=0
    while j<count:
        p=sym+j*18;row=a[p:p+18];nb=row[17];need(j+nb<count,"COFF auxiliary record extent")
        sec=int.from_bytes(row[12:14],"little",signed=True);symbols[j]=sec
        add("symbol-record",p,18,sec if sec>0 else None,j)
        if nb:
            aux=p+18
            z=debug_sections.get(sec)
            # Section symbol itself must be exact, static/local, non-COMDAT, zero type/value,
            # exact section name/index and single aux record matching the actual header.
            valid=False;crc1=crc2=0
            if z is not None and not z["flags"]&0x1000 and nb==1 and row[16]==3 and u32(row,8)==0 and u16(row,14)==0 and name(row)==z["name"].encode("ascii") and row==b[p:p+18]:
                q=20+40*(sec-1);aa=a[aux:aux+18];bb=b[aux:aux+18]
                lo=z["offset"];hi=lo+z["bytes"]
                crc1=(zlib.crc32(a[lo:hi],0xffffffff)^0xffffffff)&0xffffffff
                crc2=(zlib.crc32(b[lo:hi],0xffffffff)^0xffffffff)&0xffffffff
                valid=(u32(aa,0)==z["bytes"] and u16(aa,4)==u16(a,q+32) and u16(aa,6)==u16(a,q+34) and u16(aa,12)==sec and aa[14:18]==b"\0"*4 and aa[:8]==bb[:8] and aa[12:]==bb[12:] and u32(aa,8)==crc1 and u32(bb,8)==crc2)
            if valid:
                need(sec not in candidate,"unique debug section checksum owner")
                candidate[sec]=j
                add("symbol-auxiliary",aux,8,sec,j);add("debug-section-crc",aux+8,4,sec,j,True,{"crc_pass1":crc1,"crc_pass2":crc2});add("symbol-auxiliary",aux+12,6,sec,j)
            else:add("symbol-auxiliary",aux,18*nb,sec if sec>0 else None,j)
        j+=1+nb
    add("string-table",strings,extent)
    # No non-debug relocation may reference any symbol defined by an omitted debug section.
    # All relocation bytes themselves remain outside the admitted fields.
    functional_reference=False;external_debug=False
    for j,sec in symbols.items():
        if sec in debug_sections and a[sym+j*18+16] in (2,5,105):external_debug=True
    for z in sections:
        if z["debug"]:continue
        q=20+40*(z["section"]-1);rel=u32(a,q+24);nr=u16(a,q+32)
        for j in range(nr):
            p=rel+10*j;index=u32(a,p+4);typ=u16(a,p+8)
            if typ and (index not in symbols or symbols[index] in debug_sections):functional_reference=True
    regions.sort(key=lambda x:x["offset"]);cursor=0;allowed=True
    def observe(z):
        nonlocal allowed
        lo=z["offset"];hi=lo+z["bytes"];u=a[lo:hi];v=b[lo:hi]
        if u==v or z["kind"]=="debug-section":return
        result["different_count"]+=1
        ok=z["kind"]=="debug-section-crc" and not functional_reference and not external_debug
        if not ok:allowed=False
        if len(result["first_regions"])<32:result["first_regions"].append({**z,"allowed":ok,"comparison":repeat_byte_identity(u,v)})
    for z in regions:
        lo=z["offset"];need(cursor<=lo,"disjoint exact COFF diagnostic regions")
        if cursor<lo:observe({"kind":"padding","offset":cursor,"bytes":lo-cursor,"section":None,"symbol":None,"debug_crc":False})
        observe(z);cursor=lo+z["bytes"]
    if cursor<len(a):observe({"kind":"padding","offset":cursor,"bytes":len(a)-cursor,"section":None,"symbol":None,"debug_crc":False})
    result["linked_equal"]=allowed and result["different_count"]<=32 and not functional_reference and not external_debug
    result["reason"]="verified-only-debug-crc" if result["linked_equal"] else "nondebug-relocation-reference" if functional_reference else "external-debug-symbol" if external_debug else "outside-unadmitted"
    return result
def ring_debug_pair_gate(a,b,trace):
    x=repeat_ar_layout(a);y=repeat_ar_layout(b);report={"format":"wang-win-arm64-ring-debug-gate/1","qualified":False,"reason":"unclassified","different_rows":0,"rows":[],"locked_source":[v["locked_source"] for v in trace],"actual_trace_counts":[len(v["objects"]) for v in trace],"roster":ring_roster_pair(trace),"allowlist":None,"allowlist_sha256":None}
    if len(a)!=len(b) or len(x)!=len(y):report["reason"]="archive-shape";return report
    cursor=0;qualified=True
    for p,q in zip(x,y):
        off=p["body_offset"];end=off+p["bytes"]
        if any(p[k]!=q[k] for k in p if k!="body_sha256") or a[cursor:off]!=b[cursor:off]:
            report["reason"]="archive-header-or-container";return report
        cursor=end
        if p["body_sha256"]==q["body_sha256"]:
            need(a[off:end]==b[off:end],"exact repeat unchanged raw member bytes");continue
        report["different_rows"]+=1
        if len(report["rows"])>=32:qualified=False;continue
        ab=a[off:end];bb=b[off:end]
        tr=[v["objects"].get(p["name"]) for v in trace]
        row={"index":p["index"],"name":p["name"],"pass1_sha256":p["body_sha256"],"pass2_sha256":q["body_sha256"],"trace":tr,"sections":[],"outside_debug_equal":False,"outside_linked_equal":False,"outside":None,"reason":"unclassified"}
        report["rows"].append(row)
        if p["role"]!="member" or any(v is None or v["object"]!={"bytes":len(ab),"sha256":h} for v,h in zip(tr,(p["body_sha256"],q["body_sha256"]))) or tr[0]["source"]!=tr[1]["source"] or tr[0]["source_sha256"]!=tr[1]["source_sha256"] or tr[0]["argv_sha256"]!=tr[1]["argv_sha256"] or tr[0]["output"]!=tr[1]["output"]:
            row["reason"]="ring-source-object-mismatch";qualified=False;continue
        try:
            aa=coff_section_layout(ab);bs=coff_section_layout(bb)
            if aa!=bs:row["reason"]="section-layout";qualified=False;continue
            start=0;outside=True
            for z in sorted((x for x in aa if x["raw"]),key=lambda x:x["offset"]):
                lo=z["offset"];hi=lo+z["bytes"];u=ab[lo:hi];v=bb[lo:hi]
                if u!=v:
                    if len(row["sections"])>=128:raise ValueError("bounded differing COFF section inventory")
                    row["sections"].append({**z,"comparison":repeat_byte_identity(u,v)})
                if z["debug"]:
                    if ab[start:lo]!=bb[start:lo]:outside=False
                    start=hi
            if ab[start:]!=bb[start:]:outside=False
            row["outside_debug_equal"]=outside
            row["outside"]=coff_debug_crc_outside(ab,bb,aa);row["outside_linked_equal"]=row["outside"]["linked_equal"]
            row["reason"]="debug-only" if row["outside_linked_equal"] and row["sections"] and all(z["debug"] for z in row["sections"]) else "non-debug-difference"
            if row["reason"]!="debug-only":qualified=False
        except ValueError:
            row["reason"]="coff-layout-refused";qualified=False
    if a[cursor:]!=b[cursor:]:report["reason"]="archive-trailing-bytes";return report
    selected={row["name"] for row in report["rows"] if row["reason"]=="debug-only"}
    unaffected_equal=all(v==trace[1]["objects"].get(name) for name,v in trace[0]["objects"].items() if name not in selected)
    qualified=qualified and report["different_rows"]==len(report["rows"]) and report["different_rows"]>0 and trace[0]["locked_source"]==trace[1]["locked_source"] and report["roster"]["equal"] and unaffected_equal
    report["qualified"]=qualified;report["reason"]="verified-ring-debug-only" if qualified else "ring-roster-mismatch" if not report["roster"]["equal"] else "unaffected-ring-object-difference" if not unaffected_equal else "not-exclusive-ring-debug"
    if qualified:
        keys=("source","source_sha256","output","argv_sha256","argv_count","g3_index")
        report["allowlist"]=sorted(({k:row["trace"][0][k] for k in keys} for row in report["rows"]),key=lambda x:x["output"])
        need(len({x["output"] for x in report["allowlist"]})==len(report["allowlist"]) and len(canonical(report["allowlist"]))<=32<<10,"exact enrolled ring debug allowlist")
        report["allowlist_sha256"]=sha(canonical(report["allowlist"]))
    return report
def main(repo,root):
    need(sys.version_info>=(3,12),"Python version")
    base=module(repo,BASE,BASE_GIT);c=base.module(repo,"signed_inputs",base.CUSTODY);r4=base.module(repo,"historical_zig_provenance",base.R4)
    evidence=root/"evidence";c.owned_root(root,evidence)
    src=source(repo);lock=tomllib.loads(src["crates/wang-secure-stock-runtime/Cargo.lock"].decode())
    required={"wang_h2_tls_archive_version"}
    for rel,g in SHIMS.items():
        b=raw(repo/rel,1<<20);need(git(b)==g,"shim source guard")
        required.update(re.findall(r"(?m)^extern (?:int(?:32|64)_t|unsigned int)\s+((?:proof_|wang_h[23]_|wang_secure_)[a-z0-9_]+)\(",b.decode()))
    excluded={"wang_h2_event_v2","wang_h2_op","wang_h2_op_https","wang_h3_drain_op","wang_h3_op"}
    need(not required&excluded and len(required)==49,"exact required Rust definition family")
    stage("signed-msys");c.main(root,evidence)
    need(all(info(evidence/n,base.MAX_JSON)["sha256"]==h for n,h in base.CUSTODY_FILES.items()),"prior exact signed custody receipt")
    need(sha(raw(repo/"LICENSE",64<<10))=="87beca26fe32aab3f58a3bac3aa1c8e44bc2c04d216f7632039297a5a8f6a67c","Wang license pin")
    packages=root/"signed-packages";packages.mkdir(mode=0o700)
    for role,name,ver,expected,*_ in c.PKGS:
        f=root/"scratch"/(name+"-"+ver+"-any.pkg.tar.zst")
        need(info(f,20_000_000)["sha256"]==expected,"signed MSYS2 input raw")
        observed=json.loads(raw(evidence/(role+"-observed.json"),512<<10))
        base.package_unpack(c,role,f,packages,observed,base.child_env(root/"scratch"))
    t=root/"tools";base.fresh(t)
    stage("signed-rust");auth=base.rust_authority(t);write(evidence/"SecureRustAuthority.json",auth)
    signed=tomllib.loads(raw(t/"Manifest.toml",1<<20).decode())
    prefix=t/"prefix";prefix.mkdir(mode=0o700)
    stage("signed-components");components={}
    for pkg,triple,comp in (("rustc",HOST,"rustc"),("cargo",HOST,"cargo"),("rust-std",HOST,"rust-std-"+HOST),("rust-std",TARGET,"rust-std-"+TARGET)):
        row=signed["pkg"][pkg]["target"][triple]
        stem=pkg+"-"+VERSION+"-"+triple
        need(row["available"] is True and row["xz_url"]=="https://static.rust-lang.org/dist/2026-07-09/"+stem+".tar.xz","signed target component row")
        archive=t/(stem+".tar.xz")
        fetch_component(base,row["xz_url"],row["xz_hash"],archive)
        components[stem]=component(base,archive,stem,comp,prefix)
        archive.unlink()
    stage("zig");zigarch=t/(base.ZIG_STEM+".tar.xz");base.fetch(base.ZIG_URL,zigarch,base.ZIG_BYTES,base.ZIG_SHA,base.ZIG_BYTES)
    zigroot=t/"zig";zi=base.tool_unpack(zigarch,zigroot,base.ZIG_STEM,"zig",r4,base.MAX_TOOL_EXPANDED);base.tool_tree_identity(zigroot,zi)
    zig=zigroot/"zig";rustc=prefix/"bin/rustc";cargo=prefix/"bin/cargo"
    env=base.child_env(t);env["LD_LIBRARY_PATH"]=str(prefix/"lib")
    # Exact signed compiler processes; actual host dependencies recorded (not target libraries).
    stage("tool-identity");tools={}
    loader=P("/lib64/ld-linux-x86-64.so.2").resolve(strict=True)
    for n,p in (("rustc",rustc),("cargo",cargo),("zig",zig)):
        elf=base.run([P("/usr/bin/readelf"),"-l","-d",p],t,env,t/(n+"-elf.log"),15).decode("ascii")
        mapped={}
        if "Requesting program interpreter" in elf:
            need("/lib64/ld-linux-x86-64.so.2" in elf,"exact host loader")
            listing=base.run([loader,"--list",p],t,env,t/(n+"-loader.log"),15).decode("ascii")
            for line in listing.splitlines():
                line=line.strip()
                if re.fullmatch(r"linux-vdso\.so\.1 \(0x[0-9a-f]+\)",line):continue
                match=re.fullmatch(r"(?:\S+ => )?(/\S+) \(0x[0-9a-f]+\)",line)
                need(match is not None,"tool loader mapping")
                real=P(match[1]).resolve(strict=True)
                need(real.is_relative_to(prefix) or real.parent==P("/usr/lib/x86_64-linux-gnu"),"tool loader path outside scope")
                mapped[str(real)]=info(real)
            need(mapped,"dynamic tool loader receipt")
        tools[n]={"file":info(p),"loader":info(loader),"mapped":mapped,"elf_sha256":sha(elf.encode())}
    tools["host_linker"]={"cc":info(P("/usr/bin/cc").resolve(strict=True)),"ld":info(P("/usr/bin/ld").resolve(strict=True))}
    rv=base.run([rustc,"-Vv"],t,env,t/"rustc-version.log",30).decode()
    cv=base.run([cargo,"-Vv"],t,env,t/"cargo-version.log",30).decode()
    zv=base.run([zig,"version"],t,env,t/"zig-version.log",30).decode().strip()
    need("release: "+VERSION in rv.splitlines() and "commit-hash: "+COMMIT in rv.splitlines() and "host: "+HOST in rv.splitlines() and cv.startswith("cargo "+VERSION+" ") and zv=="0.14.1","exact tool versions")
    targetdir=prefix/"lib/rustlib"/TARGET/"lib"
    need(targetdir.is_dir() and not targetdir.is_symlink(),"signed target std")
    tools["target_std_map_sha256"]=sha(canonical({p.name:info(p) for p in sorted(targetdir.iterdir()) if p.is_file() and not p.is_symlink()}))
    signed_pins=signed_std_archives(prefix,targetdir);tools["signed_target_archive_pins"]=signed_pins
    write(evidence/"SecureToolInputs.json",{"components":components,"zig":zi,"versions":[rv,cv,zv],"tools":tools})
    stage("zig-cc-probe");cc_probe=signed_cc_probe(base,c,root,evidence,zig,zigroot,packages)
    source_dir=root/"frozen-source";source_dir.mkdir(mode=0o700)
    for rel,b in src.items():
        p=source_dir/rel;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(b)
    pkg=source_dir/"crates/wang-secure-stock-runtime"
    for d in (pkg,*pkg.parents):
        need(not (d/".cargo/config").exists() and not (d/".cargo/config").is_symlink() and not (d/".cargo/config.toml").exists() and not (d/".cargo/config.toml").is_symlink(),"unreviewed ancestor Cargo configuration")
    seed=root/"registry-seed";seed.mkdir(mode=0o700)
    acq=env|{"CARGO_HOME":str(seed),"RUSTC":str(rustc),"CARGO_NET_RETRY":"0","CARGO_HTTP_TIMEOUT":"30","CARGO_REGISTRIES_CRATES_IO_PROTOCOL":"sparse"}
    stage("registry-fetch");base.run([cargo,"fetch","--locked"],pkg,acq,t/"registry-fetch.log",360)
    need(not (seed/"config").exists() and not (seed/"config.toml").exists(),"no external Cargo config")
    locked=registry(lock,seed,None)
    acquisition=registry_summary(lock,locked,83)
    write(evidence/"SecureRegistryAcquisition.json",acquisition)
    require_seed(acquisition)
    stage("source-preflight");preflight,_=scan_authenticated_sources(prefix,targetdir,signed_pins,lock,seed,locked,set(),False)
    need(len(canonical(preflight))<=128<<10,"compact source preflight inventory")
    write(evidence/"SecureShortSourcePreflight.json",preflight)
    # Cargo resolver offline only; no claim of OS network sandbox for signed dependency build scripts.
    # Two isolated same-path passes; only index/cache copied, no extracted sources or build files reused.
    ring_gate=None;correction=None
    for mode in ("original","debug-free"):
        archives=[];proofs=[];notice_rows=[];provenance_rows=[];ring_traces=[]
        for ordinal in (1,2):
            stage("registry-copy-"+str(ordinal));active=root/"rebuild";base.fresh(active);home=active/"cargo";home.mkdir(mode=0o700)
            for name in ("index","cache"):
                shutil.copytree(seed/"registry"/name,home/"registry"/name,symlinks=True)
            need(not any(p.is_symlink() for p in home.rglob("*")),"registry cache symlink")
            copied=registry(lock,home,None);require_seed(registry_summary(lock,copied,83));need(copied==locked,"independent registry cache copy mismatch")
            target=active/"target";cc=active/"cc";ar=active/"ar";trace_root=active/"ring-trace";trace_root.mkdir(mode=0o700)
            # Signed MSYS2 header search and authenticated Zig resource; target C only.
            import shlex
            def wrapper(p,args):
                p.write_text("#!/bin/sh\nexec "+shlex.join(map(str,args))+" \"$@\"\n");p.chmod(0o700)
            need(write_cc_wrapper(cc,zig,zigroot,packages)==cc_probe["wrapper_sha256"],"exact signed target adapter wrapper")
            wrapper(ar,[zig,"ar"])
            maps=[(source_dir,"/wang/source"),(active,"/wang/build"),(home,"/wang/registry"),(prefix,"/wang/rust-toolchain")]
            renv=base.child_env(active)|{"LD_LIBRARY_PATH":str(prefix/"lib"),"CARGO_HOME":str(home),"CARGO_NET_OFFLINE":"true","CARGO_REGISTRIES_CRATES_IO_PROTOCOL":"sparse","CARGO_TARGET_DIR":str(target),"RUSTC":str(rustc),
                "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER":"/usr/bin/cc",
                "CC_aarch64_pc_windows_gnullvm":str(cc),"AR_aarch64_pc_windows_gnullvm":str(ar),
                "WANG_SECURE_RING_MODE":mode,"WANG_SECURE_RING_SOURCE_ROOT":str(home/"registry/src"),"WANG_SECURE_RING_TARGET_ROOT":str(target),"WANG_SECURE_RING_TRACE_ROOT":str(trace_root),
                "RUSTFLAGS":" ".join("--remap-path-prefix="+str(p)+"="+v for p,v in maps),
                "CFLAGS_aarch64_pc_windows_gnullvm":" ".join("-ffile-prefix-map="+str(p)+"="+v for p,v in maps)}
            if mode=="debug-free":
                need(ring_gate is not None and ring_gate["qualified"],"exact original ring allowlist authority")
                renv.update({"WANG_SECURE_RING_ALLOWLIST":str(root/"ring-debug-allowlist.json"),"WANG_SECURE_RING_ALLOWLIST_SHA":ring_gate["allowlist_sha256"]})
            argv=[cargo,"build","--offline","--locked","--release","--lib","--target",TARGET,"-j2","-vv","--message-format=json-render-diagnostics"]
            stage("cargo-build-"+str(ordinal));base.run(argv,pkg,renv,active/"cargo-build.log",900)
            stage("cargo-metadata-"+str(ordinal));mdbytes=base.run([cargo,"metadata","--offline","--locked","--format-version","1","--filter-platform",TARGET,"--quiet"],pkg,renv,active/"metadata.json",60)
            stage("license-custody-"+str(ordinal));graph,notice=graph_and_notices(json.loads(mdbytes),home,lock,repo,prefix,packages,c)
            ring_traces.append(ring_trace_rows(active,home,target,locked,json.loads(mdbytes),mode))
            stage("archive-scan-"+str(ordinal));archive=target/TARGET/"release/libwang_secure_stock_runtime.a";blob=raw(archive)
            # Before existing strict parser, preserve actual compact member-kind diagnosis.
            need(blob.startswith(b"!<arch>\n"),"native archive container")
            pos=8;index=0;kinds={};odd=[];ident=hashlib.sha256()
            while pos<len(blob):
                need(index<20000 and pos+60<=len(blob),"archive member count/header")
                hdr=blob[pos:pos+60];name=hdr[:16].rstrip(b" ");size=hdr[48:58].strip()
                need(hdr[58:60]==b"\x60\n" and size.isdigit(),"archive member header")
                size=int(size);start=pos+60;end=start+size;need(end<=len(blob),"archive member extent")
                if name not in (b"/",b"//"):
                    body=blob[start:end];kind=c.object_role(body);kinds[kind]=kinds.get(kind,0)+1
                    row={"index":index,"header_hex":hdr.hex(),"bytes":size,"sha256":sha(body),"kind":kind}
                    ident.update(canonical(row))
                    if kind!="AA64-coff" and len(odd)<16:odd.append(row)
                pos=end+(size&1);index+=1
            need(pos==len(blob) and kinds,"archive extent")
            write(evidence/("ArchiveKindPass"+str(ordinal)+".json"),{"counts":kinds,"identity_sha256":ident.hexdigest(),"first_unadmitted":odd})
            need(set(kinds)=={"AA64-coff","AA64-short-import"},"unadmitted native archive member kind; inspect compact diagnosis")
            build_log=raw(active/"cargo-build.log",4<<20);compiler=actual_rustc_invocations(build_log,rustc,target,pkg)
            stage("short-provenance-"+str(ordinal))
            provenance,summary,generated=short_provenance(prefix,targetdir,signed_pins,lock,home,locked,blob,preflight,build_log,compiler,json.loads(mdbytes),target,evidence,ordinal)
            need(summary["output_count"]==kinds["AA64-short-import"],"exact short import population")
            # Record mismatch first; even missing generated evidence cannot erase authenticated-source diagnosis.
            write(evidence/("ShortImportPass"+str(ordinal)+".json"),summary)
            if provenance["unmatched"]:
                candidates=observed_generated_matches(target,provenance["unmatched"],compiler)
                compact={"final_producer":compiler["final"],"unadmitted_generated":candidates}
                need(len(canonical(compact))<=16<<10,"generated import diagnostic cap")
                write(evidence/("ShortImportGenerated"+str(ordinal)+".json"),compact)
                raise ValueError("unmatched authenticated short imports; no producer admission")
            need(len(canonical(provenance))<=4<<20,"bounded exact short import provenance")
            provenance_rows.append(provenance)
            members=base.members(c,blob)
            need(len(members)==sum(kinds.values()) and all(x["kind"] in kinds for x in members),"exact typed native archive member population")
            member_rows=[]
            for x in members:
                if x["kind"]=="AA64-short-import":
                    row=next(y for y in provenance["matched"] if y["output"]["index"]==x["index"])
                    need(x["sha256"]==row["output"]["sha256"] and x["import"]==row["fields"]["dll"]+"!"+row["fields"]["import_name"],"short import parser consistency")
                    member_rows.append({**x,"symbols":sorted(x["symbols"]),"external_symbols":sorted(x["external_symbols"]),"short_provenance":row})
                else:
                    actual=inspect_coff_member(blob,x)
                    member_rows.append({**x,"symbols":sorted(x["symbols"]),"external_symbols":sorted(x["external_symbols"]),**actual})
            found={}
            for name in sorted(required):
                hit=[x for x in member_rows if name in x["external_symbols"]]
                need(all(x["kind"]=="AA64-coff" for x in hit),"short import cannot define required Rust code")
                need(len(hit)==1 and hit[0]["defined_counts"].get(name)==1 and name in hit[0]["code_definitions"],"missing/ambiguous/non-executable exact Rust definition "+name)
                found[name]={"member":hit[0]["name"],"index":hit[0]["index"],"sha256":hit[0]["sha256"],**hit[0]["code_definitions"][name]}
            proofs.append({"archive":info(archive),"graph":graph,"native_AA64_members":kinds["AA64-coff"],"short_import_members":kinds["AA64-short-import"],"total_archive_members":len(members),"short_provenance_sha256":sha(canonical(provenance)),"actual_staticlib_producer":compiler["final"],"actual_generated_producers":generated,"member_map_sha256":sha(canonical(member_rows)),"required_definitions":found,"build_argv":[str(x) for x in argv],"build_log_sha256":sha(raw(active/"cargo-build.log",4<<20)),"metadata_raw_sha256":sha(mdbytes)})
            notice_rows.append(notice)
            out=root/("archive-"+str(ordinal)+".a");shutil.copyfile(archive,out)
            archives.append(out)
            need(source(repo)==src and all(raw(source_dir/p,1<<20)==b for p,b in src.items()),"source drift")
            # Retain only exact archive/receipt; remove own full build/cache before second pass.
            shutil.rmtree(active)
        stage("repeat-compare");a,b=proofs
        raw_a,raw_b=raw(archives[0]),raw(archives[1]);comparison=repeat_comparison(raw_a,raw_b,notice_rows,provenance_rows,proofs)
        need(len(canonical(comparison))<=64<<10,"bounded actual repeat comparison");write(evidence/"SecureArchiveRepeatCompare.json",comparison)
        if mode=="original" and raw_a!=raw_b:
            ring_gate=ring_debug_pair_gate(raw_a,raw_b,ring_traces);ring_gate["original_comparison"]=comparison
            other_equal=all(f["equal"] for k,f in comparison["fields"].items() if k not in ("archive","structural_archive","structural_member_map_sha256"))
            if not other_equal:ring_gate["qualified"]=False;ring_gate["reason"]="non-archive-proof-difference";ring_gate["allowlist"]=None;ring_gate["allowlist_sha256"]=None
            need(len(canonical(ring_gate))<=128<<10,"bounded exact ring debug gate");write(evidence/"SecureRingDebugGate.json",ring_gate)
            if ring_gate["qualified"]:
                write(root/"ring-debug-allowlist.json",ring_gate["allowlist"]);need(info(root/"ring-debug-allowlist.json",32<<10)["sha256"]==ring_gate["allowlist_sha256"],"exact owned correction allowlist")
            # Preserve metadata only before clearing exact owned original pair artifacts; same path fresh second pair.
                held=root/"original-proof";held.mkdir(mode=0o700)
                for pattern in ("ArchiveKindPass[12].json","ShortImportStaticPass[12].json","ShortImportPass[12].json","SecureArchiveRepeatCompare.json"):
                    for p in evidence.glob(pattern):p.rename(held/p.name)
                for p in archives:p.unlink()
                del raw_a,raw_b
                continue
        if mode=="debug-free":
            need(ring_gate is not None and ring_gate["qualified"],"exact original debug-only qualification")
            roster=ring_roster_pair(ring_traces)
            need(roster["equal"] and all(stable_ring_roster(roster,i)==stable_ring_roster(ring_gate["roster"],i) for i in (0,1)),"exact entire ring C trace roster across both modes and passes")
            selected={row["name"] for row in ring_gate["rows"]}
            for i in (0,1):
                old={x["name"]:x["trace"] for x in ring_gate["roster"]["passes"][i]}
                new=ring_traces[i]["objects"]
                need(set(new)==set(old) and all((new[name]["mode"]=="debug-free" if name in selected else new[name]==old[name]) for name in old),"exact only enrolled ring C debug flag and unaffected original object bytes")
            affected=[]
            for row in ring_gate["rows"]:
                current=[v["objects"].get(row["name"]) for v in ring_traces]
                need(all(x is not None and x["source"]==old["source"] and x["source_sha256"]==old["source_sha256"] and x["argv_sha256"]==old["argv_sha256"] and x["g0_index"]==x["argv_count"] for x,old in zip(current,row["trace"])),"exact same ring source and argv except last debug flag")
                affected.append({"index":row["index"],"name":row["name"],"trace":current})
            correction={"affected":affected,"roster":roster}
            need(len(canonical(correction))<=128<<10,"bounded actual ring correction");write(evidence/"SecureRingCorrection.json",correction)
        need(raw_a==raw_b and notice_rows[0]==notice_rows[1] and provenance_rows[0]==provenance_rows[1],"independent raw archive/notice/provenance mismatch")
        need(all(a[k]==b[k] for k in ("archive","graph","native_AA64_members","short_import_members","total_archive_members","short_provenance_sha256","member_map_sha256","required_definitions","build_argv")),"independent structural/graph mismatch")
        break
    out=root/"validated-archive";out.mkdir(mode=0o700)
    shutil.copyfile(archives[0],out/"libwang_secure_stock_runtime.a")
    (out/"SecureArchiveNotices.txt").write_bytes(notice_rows[0])
    write(out/"SecureShortImportProvenance.json",provenance_rows[0])
    write(out/"SecureArchiveReceipt.json",{"tool_authority":auth,"tool_inputs":json.loads(raw(evidence/"SecureToolInputs.json",4<<20)),"msys2_custody_sha256":{p.name:info(p,4<<20)["sha256"] for p in sorted(evidence.glob("*.json")) if p.name in ("CustodyInspection.json","Keyring.json","crt-auth.json","crt-observed.json","headers-auth.json","headers-observed.json","compiler-rt-auth.json","compiler-rt-observed.json")},"format":"wang-win-arm64-secure-archive-custody/1","source_commit":os.environ["CANDIDATE"],"source_tree":os.environ["EXPECTED_TREE"],"workflow_commit":os.environ["GITHUB_SHA"],"run_id":os.environ["GITHUB_RUN_ID"],"attempt":os.environ["GITHUB_RUN_ATTEMPT"],"target":TARGET,"source_hashes":{p:sha(b) for p,b in src.items()},"lock_sha256":sha(src["crates/wang-secure-stock-runtime/Cargo.lock"]),"archive_sha256":a["archive"]["sha256"],"archive_bytes":a["archive"]["bytes"],"native_AA64_members":a["native_AA64_members"],"short_import_members":a["short_import_members"],"total_archive_members":a["total_archive_members"],"short_provenance_sha256":a["short_provenance_sha256"],"notices_sha256":sha(notice_rows[0]),"tool_receipt_sha256":info(evidence/"SecureToolInputs.json",4<<20)["sha256"],"registry_acquisition":acquisition,"cc_adapter_probe":cc_probe,"source_preflight_sha256":preflight["source_inventory_sha256"],"passes":proofs,"repeat_comparison":comparison,"ring_debug_gate":ring_gate,"ring_correction":correction,"repeat_raw_equal":True,"provider_release":False,"redistributionAuthorized":False,"executed_PE":False})
    print("Authenticated secure Rust archive custody only; no PE execution or provider release")
if __name__=="__main__":
    if len(sys.argv)!=3:raise SystemExit("secure archive custody failed; see bounded diagnostic")
    root=P(sys.argv[2])
    try:
        main(P(sys.argv[1]),root)
    except Exception as e:
        try:
            # Only owned fixed failure receipt, no archive or external data.
            owner=root/"OWNER"
            expected=os.environ.get("GITHUB_RUN_ID","")+":"+os.environ.get("GITHUB_RUN_ATTEMPT","")+":"+os.environ.get("CANDIDATE","")
            expected_path=P(os.environ.get("RUNNER_TEMP","/nonexistent"))/("wang-arm64-msys2-custody-"+os.environ.get("GITHUB_RUN_ID","")+"-"+os.environ.get("GITHUB_RUN_ATTEMPT",""))
            if root==expected_path and root.is_dir() and not root.is_symlink() and root.resolve()==root and owner.is_file() and not owner.is_symlink() and owner.read_text()==expected+"\n" and (root/"evidence").is_dir() and not (root/"evidence").is_symlink():
                p=root/"evidence"/"SecureArchiveFailure.json"
                if not p.exists():write(p,{"scope":"incomplete archive custody only; no PE execution or release","error_type":type(e).__name__,"stage":CURRENT_STAGE,"message":redact(str(e),root,P(sys.argv[1]))[:1800],"actual_logs":failure_logs(root,P(sys.argv[1])),"member_diagnostics":[json.loads(raw(x,64<<10)) for x in sorted((root/"evidence").glob("ArchiveKindPass[12].json"))],"short_diagnostics":[json.loads(raw(x,128<<10)) for pattern in ("ShortImportStaticPass[12].json","ShortImportPass[12].json") for x in sorted((root/"evidence").glob(pattern))],"generated_diagnostics":[json.loads(raw(x,16<<10)) for x in sorted((root/"evidence").glob("ShortImportGenerated[12].json"))],"source_scan_error":e.context if isinstance(e,SourceArchiveError) else None,"repeat_diagnostics":json.loads(raw(root/"evidence/SecureArchiveRepeatCompare.json",64<<10)) if (root/"evidence/SecureArchiveRepeatCompare.json").is_file() else None,"ring_debug_gate":json.loads(raw(root/"evidence/SecureRingDebugGate.json",128<<10)) if (root/"evidence/SecureRingDebugGate.json").is_file() else None,"ring_correction":json.loads(raw(root/"evidence/SecureRingCorrection.json",128<<10)) if (root/"evidence/SecureRingCorrection.json").is_file() else None})
        except Exception:
            pass  # Receipt failure must not print raw exception or traceback.
        raise SystemExit("secure archive custody failed; see bounded diagnostic") from None
