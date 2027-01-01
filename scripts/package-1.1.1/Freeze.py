# scripts/package-1.1.1/Freeze.py
import argparse, hashlib, json, math, os, pathlib, platform, re, shutil, stat, subprocess, tarfile, struct
P=pathlib.Path
VERSION="1.1.1"
BASE="scripts/package-1.1.1"
SOURCE_GATE=BASE+"/SourceGate.py"
SOURCE_PROOF=BASE+"/SourceProof.py"
POLICY=BASE+"/TargetPolicy.json"
WASM_PATH="crates/wang-core/assets/wang_wasm.wasm"
EXTRAS=("scripts/install.sh","scripts/install.ps1","LICENSE")
STATIC=(POLICY,SOURCE_PROOF,SOURCE_GATE,BASE+"/Freeze.py",BASE+"/Collect.py",BASE+"/TargetHandoff.py",BASE+"/AcceptanceController.py",BASE+"/QualifyPosix.py",BASE+"/QualifyWindows.ps1",".github/workflows/package-1.1.1.yml","Cargo.toml","Cargo.lock","rust-toolchain.toml",".cargo/config.toml",".gitattributes","scripts/stage-release-wasm-input.ps1","scripts/build-msi.ps1","deploy/wang.msi.wxs","scripts/package-windows-embed-sdk.ps1","examples/embed/wang_embed.h",WASM_PATH,*EXTRAS)
# Signed ARM64 metadata outside the full crates/wang-aot provider tree.
# The four paths are exact ordinary checkout inputs; historical commits and
# their frozen artifacts are not altered.
STATIC+=("scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt",
         "scripts/package-1.1.0/WindowsArm64SignedBase214Materialization.json",
         "scripts/package-1.1.0/WindowsArm64SignedSecure223Imports.txt",
         "scripts/package-1.1.0/WindowsArm64SignedSecure223Materialization.json")
ROWS={
"x86_64-unknown-linux-musl":("ubuntu-24.04","Linux","X64","x86_64-unknown-linux-gnu"),
"aarch64-unknown-linux-musl":("ubuntu-24.04-arm","Linux","ARM64","aarch64-unknown-linux-gnu"),
"x86_64-pc-windows-msvc":("windows-2025","Windows","X64","x86_64-pc-windows-msvc"),
"aarch64-pc-windows-msvc":("windows-11-arm","Windows","ARM64","aarch64-pc-windows-msvc"),
"aarch64-apple-darwin":("macos-26","Darwin","ARM64","aarch64-apple-darwin")}
MAX_FILE=512*1024*1024
def need(ok,message):
    if not ok: raise RuntimeError(message)
def exact(v,n=64): return isinstance(v,str) and re.fullmatch(r"[0-9a-f]{"+str(n)+"}",v) is not None
def keys(v,*ks): return isinstance(v,dict) and set(v)==set(ks)
def distinct_pairs(pairs):
    d={}
    for k,v in pairs:
        need(k not in d,"duplicate JSON key");d[k]=v
    return d
def regular(p,limit=MAX_FILE):
    p=P(p);s=p.lstat();need(stat.S_ISREG(s.st_mode) and 0<s.st_size<=limit and not p.is_symlink(),"unexpected file: "+str(p))
    need(not (getattr(s,"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0)),"reparse file")
    return s.st_size
def digest(p,limit=MAX_FILE):
    n=regular(p,limit);h=hashlib.sha256()
    with P(p).open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
    need(P(p).stat().st_size==n,"file length changed")
    return {"bytes":n,"sha256":h.hexdigest()}
def finite_float(value):
    out=float(value);need(math.isfinite(out),"nonfinite receipt number");return out
def no_constant(value):raise RuntimeError("nonfinite receipt constant")
def read(p):
    regular(p,8*1024*1024)
    return json.loads(P(p).read_text(encoding="utf-8"),object_pairs_hook=distinct_pairs,parse_float=finite_float,parse_constant=no_constant)
def write(p,v):
    with P(p).open("x",encoding="utf-8",newline="\n") as f:json.dump(v,f,sort_keys=True,separators=(",",":"));f.write("\n")
def safe_leaf(s):return isinstance(s,str) and re.fullmatch(r"[A-Za-z0-9_.-]+",s) is not None and s not in (".","..")
def owned_dir(p):
    p=P(p);need(p.is_dir() and not p.is_symlink(),"ordinary directory required")
    need(not (getattr(p.lstat(),"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0)),"reparse directory")
    return p
def inventory(p): return {x.name for x in owned_dir(p).iterdir()}
def checkout_file(s):
    need(isinstance(s,str) and "\\" not in s and ":" not in s and all(safe_leaf(k) for k in s.split("/")),"unsafe tracked path")
    p=P(s);need(not any(x.is_symlink() for x in (p,*p.parents)),"symlink tracked path")
    return p
def command(args,env=None,capture=False,timeout=2400):
    args=[str(x) for x in args]
    if capture:return subprocess.check_output(args,env=env,timeout=timeout,text=True,encoding="utf-8").strip()
    subprocess.run(args,env=env,timeout=timeout,check=True)
def git(*args):return command(["git","--no-replace-objects",*args],capture=True,timeout=60)
def identity(commit,tree,derived=False):
    E=os.environ
    need(E.get("GITHUB_EVENT_NAME")=="workflow_dispatch" and E.get("GITHUB_REPOSITORY")=="neko233-com/wang-lang" and E.get("GITHUB_REPOSITORY_ID")=="1485867597" and E.get("GITHUB_REF")=="refs/heads/main","wrong workflow authority")
    event=read(P(E["GITHUB_EVENT_PATH"]));repo=event["repository"]
    need(repo["id"]==1485867597 and repo["full_name"]=="neko233-com/wang-lang" and repo["private"] is False and repo["default_branch"]=="main","wrong public repository authority")
    need(exact(commit,40) and exact(tree,40) and E.get("GITHUB_SHA")==E.get("GITHUB_WORKFLOW_SHA")==commit,"wrong approved freeze")
    need(git("rev-parse","HEAD")==commit and git("rev-parse","HEAD^{tree}")==tree,"wrong checkout")
    changes=git("status","--porcelain=v1","--untracked-files=all").splitlines()
    need(changes in ([],["M "+WASM_PATH]) if derived else not changes,"unexpected checkout change")
def canonical_bytes(v):return (json.dumps(v,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode("utf-8")
def provider_inventory():
    raw=git("ls-tree","-r","-z","HEAD","--","crates/wang-aot")
    names={}
    for row in raw.split("\0"):
        if not row:continue
        meta,path=row.split("\t",1);mode,typ,obj=meta.split(" ")
        need(mode in ("100644","100755") and typ=="blob" and exact(obj,40) and path.startswith("crates/wang-aot/") and path not in names,"nonordinary provider closure")
        checkout_file(path);names[path]=obj
    need("crates/wang-aot/build.rs" in names and any(x.startswith("crates/wang-aot/assets/") for x in names),"missing complete provider tree")
    return names
def provider_files(p):
    pin=p["provider_closure"];rows=provider_inventory()
    need(keys(pin,"tree","count","git_map_sha256") and exact(pin["tree"],40) and type(pin["count"]) is int and 1<=pin["count"]<=4096 and exact(pin["git_map_sha256"]),"invalid provider tree pin")
    need(git("rev-parse","HEAD:crates/wang-aot")==pin["tree"] and len(rows)==pin["count"],"provider tree identity")
    git_map={k:rows[k] for k in sorted(rows)}
    need(hashlib.sha256(json.dumps(git_map,sort_keys=True,separators=(",",":")).encode("utf-8")).hexdigest()==pin["git_map_sha256"],"provider blob map identity")
    result={}
    for path,obj in git_map.items():
        fp=checkout_file(path);st=fp.lstat()
        need(stat.S_ISREG(st.st_mode) and not fp.is_symlink() and 0<=st.st_size<=MAX_FILE and not (getattr(st,"st_file_attributes",0)&getattr(stat,"FILE_ATTRIBUTE_REPARSE_POINT",0)),"nonordinary provider file")
        gh=hashlib.sha1(("blob "+str(st.st_size)+"\0").encode("ascii"));sh=hashlib.sha256();n=0
        with fp.open("rb") as fd:
            for b in iter(lambda:fd.read(1024*1024),b""):n+=len(b);need(n<=st.st_size,"provider extent changed");gh.update(b);sh.update(b)
        need(n==st.st_size,"provider extent changed "+path)
        if gh.hexdigest()!=obj:
            # Git explicitly checks out tracked PowerShell scripts with CRLF.
            # Permit precisely that declared conversion, not a generic normalization.
            attrs=git("check-attr","--cached","-z","text","eol","filter","working-tree-encoding","ident","--",path).split("\0")
            need(attrs==[path,"text","set",path,"eol","crlf",path,"filter","unspecified",path,"working-tree-encoding","unspecified",path,"ident","unspecified",""] and path.endswith(".ps1"),"provider raw Git blob mismatch "+path)
            size_text=git("cat-file","-s",obj)
            need(size_text.isascii() and size_text.isdecimal() and 0<int(size_text)<=1024*1024 and n<=2*1024*1024,"provider CRLF conversion bound "+path)
            canonical=subprocess.check_output(["git","--no-replace-objects","cat-file","blob",obj],timeout=30)
            need(len(canonical)==int(size_text) and hashlib.sha1(("blob "+str(len(canonical))+"\0").encode("ascii")+canonical).hexdigest()==obj,"provider canonical Git blob mismatch "+path)
            raw=fp.read_bytes()
            need(len(raw)==n and hashlib.sha256(raw).hexdigest()==sh.hexdigest() and b"\r" not in canonical and raw==canonical.replace(b"\n",b"\r\n"),"provider exact CRLF conversion mismatch "+path)
        result[path]={"bytes":n,"sha256":sh.hexdigest()}
    return result
def policy(chosen):
    p=read(POLICY)
    need(keys(p,"format","version","approved","rust","sdk_scope","targets","provider_closure","approved_targets") and p["format"]=="wang-desktop-package-policy/1" and p["version"]==VERSION and p["approved"] is True,"unapproved package policy")
    need(keys(p["rust"],"version","commit") and isinstance(p["rust"]["version"],str) and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+",p["rust"]["version"]) and exact(p["rust"]["commit"],40),"missing exact Rust pin")
    need(p["sdk_scope"]=="required-windows-x64-embed-if-selected","required desktop SDK scope unresolved")
    need(isinstance(p["targets"],dict) and set(p["targets"])==set(ROWS),"target matrix mismatch")
    allowed=p["approved_targets"];need(isinstance(allowed,list) and 1<=len(allowed)<=5 and all(isinstance(t,str) and t in ROWS for t in allowed) and allowed==sorted(set(allowed)),"approved target list missing or invalid")
    need(isinstance(chosen,list) and 1<=len(chosen)<=5 and all(isinstance(t,str) and t in allowed for t in chosen) and chosen==sorted(set(chosen)),"unapproved selected subset")
    provider_files(p)
    closure_sha=p["provider_closure"]["git_map_sha256"]
    for t,c in p["targets"].items():
        need(keys(c,"runner","os","arch","host","payload","asset_pins","musl","wix"),"target schema")
        need(tuple(c[k] for k in ("runner","os","arch","host"))==ROWS[t],"target identity")
        if t not in chosen:continue  # unapproved target pins and payload may remain null
        if c["os"]=="Linux":
            need(c["payload"] in (["wang"],["wang","libwang_host.so"],["wang","optional:libwang_host.so"]),"unresolved Linux sidecar")
            m=c["musl"]
            need(keys(m,"mode","expected_packages","expected_gcc_sha256") and m["mode"] in ("fixed","official-noble-first-acquisition"),"unresolved musl acquisition mode")
            pins=m["expected_packages"];gcc_pin=m["expected_gcc_sha256"]
            need(pins is None or (isinstance(pins,dict) and set(pins)==MUSL_PACKAGES and all(valid_deb_version(v) for v in pins.values())),"invalid optional musl package pins")
            need(gcc_pin is None or exact(gcc_pin),"invalid optional musl linker pin")
            if m["mode"]=="fixed":need(pins is not None and gcc_pin is not None,"fixed musl mode requires complete pins")
            need(c["wix"] is None,"unexpected WiX")
        elif c["os"]=="Windows":
            need(c["payload"]==["wang.exe","wang_host.dll"] and c["musl"] is None and c["wix"]=={"version":"5.0.2"},"Windows package policy")
        else:need(c["payload"]==["wang","libwang_host.dylib"] and c["musl"] is None and c["wix"] is None,"Mac package policy")
        need(c["asset_pins"]==closure_sha,"target missing complete approved provider closure digest")
    return p
def metadata(p):
    tool=p['rust']['version']+'-x86_64-unknown-linux-gnu'
    need(platform.system()=='Linux' and os.environ.get('RUNNER_ARCH')=='X64','freeze host mismatch')
    command(['rustup','toolchain','install',tool,'--profile','minimal'],timeout=300)
    rv=command(['rustup','run',tool,'rustc','-vV'],capture=True).splitlines()
    need({'host: x86_64-unknown-linux-gnu','release: '+p['rust']['version'],'commit-hash: '+p['rust']['commit']}<=set(rv),'freeze Rust mismatch')
    r=json.loads(command(['rustup','run',tool,'cargo','metadata','--locked','--no-deps','--format-version','1'],capture=True,timeout=60))
    need([q["version"] for q in r["packages"] if q["name"]=="wang-cli"]==[VERSION],"workspace version mismatch")
def exact_inputs(p):
    names=set(STATIC)
    return {**{k:digest(checkout_file(k)) for k in sorted(names)},**provider_files(p)}
def source_gate():
    # This caller runs only under the reviewed workflow and exact source
    # commit. Load its own fixed companion from the selected Git object,
    # not from PYTHONPATH or the historical package directory.
    path=checkout_file(SOURCE_GATE);n=regular(path,128*1024)
    with path.open("rb") as fd:raw=fd.read(128*1024+1)
    need(len(raw)==n and hashlib.sha1(("blob "+str(n)+"\0").encode("ascii")+raw).hexdigest()==git("rev-parse","HEAD:"+SOURCE_GATE),"source gate checkout bytes mismatch")
    scope={"__name__":"_wang_111_source_gate","__file__":str(path.resolve())}
    exec(compile(raw,str(path),"exec"),scope)
    need(scope["VERSION"]==VERSION and scope["SCRIPT"]==SOURCE_PROOF,"source gate version/path")
    return scope
def source_pin():
    value=os.environ.get("WANG_SOURCE_PROOF_SHA256")
    need(exact(value),"external reviewed SourceProof SHA-256 is required")
    return value
def bind_source(proof,commit,tree,chosen,p,files):
    source_gate()["bind"](proof,commit,tree,chosen,source_pin())
    need(set(proof["static"])==set(STATIC) and proof["provider_closure"]==p["provider_closure"]
         and set(files)==set(proof["static"])|set(proof["providers"]),"source proof static/provider closure mismatch")
    # Git object bytes and actual working checkout bytes are separate:
    # .gitattributes deliberately materializes CRLF PowerShell scripts.
    # exact_inputs validates the checkout across producer jobs; SourceProof
    # binds canonical immutable objects without assuming raw EOL equality.
def freeze(commit,tree,targets,out):
    identity(commit,tree);chosen=targets.split(",");p=policy(chosen)
    proof=source_gate()["prove"](P.cwd(),commit,tree,chosen,source_pin())
    metadata(p);files=exact_inputs(p);identity(commit,tree)
    bind_source(proof,commit,tree,chosen,p,files)
    record={"format":"wang-desktop-package-freeze/1","version":VERSION,"source_commit":commit,"source_tree":tree,"workflow_commit":commit,"run_id":os.environ["GITHUB_RUN_ID"],"run_attempt":int(os.environ["GITHUB_RUN_ATTEMPT"]),"policy":p,"files":files,"selected_targets":chosen,"source_proof":proof}
    need(len(canonical_bytes(record))<=8*1024*1024,"freeze receipt extent")
    out.mkdir();write(out/"freeze.json",record)
    matrix={"include":[{"runner":ROWS[t][0],"target":t} for t in chosen]}
    with P(os.environ["GITHUB_OUTPUT"]).open("a",encoding="utf-8",newline="\n") as fd:fd.write("matrix="+json.dumps(matrix,separators=(",",":"))+"\n")
def check_freeze(path):
    f=read(path)
    need(keys(f,"format","version","source_commit","source_tree","workflow_commit","run_id","run_attempt","policy","files","selected_targets","source_proof") and f["format"]=="wang-desktop-package-freeze/1" and f["version"]==VERSION,"freeze schema")
    need(f["workflow_commit"]==f["source_commit"] and f["run_id"]==os.environ["GITHUB_RUN_ID"] and f["run_attempt"]==int(os.environ["GITHUB_RUN_ATTEMPT"]),"freeze run mismatch")
    identity(f["source_commit"],f["source_tree"])
    need(policy(f["selected_targets"])==f["policy"] and exact_inputs(f["policy"])==f["files"],"freeze inputs mismatch")
    bind_source(f["source_proof"],f["source_commit"],f["source_tree"],f["selected_targets"],f["policy"],f["files"])
    return f
def build_env(f,t,work):
    r=f["policy"]["targets"][t]
    need(platform.system()==r["os"] and os.environ.get("RUNNER_ARCH")==r["arch"],"wrong native build host")
    work.mkdir();E={k:v for k,v in os.environ.items() if k not in ("RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","RUSTC_WRAPPER","RUSTC_WORKSPACE_WRAPPER","CC","CXX","WANG_AOT_CC","WANG_AOT_SDK","WANG_AOT_LINKER","WANG_WBC_FALLBACK","CARGO_TARGET_DIR") and not k.startswith(("CARGO_TARGET_","CC_","CXX_"))}
    tool=f["policy"]["rust"]["version"]+"-"+r["host"]
    command(["rustup","toolchain","install",tool,"--profile","minimal"],env=E,timeout=300)
    rv=command(["rustup","run",tool,"rustc","-vV"],env=E,capture=True,timeout=30).splitlines()
    need({"host: "+r["host"],"release: "+f["policy"]["rust"]["version"],"commit-hash: "+f["policy"]["rust"]["commit"]}<=set(rv),"unapproved native Rust")
    E.update(RUSTUP_TOOLCHAIN=tool,CARGO_TARGET_DIR=str(work/"cargo"),CARGO_INCREMENTAL="0",CWANG="0",RUSTC_WRAPPER="")
    return E,tool,rv
def add_target(tool,t,E):command(["rustup","target","add","--toolchain",tool,t],env=E,timeout=300)
MUSL_PACKAGES={"musl","musl-dev","musl-tools"}
def valid_deb_version(v):return isinstance(v,str) and re.fullmatch(r"[A-Za-z0-9.+:~_-]+",v) is not None
def noble_source(target):
    arch="amd64" if target.startswith("x86_64") else "arm64"
    url="https://archive.ubuntu.com/ubuntu" if arch=="amd64" else "https://ports.ubuntu.com/ubuntu-ports"
    return arch,url
def musl_receipt_ok(m,target,policy):
    if not keys(m,"mode","packages","gcc","gcc_path","gcc_resolved","architecture","source","suites","keyring","signed_index_exit","apt_policy","installed_now"):return False
    arch,url=noble_source(target);pkgs=m["packages"];g=m["gcc"]
    return (m["mode"]==policy["mode"] and m["architecture"]==arch and m["source"]==url and m["suites"]==["noble","noble-updates","noble-security"] and m["signed_index_exit"]==0
        and isinstance(pkgs,dict) and set(pkgs)==MUSL_PACKAGES and all(valid_deb_version(v) for v in pkgs.values())
        and (policy["expected_packages"] is None or pkgs==policy["expected_packages"])
        and keys(g,"bytes","sha256") and type(g["bytes"]) is int and 0<g["bytes"]<=MAX_FILE and exact(g["sha256"])
        and (policy["expected_gcc_sha256"] is None or g["sha256"]==policy["expected_gcc_sha256"])
        and m["gcc_path"]=="/usr/bin/musl-gcc" and isinstance(m["gcc_resolved"],str) and m["gcc_resolved"].startswith("/usr/bin/")
        and keys(m["keyring"],"bytes","sha256") and exact(m["keyring"]["sha256"]) and isinstance(m["keyring"]["bytes"],int) and 0<m["keyring"]["bytes"]<=MAX_FILE
        and isinstance(m["apt_policy"],dict) and set(m["apt_policy"])==MUSL_PACKAGES and all(exact(v) for v in m["apt_policy"].values())
        and isinstance(m["installed_now"],list) and m["installed_now"]==sorted(set(m["installed_now"])) and set(m["installed_now"])<=MUSL_PACKAGES)
def musl_env(r,t,E,work):
    m=r["musl"];arch,url=noble_source(t)
    osinfo=platform.freedesktop_os_release();need(osinfo.get("ID")=="ubuntu" and osinfo.get("VERSION_ID")=="24.04" and osinfo.get("VERSION_CODENAME")=="noble","required native Ubuntu noble")
    need(command(["dpkg","--print-architecture"],env=E,capture=True)==arch,"native package architecture mismatch")
    keyring=P("/usr/share/keyrings/ubuntu-archive-keyring.gpg");keyinfo=digest(keyring,1024*1024)
    owner=command(["dpkg-query","-S",str(keyring)],env=E,capture=True);need(owner=="ubuntu-keyring: "+str(keyring),"official Ubuntu archive keyring owner")
    # Isolated apt source and list tree; no PPA or existing machine source list. Apt still verifies signed Release metadata.
    apt=work/"apt";apt.mkdir();lists=apt/"lists";lists.mkdir();sources=apt/"noble.list"
    suites=["noble","noble-updates","noble-security"]
    sources.write_text("".join(f"deb [arch={arch} signed-by={keyring}] {url} {suite} main universe\n" for suite in suites),encoding="ascii")
    opts=["-o","Dir::Etc::sourcelist="+str(sources),"-o","Dir::Etc::sourceparts=-","-o","Dir::State::Lists="+str(lists),"-o","APT::Architecture="+arch,
        "-o","Acquire::AllowInsecureRepositories=false","-o","Acquire::AllowDowngradeToInsecureRepositories=false","-o","APT::Get::AllowUnauthenticated=false","-o","Acquire::Check-Valid-Until=true"]
    command(["sudo","apt-get",*opts,"update"],env=E,timeout=240)
    general=command(["apt-cache",*opts,"policy"],env=E,capture=True,timeout=60)
    releases=[line.strip() for line in general.splitlines() if line.strip().startswith("release ")]
    # The local dpkg status row is legitimate. Every package index row must be Ubuntu/Noble.
    actual=[x for x in releases if x!="release a=now"]
    need(actual and all("o=Ubuntu" in x and "n=noble" in x and any(("a="+s+",") in x+"," for s in suites) for x in actual),"unexpected apt release origin")
    versions={};policy_sha={};missing=[]
    for k in sorted(MUSL_PACKAGES):
        selected=k+":"+arch
        raw=command(["apt-cache",*opts,"policy",selected],env=E,capture=True,timeout=60)
        found=re.findall(r"(?m)^\s*Candidate:\s*(\S+)\s*$",raw);need(len(found)==1 and valid_deb_version(found[0]) and found[0]!="(none)","musl candidate missing")
        v=found[0];versions[k]=v;policy_sha[k]=hashlib.sha256(raw.encode("utf-8")).hexdigest()
        # Find the candidate version row and require an exact official HTTPS Noble package index for it.
        active=False;proven=False
        for line in raw.splitlines():
            match=re.fullmatch(r"\s*(?:\*\*\*\s+)?(\S+)\s+\d+\s*",line)
            if match:active=(match.group(1)==v);continue
            if active and re.fullmatch(r"\s*\d+\s+"+re.escape(url)+r"/?\s+("+ "|".join(suites)+r")/(main|universe)\s+"+arch+r"\s+Packages\s*",line):proven=True
        need(proven,"candidate not in signed explicit Ubuntu Noble source "+k)
        probe=subprocess.run(["dpkg-query","-W","-f="+chr(36)+"{Status}\t"+chr(36)+"{Version}\t"+chr(36)+"{Architecture}",selected],env=E,capture_output=True,text=True,timeout=30)
        if probe.returncode!=0:missing.append(k)
        else:need(probe.stdout.strip().split("\t")==["install ok installed",v,arch],"preinstalled musl version/architecture differs from approved candidate")
    need(m["expected_packages"] is None or versions==m["expected_packages"],"candidate versions differ from fixed pins")
    if missing:
        args=[k+":"+arch+"="+versions[k] for k in sorted(MUSL_PACKAGES)]
        sim=command(["apt-get",*opts,"-s","--no-install-recommends","install",*args],env=E,capture=True,timeout=120)
        changed=set()
        for line in sim.splitlines():
            if line.startswith("Remv "):raise RuntimeError("unapproved apt removal")
            if line.startswith("Inst "):
                leaf=line.split()[1].split(":")[0];need(leaf in missing,"unexpected apt dependency/upgrade "+leaf);changed.add(leaf)
        need(changed==set(missing),"apt simulation missing explicit package")
        command(["sudo","apt-get",*opts,"install","-y","--no-install-recommends",*args],env=E,timeout=300)
    for k,v in versions.items():
        actual=command(["dpkg-query","-W","-f="+chr(36)+"{Status}\t"+chr(36)+"{Version}\t"+chr(36)+"{Architecture}",k+":"+arch],env=E,capture=True)
        need(actual.split("\t")==["install ok installed",v,arch],"musl installed package identity")
    link=P("/usr/bin/musl-gcc");resolved=link.resolve(strict=True);need(str(resolved).startswith("/usr/bin/"),"unexpected musl linker path")
    for path in {link,resolved}:
        owners=command(["dpkg-query","-S",str(path)],env=E,capture=True).splitlines()
        need(len(owners)==1 and owners[0].endswith(": "+str(path)) and owners[0].split(":")[0] in MUSL_PACKAGES,"unapproved musl linker package owner")
    info=digest(resolved);need(m["expected_gcc_sha256"] is None or info["sha256"]==m["expected_gcc_sha256"],"musl linker bytes differ from pin")
    need(digest(keyring,1024*1024)==keyinfo,"Ubuntu keyring changed")
    E["CARGO_TARGET_"+t.upper().replace("-","_")+"_LINKER"]=str(link);E["CC_"+t.replace("-","_")]=str(link)
    result={"mode":m["mode"],"packages":versions,"gcc":info,"gcc_path":str(link),"gcc_resolved":str(resolved),"architecture":arch,"source":url,"suites":suites,"keyring":keyinfo,"signed_index_exit":0,"apt_policy":policy_sha,"installed_now":missing}
    need(musl_receipt_ok(result,t,m),"musl acquisition receipt invalid");return result
def run_identity(f,path):return {"source_commit":f["source_commit"],"source_tree":f["source_tree"],"freeze_sha256":digest(path)["sha256"],"run_id":f["run_id"],"run_attempt":f["run_attempt"]}
def wasm(fpath,work,out):
    f=check_freeze(fpath);E,tool,rv=build_env(f,"aarch64-unknown-linux-musl",work)
    t="wasm32-unknown-unknown";add_target(tool,t,E)
    args=["rustup","run",tool,"cargo","build","--locked","--release","--lib","-p","wang-wasm","--target",t,"-j2"]
    command(args,env=E);identity(f["source_commit"],f["source_tree"])
    src=work/"cargo"/t/"release"/"wang_wasm.wasm";info=digest(src,16*1024*1024);need(info["bytes"]>=8,"Wasm artifact empty")
    out.mkdir();shutil.copyfile(src,out/"wang_wasm.wasm");need(digest(out/"wang_wasm.wasm",16*1024*1024)==info,"Wasm copy mismatch")
    write(out/"wang-wasm-input.json",{"format":"wang.release-wasm-input/1","source":f["source_commit"],**info})
    write(out/"custody.json",{"format":"wang-package-wasm/1",**run_identity(f,fpath),"runtime":info,"manifest":digest(out/"wang-wasm-input.json"),"rustc":rv,"build_args":args,"build_exit":0})
def check_wasm(f,fpath,d):
    need(inventory(d)=={"wang_wasm.wasm","wang-wasm-input.json","custody.json"},"Wasm inventory")
    c=read(d/"custody.json");m=read(d/"wang-wasm-input.json");info=digest(d/"wang_wasm.wasm",16*1024*1024)
    need(keys(c,"format","source_commit","source_tree","freeze_sha256","run_id","run_attempt","runtime","manifest","rustc","build_args","build_exit"),"Wasm custody schema")
    need(c["format"]=="wang-package-wasm/1" and all(c[k]==v for k,v in run_identity(f,fpath).items()) and c["build_exit"]==0 and c["runtime"]==info and c["manifest"]==digest(d/"wang-wasm-input.json"),"Wasm custody mismatch")
    need(m=={"format":"wang.release-wasm-input/1","source":f["source_commit"],**info} and info["bytes"]>=8,"Wasm manifest mismatch")
    rust=f["policy"]["rust"];host=ROWS["aarch64-unknown-linux-musl"][3];tool=rust["version"]+"-"+host
    need(isinstance(c["rustc"],list) and {"host: "+host,"release: "+rust["version"],"commit-hash: "+rust["commit"]}<=set(c["rustc"]),"Wasm Rust provenance")
    need(c["build_args"]==["rustup","run",tool,"cargo","build","--locked","--release","--lib","-p","wang-wasm","--target","wasm32-unknown-unknown","-j2"],"Wasm build arguments")
    return info
def read_at(f,size,at,n):
    need(type(at) is int and type(n) is int and 0<=at<=size and 0<=n<=4*1024*1024 and n<=size-at,"binary structure extent")
    f.seek(at);b=f.read(n);need(len(b)==n,"binary structure short read");return b
def elf_identity(f,size,target,leaf):
    h=read_at(f,size,0,64)
    need(h[:7]==b"\x7fELF\x02\x01\x01","ELF64 little endian required")
    typ,machine,version,entry,phoff,shoff,flags,ehsize,ents,count,shents,shcount,shstr=struct.unpack_from("<HHIQQQIHHHHHH",h,16)
    expected=62 if target.startswith("x86_64") else 183
    library=leaf=="libwang_host.so"
    need(machine==expected and version==1 and ehsize==64 and ents==56 and 1<=count<=128,"ELF machine/header identity")
    need((typ==3 and entry==0) if library else (typ in (2,3) and entry>0),"ELF executable/sidecar role")
    table=read_at(f,size,phoff,count*56);load=[];dynamic=[];interp=0
    for row in struct.iter_unpack("<IIQQQQQQ",table):
        kind,perm,off,vaddr,paddr,fs,ms,align=row
        need(off<=size and fs<=size-off and fs<=ms and vaddr+ms<=1<<64,"ELF segment bounds")
        if kind==1:load.append((vaddr,ms,perm))
        if kind==2:dynamic.append((off,fs))
        if kind==3:interp+=1
    need(load and interp==0 and len(dynamic)<=1,"ELF load/interpreter/dynamic identity")
    if not library:need(any(v<=entry<v+n and perm&1 for v,n,perm in load),"ELF executable entry not mapped")
    else:need(len(dynamic)==1,"ELF shared sidecar missing dynamic table")
    needed=0
    for off,fs in dynamic:
        need(0<fs<=4*1024*1024 and fs%16==0,"ELF dynamic table bounds")
        data=read_at(f,size,off,fs);terminated=False
        for tag,value in struct.iter_unpack("<QQ",data):
            if tag==0:terminated=True;break
            if tag==1:needed+=1
        need(terminated,"ELF dynamic table not terminated")
    if not library:need(needed==0,"musl CLI must not have DT_NEEDED")
    return {"format":"ELF64-LE","machine":machine,"file_type":typ,"role":"shared-library" if library else "static-executable","pt_interp":interp,"dt_needed_count":needed}
def macho_identity(f,size,leaf):
    magic,cpu,sub,typ,ncmd,bytes_cmd,flags,reserved=struct.unpack("<8I",read_at(f,size,0,32))
    library=leaf=="libwang_host.dylib"
    need(magic==0xfeedfacf and cpu==0x0100000c and typ==(6 if library else 2),"Mach-O ARM64 executable/dylib identity")
    need(1<=ncmd<=512 and 8*ncmd<=bytes_cmd<=4*1024*1024,"Mach-O command bounds")
    data=read_at(f,size,32,bytes_cmd);pos=0;main=0;dylib_id=0;execseg=0
    for _ in range(ncmd):
        need(pos<=len(data)-8,"Mach-O command header")
        cmd,n=struct.unpack_from("<II",data,pos)
        need(n>=8 and n%8==0 and n<=len(data)-pos,"Mach-O command extent")
        if cmd==0x19:
            need(n>=72,"Mach-O segment header")
            fileoff,filesize=struct.unpack_from("<QQ",data,pos+40)
            maxprot,initprot,nsects=struct.unpack_from("<III",data,pos+56)
            need(n==72+nsects*80 and fileoff<=size and filesize<=size-fileoff,"Mach-O segment bounds")
            if filesize and initprot&4:execseg+=1
        if cmd==0x80000028:need(n>=24,"Mach-O LC_MAIN extent");main+=1
        if cmd==0xd:need(n>=24,"Mach-O dylib ID extent");dylib_id+=1
        pos+=n
    need(pos==len(data) and execseg>0 and ((main==0 and dylib_id==1) if library else (main==1 and dylib_id==0)),"Mach-O command role identity")
    return {"format":"Mach-O64-LE","cpu_type":cpu,"cpu_subtype":sub,"file_type":typ,"role":"dylib" if library else "executable"}
def binary_identity(f,size,target,leaf):
    if target.endswith("-musl"):
        need(leaf in ("wang","libwang_host.so"),"unknown ELF role")
        return elf_identity(f,size,target,leaf)
    need(target=="aarch64-apple-darwin" and leaf in ("wang","libwang_host.dylib"),"unknown Mach-O role")
    return macho_identity(f,size,leaf)
def stage_identities(stage,target,records):
    if target.endswith("-msvc"):return {}  # existing MSI packer checks PE role/machine from sealed inputs
    result={}
    for leaf,row in records.items():
        with (stage/leaf).open("rb") as f:result[leaf]=binary_identity(f,row["bytes"],target,leaf)
    return result
def archive_name(t):return "wang-"+VERSION+"-"+t+(".msi" if t.endswith("-msvc") else ".tar.gz")
def receipt_name(t):return "wang-"+VERSION+"-"+t+".receipt.json"
def sums_name(t):return "wang-"+VERSION+"-"+t+".SHA256SUMS"
SDK_NAME="wang-embed-sdk-"+VERSION+"-x86_64-pc-windows-msvc.zip"
SDK_FILES=("LICENSE","wang_embed.h","wang_embed.dll","wang_embed.dll.lib")
SDK_LINK = r'''
param([switch]$ProbeOnly,[Parameter(Mandatory)][string]$Receipt,[string]$ExpectedReceiptSha256,
      [string]$Build,[string]$Inputs,[string]$Definition,[string]$Libraries)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
function RegularSdk([string]$Path) {
    $item=Get-Item -LiteralPath $Path -Force
    if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -le 0){throw 'Unreviewed SDK file'}
    return $item
}
function SdkIdentity([string]$Path) {
    $item=RegularSdk $Path
    if($item.Length -gt 268435456){throw 'SDK file extent'}
    return [ordered]@{path=$item.FullName;bytes=$item.Length;sha256=(Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
}
function ReadSdkProcess([string]$Path,[string[]]$Arguments) {
    # Exact argv and complete stdout/stderr; never stop a native output pipeline early.
    $info=[Diagnostics.ProcessStartInfo]::new()
    $info.FileName=$Path;$info.UseShellExecute=$false
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($arg in $Arguments){$info.ArgumentList.Add($arg)}
    $process=[Diagnostics.Process]::new();$process.StartInfo=$info
    try {
        if(!$process.Start()){throw 'SDK discovery launcher failed'}
        $outTask=$process.StandardOutput.ReadToEndAsync()
        $errTask=$process.StandardError.ReadToEndAsync()
        if(!$process.WaitForExit(20000)){$process.Kill($true);$process.WaitForExit();throw 'SDK discovery launcher timeout'}
        $stdout=$outTask.GetAwaiter().GetResult();$stderr=$errTask.GetAwaiter().GetResult()
        if([Text.Encoding]::UTF8.GetByteCount($stdout) -gt 65536 -or [Text.Encoding]::UTF8.GetByteCount($stderr) -gt 4096){throw 'SDK discovery output exceeded bound'}
        return [ordered]@{exit=$process.ExitCode;stdout=$stdout;stderr=$stderr}
    } finally {$process.Dispose()}
}
function InspectSdk([string]$VsPath) {
    $pf=[Environment]::GetEnvironmentVariable('ProgramFiles')
    $pf86=[Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
    if(!$pf -or !$pf86 -or ![IO.Path]::IsPathFullyQualified($pf) -or ![IO.Path]::IsPathFullyQualified($pf86)){throw 'Missing native SDK roots'}
    $vsRoot=Join-Path $pf 'Microsoft Visual Studio'
    if(![IO.Path]::IsPathFullyQualified($VsPath) -or ![IO.Path]::GetFullPath($VsPath).StartsWith($vsRoot+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Unreviewed Visual Studio path'}
    $vs=Get-Item -LiteralPath $VsPath -Force
    if(!$vs.PSIsContainer -or ($vs.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $vs.FullName -ine $VsPath){throw 'Unreviewed Visual Studio directory'}
    $dev=SdkIdentity (Join-Path $vs.FullName 'Common7/Tools/Microsoft.VisualStudio.DevShell.dll')
    $vf=RegularSdk (Join-Path $vs.FullName 'VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt')
    if($vf.Length -gt 128){throw 'SDK VC version extent'}
    $version=(Get-Content -LiteralPath $vf.FullName -Raw).Trim()
    if($version -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+(?:\.[0-9]+)?$'){throw 'SDK VC version format'}
    $vc=Join-Path $vs.FullName "VC/Tools/MSVC/$version"
    $link=SdkIdentity (Join-Path $vc 'bin/Hostx64/x64/link.exe')
    Import-Module $dev.path -ErrorAction Stop
    Enter-VsDevShell -VsInstallPath $vs.FullName -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' *>&1 | Out-Null
    $actualVc=(Get-Item -LiteralPath $env:VCToolsInstallDir).FullName.TrimEnd('\')
    $sdkRoot=(Get-Item -LiteralPath $env:WindowsSdkDir).FullName.TrimEnd('\')
    $sdkExpected=(Get-Item -LiteralPath (Join-Path $pf86 'Windows Kits/10')).FullName.TrimEnd('\')
    $sdkVersion=$env:WindowsSDKVersion.TrimEnd('\')
    if($actualVc -ine $vc -or $sdkRoot -ine $sdkExpected -or $sdkVersion -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$' -or
       $env:VSCMD_ARG_TGT_ARCH -ine 'x64' -or $env:VSCMD_ARG_HOST_ARCH -ine 'x64'){throw 'DevShell selected unexpected x64 SDK'}
    $stream=[IO.File]::OpenRead($link.path)
    try{
        $reader=[IO.BinaryReader]::new($stream)
        if($reader.ReadUInt16() -ne 0x5a4d){throw 'SDK link DOS header'}
        $stream.Position=60;$offset=$reader.ReadInt32()
        if($offset -lt 64 -or $offset -gt 1048576 -or $offset+6 -gt $stream.Length){throw 'SDK link PE offset'}
        $stream.Position=$offset
        if($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664){throw 'SDK link.exe not x64 PE'}
    }finally{$stream.Dispose()}
    $kernel=SdkIdentity (Join-Path $sdkRoot "Lib/$sdkVersion/um/x64/kernel32.lib")
    $ucrt=SdkIdentity (Join-Path $sdkRoot "Lib/$sdkVersion/ucrt/x64/ucrt.lib")
    $vcruntime=SdkIdentity (Join-Path $actualVc 'lib/x64/vcruntime.lib')
    return [ordered]@{vs=$vs.FullName;devshell=$dev;vc=$actualVc;link=$link;sdkVersion=$sdkVersion;kernel32=$kernel;ucrt=$ucrt;vcruntime=$vcruntime}
}
if($ProbeOnly){
    if(Test-Path -LiteralPath $Receipt){throw 'Existing SDK discovery receipt'}
    $pf86=[Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
    if(!$pf86 -or ![IO.Path]::IsPathFullyQualified($pf86)){throw 'Missing SDK discovery root'}
    $vswhere=SdkIdentity (Join-Path $pf86 'Microsoft Visual Studio/Installer/vswhere.exe')
    $discovery=ReadSdkProcess $vswhere.path @('-latest','-products','*','-requires','Microsoft.VisualStudio.Component.VC.Tools.x86.x64','-property','installationPath')
    Write-Host ('SDK vswhere exit='+$discovery.exit+' stdout='+($discovery.stdout|ConvertTo-Json -Compress)+' stderr='+($discovery.stderr|ConvertTo-Json -Compress))
    if($discovery.exit -ne 0 -or $discovery.stdout -cnotmatch '^[^\r\n]+(?:\r?\n)?\z'){throw 'MSVC x64 build tools unavailable'}
    $vs=$discovery.stdout.TrimEnd([char]13,[char]10)
    if($vs.Trim() -cne $vs){throw 'Unexpected SDK path whitespace'}
    $identity=InspectSdk $vs
    $sealed=[ordered]@{format='wang-winx64-sdk-toolchain/1';vswhere=$vswhere;identity=$identity}
    $json=$sealed|ConvertTo-Json -Depth 8 -Compress
    if([Text.Encoding]::UTF8.GetByteCount($json) -gt 16384){throw 'SDK identity receipt bound'}
    Set-Content -LiteralPath $Receipt -Value $json -Encoding utf8NoBOM -NoNewline
    Write-Host ('SDK_TOOLCHAIN_RECEIPT '+$json)
    exit 0
}
if($ExpectedReceiptSha256 -cnotmatch '^[0-9a-f]{64}$' -or
   (Get-FileHash -LiteralPath $Receipt -Algorithm SHA256).Hash.ToLowerInvariant() -cne $ExpectedReceiptSha256){throw 'SDK toolchain receipt identity mismatch'}
$sealed=Get-Content -LiteralPath $Receipt -Raw | ConvertFrom-Json -AsHashtable
if($sealed.format -cne 'wang-winx64-sdk-toolchain/1'){throw 'SDK toolchain receipt format'}
$vswhereNow=SdkIdentity $sealed.vswhere.path
if(($vswhereNow|ConvertTo-Json -Depth 8 -Compress) -cne ($sealed.vswhere|ConvertTo-Json -Depth 8 -Compress)){throw 'SDK discovery tool changed'}
$identity=InspectSdk $sealed.identity.vs
if(($identity|ConvertTo-Json -Depth 8 -Compress) -cne ($sealed.identity|ConvertTo-Json -Depth 8 -Compress)){throw 'SDK link toolchain changed since preflight'}
$libs=@(Get-Content -LiteralPath $Libraries -Encoding UTF8)
if(!$libs.Count){throw 'Missing linker library list'}
foreach($lib in $libs){if($lib -cnotmatch '^[A-Za-z0-9_]+\.lib$'){throw 'Unexpected linker library'}}
& $identity.link.path /nologo /dll /machine:x64 /opt:ref /opt:icf /dynamicbase /nxcompat "/def:$Definition" "/out:$Inputs/wang_embed.dll" "/implib:$Inputs/wang_embed.dll.lib" "$Build/wang_embed.lib" @libs
if($LASTEXITCODE -ne 0){throw 'Desktop SDK link failed'}
'''
def prepare_sdk_link(E,work):
    ps=work/"sdk-link.ps1";ps.write_text(SDK_LINK,encoding="utf-8")
    script_pin=digest(ps);receipt=work/"sdk-link-toolchain.json"
    command(["pwsh","-NoProfile","-File",ps,"-ProbeOnly","-Receipt",receipt],env=E,timeout=90)
    regular(receipt,16384);need(digest(ps)==script_pin,"SDK preflight link script changed")
    return ps,script_pin,receipt,digest(receipt)
def sdk_build(f,tool,E,work,out,sdk_link):
    t="x86_64-pc-windows-msvc";need(platform.system()=="Windows" and os.environ.get("RUNNER_ARCH")=="X64","SDK host")
    args=["rustup","run",tool,"cargo","rustc","--color","never","--locked","--release","--lib","-p","wang-embed","--features","publisher-archives","--target",t,"-j2","--","--print=native-static-libs"]
    log=work/"sdk-build.log"
    with log.open("xb") as fd:
        subprocess.run(args,env=E,stdout=fd,stderr=subprocess.STDOUT,check=True,timeout=1800)
    regular(log,32*1024*1024);text=log.read_text(encoding="utf-8",errors="strict")
    notes=re.findall(r"(?m)^note: native-static-libs:\s+(.+)$",text)
    need(len(notes)>=1,"Missing SDK static library requirements")
    libs=[]
    for token in notes[-1].split():
        m=re.fullmatch(r"[-/]defaultlib:(msvcrt|libcmt)(?:\.lib)?",token,re.I)
        if m: libs.append(m.group(1)+".lib")
        else:
            need(re.fullmatch(r"[A-Za-z0-9_]+\.lib",token) is not None,"Unknown SDK static library requirement")
            libs.append(token)
    need(libs,"empty SDK linker library list")
    inputs=work/"sdk-input";inputs.mkdir();built=work/"sdk-built";built.mkdir()
    shutil.copyfile(checkout_file("examples/embed/wang_embed.h"),inputs/"wang_embed.h");shutil.copyfile(checkout_file("LICENSE"),inputs/"LICENSE")
    header=(inputs/"wang_embed.h").read_text(encoding="utf-8");plain=re.sub(r"/\*[\s\S]*?\*/|//[^\r\n]*"," ",header)
    names=re.findall(r"\b(wang_embed_[a-z0-9_]+)\s*\(",plain)
    need(len(names)==31 and len(set(names))==31,"SDK ABI declaration set changed")
    definition=work/"wang_embed.def";definition.write_text("LIBRARY wang_embed.dll\nEXPORTS\n"+"\n".join(names)+"\n",encoding="ascii")
    libfile=work/"sdk-libs.txt";libfile.write_text("\n".join(libs)+"\n",encoding="ascii")
    ps,script_pin,receipt,receipt_pin=sdk_link
    need(digest(ps)==script_pin and digest(receipt)==receipt_pin,"SDK preflight identity changed")
    build=work/"cargo"/t/"release";regular(build/"wang_embed.lib");linked=work/"sdk-link-output";linked.mkdir()
    command(["pwsh","-NoProfile","-File",ps,"-Receipt",receipt,"-ExpectedReceiptSha256",receipt_pin["sha256"],"-Build",build,"-Inputs",linked,"-Definition",definition,"-Libraries",libfile],env=E,timeout=300)
    need(digest(ps)==script_pin and digest(receipt)==receipt_pin,"SDK link identity changed")
    for leaf in ("wang_embed.dll","wang_embed.dll.lib"):
        info=digest(linked/leaf);shutil.copyfile(linked/leaf,inputs/leaf);need(digest(inputs/leaf)==info,"SDK linked input copy mismatch")
    need(inventory(inputs)==set(SDK_FILES),"SDK sealed input inventory")
    records={k:digest(inputs/k) for k in SDK_FILES}
    pins=work/"sdk-inputs.json";write(pins,{"format":"wang-embed-sdk-inputs/1","source":f["source_commit"],"version":VERSION,"target":t,"abi_version":2,"sha256":{k:v["sha256"].upper() for k,v in records.items()}})
    command(["pwsh","-NoProfile","-File","scripts/package-windows-embed-sdk.ps1","-InputDir",inputs,"-ApprovedInputs",pins,"-ApprovedInputsSha256",digest(pins)["sha256"].upper(),"-OutputDir",built],env=E,timeout=300)
    need(inventory(built)=={SDK_NAME} and {k:digest(inputs/k) for k in SDK_FILES}==records,"SDK assembly custody")
    info=digest(built/SDK_NAME);shutil.copyfile(built/SDK_NAME,out/SDK_NAME);need(digest(out/SDK_NAME)==info,"SDK archive copy changed")
    return {"archive":{"name":SDK_NAME,**info},"inputs":records,"build_args":args,"build_log":digest(log),"link_script":digest(ps),"input_pins":digest(pins),"exports":names,"abi_version":2,"build_exit":0,"package_exit":0,"functional_validation":"not_run_in_packaging"}

def payload_ok(policy_payload,actual):
    return actual in ({"wang"},{"wang","libwang_host.so"}) if policy_payload==["wang","optional:libwang_host.so"] else actual==set(policy_payload)
def prepare_wix(r,E,work):
    # Resolve the standard native SDK host before compiling Wang. WiX 5.0.2
    # targets net6.0 with vendor RollForward=Major; use the installed supported
    # newer runtime, never install the obsolete runtime or change global state.
    program=E.get("PROGRAMFILES") or E.get("ProgramFiles")
    need(program and P(program).is_absolute(),"missing native Program Files")
    root=owned_dir(P(program)/"dotnet").resolve(strict=True)
    dotnet=root/"dotnet.exe"
    def native_host(path):
        n=regular(path,32*1024*1024)
        with path.open("rb") as fd:
            dos=read_at(fd,n,0,64);need(dos[:2]==b"MZ","Windows build tool DOS header")
            at=struct.unpack_from("<I",dos,60)[0]
            need(64<=at<=1048576,"Windows build tool PE header offset")
            head=read_at(fd,n,at,6)
            need(head[:4]==b"PE\0\0" and struct.unpack_from("<H",head,4)[0]==({"X64":0x8664,"ARM64":0xaa64}[r["arch"]]),"Windows build tool machine mismatch")
    native_host(dotnet)
    W={k:v for k,v in E.items() if not k.upper().startswith("DOTNET_ROOT") and k.upper()!="DOTNET_ROLL_FORWARD"}
    W.update(DOTNET_ROOT=str(root),DOTNET_ROLL_FORWARD="Major")
    W["DOTNET_ROOT_"+r["arch"]]=str(root)
    # Preserve the actual tool/runtime inventory in the runner log.
    command([dotnet,"--list-runtimes"],env=W,timeout=30)
    wixdir=work/"wix"
    command([dotnet,"tool","install","wix","--version",r["wix"]["version"],"--tool-path",wixdir],env=W,timeout=300)
    wix=wixdir/"wix.exe";native_host(wix)
    # The existing MSI script hides launcher stderr. Probe the same exact
    # executable and environment before the expensive Rust compile and retain
    # bounded actual stdout/stderr and exit for a first-red diagnostic.
    stdout=work/"wix-version.stdout";stderr=work/"wix-version.stderr";exit_code=None
    with stdout.open("xb") as o,stderr.open("xb") as e:
        try:exit_code=subprocess.run([str(wix),"--version"],env=W,stdout=o,stderr=e,timeout=30).returncode
        except subprocess.TimeoutExpired:pass
    def probe_log(path):
        n=path.stat().st_size
        with path.open("rb") as fd:data=fd.read(4096)
        print(path.name+" bytes="+str(n)+" sample="+json.dumps(data.decode("utf-8",errors="replace")),flush=True)
        return n,data
    print("WiX version launcher exit="+str(exit_code),flush=True)
    out_n,out_bytes=probe_log(stdout);err_n,_=probe_log(stderr)
    need(out_n<=4096 and err_n<=4096,"WiX version diagnostic exceeded bound")
    version=out_bytes.decode("utf-8",errors="replace").strip()
    need(exit_code==0 and re.fullmatch(re.escape(r["wix"]["version"])+r"(?:\+[A-Za-z0-9.-]+)?",version) is not None,"WiX build tool version prerequisite failed")
    # Verify the same PowerShell build-tool launch before the Rust compile.
    command(["pwsh","-NoProfile","-File","scripts/build-msi.ps1","-ProbeWixOnly","-WixPath",wix,"-ExpectedWixVersion",r["wix"]["version"]],env=W,timeout=60)
    return wix,W
def package(fpath,wd,target,work,out):
    f=check_freeze(fpath);need(target in f["selected_targets"],"target not approved in freeze");r=f["policy"]["targets"][target];w=check_wasm(f,fpath,wd)
    E,tool,rv=build_env(f,target,work)
    wix,W=prepare_wix(r,E,work) if r["os"]=="Windows" else (None,None)
    sdk_link=prepare_sdk_link(E,work) if target=="x86_64-pc-windows-msvc" else None
    add_target(tool,target,E);linker=musl_env(r,target,E,work) if r["os"]=="Linux" else None
    command(["pwsh","-NoProfile","-File","scripts/stage-release-wasm-input.ps1","-InputDirectory",wd,"-ExpectedCommit",f["source_commit"]],env=E)
    need(digest(P(WASM_PATH))==w,"derived Wasm mismatch");identity(f["source_commit"],f["source_tree"],True)
    args=["rustup","run",tool,"cargo","build","--locked","--release","-p","wang-cli","-p","wang-host","--target",target,"-j2"]
    command(args,env=E);identity(f["source_commit"],f["source_tree"],True);need(digest(P(WASM_PATH))==w,"derived Wasm changed during build")
    src=work/"cargo"/target/"release";stage=work/"payload";stage.mkdir();out.mkdir()
    all_payload={"wang","wang.exe","wang_host.dll","libwang_host.so","libwang_host.dylib"};actual={x.name for x in src.iterdir() if x.name in all_payload};need(payload_ok(r["payload"],actual),"unapproved generated payload inventory")
    leaves=sorted(actual)
    for leaf in leaves:
        regular(src/leaf);shutil.copy2(src/leaf,stage/leaf)
        if leaf=="wang":(stage/leaf).chmod(0o755)
    records={leaf:digest(stage/leaf) for leaf in leaves};roles=stage_identities(stage,target,records);name=archive_name(target);archive=out/name
    if r["os"]=="Windows":
        msi_build=work/"msi-built";msi_build.mkdir()
        command(["pwsh","-NoProfile","-File","scripts/build-msi.ps1","-Arch","arm64" if target.startswith("aarch64") else "x64","-Version",VERSION,"-SourceDir",stage,"-WixPath",wix,"-ExpectedWixVersion",r["wix"]["version"],"-OutDir",msi_build],env=W,timeout=300)
        built=msi_build/name;regular(built);have=digest(built);shutil.copyfile(built,archive);need(digest(archive)==have,"MSI copy changed")
    else:
        with tarfile.open(archive,"x:gz",format=tarfile.USTAR_FORMAT) as z:
            for leaf in leaves:z.add(stage/leaf,arcname=leaf,recursive=False)
    need(inventory(out)=={name},"package producer output inventory")
    sdk=sdk_build(f,tool,E,work,out,sdk_link) if target=="x86_64-pc-windows-msvc" else None
    need(inventory(out)==({name,SDK_NAME} if sdk else {name}),"package plus required SDK inventory")
    identity(f["source_commit"],f["source_tree"],True);need(digest(P(WASM_PATH))==w,"derived Wasm changed during SDK build")
    need({leaf:digest(stage/leaf) for leaf in leaves}==records,"package stage changed")
    rec={"format":"wang-desktop-package/1",**run_identity(f,fpath),"version":VERSION,"target":target,"runner":r["runner"],"build_host":{"os":platform.system(),"runner_arch":os.environ["RUNNER_ARCH"],"rustc":rv},"cwang":"0","wasm":w,"linker":linker,"build_args":args,"build_exit":0,"package_exit":0,"payload":records,"archive":{"name":name,**digest(archive)},"functional_validation":"not_run_in_packaging","installed_validation":"not_run_in_packaging","sdk":sdk,"binary_identity":roles}
    rec["selected_targets"]=f["selected_targets"]
    write(out/receipt_name(target),rec)
    for rel in EXTRAS:
        src=checkout_file(rel);leaf=src.name;need(digest(src)==f["files"][rel],"common source byte custody");shutil.copyfile(src,out/leaf);need(digest(out/leaf)==f["files"][rel],"common file copy changed")
    names={name,receipt_name(target),*(P(x).name for x in EXTRAS)}|({SDK_NAME} if sdk else set())
    need(inventory(out)==names,"target output scope")
    with (out/sums_name(target)).open("x",encoding="ascii",newline="\n") as fd:
        for leaf in sorted(names):fd.write(digest(out/leaf)["sha256"]+"  "+leaf+"\n")
    command(["git","restore","--source=HEAD","--",WASM_PATH],env=E);identity(f["source_commit"],f["source_tree"]);need(exact_inputs(f["policy"])==f["files"],"frozen inputs changed")
def main():
    a=argparse.ArgumentParser();s=a.add_subparsers(dest="cmd",required=True)
    x=s.add_parser("freeze");x.add_argument("commit");x.add_argument("tree");x.add_argument("targets");x.add_argument("out",type=P)
    x=s.add_parser("wasm");x.add_argument("freeze",type=P);x.add_argument("work",type=P);x.add_argument("out",type=P)
    x=s.add_parser("package");x.add_argument("freeze",type=P);x.add_argument("wasm",type=P);x.add_argument("target",choices=ROWS);x.add_argument("work",type=P);x.add_argument("out",type=P)
    q=a.parse_args()
    if q.cmd=="freeze":freeze(q.commit,q.tree,q.targets,q.out.resolve())
    elif q.cmd=="wasm":wasm(q.freeze.resolve(),q.work.resolve(),q.out.resolve())
    else:package(q.freeze.resolve(),q.wasm.resolve(),q.target,q.work.resolve(),q.out.resolve())
if __name__=="__main__":main()
