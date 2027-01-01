#!/usr/bin/env python3
"""One exact signed BASE214 materialization, no proof-only duplicate or shadow.
Only reviewed compact custody may leave the runner; never execute PE or upload
raw PE, native archives, objects, tool binaries or source/header libraries.
"""
import hashlib,importlib.util,json,os,pathlib,re,struct,sys
P=pathlib.Path
PRODUCER="scripts/maintainer-arm64-signed-provider.py"
MANIFEST="scripts/package-1.1.0/WindowsArm64SignedBase214Materialization.json"
IMPORTS="scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt"
SUPPLEMENT="scripts/package-1.1.0/WindowsArm64SignedBase214NoticeSupplement.txt"
PINS={
    PRODUCER:("09a61012ce36621d31bb239496e3e0d84e5e0a90","91e9cc5bc57c6f94e87989ab619fd2a46493bc062ff0c91f0ea69fa945992482",113228),
    ".github/workflows/arm64-maintainer-signed-base214.yml":("d95ac61979bc7947713aeb6f26759ce0c1220201","c79fd89f294bad81a9d09af2deac49919b4eb4899e14f4dc0cb232911e2f2d7a",42836),
    MANIFEST:("4f0b20e7f566265a4cb4dbb1d50716c1cde6be4a","338b4a6d01e61e3b254b583c0a03b7916c7ec6c383aa5ac8e51d545de42f7501",149979),
    IMPORTS:("9581f0bca0affd06f6ab0f3823b16987dfcb9a6e","fd2984ecfcc64e8345012a4057174617f08c4fd95bb0f86c765071df0be14218",4835),
    SUPPLEMENT:("3dc3762fc965bf5ccb4b75d1c0338fb7346c5e2d","78fa8df95d3c4ac450122bd993dfaf4929126a733dafaafc29bd798ad534b955",35026),
}
def need(ok,why):
    if not ok:raise RuntimeError(why)
def sha(b):return hashlib.sha256(b).hexdigest()
def git(b):return hashlib.sha1(("blob "+str(len(b))+"\0").encode()+b).hexdigest()
def raw(path,cap):
    need(path.is_file() and not path.is_symlink() and 0<path.stat().st_size<=cap,"bounded materialization input: "+str(path))
    return path.read_bytes()
def identity(b):return {"bytes":len(b),"sha256":sha(b)}
def pin(repo,rel):
    old,h,n=PINS[rel];b=raw(repo/rel,n);need((git(b),sha(b),len(b))==(old,h,n),"exact materialization preimage: "+rel);return b
def emit(p,row):
    data=(json.dumps(row,sort_keys=True,separators=(",",":"),ensure_ascii=True)+"\n").encode()
    need(0<len(data)<=512*1024 and not p.exists(),"bounded new materialization metadata")
    with p.open("xb") as f:f.write(data)
def module(repo):
    pin(repo,PRODUCER)
    spec=importlib.util.spec_from_file_location("frozen_signed_base214",repo/PRODUCER)
    need(spec is not None and spec.loader is not None,"exact producer module loader")
    p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p);return p

def reanchor(value,old,new):
    # Only explicit prior owned runner path prefix in metadata identities.
    # No raw PE/map/object modification, no log normalization for output.
    if isinstance(value,str):
        if value==old or value.startswith(old+"/"):return new+value[len(old):]
        need(old not in value,"unexpected prior root inside metadata string")
        return value
    if isinstance(value,list):return [reanchor(x,old,new) for x in value]
    if isinstance(value,dict):return {reanchor(k,old,new):reanchor(v,old,new) for k,v in value.items()}
    return value

def prior_discarded(m,root):
    a=m["prior"];old=a["root"];new=str(root.parent)
    seq=a["selection_sequence"]
    need(sha(json.dumps(seq,separators=(",",":")).encode())==a["sequence_sha256"] and len(seq)==218,"prior exact actual ordered trace receipt")
    out=[]
    for line in seq:
        prefix="rust-lld: Reading "+old+"/rebuild/"
        if line.startswith(prefix):line="rust-lld: Reading "+new+line[len("rust-lld: Reading "+old):]
        else:need(old not in line,"unexpected prior path outside direct reading")
        out.append(line)
    return {"normal_members":a["normal_members"],"discarded_members":a["discarded_members"],
            "input_identity":reanchor(a["exact_link_inputs"],old,new),
            "selection_sequence_sha256":sha(json.dumps(out,separators=(",",":")).encode()),
            "normal_imports_sha256":m["imports"]["sha256"]}

def notice_section(label,b):
    # Original raw notice bytes remain exactly intact; separator is external.
    b.decode("utf-8","strict")
    return ("\n===== "+label+"; SHA256 "+sha(b)+"; "+str(len(b))+" bytes =====\n").encode()+b+b"\n"

def materialize_notices(repo,m,root,zigroot,row,selected):
    n=m["notices"];wang=raw(repo/"LICENSE",32768)
    need(git(wang)==n["wangLicense"]["git"] and identity(wang)=={k:n["wangLicense"][k] for k in ("bytes","sha256")},"actual Wang notice identity")
    body=n["header"].encode()+notice_section("Wang LICENSE",wang);actual=[]
    for x in n["packagePlan"]:
        b=raw(root/x["path"],65536)
        need(identity(b)=={k:x[k] for k in ("bytes","sha256")},"actual signed package notice drift")
        body+=notice_section("signed "+x["role"]+" "+x["path"],b);actual.append({"role":x["role"],"path":x["path"],"raw":identity(b)})
    sup=pin(repo,SUPPLEMENT);body+=sup
    ziglicense=raw(zigroot/"LICENSE",32768)
    need(identity(ziglicense)=={"bytes":1080,"sha256":"5c537d6853e005298a285d508cff9ac7192cea23576c840d485b2b586a7ff177"},"actual Zig archive source notice")
    need(identity(body)==n["expected"],"actual aggregate complete notice text differs from reviewed digest")
    resource={};headers={}
    for dep in row["dependencies"].values():
        for x in dep["rows"]:
            if x["class"]=="resource":resource[x["path"]]=x["raw"]
            if x["class"]=="headers":headers[x["path"]]=x["raw"]
    need(resource=={x["path"]:{k:x[k] for k in ("bytes","sha256")} for x in n["resourceHeaders"]} and
         headers=={x["path"]:{k:x["identity"][k] for k in ("bytes","sha256")} for x in n["mingwHeaders"]},
         "actual included notice-source header cohort differs")
    # Every selected ordinary native member has an independently reviewed
    # upstream source path classification, not a claim of vendor rebuild.
    src=n["selectedNative"];used=set()
    for x in selected:
        if x["kind"]!="AA64-coff":continue
        if x==n["compilerRtSelected"]["actual"]:continue
        if x["archive"]=="libucrt.a" and x["index"]==1052 and x["sha256"]=="efc0e47ec872eb83dc0cb092e0357f2b1511628ea616550f5092a3b91e876100":continue
        mm=[s for s in src if x["name"].endswith("-"+P(s["path"]).stem+".o")]
        need(len(mm)==1,"selected native source notice mapping absent/ambiguous: "+x["name"])
        used.add(mm[0]["path"])
    for q,name in (("crt2.o","crtexe.c"),("crtbegin.o","crtbegin.c"),("crtend.o","crtend.c")):
        mm=[s for s in src if P(s["path"]).name==name]
        need(len(mm)==1 and any(P(k).name==q for k in row["exact_link_inputs"]), "actual direct CRT source notice mapping")
        used.add(mm[0]["path"])
    need(len(src)==25 and used=={x["path"] for x in src},"actual selected native license source closure")
    need(len(resource)==10 and len(headers)==2 and len(actual)==8,"actual complete reviewed notice-input counts")
    return body,{"aggregate":identity(body),"signed_package_notices":actual,"source_supplement":identity(sup),
                 "wang_license":identity(wang),"zig_archive_license":identity(ziglicense),
                 "resource_headers":resource,"mingw_headers":headers,"selected_source_paths":sorted(used)}

def coff_memset_relocations(b):
    """Bounded native COFF relocation-to-undefined evidence, never object bytes."""
    need(len(b)>=20,"memset COFF header")
    machine,nsec,stamp,symoff,count,optional,flags=struct.unpack_from("<HHIIIHH",b)
    table=20+40*nsec
    need(machine==0xaa64 and 0<nsec<=4096 and optional==0 and table<=len(b),
         "memset exact native AA64 section table")
    if count==0:return []
    need(0<count<=100000 and symoff>=table and symoff+18*count+4<=len(b),"memset COFF symbols")
    st=symoff+18*count;size=struct.unpack_from("<I",b,st)[0]
    need(size>=4 and st+size<=len(b),"memset string table")
    def string(k):
        need(4<=k<size,"memset COFF string offset")
        end=b.find(b"\0",st+k,st+size)
        need(st+k<end<=min(st+size,st+k+4096),"memset COFF string terminator")
        return b[st+k:end].decode("utf-8","strict")
    syms={};i=0
    while i<count:
        q=symoff+18*i;name=b[q:q+8]
        if name[:4]==bytes(4):
            off=struct.unpack_from("<I",name,4)[0];name=string(off)
        else:name=name.split(b"\0",1)[0].decode("utf-8","strict")
        value,sec,typ,storage,aux=struct.unpack_from("<IhHBB",b,q+8)
        need(i+aux<count,"memset COFF auxiliary extent")
        syms[i]={"index":i,"name":name,"value":value,"section":sec,"type":typ,"storage":storage}
        i+=1+aux
    wanted={i for i,x in syms.items() if x["section"]==0 and x["value"]==0 and x["storage"]==2 and x["name"] in ("memset","__imp_memset")}
    if not wanted:return []
    out=[];total=0
    for i in range(nsec):
        q=20+40*i;name=b[q:q+8].rstrip(b"\0")
        if name.startswith(b"/"):
            need(name[1:].isdigit(),"memset COFF long section name");name=string(int(name[1:]))
        else:name=name.decode("ascii","strict")
        rawsize,rawptr,relptr,lineptr,nrel,nline,ch=struct.unpack_from("<IIIIHHI",b,q+16)
        need(not ch&0x01000000 and nrel!=65535,"memset relocation overflow table unsupported")
        total+=nrel;need(total<=1000000,"memset relocation total bound")
        if not nrel:continue
        need(relptr>=table and relptr+10*nrel<=len(b),"memset relocation table range")
        for k in range(nrel):
            offset,index,typ=struct.unpack_from("<IIH",b,relptr+10*k)
            if index not in wanted:continue
            need(offset<rawsize and rawptr>=table and rawptr+rawsize<=len(b),"memset relocation target extent")
            funcs=[x for x in syms.values() if x["section"]==i+1 and x["value"]<=offset and x["type"]&0x20 and x["storage"] in (2,3)]
            owners=sorted(funcs,key=lambda x:(x["value"],x["index"]))
            owner=owners[-1] if owners else None
            if owner is not None and sum(x["value"]==owner["value"] for x in owners)>1:owner=None
            if owner is None and name.startswith(".text$"):
                exact=[x for x in syms.values() if x["section"]==i+1 and x["name"]==name[6:] and x["value"]<=offset and x["storage"] in (2,3)]
                if len(exact)==1:owner=exact[0]
            out.append({"section":{"index":i+1,"name":name,"flags":ch,"raw_size":rawsize},"relocation":{"index":k,"offset":offset,"type":typ,"symbol":syms[index]},"owner":owner})
            need(len(out)<=64,"memset relocation candidate bound")
    return out

def map_symbol_rows(mapbytes,names):
    out=[]
    for i,line in enumerate(mapbytes.decode("utf-8","strict").splitlines(),1):
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m and m[1] in names:
            need(len(out)<256 and len(line)<=1024 and all(ord(x)==9 or 32<=ord(x)<=126 for x in line),"memset bounded map evidence")
            out.append({"line":i,"symbol":m[1],"va":int(m[2],16),"owner":m[3],"raw":line})
    return out

def memset_evidence(p,pe,mapbytes,root,selected):
    paths=[(root/(unit+".obj"),{"kind":"compiled","unit":unit}) for unit in p.UNITS]
    paths += [(root/n,{"kind":"signed-direct","path":n}) for n in ("clangarm64/lib/crt2.o","clangarm64/lib/crtbegin.o","clangarm64/lib/crtend.o")]
    archives={P(n).name:root/n for n in p.NATIVE_PIN if n.endswith(".a")}
    need(len(archives)==sum(n.endswith(".a") for n in p.NATIVE_PIN),"exact signed archive path roster")
    blobs=[]
    for path,id in paths:
        b=p.raw(path,p.input_object_cap(path,root))
        blobs.append((b,{**id,"file":path.name,"bytes":len(b),"sha256":sha(b)},path.name))
    for m in selected:
        if m["kind"]!="AA64-coff":continue
        data=p.raw(archives[m["archive"]],32_000_000);b=data[m["offset"]:m["offset"]+m["bytes"]]
        need(len(b)==m["bytes"] and sha(b)==m["sha256"],"memset selected native archive member drift")
        blobs.append((b,{"kind":"signed-member","member":m},P(m["archive"]).stem+":"+m["name"]))
    candidates=[]
    for b,id,owner in blobs:
        for x in coff_memset_relocations(b):
            candidates.append({"input":id,"map_owner":owner,**x})
    need(len(candidates)<=128,"memset actual relocation candidate bound")
    names={"memset","__imp_memset"}|{x["owner"]["name"] for x in candidates if x["owner"] is not None}
    maps=map_symbol_rows(mapbytes,names)
    imp=[x for x in maps if x["symbol"]=="__imp_memset" and x["owner"]=="libucrt:api-ms-win-crt-string-l1-1-0.dll"]
    thunk=[x for x in maps if x["symbol"]=="memset" and x["owner"]=="libucrt:api-ms-win-crt-string-l1-1-0.dll"]
    named="api-ms-win-crt-string-l1-1-0.dll!memset"
    iat=p.exact_terminal_iat(pe,named)
    need(len(imp)==1 and imp[0]["va"]==pe.base+iat,"memset actual exact signed named IAT map")
    short=[m for m in selected if m["import"]==named]
    need(len(short)==1 and short[0]["archive"]=="libucrt.a" and short[0]["index"]==1439
         and short[0]["sha256"]=="4503cf6d5f07cbb3d87739eded02721f76db79abc77412f9b4e774c6c6071df5",
         "memset exact prior signed short import identity")
    linked=[]
    for x in candidates:
        owner=x["owner"];rel=x["relocation"]
        if owner is None or rel["type"]!=3 or rel["symbol"]["name"]!="memset" or len(thunk)!=1:continue
        mm=[m for m in maps if m["symbol"]==owner["name"] and m["owner"]==x["map_owner"]]
        if len(mm)!=1:continue
        site=mm[0]["va"]-pe.base+rel["offset"]-owner["value"]
        _,vs,va,_,_,ch=pe.sec[".text"]
        if not (site%4==0 and va<=site and site+4<=va+vs and ch&0xe0000000==0x60000000):continue
        instr=struct.unpack_from("<I",pe.b,pe.off(site,4))[0]
        if instr&0x7c000000!=0x14000000:continue
        delta=instr&0x03ffffff
        if delta&0x02000000:delta-=0x04000000
        target=site+4*delta
        if pe.base+target==thunk[0]["va"]:
            linked.append({"input":x["input"],"owner":owner["name"],"site_rva":site,"target_rva":target,"opcode_class":"ARM64_BRANCH26","map_owner":mm[0]})
    # Exact common ARM64 indirect import sequence: adjacent ADRP and LDR
    # unsigned 64-bit from the same undefined __imp_memset, followed by BLR/BR
    # to the loaded register. No generalized register-state inference.
    indirect=[]
    for x in candidates:
        owner=x["owner"];rel=x["relocation"]
        if owner is None or rel["type"]!=4 or rel["symbol"]["name"]!="__imp_memset":continue
        others=[y for y in candidates if y["input"]==x["input"] and y["section"]==x["section"] and y["owner"]==owner and
                y["relocation"]["symbol"]==rel["symbol"] and y["relocation"]["type"]==7 and y["relocation"]["offset"]==rel["offset"]+4]
        mm=[m for m in maps if m["symbol"]==owner["name"] and m["owner"]==x["map_owner"]]
        if len(others)!=1 or len(mm)!=1:continue
        site=mm[0]["va"]-pe.base+rel["offset"]-owner["value"]
        _,vs,va,_,_,ch=pe.sec[".text"]
        if not (site%4==0 and va<=site and site+12<=va+vs and ch&0xe0000000==0x60000000):continue
        a,l,c=struct.unpack_from("<III",pe.b,pe.off(site,12))
        if a&0x9f000000!=0x90000000 or l&0xffc00000!=0xf9400000 or c&0xfffffc1f not in (0xd63f0000,0xd61f0000):continue
        if a&31!=(l>>5)&31 or l&31!=(c>>5)&31:continue
        delta=(((a>>5)&0x7ffff)<<2)|((a>>29)&3)
        if delta&0x100000:delta-=0x200000
        target=(site&~4095)+(delta<<12)+((l>>10)&0xfff)*8
        if target==iat:indirect.append({"input":x["input"],"owner":owner["name"],"site_rva":site,"target_iat_rva":target,"opcode_class":"ARM64_ADRP_LDR_BLR_OR_BR","map_owner":mm[0]})
    return {"scope":"actual bounded memset COFF relocation and linked named IAT metadata; no object or PE bytes",
            "candidates":candidates,"map_rows":maps,"selected_short_import":short[0],"iat_rva":iat,"verified_direct_branches":linked,"verified_indirect_calls":indirect}


def main(repo,root,evidence,custody):
    need(sys.version_info>=(3,12) and repo.is_absolute() and repo.resolve()==repo and P(__file__).resolve()==repo/"scripts/maintainer-arm64-signed-base214-materialize.py","exact materialization script/repo")
    sys.dont_write_bytecode=True
    p=module(repo);manifest_bytes=pin(repo,MANIFEST);m=json.loads(manifest_bytes);prior=m["prior"]
    imp_bytes=pin(repo,IMPORTS);approved=imp_bytes.decode("ascii").splitlines()
    need(len(approved)==len(set(approved))==149 and approved==sorted(approved) and imp_bytes==("\n".join(approved)+"\n").encode() and sha(imp_bytes)==m["imports"]["sha256"],"exact reviewed signed-base-only imports")
    pin(repo,SUPPLEMENT);pin(repo,".github/workflows/arm64-maintainer-signed-base214.yml")
    c=p.module(repo,"signed_inputs",p.CUSTODY);c.owned_root(root,evidence)
    renderer=p.module(repo,"historical_base_structure",p.RENDERER)
    signed=p.module(repo,"signed_only_pe_structure",p.SIGNED_PE)
    r4=p.module(repo,"historical_zig_provenance",p.R4)
    source_bytes,names,old=p.source(repo)
    need({n:identity(b) for n,b in source_bytes.items()}==prior["source_raw"] and len(names)==214 and len(old)==140,"exact previous source closure and immutable historical imports")
    c.main(root,evidence)
    need(all(p.digest(evidence/n,p.MAX_JSON)["sha256"]==h for n,h in p.CUSTODY_FILES.items()),"prior signed custody receipt differs")
    packages=[];observed={}
    for role,name,version,expected,_,_,_ in c.PKGS:
        archive=root/"scratch"/(name+"-"+version+"-any.pkg.tar.zst")
        need(p.digest(archive,20_000_000)["sha256"]==expected,"signed input raw graph")
        packages.append((role,archive));observed[role]=json.loads((evidence/(role+"-observed.json")).read_text())
    t=root/"tools";p.fresh(t)
    authority=p.rust_authority(t);p.emit(evidence/"RustAuthority.json",authority)
    need(authority==prior["rust_authority"],"exact prior authenticated Rust tool authority")
    ra=t/(p.RUST_STEM+".tar.xz");za=t/(p.ZIG_STEM+".tar.xz")
    rr=p.fetch(p.RUST_URL,ra,p.MAX_ARCHIVE_BYTES,p.RUST_SHA);zz=p.fetch(p.ZIG_URL,za,p.ZIG_BYTES,p.ZIG_SHA,p.ZIG_BYTES)
    rustroot=t/"rust";zigroot=t/"zig"
    ri=p.tool_unpack(ra,rustroot,p.RUST_STEM,"rust",r4,p.MAX_TOOL_EXPANDED)
    zi=p.tool_unpack(za,zigroot,p.ZIG_STEM,"zig",r4,min(p.MAX_TOOL_EXPANDED,(1<<30)-ri["expanded_regular_bytes"]))
    rusttool=rustroot/p.RUST_LLD;zigtool=zigroot/"zig";rustlib=rustroot/"rustc/lib";resource=zigroot/"lib/include"
    p.tool_tree_identity(rustroot,ri);p.tool_tree_identity(zigroot,zi)
    rustlaunch,rl=p.tool_launch(rusttool,rustroot,rustlib,t,"rust-lld");ziglaunch,zl=p.tool_launch(zigtool,zigroot,None,t,"zig")
    ver=p.run(ziglaunch+["version"],t,p.child_env(t),t/"zig.version",20).decode().strip()
    lver=p.run(rustlaunch+["-flavor","link","--version"],t,p.child_env(t),t/"lld.version",20).decode().strip()
    need(ver=="0.14.1" and re.search(r"\bLLD 22\.1\.6\b",lver,re.I) is not None,"exact prior tool versions")
    tr={"rust_archive":rr,"rust_members":ri,"rust_lld":rl,"rust_lld_version":lver,
        "zig_archive":zz,"zig_members":zi,"zig":zl,"zig_version":ver,
        "metadata_tools":{n:p.digest(P(n).resolve()) for n in ("/usr/bin/readelf","/usr/bin/gpg","/usr/bin/zstd")}}
    p.emit(evidence/"ToolInputs.json",tr)
    need(tr==reanchor(prior["tool_inputs"],prior["root"],str(root)),"exact prior tool/host input identity")
    p.compiler_include_probe(t,ziglaunch,resource,evidence)
    active=root/"rebuild";discarded=prior_discarded(m,active)
    # Immutable previously-qualified producer ordinal 2 path checks exact
    # same inputs/trace/normal member complement, and never runs shadow.
    row,rawpe,mapbytes,objs,proof=p.one(c,renderer,signed,source_bytes,names,old,packages,observed,active,t,rustlaunch,ziglaunch,resource,evidence,2,discarded)
    need(proof==discarded and row["raw_pe"]==prior["raw_pe"] and row["raw_map"]==prior["raw_map"] and row["compact_raw"]==prior["compact"]
         and row["actual_objects"]==prior["object_hashes"] and row["compact_security_sha256"]==prior["compact_security_sha256"]
         and row["compact_security_full_sha256"]==prior["compact_security_full_sha256"] and row["typed_map"]==prior["typed_map"]
         and row["observed_imports"]==approved and row["selected_input_count"]==prior["selected_input_count"]
         and row["selected_input_map_sha256"]==prior["selected_input_map_sha256"],"materialized actual raw/compact/security/source graph differs from two-run prior proof")
    for name,d in row["dependencies"].items():
        pd=prior["dependencies"][name]
        need(d["rows"]==pd["rows"] and d["search"]==reanchor(pd["search"],prior["root"],str(root)),"actual dependency closure/path drift")
    attr=row["member_attribution"]
    need(attr["selected_members"]==prior["normal_members"] and attr["discarded_members"]==prior["discarded_members"] and not attr["unassigned_pe_imports"]
         and attr["weak_alias_binding"]==prior["weak_alias_binding"] and attr["tls_inputs"]==prior["tls_inputs"],"actual signed member/alias/TLS closure differs")
    for receipt in prior["receipts"]:
        if receipt["member"] in ("SecurityPeObserved2.json","SecurityRoots2.json"):
            need(p.digest(evidence/receipt["member"],p.MAX_JSON)=={"bytes":receipt["size"],"sha256":receipt["sha256"]},"exact prior ordinal-2 signed security receipt drift")
    compact=signed.compact(rawpe,approved,names)
    need(identity(compact)==prior["compact"] and len(compact)==262144,"exact signed compact materialized bytes")
    pe=signed.SignedPe(rawpe)
    me=memset_evidence(p,pe,mapbytes,active,attr["selected_members"]);emit(evidence/"MemsetRelocationObserved.json",me)
    notice,ne=materialize_notices(repo,m,active,zigroot,row,attr["selected_members"]);emit(evidence/"MaterializedNoticeObserved.json",ne)
    need(me["verified_direct_branches"] or me["verified_indirect_calls"],"exact actual live memset caller branch/IAT proof missing; no binary custody")
    need(all(p.digest(a,20_000_000)["sha256"]==observed[r]["package_raw"]["sha256"] for r,a in packages),"actual signed package drift")
    p.tool_tree_identity(rustroot,ri);p.tool_tree_identity(zigroot,zi)
    _,rl2=p.tool_launch(rusttool,rustroot,rustlib,t,"rust-lld-repeat");_,zl2=p.tool_launch(zigtool,zigroot,None,t,"zig-repeat")
    need(rl2==rl and zl2==zl and p.digest(ra,p.MAX_ARCHIVE_BYTES)==rr and p.digest(za,p.ZIG_BYTES)==zz,"actual final tool/loader custody drift")
    need(p.source(repo)[0]==source_bytes,"actual final frozen source drift")
    receipt={"format":"wang-win-arm64-signed-base214-compact-custody/1","scope":"compact-only candidate custody; no PE execution, Windows runtime qualification or release",
             "commit":os.environ.get("CANDIDATE"),"prior_repeat":{k:prior[k] for k in ("commit","run","job","artifact","artifactSha256")},
             "raw_pe":row["raw_pe"],"compact":identity(compact),"imports":m["imports"],"manifest":identity(manifest_bytes),
             "notice":identity(notice),"memset_receipt":p.digest(evidence/"MemsetRelocationObserved.json",p.MAX_JSON),
             "notice_receipt":p.digest(evidence/"MaterializedNoticeObserved.json",p.MAX_JSON),
             "base_pass":p.digest(evidence/"BasePass2.json",p.MAX_JSON),"actual_normal_builds":1,"actual_shadow_links":0,
             "actual_tests":0,"actual_executed":0,"compact_custody_authorized":custody}
    emit(evidence/"BaseMaterializationReceipt.json",receipt)
    if custody:
        out=root/"compact-custody"
        need(not out.exists() and not out.is_symlink(),"exclusive empty compact custody directory");out.mkdir(mode=0o700)
        for name,b in (("runtime-arm64-windows-signed-base214.exe",compact),("Base214MaterializationReceipt.json",(evidence/"BaseMaterializationReceipt.json").read_bytes()),
                       ("Base214MaterializationManifest.json",manifest_bytes),("Base214-NOTICES.txt",notice)):
            with (out/name).open("xb") as f:f.write(b)
    print("Exact signed base214 compact materialization; no execution or release")

if __name__=="__main__":
    need(len(sys.argv)==5 and sys.argv[4] in ("true","false"),"usage exact repo/owned-root/evidence/custody")
    repo,root,evidence=map(P,sys.argv[1:4]);custody=sys.argv[4]=="true"
    try:main(repo,root,evidence,custody)
    except Exception as ex:
        try:
            runid=os.environ.get("GITHUB_RUN_ID","");attempt=os.environ.get("GITHUB_RUN_ATTEMPT","");candidate=os.environ.get("CANDIDATE","");temporary=os.environ.get("RUNNER_TEMP","")
            safe=(temporary and re.fullmatch("[0-9]+",runid) and re.fullmatch("[0-9]+",attempt) and re.fullmatch("[0-9a-f]{40}",candidate)
                 and root==P(temporary).resolve()/("wang-arm64-msys2-custody-"+runid+"-"+attempt) and root.is_dir() and not root.is_symlink()
                 and evidence==root/"evidence" and evidence.is_dir() and not evidence.is_symlink() and (root/"OWNER").is_file()
                 and not (root/"OWNER").is_symlink() and (root/"OWNER").read_bytes()==(runid+":"+attempt+":"+candidate+"\n").encode())
            if safe and not (evidence/"Failure.json").exists():
                # Only exact fixed reviewed gate text, never arbitrary exception data.
                allowed=("materialized actual raw/compact/security/source graph differs from two-run prior proof",
                         "actual dependency closure/path drift","actual signed member/alias/TLS closure differs",
                         "exact prior ordinal-2 signed security receipt drift","exact signed compact materialized bytes",
                         "exact actual live memset caller branch/IAT proof missing; no binary custody",
                         "actual aggregate complete notice text differs from reviewed digest",
                         "actual signed package drift","actual final tool/loader custody drift",
                         "actual final frozen source drift","exclusive empty compact custody directory")
                message=str(ex) if type(ex) is RuntimeError and str(ex) in allowed else "Unclassified materialization refusal; inspect bounded prior evidence"
                emit(evidence/"Failure.json",{"scope":"incomplete exact compact materialization; no binary custody, release or execution","error":message})
        except Exception:
            pass
        raise SystemExit("Exact signed BASE214 materialization failed; inspect bounded evidence") from None
