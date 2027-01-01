#!/usr/bin/env python3
"""Signed SECURE223 link observation only, no PE execution or asset release.
Private draft callable after independently verified one-pass R16 archive custody.
"""
import collections,hashlib,importlib.util,json,os,pathlib,re,selectors,shutil,signal,struct,subprocess,sys,tarfile,time
P=pathlib.Path
SOURCE_DIR="crates/wang-aot/src/"
PINS=json.loads(r'''{"crates/wang-aot/src/bytes_runtime.inc":"305bf298a537ce396a83706dc201257e91178ea2","crates/wang-aot/src/clock_us.h":"79ea54a7b958294ceb439e058574fd6ab9b3046e","crates/wang-aot/src/compress_runtime.inc":"ab9f004007dca4186b1e03fd873e2e46850de165","crates/wang-aot/src/deadline_queue.inc":"2e6680fd57155a75392d3e8f99ad0a39b827a8a0","crates/wang-aot/src/deadline_runtime_fs.inc":"552de1eb427890611a3101cc53f74b7acc120008","crates/wang-aot/src/dense_list_runtime.inc":"e6b6de5e40320085a2d2773aa70753b619b65144","crates/wang-aot/src/held_byte_writer.inc":"a1374fff092432c00bc988f9eb1fb5cb927f5fb2","crates/wang-aot/src/json_parse.inc":"17ddc03c11110d445ba559335fe558bb5877c6b3","crates/wang-aot/src/local_io_fs.inc":"49a6fb00a151be63dc70bb965522ce50e5d7c012","crates/wang-aot/src/log_runtime.c":"4a09daf151b0290de2f16f8100a89def2cf1fb33","crates/wang-aot/src/mac_cooperating_writer.inc":"3ef825a33da20110836f1cf8ba9823f98b655670","crates/wang-aot/src/ordinary_worker_retire_fs.inc":"e35df847e0eb765ea5ea0b5ae7f6ad5d1ffc237f","crates/wang-aot/src/ownership_runtime.inc":"a1841be52ae982d7929f2bf7747d977b8b0dd013","crates/wang-aot/src/plugin_windows.inc":"68e8d9f78891625baf28e8a941ba71a040d965a3","crates/wang-aot/src/posix_exec.inc":"356d314cf5100e7dc18315ee90fd0521651a7666","crates/wang-aot/src/posix_fs.inc":"fbe922f3ce30561e1a7bfac0e96b68e33df445a5","crates/wang-aot/src/posix_net.inc":"9321cce7084ca93adfa89cfc868bce8ee3c3e0fe","crates/wang-aot/src/posix_net_registry.inc":"7373f38aec29028f0bcb98a7056a9ef3766406ce","crates/wang-aot/src/posix_os.inc":"3516862fa853760f6dee2c46ff9a9d94cb6f97d7","crates/wang-aot/src/posix_ready_owner.inc":"f7de9d9bbf3c9c7636e3f123a9d773b8d7126f64","crates/wang-aot/src/posix_server.inc":"7794d8689a8b8a19f3301216c9a0e3e4a131724e","crates/wang-aot/src/posix_sync.inc":"74f59a2ff02d14b334c9bfb096fed06dac57172a","crates/wang-aot/src/resume_worker_retire_fs.inc":"883051051738be4b4470b10dec6870bd49e34d3e","crates/wang-aot/src/runtime.c":"6fd6666e3dad2bdf929788f809b712001f3ef37c","crates/wang-aot/src/runtime_types.c":"7a303697b2d2c3e258c9a43342fc355ea20ff39a","crates/wang-aot/src/server_runtime.inc":"7edc54dc9e335786c14e2834afc081f0ee374b3a","crates/wang-aot/src/sha_stream.inc":"3e2251bbea9db3177237aac288b6759b6ee78d75","crates/wang-aot/src/sync_runtime.c":"fb1f0ed829e800e0cea43fb3d0d8f37ecd6dd3c8","crates/wang-aot/src/typed_deadline_custody_probe.inc":"1a876acdcced7540e50d520cf2f92775730a319c","crates/wang-aot/src/win_arm64_base_runtime.c":"36326a8b48ecbeaca3f1b6035aae9c63e646b47e","crates/wang-aot/src/tls_runtime.inc":"87ab2e1b0f91c8858a1c156a277accb3871fbf37","crates/wang-aot/src/h2_runtime.inc":"7b6bec2c693b9074bc18a6c3431e4ba22ebedc0d","crates/wang-aot/src/h3_runtime.inc":"740b77c9ea7ce7b917461a54a75939796cf480ad","crates/wang-aot/src/crypto_runtime.inc":"7690028f5a904505006d89093083a529fee93025","crates/wang-aot/src/win_arm64_secure_slots.S":"54a96635e86e56599ceb52d73a3950c08948faef","crates/wang-aot/src/win_arm64_secure_exports.txt":"749a5c8e2cbb7c10d48aace2a43d670fd6528787","crates/wang-aot/src/win_arm64_secure_map.inc":"a5afb5d351155ec8242beda9f86e02444af9ad13","crates/wang-aot/src/win_arm64_secure_imports.txt":"1ded081c07f918122d1666a00930fff5dec9b138","crates/wang-aot/src/secure_stock_abi.txt":"71998e6109e6cacf7e7fa009f46dbe4ebe74e108","crates/wang-aot/src/win_arm64_base_exports.txt":"9012d163782b76a3d7a452785bde1ad577c01ebb","LICENSE":"c48c8fd54fdf20d1a7fc203ea587300e6e0301f1"}''')
TOOL_PINS={
    "scripts/maintainer-arm64-signed-provider.py":"09a61012ce36621d31bb239496e3e0d84e5e0a90",
    "scripts/maintainer-arm64-signed-profile-pe.py":"10575231221f9a27032482568c1dc389bac04ad4",
    "scripts/build-aot-windows-arm64-base-stock.py":"50e7c95a294b2ade921d23387b64758db7b1d447",
    "scripts/maintainer-arm64-msys2-input-custody.py":"faa7142c20f8c83441c177cb17fee1180af9bcb6",
    "scripts/maintainer-arm64-secure-archive-materialize-r16.py":"30a523026f660743eca174aeecd8fd362b3c43d1",
}
ARCHIVE={"bytes":34081304,"sha256":"0549cd31a47b8c2fd732c303c91a4e21a99ce4c420295f46f85eff4ffb2afd7c"}
NOTICES={"bytes":872473,"sha256":"73d13e38d9d0b32a0903e9bb5c4c894c00d2857d71665a04e7a8b05af7b9875b"}
PROVENANCE={"bytes":1500228,"sha256":"863a04dc5b835e3cf2bc8fdd175d40135033ee8f0c3fa914529eb5319056c41e"}
UNITS=["win_arm64_base_runtime.c","runtime_types.c","sync_runtime.c","log_runtime.c","tls.c","h2.c","h3.c","crypto.c","win_arm64_secure_slots.S"]
ABI={"wang_tls_op":5,"wang_tls_h2_config":3,"wang_tls_raw_config":1,"wang_h2_op":7,"wang_h2_op_https":1,"wang_h2_event_v2":7,"wang_h3_op":7,"wang_h3_drain_op":7,"wang_crypto_verify_ed25519":3}
NEW=set(("wang_channel_send","wang_task_failure_pending","wang_task_record_panic","wang_task_spawn_fallible"))
PREFIX="#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\n#if !defined(_WIN32)||!(defined(__aarch64__)||defined(_M_ARM64))\n#error Windows ARM64 only\n#endif\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n_Static_assert(sizeof(void*)==8&&sizeof(long)==4&&sizeof(size_t)==8&&sizeof(int64_t)==8,\"Windows ARM64 LLP64 carrier\");\n_Static_assert(sizeof(TWangStr)==40&&offsetof(TWangStr,owner)==32&&offsetof(TWangStr,len)==8,\"Windows ARM64 checked descriptor\");\n"
WRAPS={"tls":"#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n","h2":"#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n","h3":"#define WANG_H3_DRAIN 1\n","crypto":""}
MAX_ROWS=32768
MAX_LOG=16<<20
MAX_MAP=16<<20
MAX_PE=32<<20
def need(ok,why):
    if not ok:raise RuntimeError(why)
def sha(b):return hashlib.sha256(b).hexdigest()
def git(b):return hashlib.sha1(("blob "+str(len(b))+"\0").encode()+b).hexdigest()
def ident(b):return {"bytes":len(b),"sha256":sha(b)}
def read(p,cap):
    need(p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=cap,"bounded ordinary secure input")
    return p.read_bytes()
def module(repo,rel):
    f=repo/rel;need(git(read(f,512<<10))==TOOL_PINS[rel],"exact immutable signed helper")
    spec=importlib.util.spec_from_file_location(P(rel).stem,f)
    need(spec and spec.loader,"exact helper loader")
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def valid_evidence_leaf(name):
    compiler={"SecureLinkCompilerUnit"+str(i)+"-"+u.replace(".","-")+".json" for i in (1,2) for u in UNITS}
    if name.startswith("SecureLinkCompilerUnit"):return name in compiler
    return re.fullmatch(r"SecureLink[A-Za-z0-9-]+[.]json",name) is not None
def emit(evidence,name,row,cap=512<<10):
    need(valid_evidence_leaf(name),"exact secure link evidence leaf")
    b=(json.dumps(row,sort_keys=True,separators=(",",":"),ensure_ascii=True)+"\n").encode()
    need(0<len(b)<=cap and not (evidence/name).exists(),"secure link evidence bound")
    previous=[f for f in evidence.iterdir() if f.name.startswith("SecureLink") and f.suffix==".json"]
    need(len(previous)<1024 and all(f.is_file() and not f.is_symlink() for f in previous) and sum(f.stat().st_size for f in previous)+len(b)<=24<<20,"bounded secure evidence total")
    with (evidence/name).open("xb") as f:f.write(b)
    return ident(b)
def chunks(evidence,name,rows):
    need(len(rows)<=MAX_ROWS,"exact secure evidence rows bound")
    refs=[]
    for i in range(0,len(rows),128):
        leaf=name+"-"+str(i//128+1)+".json"
        refs.append({"leaf":leaf,**emit(evidence,leaf,rows[i:i+128])})
    return {"count":len(rows),"parts":refs,"rows_sha256":sha(json.dumps(rows,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode())}
def parse_abi(raw):
    abi={}
    for line in raw.decode("ascii").splitlines():
        parts=line.split();need(len(parts)==4 and parts[2:]==["i64","i64"] and parts[0] not in abi and parts[1].isdigit(),"exact secure ABI four physical columns")
        abi[parts[0]]=int(parts[1])
    need(len(abi)==9 and raw==("\n".join(n+" "+str(k)+" i64 i64" for n,k in sorted(abi.items()))+"\n").encode(),"exact secure ABI canonical text")
    return abi

def source(repo):
    raw={}
    for rel,g in PINS.items():
        b=read(repo/rel,16<<20);need(git(b)==g,"exact frozen secure source Git identity: "+rel);raw[rel]=b
    old=raw[SOURCE_DIR+"win_arm64_secure_exports.txt"].decode("ascii").splitlines()
    base=raw[SOURCE_DIR+"win_arm64_base_exports.txt"].decode("ascii").splitlines()
    need(len(old)==len(set(old))==219 and len(base)==len(set(base))==210 and sorted(set(base)|set(ABI))==old and not set(old)&NEW,"historical secure nine export extent")
    abi=parse_abi(raw[SOURCE_DIR+"secure_stock_abi.txt"])
    need(abi==ABI,"exact nine secure signatures")
    names=sorted(set(old)|NEW);exp=("\n".join(names)+"\n").encode();mp=(".quad 223\n"+"".join(".quad "+n+"\n" for n in names)).encode()
    need(len(names)==223 and ident(exp)=={"bytes":3773,"sha256":"b3ac910757d3d9ac097e3719b71774c38590b33bacc889f5d073c6744c6636d0"} and git(exp)=="89bbddf75608e6296f6bad2b8da52f9a0b942f66" and ident(mp)=={"bytes":5121,"sha256":"f350781adc7a480a7dcc1f6e9950445469c6d90f581d7f1a1a228f2d938cd338"} and git(mp)=="48d133812300e8476fd7996219bd4632a5bad5e4","exact secure223 generated map")
    roots=["win_arm64_base_runtime.c","win_arm64_secure_slots.S","runtime_types.c","sync_runtime.c","log_runtime.c",*(n+"_runtime.inc" for n in WRAPS)]
    found=set();todo=list(roots)
    while todo:
        n=todo.pop()
        if n in found:continue
        need(re.fullmatch(r"[A-Za-z0-9_.-]+",n) and n not in (".","..") and SOURCE_DIR+n in raw,"exact quoted secure include closure")
        found.add(n);todo+=re.findall(r'^\s*#\s*include\s*"([^"\n]+)"',raw[SOURCE_DIR+n].decode("utf-8","strict"),re.M)
    expected={P(x).name for x in PINS if x.startswith(SOURCE_DIR)}-{"win_arm64_base_exports.txt","win_arm64_secure_exports.txt","win_arm64_secure_imports.txt","secure_stock_abi.txt"}
    need(found==expected and len(found)==36,"exact 36 source closure")
    out={n:raw[SOURCE_DIR+n] for n in sorted(found)}
    out["win_arm64_secure_map.inc"]=mp
    actual={}
    for n,flags in WRAPS.items():
        t=out[n+"_runtime.inc"].decode("utf-8")
        for match in re.finditer(r'(?m)^int64_t\s+(wang_[a-z0-9_]+)\(([^)]*)\)\s*\{',t):
            args=match[2].split(",")
            need(match[1] not in actual and all(re.fullmatch(r"\s*int64_t\s+[A-Za-z_][A-Za-z0-9_]*\s*",a) for a in args),"exact C secure signature")
            actual[match[1]]=len(args)
        out[n+".c"]=(flags+PREFIX+t).encode()
    need(actual==ABI,"actual nine C dispatch signatures")
    past=raw[SOURCE_DIR+"win_arm64_secure_imports.txt"].decode("ascii").splitlines()
    need(len(past)==188 and past==sorted(set(past)),"immutable historical secure imports")
    return raw,out,names,past

def native_map(pe,names,mp):
    # Historical BASE helper binds its own five units only. New secure nine
    # dispatchers are exact source-owned C definitions, never Rust raw exports.
    allowed={x+".obj" for x in UNITS};expected={n:k+".c.obj" for k in WRAPS for n in ABI if (n.startswith("wang_"+k+"_") or k=="crypto" and n=="wang_crypto_verify_ed25519")}
    need(set(expected)==set(ABI),"exact nine typed map owners")
    entries={};owners={}
    for line in mp.decode("utf-8","strict").splitlines():
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m and m[1] in names:
            need(m[1] not in entries and m[3] in allowed and (m[1] not in expected or m[3]==expected[m[1]]),"exact typed map source owner")
            entries[m[1]]=int(m[2],16);owners[m[1]]=m[3]
    need(set(entries)==set(names),"exact 223 map definitions")
    _,vs,va,ln,off,ch=pe.sec[".wangmap"]
    need(vs==16+8*len(names) and ln>=vs and ch&0xe0000000==0x40000000 and all(struct.unpack_from("<Q",pe.b,off+16+8*i)[0]==entries[n] for i,n in enumerate(names)),"typed map raw address order")
    return [{"name":n,"va":entries[n],"owner":owners[n]} for n in names]

def security_observe(p,pe,roots,mp,trace):
    # Actual signed secure metadata, not BASE address/size/field authority.
    # Output independent exact structural observations for subsequent peer.
    b=pe.b;base=pe.base;image=pe.image
    def loc(r,n):
        if type(r) is not int or n<=0 or not 0<=r<image or r+n>image:return None
        hit=[]
        for name,(_,vs,va,ln,off,ch) in pe.sec.items():
            if va<=r and r+n<=va+vs:
                rb=ln>0 and r+n<=va+ln and off+r-va+n<=len(b)
                hit.append({"section":name,"rva":r,"bytes":n,"raw":rb,"file_offset":off+r-va if rb else None,"flags":ch})
        return hit[0] if len(hit)==1 else None
    def fromva(v,n):return loc(v-base,n) if base<=v<base+image else None
    def extent(x):return b[x["file_offset"]:x["file_offset"]+x["bytes"]] if x and x["raw"] else None
    dirs={str(i):{"rva":pe.dir(i)[0],"bytes":pe.dir(i)[1],"location":loc(*pe.dir(i)) if pe.dir(i)[1] else None,"sha256":sha(pe.directory(i)) if pe.dir(i)[1] else None} for i in range(16)}
    fixes=[];rel=pe.directory(5);at=0
    while at<len(rel):
        page,size=struct.unpack_from("<II",rel,at)
        need(page%4096==0 and 8<=size<=len(rel)-at and size%4==0,"secure relocation block")
        for j in range(at+8,at+size,2):
            v=struct.unpack_from("<H",rel,j)[0]
            if v:
                r=page+(v&4095);where=loc(r,8)
                fixes.append({"rva":r,"entry_rva":pe.dir(5)[0]+j,"word":v,"location":where,"target_value":struct.unpack("<Q",extent(where))[0] if extent(where) is not None else None})
                need(len(fixes)<=MAX_ROWS,"secure relocation evidence cap")
        at+=size
    fs={x["rva"] for x in fixes}
    need(len(fs)==len(fixes),"secure duplicate relocation")
    def field(v,n=8):return {"value":v,"location":fromva(v,n)}
    tls_raw=pe.directory(9);load_raw=pe.directory(10)
    tls={"raw":ident(tls_raw),"fields":None};load={"raw":ident(load_raw),"fields":None}
    if len(tls_raw)==40:
        tv=struct.unpack("<QQQQII",tls_raw);tr=pe.dir(9)[0]
        tls["fields"]={k:{**field(v,4 if k=="index" else 8),"dir64":tr+i*8 in fs} for i,(k,v) in enumerate(zip(("start","end","index","callbacks"),tv[:4]))}
        tls["fields"].update({"zero_fill":{"value":tv[4]},"characteristics":{"value":tv[5]}})
        start,end,index,cb=tv[:4];template=fromva(start,end-start) if 0<end-start<=1<<20 else None
        tls["template"]={"location":template,"sha256":sha(extent(template))} if extent(template) is not None else None
        ix=fromva(index,4);tls["index_initial"]=struct.unpack("<I",extent(ix))[0] if extent(ix) is not None else None
        anchor=fromva(cb-8,8);tls["callback_anchor"]={"location":anchor,"sha256":sha(extent(anchor))} if extent(anchor) is not None else None
        tls["callbacks"]=[]
        for i in range(256):
            r=cb+8*i;z=fromva(r,8);data=extent(z)
            if data is None:break
            v=struct.unpack("<Q",data)[0];tls["callbacks"].append({"slot_va":r,"dir64":r-base in fs,**field(v,4)})
            if not v:break
    if len(load_raw)==312:
        offset=0;fields={}
        for name,fmt in p.LOAD_FIELDS:
            value=struct.unpack_from("<"+fmt,load_raw,offset)[0]
            fields[name]={"offset":offset,"value":value,"role":"va" if name in p.LOAD_POINTERS else "scalar"}
            if name in p.LOAD_POINTERS:fields[name].update({"dir64":pe.dir(10)[0]+offset in fs,"location":fromva(value,1) if value else None})
            offset+=struct.calcsize("<"+fmt)
        need(offset==len(load_raw),"load config standard observation extent")
        load["fields"]=fields;guard=fields["GuardCFCheckFunctionPointer"]["value"];g=fromva(guard,8)
        if extent(g) is not None:
            v=struct.unpack("<Q",extent(g))[0];load["guard_storage"]={"storage":g,"dir64":guard-base in fs,"value":v,"target":fromva(v,4)}
    roots_map={};wanted={n:(P(v["archive"]).stem+":"+v["member"]["name"],v["root_symbol"]) for v in roots for n in v["external_definitions"]}
    for line in mp.decode("utf-8","strict").splitlines():
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m and m[1] in wanted:
            need(m[1] not in roots_map,"ambiguous actual signed root map")
            roots_map[m[1]]={"owner":m[3],"va":int(m[2],16),"expected_owner":wanted[m[1]][0]}
    selected=[]
    for line in trace.decode("utf-8","strict").splitlines():
        if line.startswith("rust-lld: Loaded ") and any(v["member"]["name"] in line for v in roots):
            need(len(line)<=4096 and len(selected)<128,"root selection bound")
            selected.append(line)
    return {"image_base":base,"image_bytes":image,"dll_flags":struct.unpack_from("<H",b,pe.opt+70)[0],"directories":dirs,"tls":tls,"load_config":load,"cfg_enforcement_claim":False,"relocation_table_sha256":sha(rel),"fixups":sorted(fixes,key=lambda x:x["rva"]),"roots":roots_map,"root_selected_lines":selected}
def security_checks(sec,roots):
    # Structural semantics only, exact final secure values/notice cohort
    # still await independent actual peer. Novel field shapes stay explicit.
    def role(z,rights,name=None):
        return z is not None and z["raw"] and z["flags"]&0xe0000000==rights and (name is None or z["section"]==name)
    ro=0x40000000;rw=0xc0000000;rx=0x60000000
    rootmap=sec["roots"];expected={n:P(r["archive"]).stem+":"+r["member"]["name"] for r in roots for n in r["external_definitions"]}
    rootrows=collections.Counter()
    for line in sec["root_selected_lines"]:
        m=re.fullmatch(r"rust-lld: Loaded ([^()]+)\(([^()]+)\) for (\S+)",line)
        if m:
            ar,member,symbol=m.groups()
            if symbol in expected and P(ar).stem+":"+member==expected[symbol]:rootrows[symbol]+=1
    roots_ok=set(rootmap)==set(expected) and all(rootmap[n]["owner"]==v for n,v in expected.items()) and rootrows==collections.Counter({x["root_symbol"]:1 for x in roots})
    d=sec["directories"];dirs_ok=all(role(d[str(i)]["location"],ro,name) for i,name in ((1,".rdata"),(3,".pdata"),(5,".reloc"),(9,".rdata"),(10,".rdata"),(12,".rdata")))
    fixes=sec["fixups"];fr=[r["rva"] for r in fixes]
    reloc_ok=all(x["word"]>>12==10 and x["rva"]%8==0 and x["location"] is not None and x["location"]["raw"] for x in fixes) and all(a+8<=b for a,b in zip(fr,fr[1:]))
    tls=sec["tls"];t=tls["fields"];load=sec["load_config"];l=load["fields"]
    tls_ok=False;load_ok=False
    if t is not None and roots_ok:
        cb=tls.get("callbacks",[]);template=tls.get("template")
        tls_ok=all(t[k]["dir64"] for k in ("start","end","index","callbacks")) and template is not None and role(template["location"],rw,".tls") and role(t["index"]["location"],rw,".data") and role(t["callbacks"]["location"],ro,".rdata") and tls["index_initial"]==0xffffffff and bool(cb) and cb[-1]["value"]==0 and not cb[-1]["dir64"] and all(x["dir64"] and x["value"]%4==0 and role(x["location"],rx,".text") for x in cb[:-1]) and rootmap["_tls_used"]["va"]==sec["image_base"]+d["9"]["rva"] and rootmap["_tls_start"]["va"]==t["start"]["value"] and rootmap["_tls_end"]["va"]==t["end"]["value"] and rootmap["_tls_index"]["va"]==t["index"]["value"] and rootmap["__xl_a"]["va"]+8==t["callbacks"]["value"] and rootmap["__xl_z"]["va"]==cb[-1]["slot_va"]
    if l is not None and roots_ok:
        g=load.get("guard_storage");load_ok=l["Size"]["value"]==312 and rootmap["_load_config_used"]["va"]==sec["image_base"]+d["10"]["rva"] and g is not None and l["GuardCFCheckFunctionPointer"]["dir64"] and g["dir64"] and role(g["storage"],ro,".rdata") and role(g["target"],rx,".text") and g["value"]%4==0 and not bool(sec["dll_flags"]&0x4000)
    # Nonzero other security fields and extra TLS roles are actual observations
    # for peer, never silently admitted by these structural checks.
    def overlaps(r,n,expected):
        return {v for v in fr if v<r+n and r<v+8}==set(expected)
    other_ok=all(overlaps(d[str(i)]["rva"],d[str(i)]["bytes"],[]) for i in (1,3,5,12))
    tls_reloc_ok=False;load_reloc_ok=False
    if tls_ok:
        r=d["9"]["rva"];start=t["start"]["value"]-sec["image_base"];end=t["end"]["value"]-sec["image_base"];idx=t["index"]["value"]-sec["image_base"];cr=t["callbacks"]["value"]-sec["image_base"]
        tls_reloc_ok=overlaps(r,40,[r+i*8 for i in range(4)]) and overlaps(start,end-start,[]) and overlaps(idx,4,[]) and overlaps(cr-8,8,[]) and overlaps(cr,len(cb)*8,[x["slot_va"]-sec["image_base"] for x in cb[:-1]])
    if load_ok:
        r=d["10"]["rva"];guard=l["GuardCFCheckFunctionPointer"]["value"]-sec["image_base"]
        pointers=[r+x["offset"] for x in l.values() if x["role"]=="va" and x["value"]]
        load_reloc_ok=overlaps(r,312,pointers) and all(x["dir64"]==(x["value"]!=0) and (x["value"]==0 or x["location"] is not None) for x in l.values() if x["role"]=="va") and overlaps(guard,8,[guard]) and overlaps(g["value"]-sec["image_base"],4,[])
    return {"roots":roots_ok,"directory_roles":dirs_ok,"relocation_shape":reloc_ok,"tls_root_roles":tls_ok,"load_config_root_roles":load_ok,"other_directory_no_dir64":other_ok,"tls_exact_dir64":tls_reloc_ok,"load_config_exact_dir64":load_reloc_ok}

def semantic(x):
    if isinstance(x,dict):return {k:semantic(v) for k,v in x.items() if k!="file_offset"}
    if isinstance(x,list):return [semantic(v) for v in x]
    return x

def imports_iat(pe):
    out={};r,n=pe.dir(1);start=pe.off(r,n)
    for q in range(start,start+n,20):
        ilt,ts,fw,d,iat=struct.unpack_from("<IIIII",pe.b,q)
        if not any((ilt,ts,fw,d,iat)):break
        dll=pe.name(d);k=0
        while True:
            v=struct.unpack_from("<Q",pe.b,pe.off(ilt+8*k,8))[0]
            if not v:break
            row=dll+"!"+pe.name(v+2);need(row not in out and len(out)<512,"unique actual named secure IAT")
            out[row]=iat+8*k;k+=1
    return out
def observe_attribution(p,c,paths,objects,pe,mp,trace,provenance):
    """No selected-member admission; emit exact candidate/ambiguity census.
    Full raw member identities are retained independently of archive basename.
    """
    catalog={};by_member={};by_sym={};short={};stems={};read_counts=collections.Counter()
    for a in paths:
        if a.suffix!=".a":continue
        cap=ARCHIVE["bytes"] if a.name=="libwang_secure_stock_runtime.a" else 32_000_000
        data=read(a,cap);need(a.name not in catalog,"unique archive input basename")
        rows=p.members(c,data);catalog[a.name]=rows;stems[a.stem]=a.name
        for row in rows:
            key=(a.name,row["index"])
            by_member.setdefault((a.name,row["name"]),[]).append(row)
            for sym in row["external_symbols"]:by_sym.setdefault((a.name,row["name"],sym),[]).append(row)
            if row["kind"]=="AA64-short-import":
                h=p.signed_short_import_header(data[row["offset"]:row["offset"]+row["bytes"]])
                need(h["named_import"]==row["import"],"actual secure short import parser parity")
                short[key]=h
    rname="libwang_secure_stock_runtime.a";need(len(catalog[rname])==2508 and sum(x["kind"]=="AA64-short-import" for x in catalog[rname])==1709,"exact R16 archive native/short count")
    proof={x["output"]["index"]:x for x in provenance["matched"]};need(len(proof)==1709,"exact R16 short provenance unique index")
    for row in catalog[rname]:
        if row["kind"]=="AA64-short-import":
            x=proof[row["index"]];need(x["output"]["sha256"]==row["sha256"] and x["fields"]["dll"]+"!"+x["fields"]["import_name"]==row["import"],"R16 exact short member provenance")
    def ref(ar,row):
        return {"archive":ar,"index":row["index"],"name":row["name"],"sha256":row["sha256"],"bytes":row["bytes"],"kind":row["kind"]}
    selection=[];loads=[];direct=[];unparsed=[]
    names={x.name for x in paths}|{x.name for x in objects};exact_paths={str(x) for x in paths+objects}
    for lineno,raw_line in enumerate(trace.splitlines(keepends=True),1):
        t=raw_line.rstrip(b"\r\n")
        if not t.startswith((b"rust-lld: Reading ",b"rust-lld: Loaded ")):continue
        need(len(t)<=4096 and all(32<=x<=126 for x in t) and raw_line[len(t):] in (b"",b"\n",b"\r\n"),"bounded exact secure linker line")
        line=t.decode("ascii");msg=line[10:]
        need(len(selection)<MAX_ROWS,"bounded full secure selection trace")
        selection.append({"line":lineno,"raw_ascii":raw_line.decode("ascii")})
        q=re.fullmatch(r"Reading ([^()]+)\(([^()]+)\)",msg)
        if q:
            ar,name=q.groups();need((ar,name) in by_member,"unreviewed reading owner")
            read_counts[(ar,name)]+=1
        elif msg.startswith("Reading "):
            value=msg[8:];need(value in names or value in exact_paths,"unreviewed direct secure input")
            direct.append(P(value).name)
        else:
            parsed=p.loaded_cause(msg)
            if parsed is None:unparsed.append({"line":lineno,"raw":line});continue
            ar,name,sym=parsed;rows=by_sym.get((ar,name,sym),[])
            need(len(rows)<=64,"bounded secure Loaded candidates")
            loads.append({"line":lineno,"archive":ar,"name":name,"symbol":sym,"candidates":[ref(ar,x) for x in rows if x["kind"]=="AA64-coff"]})
    need(collections.Counter(direct)==collections.Counter({n:1 for n in names}),"exact direct secure input roster")
    maprows=[];owners=collections.Counter();iat_map=imports_iat(pe);reverse={pe.base+v:n for n,v in iat_map.items()};iat_rows=[]
    for lineno,line in enumerate(mp.decode("utf-8","strict").splitlines(),1):
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if not m:continue
        sym,va,owner=m[1],int(m[2],16),m[3]
        if ":" not in owner:
            need(owner in names or owner in ("<absolute>","<linker-defined>","<common>"),"unreviewed direct map owner")
            continue
        stem,member=owner.split(":",1);need(stem in stems,"unreviewed map archive stem")
        ar=stems[stem];candidates=by_member.get((ar,member),[]);need(candidates,"unreviewed map archive member")
        owners[(ar,member)]+=1
        need(len(line.encode("utf-8"))<=4096 and len(maprows)<MAX_ROWS,"bounded secure map archive rows")
        maprows.append({"line":lineno,"raw":line})
        if va in reverse and sym.startswith("__imp_"):
            named=reverse[va];hits=[]
            for candidate in candidates:
                h=short.get((ar,candidate["index"]))
                if h and h["named_import"]==named and sym=="__imp_"+h["symbol"]:hits.append({**ref(ar,candidate),"header":h})
            need(len(hits)<=64,"bounded exact secure short IAT candidates")
            iat_rows.append({"line":lineno,"named":named,"iat_rva":va-pe.base,"symbol":sym,"archive":ar,"member":member,"candidates":hits})
    names_iat=collections.Counter(x["named"] for x in iat_rows)
    unresolved=sorted(n for n in iat_map if names_iat[n]!=1 or any(x["named"]==n and len(x["candidates"])!=1 for x in iat_rows))
    # R4 exact 50-name cohort, no blanket module spellings or arbitrary first
    # archive member. Preserve all byte-identical occurrence and provenance rows.
    need(sorted(iat_map)==R4_PRIOR["imports"] and unresolved==R4_PRIOR["unassigned"],"exact R4 named IAT observation before bounded proof")
    resolved=[];raw_archive={}
    for n in unresolved:
        got=[x for x in iat_rows if x["named"]==n];need(len(got)==1,"exact R4 IAT row count")
        row=got[0];ar=row["archive"];mem=row["member"]
        if ar not in raw_archive:raw_archive[ar]=read(next(x for x in paths if x.name==ar),ARCHIVE["bytes"] if ar=="libwang_secure_stock_runtime.a" else 32_000_000)
        data=raw_archive[ar]
        if n in R4_CASES:
            x=R4_CASES[n]
            need(all(row[k]==x[k] for k in ("line","iat_rva","symbol","archive","member")) and row["candidates"]==[] and ar=="libkernel32.a" and mem=="KERNEL32.dll" and n.startswith("kernel32.dll!"),"exact reviewed KERNEL32 case cohort")
            exp=x["match"];hits=[v for v in by_member[(ar,mem)] if v["kind"]=="AA64-short-import" and v["import"]==exp["import"]]
            need(len(hits)==1 and all(hits[0][k]==exp[k] for k in ("index","sha256","name","import")),"exact unique signed raw case-only member")
            v=hits[0];h=short[(ar,v["index"])]
            need(h["dll"]=="KERNEL32.dll" and h["named_import"]=="KERNEL32.dll!"+n.split("!",1)[1] and row["symbol"]=="__imp_"+h["symbol"] and h["symbol"]==n.split("!",1)[1],"exact named symbol; DLL case change only")
            resolved.append({"named":n,"mode":"exact-KERNEL32-case-cohort","iat":row,"member":{k:v[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256")},"header":h})
        else:
            need(n in R4_DUPLICATES and row=={**R4_DUPLICATES[n],"named":n} and ar=="libwang_secure_stock_runtime.a" and len(row["candidates"])==2,"exact reviewed duplicate R16 candidates")
            occurrences=[];raw=[]
            for x in row["candidates"]:
                hit=[v for v in by_member[(ar,mem)] if v["index"]==x["index"]];need(len(hit)==1,"exact distinct duplicate index")
                v=hit[0];b=data[v["offset"]:v["offset"]+v["bytes"]];p0=proof[v["index"]]
                need(sha(b)==x["sha256"]==p0["output"]["sha256"] and len(b)==x["bytes"] and p0["fields"]["dll"]+"!"+p0["fields"]["import_name"]==n and short[(ar,v["index"])]==x["header"],"exact signed/locked duplicate provenance")
                raw.append(b);occurrences.append({"member":{k:v[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256")},"header":x["header"],"provenance":p0})
            need(occurrences[0]["member"]["index"]!=occurrences[1]["member"]["index"] and raw[0]==raw[1],"exact raw duplicate equivalence, no selected occurrence claim")
            resolved.append({"named":n,"mode":"exact-two-byte-identical-R16-occurrences","iat":row,"occurrences":occurrences})
    need(len(resolved)==50 and set(x["named"] for x in resolved)==set(unresolved),"complete exact R4 exceptional import attribution")
    input_rows=[]
    for ar,rows in catalog.items():
        for row in rows:
            # Retain raw identity for archive members with a Reading or map owner;
            # no arbitrary archive contents leave the runner.
            if (ar,row["name"]) in read_counts or (ar,row["name"]) in owners:
                input_rows.append({"archive":ar,**{k:v for k,v in row.items() if k not in ("symbols","external_symbols")}})
    return {"scope":"observed secure signed selection candidates; no import or redistribution authority","selection":selection,"loads":loads,"unparsed_loads":unparsed,"map_rows":maprows,"members":input_rows,
            "reading":[{"archive":a,"member":n,"count":k} for (a,n),k in sorted(read_counts.items())],
            "map_owners":[{"archive":a,"member":n,"count":k} for (a,n),k in sorted(owners.items())],
            "iat":iat_rows,"unassigned_or_ambiguous_imports":unresolved,"exact_r4_exceptional_imports":resolved}
def bounded_run(args,cwd,env,log,seconds):
    need(not log.exists() and P(args[0]).is_absolute(),"exact owned secure tool invocation")
    proc=subprocess.Popen(list(map(str,args)),cwd=cwd,env=env,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
    total=0;deadline=time.monotonic()+seconds
    try:
        with log.open("xb") as f,selectors.DefaultSelector() as sel:
            sel.register(proc.stdout,selectors.EVENT_READ)
            while True:
                left=deadline-time.monotonic();need(left>0 and sel.select(left),"secure linker deadline")
                b=os.read(proc.stdout.fileno(),65536)
                if not b:break
                total+=len(b);need(total<=MAX_LOG,"secure linker transcript cap");f.write(b)
        rc=proc.wait(timeout=max(1,int(deadline-time.monotonic())))
        need(rc==0,"secure linker returned nonzero")
        return read(log,MAX_LOG)
    finally:
        if proc.poll() is None:os.killpg(proc.pid,signal.SIGKILL);proc.wait(timeout=5)
        proc.stdout.close()
R4_PRIOR={"run":53094072105,"commit":"6175c8e6b9cc2b17ba2a35895ae2e4427b2beea8","receipt_sha256":"e8509ff93522b952d9dd346f90c4d5148e56b5f9a902bd428719595785949716","raw_pe":{"bytes":19900928,"sha256":"aff33c2de916e86ba413da3196f7b1a1e3981406ba3886048ec0ae7179348893"},"raw_map":{"bytes":5982773,"sha256":"1107068c61120a281c0835600b14b70a5910d2767c6b394b85a8c55280d17086"},"compact":{"bytes":3140096,"sha256":"7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a"},"imports":["ADVAPI32.dll!SystemFunction036","api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle","api-ms-win-crt-convert-l1-1-0.dll!mbrtowc","api-ms-win-crt-convert-l1-1-0.dll!strtol","api-ms-win-crt-convert-l1-1-0.dll!wcrtomb","api-ms-win-crt-environment-l1-1-0.dll!__p__environ","api-ms-win-crt-environment-l1-1-0.dll!getenv","api-ms-win-crt-filesystem-l1-1-0.dll!_lock_file","api-ms-win-crt-filesystem-l1-1-0.dll!_unlock_file","api-ms-win-crt-heap-l1-1-0.dll!_set_new_mode","api-ms-win-crt-heap-l1-1-0.dll!free","api-ms-win-crt-heap-l1-1-0.dll!malloc","api-ms-win-crt-locale-l1-1-0.dll!_configthreadlocale","api-ms-win-crt-locale-l1-1-0.dll!localeconv","api-ms-win-crt-math-l1-1-0.dll!__setusermatherr","api-ms-win-crt-math-l1-1-0.dll!atan2","api-ms-win-crt-math-l1-1-0.dll!cbrt","api-ms-win-crt-math-l1-1-0.dll!ceil","api-ms-win-crt-math-l1-1-0.dll!cos","api-ms-win-crt-math-l1-1-0.dll!exp","api-ms-win-crt-math-l1-1-0.dll!fabs","api-ms-win-crt-math-l1-1-0.dll!floor","api-ms-win-crt-math-l1-1-0.dll!sin","api-ms-win-crt-math-l1-1-0.dll!sqrt","api-ms-win-crt-math-l1-1-0.dll!tan","api-ms-win-crt-private-l1-1-0.dll!memcmp","api-ms-win-crt-private-l1-1-0.dll!memcpy","api-ms-win-crt-private-l1-1-0.dll!memmove","api-ms-win-crt-runtime-l1-1-0.dll!__p___argc","api-ms-win-crt-runtime-l1-1-0.dll!__p___argv","api-ms-win-crt-runtime-l1-1-0.dll!_assert","api-ms-win-crt-runtime-l1-1-0.dll!_configure_narrow_argv","api-ms-win-crt-runtime-l1-1-0.dll!_crt_atexit","api-ms-win-crt-runtime-l1-1-0.dll!_errno","api-ms-win-crt-runtime-l1-1-0.dll!_exit","api-ms-win-crt-runtime-l1-1-0.dll!_fpreset","api-ms-win-crt-runtime-l1-1-0.dll!_initialize_narrow_environment","api-ms-win-crt-runtime-l1-1-0.dll!_initterm","api-ms-win-crt-runtime-l1-1-0.dll!_initterm_e","api-ms-win-crt-runtime-l1-1-0.dll!_seh_filter_exe","api-ms-win-crt-runtime-l1-1-0.dll!_set_app_type","api-ms-win-crt-runtime-l1-1-0.dll!_set_invalid_parameter_handler","api-ms-win-crt-runtime-l1-1-0.dll!abort","api-ms-win-crt-runtime-l1-1-0.dll!exit","api-ms-win-crt-runtime-l1-1-0.dll!strerror","api-ms-win-crt-stdio-l1-1-0.dll!__acrt_iob_func","api-ms-win-crt-stdio-l1-1-0.dll!__p__commode","api-ms-win-crt-stdio-l1-1-0.dll!__p__fmode","api-ms-win-crt-stdio-l1-1-0.dll!__stdio_common_vfprintf","api-ms-win-crt-stdio-l1-1-0.dll!_write","api-ms-win-crt-stdio-l1-1-0.dll!fflush","api-ms-win-crt-stdio-l1-1-0.dll!fputc","api-ms-win-crt-stdio-l1-1-0.dll!setvbuf","api-ms-win-crt-string-l1-1-0.dll!memset","api-ms-win-crt-string-l1-1-0.dll!strlen","api-ms-win-crt-string-l1-1-0.dll!strnlen","api-ms-win-crt-string-l1-1-0.dll!wcslen","api-ms-win-crt-string-l1-1-0.dll!wcsnlen","api-ms-win-crt-utility-l1-1-0.dll!rand_s","bcrypt.dll!BCryptGenRandom","bcryptprimitives.dll!ProcessPrng","kernel32.dll!AcquireSRWLockExclusive","kernel32.dll!CloseHandle","kernel32.dll!CopyFileW","kernel32.dll!CreateDirectoryA","kernel32.dll!CreateDirectoryW","kernel32.dll!CreateEventA","kernel32.dll!CreateFileA","kernel32.dll!CreateFileMappingA","kernel32.dll!CreateFileW","kernel32.dll!CreateIoCompletionPort","kernel32.dll!CreateMutexA","kernel32.dll!CreatePipe","kernel32.dll!CreateProcessW","kernel32.dll!CreateSemaphoreA","kernel32.dll!CreateSymbolicLinkW","kernel32.dll!CreateThread","kernel32.dll!CreateToolhelp32Snapshot","kernel32.dll!DeleteCriticalSection","kernel32.dll!DeleteFileW","kernel32.dll!DeleteProcThreadAttributeList","kernel32.dll!DuplicateHandle","kernel32.dll!EnterCriticalSection","kernel32.dll!ExitProcess","kernel32.dll!FindClose","kernel32.dll!FindFirstFileW","kernel32.dll!FindNextFileW","kernel32.dll!FlushFileBuffers","kernel32.dll!FormatMessageW","kernel32.dll!FreeEnvironmentStringsW","kernel32.dll!FreeLibrary","kernel32.dll!GetCommandLineW","kernel32.dll!GetConsoleMode","kernel32.dll!GetConsoleOutputCP","kernel32.dll!GetCurrentDirectoryW","kernel32.dll!GetCurrentProcess","kernel32.dll!GetCurrentThreadId","kernel32.dll!GetDriveTypeW","kernel32.dll!GetEnvironmentStringsW","kernel32.dll!GetEnvironmentVariableA","kernel32.dll!GetEnvironmentVariableW","kernel32.dll!GetExitCodeProcess","kernel32.dll!GetFileAttributesExW","kernel32.dll!GetFileAttributesW","kernel32.dll!GetFileInformationByHandle","kernel32.dll!GetFileInformationByHandleEx","kernel32.dll!GetFileSizeEx","kernel32.dll!GetFileType","kernel32.dll!GetFinalPathNameByHandleW","kernel32.dll!GetFullPathNameW","kernel32.dll!GetLastError","kernel32.dll!GetModuleHandleW","kernel32.dll!GetProcAddress","kernel32.dll!GetProcessHeap","kernel32.dll!GetQueuedCompletionStatusEx","kernel32.dll!GetStdHandle","kernel32.dll!GetSystemTimeAsFileTime","kernel32.dll!GetSystemTimePreciseAsFileTime","kernel32.dll!GetThreadId","kernel32.dll!GetTickCount64","kernel32.dll!GetVolumeInformationByHandleW","kernel32.dll!GlobalMemoryStatusEx","kernel32.dll!HeapAlloc","kernel32.dll!HeapFree","kernel32.dll!HeapReAlloc","kernel32.dll!InitializeCriticalSection","kernel32.dll!InitializeProcThreadAttributeList","kernel32.dll!IsProcessorFeaturePresent","kernel32.dll!LeaveCriticalSection","kernel32.dll!LoadLibraryA","kernel32.dll!LoadLibraryExW","kernel32.dll!MapViewOfFile","kernel32.dll!Module32FirstW","kernel32.dll!Module32NextW","kernel32.dll!MoveFileExW","kernel32.dll!MultiByteToWideChar","kernel32.dll!PeekNamedPipe","kernel32.dll!PostQueuedCompletionStatus","kernel32.dll!QueryPerformanceCounter","kernel32.dll!QueryPerformanceFrequency","kernel32.dll!ReadFile","kernel32.dll!ReleaseMutex","kernel32.dll!ReleaseSRWLockExclusive","kernel32.dll!ReleaseSemaphore","kernel32.dll!RemoveDirectoryW","kernel32.dll!SetCurrentDirectoryW","kernel32.dll!SetEvent","kernel32.dll!SetFileCompletionNotificationModes","kernel32.dll!SetFileInformationByHandle","kernel32.dll!SetFilePointerEx","kernel32.dll!SetFileTime","kernel32.dll!SetHandleInformation","kernel32.dll!SetLastError","kernel32.dll!SetUnhandledExceptionFilter","kernel32.dll!Sleep","kernel32.dll!SleepConditionVariableSRW","kernel32.dll!TerminateProcess","kernel32.dll!TlsAlloc","kernel32.dll!TlsGetValue","kernel32.dll!TlsSetValue","kernel32.dll!UnmapViewOfFile","kernel32.dll!UpdateProcThreadAttribute","kernel32.dll!VirtualAlloc","kernel32.dll!VirtualFree","kernel32.dll!VirtualProtect","kernel32.dll!VirtualQuery","kernel32.dll!WaitForSingleObject","kernel32.dll!WakeAllConditionVariable","kernel32.dll!WideCharToMultiByte","kernel32.dll!WriteConsoleW","kernel32.dll!WriteFile","ntdll.dll!NtCancelIoFileEx","ntdll.dll!NtCreateFile","ntdll.dll!NtDeviceIoControlFile","ntdll.dll!NtWriteFile","ntdll.dll!RtlCaptureContext","ntdll.dll!RtlLookupFunctionEntry","ntdll.dll!RtlNtStatusToDosError","ntdll.dll!RtlRestoreContext","ntdll.dll!RtlUnwindEx","ntdll.dll!RtlVirtualUnwind","ws2_32.dll!WSACleanup","ws2_32.dll!WSAGetLastError","ws2_32.dll!WSAIoctl","ws2_32.dll!WSAPoll","ws2_32.dll!WSASendMsg","ws2_32.dll!WSASocketW","ws2_32.dll!WSAStartup","ws2_32.dll!accept","ws2_32.dll!bind","ws2_32.dll!closesocket","ws2_32.dll!connect","ws2_32.dll!freeaddrinfo","ws2_32.dll!getaddrinfo","ws2_32.dll!getpeername","ws2_32.dll!getsockname","ws2_32.dll!getsockopt","ws2_32.dll!inet_ntop","ws2_32.dll!ioctlsocket","ws2_32.dll!listen","ws2_32.dll!recv","ws2_32.dll!recvfrom","ws2_32.dll!send","ws2_32.dll!sendto","ws2_32.dll!setsockopt","ws2_32.dll!shutdown","ws2_32.dll!socket"],"unassigned":["api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll","api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle","bcryptprimitives.dll!ProcessPrng","kernel32.dll!CreateFileMappingA","kernel32.dll!CreateFileW","kernel32.dll!CreateToolhelp32Snapshot","kernel32.dll!DeleteCriticalSection","kernel32.dll!DuplicateHandle","kernel32.dll!EnterCriticalSection","kernel32.dll!FormatMessageW","kernel32.dll!FreeEnvironmentStringsW","kernel32.dll!GetCommandLineW","kernel32.dll!GetConsoleMode","kernel32.dll!GetConsoleOutputCP","kernel32.dll!GetCurrentDirectoryW","kernel32.dll!GetCurrentProcess","kernel32.dll!GetEnvironmentStringsW","kernel32.dll!GetEnvironmentVariableA","kernel32.dll!GetEnvironmentVariableW","kernel32.dll!GetModuleHandleW","kernel32.dll!GetProcAddress","kernel32.dll!GetProcessHeap","kernel32.dll!GetStdHandle","kernel32.dll!GetSystemTimeAsFileTime","kernel32.dll!GetSystemTimePreciseAsFileTime","kernel32.dll!GetTickCount64","kernel32.dll!GlobalMemoryStatusEx","kernel32.dll!HeapAlloc","kernel32.dll!HeapFree","kernel32.dll!HeapReAlloc","kernel32.dll!InitializeCriticalSection","kernel32.dll!LeaveCriticalSection","kernel32.dll!LoadLibraryA","kernel32.dll!LoadLibraryExW","kernel32.dll!MapViewOfFile","kernel32.dll!Module32FirstW","kernel32.dll!Module32NextW","kernel32.dll!MultiByteToWideChar","kernel32.dll!QueryPerformanceCounter","kernel32.dll!QueryPerformanceFrequency","kernel32.dll!SetCurrentDirectoryW","kernel32.dll!SetUnhandledExceptionFilter","kernel32.dll!UnmapViewOfFile","kernel32.dll!VirtualAlloc","kernel32.dll!VirtualFree","kernel32.dll!VirtualProtect","kernel32.dll!VirtualQuery","kernel32.dll!WideCharToMultiByte","kernel32.dll!WriteConsoleW"]}
R4_CASES=json.loads(r'''{"kernel32.dll!CreateFileMappingA":{"line":23122,"iat_rva":2973352,"symbol":"__imp_CreateFileMappingA","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":225,"sha256":"6d41b632b5204267669bbbf04abdfd9e41deffe16b252ba2df154afbda2d608b","import":"KERNEL32.dll!CreateFileMappingA"}},"kernel32.dll!CreateToolhelp32Snapshot":{"line":23131,"iat_rva":2973424,"symbol":"__imp_CreateToolhelp32Snapshot","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":281,"sha256":"ab61b3ea4c4a5feb029ce1c6eee2d27426f6360be508b6ed2789e6bafda65aa7","import":"KERNEL32.dll!CreateToolhelp32Snapshot"}},"kernel32.dll!DeleteCriticalSection":{"line":23132,"iat_rva":2973432,"symbol":"__imp_DeleteCriticalSection","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":302,"sha256":"4ffa05b1cf772c6b20d2c12ee5512c983a9059b66fce9321a46c210137a9d91f","import":"KERNEL32.dll!DeleteCriticalSection"}},"kernel32.dll!EnterCriticalSection":{"line":23136,"iat_rva":2973464,"symbol":"__imp_EnterCriticalSection","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":339,"sha256":"162badd2b8982f05c5129f5f37b485150ae5e38cd6a6f948def0fccf63c4bc99","import":"KERNEL32.dll!EnterCriticalSection"}},"kernel32.dll!FormatMessageW":{"line":23142,"iat_rva":2973512,"symbol":"__imp_FormatMessageW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":458,"sha256":"5688bec7d464d95ce15bb82daabfa35108d91ad5c92cda1ce779e6953adb8c4b","import":"KERNEL32.dll!FormatMessageW"}},"kernel32.dll!FreeEnvironmentStringsW":{"line":23143,"iat_rva":2973520,"symbol":"__imp_FreeEnvironmentStringsW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":461,"sha256":"407ce4b364f05cd8c6a0c2626caef193d1718ed7ba5afb694d42d7df30b856e4","import":"KERNEL32.dll!FreeEnvironmentStringsW"}},"kernel32.dll!GetCommandLineW":{"line":23145,"iat_rva":2973536,"symbol":"__imp_GetCommandLineW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":507,"sha256":"64928b08e64e71c67597cc34bdecd74bb726a4f201026cee66a704046f52e14e","import":"KERNEL32.dll!GetCommandLineW"}},"kernel32.dll!GetConsoleMode":{"line":23146,"iat_rva":2973544,"symbol":"__imp_GetConsoleMode","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":544,"sha256":"f4798902e7b06abe177aa163ab12f7787dfead2139124a631de1c2142a08e5cc","import":"KERNEL32.dll!GetConsoleMode"}},"kernel32.dll!GetConsoleOutputCP":{"line":23147,"iat_rva":2973552,"symbol":"__imp_GetConsoleOutputCP","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":548,"sha256":"c05d3615711131277f294d8a8a888fdd6202057e19f67ec2c6fa01b5133e8a48","import":"KERNEL32.dll!GetConsoleOutputCP"}},"kernel32.dll!GetCurrentDirectoryW":{"line":23148,"iat_rva":2973560,"symbol":"__imp_GetCurrentDirectoryW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":565,"sha256":"34766d5ea46774185855341f9e05fe183a18843769d28f623c406cee974c2e3f","import":"KERNEL32.dll!GetCurrentDirectoryW"}},"kernel32.dll!GetEnvironmentStringsW":{"line":23152,"iat_rva":2973592,"symbol":"__imp_GetEnvironmentStringsW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":606,"sha256":"39c940fa46a0377d487b484311d67b3605a24a9483cd491633ddf2f5870a5cef","import":"KERNEL32.dll!GetEnvironmentStringsW"}},"kernel32.dll!GetEnvironmentVariableA":{"line":23153,"iat_rva":2973600,"symbol":"__imp_GetEnvironmentVariableA","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":607,"sha256":"71376f0a88c0a1d938f87a4350885fdc96092a5eae84aa0c4c6bcf4f2985d407","import":"KERNEL32.dll!GetEnvironmentVariableA"}},"kernel32.dll!GetEnvironmentVariableW":{"line":23154,"iat_rva":2973608,"symbol":"__imp_GetEnvironmentVariableW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":608,"sha256":"5522dca789f6600a3a4238694da536604941ce3d36854393a167f3d09e16d314","import":"KERNEL32.dll!GetEnvironmentVariableW"}},"kernel32.dll!GetModuleHandleW":{"line":23165,"iat_rva":2973696,"symbol":"__imp_GetModuleHandleW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":676,"sha256":"09b82b8cc04afc424f76c77bc9283a18e786ab963fe4d03d83b6dfc18c1dc6a1","import":"KERNEL32.dll!GetModuleHandleW"}},"kernel32.dll!GetProcAddress":{"line":23166,"iat_rva":2973704,"symbol":"__imp_GetProcAddress","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":732,"sha256":"348dc640143aed5656a40296fd64638f6311a501c76c56a6baa6403a3a6a33df","import":"KERNEL32.dll!GetProcAddress"}},"kernel32.dll!GetProcessHeap":{"line":23167,"iat_rva":2973712,"symbol":"__imp_GetProcessHeap","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":739,"sha256":"a0df8c40ba4f62e09bcf4ca822cd2330c127fa2a19fa7fe364f1f320c71991c3","import":"KERNEL32.dll!GetProcessHeap"}},"kernel32.dll!GetStdHandle":{"line":23169,"iat_rva":2973728,"symbol":"__imp_GetStdHandle","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":770,"sha256":"0d0997228fa14e7c30edd80112781613d46af8b98fb649c2b82f74e9defdecc2","import":"KERNEL32.dll!GetStdHandle"}},"kernel32.dll!GetSystemTimeAsFileTime":{"line":23170,"iat_rva":2973736,"symbol":"__imp_GetSystemTimeAsFileTime","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":793,"sha256":"6843698f6970017c89cb32383caefcc39893df8ebf584619b0cfc97d1472392b","import":"KERNEL32.dll!GetSystemTimeAsFileTime"}},"kernel32.dll!GetSystemTimePreciseAsFileTime":{"line":23171,"iat_rva":2973744,"symbol":"__imp_GetSystemTimePreciseAsFileTime","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":794,"sha256":"c3e2954138e202654d4c1742ea813c945ffd820e1fb0e42eab63b8b6089df232","import":"KERNEL32.dll!GetSystemTimePreciseAsFileTime"}},"kernel32.dll!GetTickCount64":{"line":23173,"iat_rva":2973760,"symbol":"__imp_GetTickCount64","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":828,"sha256":"de14867b1ba10c6d141b6349d59ab5103088e8b72ae3c4ad2280cfb9dfac3a73","import":"KERNEL32.dll!GetTickCount64"}},"kernel32.dll!GlobalMemoryStatusEx":{"line":23175,"iat_rva":2973776,"symbol":"__imp_GlobalMemoryStatusEx","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":879,"sha256":"ea751aebdbad72e5e58174149a7f2bae900e3a3c74a5aca2ce1102f3b740d240","import":"KERNEL32.dll!GlobalMemoryStatusEx"}},"kernel32.dll!HeapAlloc":{"line":23176,"iat_rva":2973784,"symbol":"__imp_HeapAlloc","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":890,"sha256":"a41e61f7ddb2ca51ecb7545d3b32772f7818ccb5f3a0057a3f206b9a07b94cce","import":"KERNEL32.dll!HeapAlloc"}},"kernel32.dll!HeapFree":{"line":23177,"iat_rva":2973792,"symbol":"__imp_HeapFree","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":896,"sha256":"3e643b32edcdc4566f8a053aa44e2032911ef76f919ed824eeaab930b81abb53","import":"KERNEL32.dll!HeapFree"}},"kernel32.dll!HeapReAlloc":{"line":23178,"iat_rva":2973800,"symbol":"__imp_HeapReAlloc","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":900,"sha256":"d3e1322a0306ae99220c9aa2cfc397562791f0a6e4ea83bbd2ade9b0df195e6f","import":"KERNEL32.dll!HeapReAlloc"}},"kernel32.dll!InitializeCriticalSection":{"line":23179,"iat_rva":2973808,"symbol":"__imp_InitializeCriticalSection","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":919,"sha256":"fc4d56b0cba8bd604fda0628e5c3b2b4623b7e589c74037ec066c66e1d01cd0a","import":"KERNEL32.dll!InitializeCriticalSection"}},"kernel32.dll!LeaveCriticalSection":{"line":23182,"iat_rva":2973832,"symbol":"__imp_LeaveCriticalSection","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1013,"sha256":"2f48622870bce70be2c7b147450cc337b2ea70594337f2271194329c9472f11a","import":"KERNEL32.dll!LeaveCriticalSection"}},"kernel32.dll!LoadLibraryA":{"line":23183,"iat_rva":2973840,"symbol":"__imp_LoadLibraryA","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1017,"sha256":"c03f6522fafbd74a4a07d18cbe39679737f37db2a38b5461c3c11785659cdfc2","import":"KERNEL32.dll!LoadLibraryA"}},"kernel32.dll!LoadLibraryExW":{"line":23184,"iat_rva":2973848,"symbol":"__imp_LoadLibraryExW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1019,"sha256":"f8805918a49be1b4a09c9f1bdc44e37506fe1eef3ccd26c519790d66fccbdb3c","import":"KERNEL32.dll!LoadLibraryExW"}},"kernel32.dll!MapViewOfFile":{"line":23185,"iat_rva":2973856,"symbol":"__imp_MapViewOfFile","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1048,"sha256":"c992ae4a7188f2b820ad666db82f1cbd0efa156c2e6e27f077a56dc2ff7cf857","import":"KERNEL32.dll!MapViewOfFile"}},"kernel32.dll!Module32FirstW":{"line":23186,"iat_rva":2973864,"symbol":"__imp_Module32FirstW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1053,"sha256":"2a2da9a567fea665af64c78838584c07defb7b4732751bb3aba15539b2b61915","import":"KERNEL32.dll!Module32FirstW"}},"kernel32.dll!Module32NextW":{"line":23187,"iat_rva":2973872,"symbol":"__imp_Module32NextW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1055,"sha256":"604d48095c99b9b189d81cf865d994e6bbc327c962cd7a4f8629d2c7058cc591","import":"KERNEL32.dll!Module32NextW"}},"kernel32.dll!MultiByteToWideChar":{"line":23189,"iat_rva":2973888,"symbol":"__imp_MultiByteToWideChar","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1065,"sha256":"7a98623391ec549212fc1f95e1a58dad57d8acf9276687909353ff778297c79a","import":"KERNEL32.dll!MultiByteToWideChar"}},"kernel32.dll!QueryPerformanceCounter":{"line":23192,"iat_rva":2973912,"symbol":"__imp_QueryPerformanceCounter","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1162,"sha256":"62298a870a2c11fd665663feba61af539162cfacfdb05005860c811fe6237b9c","import":"KERNEL32.dll!QueryPerformanceCounter"}},"kernel32.dll!QueryPerformanceFrequency":{"line":23193,"iat_rva":2973920,"symbol":"__imp_QueryPerformanceFrequency","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1163,"sha256":"fe8a4b9fb9eb1053d56cff5f3c2ecb73a30b5c77b5b9666d306ec3f4fc9d2a61","import":"KERNEL32.dll!QueryPerformanceFrequency"}},"kernel32.dll!SetCurrentDirectoryW":{"line":23199,"iat_rva":2973968,"symbol":"__imp_SetCurrentDirectoryW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1330,"sha256":"0dc7a126ebe3ad7a8cb444de8cae490794401a0e011fc2f60bd9f1bca65e7a06","import":"KERNEL32.dll!SetCurrentDirectoryW"}},"kernel32.dll!SetUnhandledExceptionFilter":{"line":23207,"iat_rva":2974032,"symbol":"__imp_SetUnhandledExceptionFilter","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1434,"sha256":"9ffec2c2105d3d036880548c6e88c14aaab2a34000b2a4ba36b5eccaadf66a40","import":"KERNEL32.dll!SetUnhandledExceptionFilter"}},"kernel32.dll!UnmapViewOfFile":{"line":23214,"iat_rva":2974088,"symbol":"__imp_UnmapViewOfFile","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1503,"sha256":"c1c21cd5aa7dfadd448648feefc24c6bbbfff494582769a9ecfc03530b818c72","import":"KERNEL32.dll!UnmapViewOfFile"}},"kernel32.dll!VirtualAlloc":{"line":23216,"iat_rva":2974104,"symbol":"__imp_VirtualAlloc","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1527,"sha256":"e61fc3613ddfb897fee26915587f0c8897efcfded5b56017ad3ff7ba0ee3e6cf","import":"KERNEL32.dll!VirtualAlloc"}},"kernel32.dll!VirtualFree":{"line":23217,"iat_rva":2974112,"symbol":"__imp_VirtualFree","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1530,"sha256":"66d7ff1ab5040686c80e24ee8061ae14bdd5ca4b510289f996bb5fafc3099f0c","import":"KERNEL32.dll!VirtualFree"}},"kernel32.dll!VirtualProtect":{"line":23218,"iat_rva":2974120,"symbol":"__imp_VirtualProtect","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1533,"sha256":"ff5c3416a4ef0ffb7b8d198d97804c4f5585879bfda097e4b85fa9cbbb26ade1","import":"KERNEL32.dll!VirtualProtect"}},"kernel32.dll!VirtualQuery":{"line":23219,"iat_rva":2974128,"symbol":"__imp_VirtualQuery","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1535,"sha256":"dbc97eefe1266250b5eefa8f598cdbaa3ca2bb6dfa9f88fb752ab01e68659948","import":"KERNEL32.dll!VirtualQuery"}},"kernel32.dll!WideCharToMultiByte":{"line":23222,"iat_rva":2974152,"symbol":"__imp_WideCharToMultiByte","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1588,"sha256":"c450ab67a7249d3908b59c854a3deaa603011a31e9ef030864a371ac6a62d3be","import":"KERNEL32.dll!WideCharToMultiByte"}},"kernel32.dll!WriteConsoleW":{"line":23223,"iat_rva":2974160,"symbol":"__imp_WriteConsoleW","member":"KERNEL32.dll","archive":"libkernel32.a","match":{"archive":"libkernel32.a","name":"KERNEL32.dll","index":1607,"sha256":"6faa5e2f8a90cd36c6f4a47651d1b0572b17309abcec11b5d352b329a820962e","import":"KERNEL32.dll!WriteConsoleW"}}}''')
R4_DUPLICATES=json.loads(r'''{"api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress":{"line":23305,"iat_rva":2974904,"symbol":"__imp_WaitOnAddress","archive":"libwang_secure_stock_runtime.a","member":"api-ms-win-core-synch-l1-2-0.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":67,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress","payload_bytes":47,"signature":[0,65535],"symbol":"WaitOnAddress","timestamp":0,"type":0,"version":0},"index":1981,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"3aeb9fb0b121e7222e5f4e34c77e502ed7474705cc64b0aa4461dbfd19664597"},{"archive":"libwang_secure_stock_runtime.a","bytes":67,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WaitOnAddress","payload_bytes":47,"signature":[0,65535],"symbol":"WaitOnAddress","timestamp":0,"type":0,"version":0},"index":2118,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"3aeb9fb0b121e7222e5f4e34c77e502ed7474705cc64b0aa4461dbfd19664597"}]},"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll":{"line":23306,"iat_rva":2974912,"symbol":"__imp_WakeByAddressAll","archive":"libwang_secure_stock_runtime.a","member":"api-ms-win-core-synch-l1-2-0.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":70,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll","payload_bytes":50,"signature":[0,65535],"symbol":"WakeByAddressAll","timestamp":0,"type":0,"version":0},"index":1982,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"9d6b0f148648c17ea639b8a5a2c226bfb66c35cd475e6e2b9ed2ec5870360997"},{"archive":"libwang_secure_stock_runtime.a","bytes":70,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressAll","payload_bytes":50,"signature":[0,65535],"symbol":"WakeByAddressAll","timestamp":0,"type":0,"version":0},"index":2120,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"9d6b0f148648c17ea639b8a5a2c226bfb66c35cd475e6e2b9ed2ec5870360997"}]},"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle":{"line":23307,"iat_rva":2974920,"symbol":"__imp_WakeByAddressSingle","archive":"libwang_secure_stock_runtime.a","member":"api-ms-win-core-synch-l1-2-0.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":73,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle","payload_bytes":53,"signature":[0,65535],"symbol":"WakeByAddressSingle","timestamp":0,"type":0,"version":0},"index":1983,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"e64ebe35594794abe51c5cce676e0a92459be7793bce368b9d49dca8a6282922"},{"archive":"libwang_secure_stock_runtime.a","bytes":73,"header":{"dll":"api-ms-win-core-synch-l1-2-0.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"api-ms-win-core-synch-l1-2-0.dll!WakeByAddressSingle","payload_bytes":53,"signature":[0,65535],"symbol":"WakeByAddressSingle","timestamp":0,"type":0,"version":0},"index":2119,"kind":"AA64-short-import","name":"api-ms-win-core-synch-l1-2-0.dll","sha256":"e64ebe35594794abe51c5cce676e0a92459be7793bce368b9d49dca8a6282922"}]},"bcryptprimitives.dll!ProcessPrng":{"line":23318,"iat_rva":2975024,"symbol":"__imp_ProcessPrng","archive":"libwang_secure_stock_runtime.a","member":"bcryptprimitives.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":53,"header":{"dll":"bcryptprimitives.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"bcryptprimitives.dll!ProcessPrng","payload_bytes":33,"signature":[0,65535],"symbol":"ProcessPrng","timestamp":0,"type":0,"version":0},"index":103,"kind":"AA64-short-import","name":"bcryptprimitives.dll","sha256":"0e0489d5667e19841a087833de660646ead2504461659f5213be98760d574d47"},{"archive":"libwang_secure_stock_runtime.a","bytes":53,"header":{"dll":"bcryptprimitives.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"bcryptprimitives.dll!ProcessPrng","payload_bytes":33,"signature":[0,65535],"symbol":"ProcessPrng","timestamp":0,"type":0,"version":0},"index":2114,"kind":"AA64-short-import","name":"bcryptprimitives.dll","sha256":"0e0489d5667e19841a087833de660646ead2504461659f5213be98760d574d47"}]},"kernel32.dll!CreateFileW":{"line":23123,"iat_rva":2973360,"symbol":"__imp_CreateFileW","archive":"libwang_secure_stock_runtime.a","member":"kernel32.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":45,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!CreateFileW","payload_bytes":25,"signature":[0,65535],"symbol":"CreateFileW","timestamp":0,"type":0,"version":0},"index":263,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"7962d6239ef1887acfa2af17ef4b48a9bba31a03d8008a0fa07592f91ffa4d22"},{"archive":"libwang_secure_stock_runtime.a","bytes":45,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!CreateFileW","payload_bytes":25,"signature":[0,65535],"symbol":"CreateFileW","timestamp":0,"type":0,"version":0},"index":801,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"7962d6239ef1887acfa2af17ef4b48a9bba31a03d8008a0fa07592f91ffa4d22"}]},"kernel32.dll!DuplicateHandle":{"line":23135,"iat_rva":2973456,"symbol":"__imp_DuplicateHandle","archive":"libwang_secure_stock_runtime.a","member":"kernel32.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":49,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!DuplicateHandle","payload_bytes":29,"signature":[0,65535],"symbol":"DuplicateHandle","timestamp":0,"type":0,"version":0},"index":265,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"fb4d8290a0d1a5d408264ab10e6d4df8229cc20f907e18a36f61b7d0deeba9c2"},{"archive":"libwang_secure_stock_runtime.a","bytes":49,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!DuplicateHandle","payload_bytes":29,"signature":[0,65535],"symbol":"DuplicateHandle","timestamp":0,"type":0,"version":0},"index":758,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"fb4d8290a0d1a5d408264ab10e6d4df8229cc20f907e18a36f61b7d0deeba9c2"}]},"kernel32.dll!GetCurrentProcess":{"line":23149,"iat_rva":2973568,"symbol":"__imp_GetCurrentProcess","archive":"libwang_secure_stock_runtime.a","member":"kernel32.dll","candidates":[{"archive":"libwang_secure_stock_runtime.a","bytes":51,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!GetCurrentProcess","payload_bytes":31,"signature":[0,65535],"symbol":"GetCurrentProcess","timestamp":0,"type":0,"version":0},"index":266,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"5450445302b35e8881b45abf7eb826ae0cb1328d1adeaeee1fc6d576cc31db8a"},{"archive":"libwang_secure_stock_runtime.a","bytes":51,"header":{"dll":"kernel32.dll","export_as":null,"hint_or_ordinal":0,"machine":43620,"name_type":1,"named_import":"kernel32.dll!GetCurrentProcess","payload_bytes":31,"signature":[0,65535],"symbol":"GetCurrentProcess","timestamp":0,"type":0,"version":0},"index":1099,"kind":"AA64-short-import","name":"kernel32.dll","sha256":"5450445302b35e8881b45abf7eb826ae0cb1328d1adeaeee1fc6d576cc31db8a"}]}}''')
EH_RVA=3252252
EH_TARGET=1804096
EH_MEMBER="4f701d2e06800872-chacha20_poly1305_armv8-win64.o"
EH_LABEL="Lpoly_hash_ad_internal"

UNWIND_PACKAGE={"name":"mingw-w64-clang-aarch64-libunwind","version":"23.1.8-1","filename":"mingw-w64-clang-aarch64-libunwind-23.1.8-1-any.pkg.tar.zst","raw":{"bytes":78906,"sha256":"7ba9990ba962d3541c612bb9bbadabe6a50b6cdb127a3b6a25d632ec62e3d806"},"sig":{"bytes":566,"sha256":"cd488d81e13841aab3e972e1430cf0b92decde8e9dde7470bb02bf6540565300"},"signer":"5F944B027F7FE2091985AA2EFA11531AA0AA7F57","recipe":{"commit":"03af4d729acb4e230be82888b4b7aa0047d596a1","path":"mingw-w64-libc++/PKGBUILD","git":"178aa4b504248a3b5d933c957e06ad44f33158fd","sha256":"1fa4505f9121a2b3df8d6ceff185e044d79e3a3e9774f04142d325a547940bfb"},"build":"49877381947/job/153703519535","raw_license":"spdx:Apache-2.0 WITH LLVM-exception","source_commit":"8bd1f7f0e77138b8a5a310dd1d74e74510aa32a3","source_tar_sha256":"3c29e3e3f31b01df916fabbbf3590bb1901e6e88f96daa1891f9722a33916433","notice":{"bytes":16706,"sha256":"b5efebcaca80879234098e52d1725e6d9eb8fb96a19fce625d39184b705f7b6d","git":"1e3120621caeb62648745a42f7a9a25d1e2731ab"}}
UNWIND_REL="clangarm64/lib/libunwind.a"
UNWIND_NOTICE="clangarm64/share/licenses/libunwind/LICENSE"
UNWIND_SYMBOLS=("_Unwind_Resume","_Unwind_GetTextRelBase","_Unwind_GetDataRelBase","_Unwind_GetLanguageSpecificData","_Unwind_GetIPInfo","_Unwind_GetRegionStart","_Unwind_SetGR","_Unwind_SetIP","_GCC_specific_handler")
CRT_EXTRA={
"clangarm64/lib/libuserenv.a":("GetUserProfileDirectoryW","USERENV.dll"),
"clangarm64/lib/libntdll.a":("NtCreateNamedPipeFile","ntdll.dll"),
"clangarm64/lib/libbcrypt.a":("BCryptGenRandom","bcrypt.dll"),
"clangarm64/lib/libadvapi32.a":("SystemFunction036","ADVAPI32.dll"),
}
def extract_native_package(p,c,archive,dest,selected,env):
    # Fresh exact selected files; hash every regular tar member, never extract
    # any path outside the explicit selected leaf set.
    need(dest.is_dir() and not dest.is_symlink() and dest.resolve(strict=True)==dest,"owned supplemental native destination")
    z=subprocess.Popen(["/usr/bin/zstd","-q","-dc",str(archive)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,start_new_session=True)
    seen,tree,nbytes,saved=set(),[],0,{}
    try:
        stream=p.Bound(z.stdout,p.MAX_MSY_STREAM)
        with tarfile.open(fileobj=stream,mode="r|") as f:
            for m in f:
                name=p.clean_name(m.name)
                need(name not in seen and len(seen)<5000,"supplemental package duplicate/count")
                seen.add(name)
                if m.isdir():
                    tree.append([name,"dir"]);continue
                need(m.isfile(),"supplemental package nonregular member")
                nbytes+=m.size;need(nbytes<=p.MAX_MSY_BYTES,"supplemental package expanded cap")
                wanted=name in selected
                item=p.consume(f,m,dest/name if wanted else None,32_000_000)
                tree.append([name,"file",item["bytes"],item["sha256"]])
                if wanted:saved[name]=item
        p.trailing(stream);z.stdout.close()
        z.stderr.read(4096);need(z.wait(timeout=15)==0,"supplemental package decompression failed")
    finally:
        if z.poll() is None:os.killpg(z.pid,signal.SIGKILL);z.wait(timeout=5)
        z.stdout.close();z.stderr.close()
    need(set(saved)==set(selected) and all(ident(read(dest/n,32_000_000))==v for n,v in saved.items()),"supplemental selected file identity")
    return {"sorted_all_entry_map_sha256":sha(json.dumps(sorted(tree),separators=(",",":"),ensure_ascii=True).encode()),"member_count":len(seen),"regular_expanded_bytes":nbytes,"selected":saved}

def exact_native_definitions(p,c,archive,expected):
    data=read(archive,32_000_000);rows=p.members(c,data)
    need(rows and all(x["kind"] in ("AA64-coff","AA64-short-import") for x in rows),"supplemental native AA64 member inventory")
    proof=[]
    for sym,dll in expected:
        hit=[x for x in rows if sym in x["external_symbols"]]
        need(len(hit)==1,"supplemental required AA64 symbol uniqueness "+sym)
        row=hit[0];body=data[row["offset"]:row["offset"]+row["bytes"]]
        need(len(body)==row["bytes"] and sha(body)==row["sha256"],"supplemental signed native member identity")
        result={k:row[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256","kind")}
        if dll is None:
            need(row["kind"]=="AA64-coff" and row["import"] is None,"supplemental native required strong definition")
        else:
            need(row["kind"]=="AA64-short-import","supplemental required named import member")
            h=p.signed_short_import_header(body)
            need(h["type"]==0 and h["name_type"]==1 and h["symbol"]==sym and h["dll"].lower()==dll.lower() and h["named_import"]==h["dll"]+"!"+sym,"supplemental exact named native import")
            result["short_import_header"]=h
        proof.append({"required_symbol":sym,"expected_dll":dll,"member":result})
    return {"archive":ident(data),"member_count":len(rows),"required":proof}
def prepare_unwind(repo,root,evidence):
    p=module(repo,"scripts/maintainer-arm64-signed-provider.py");c=module(repo,"scripts/maintainer-arm64-msys2-input-custody.py")
    work=root/"secure-unwind-input";p.fresh(work);env=p.child_env(work)
    budget=[0];key=work/"msys2.gpg"
    k=c.fetch(c.KEY_URL,key,65536,budget);kb=read(key,65536)
    need(k=={"bytes":c.KEY_BYTES,"sha256":c.KEY_SHA} and git(kb)==c.KEY_GIT,"exact reviewed supplemental keyring")
    gpg,keys=c.gpg_authority(work,key)
    fn=UNWIND_PACKAGE["filename"];a=work/fn;sig=work/(fn+".sig")
    need(c.fetch(c.SERVER+fn,a,UNWIND_PACKAGE["raw"]["bytes"],budget)==UNWIND_PACKAGE["raw"],"exact official libunwind package raw")
    need(c.fetch(c.SERVER+sig.name,sig,UNWIND_PACKAGE["sig"]["bytes"],budget)==UNWIND_PACKAGE["sig"],"exact official libunwind signature raw")
    signature=c.verify_package(gpg,a,sig)
    need(signature["signing_fingerprint"]==signature["primary_fingerprint"]==UNWIND_PACKAGE["signer"],"exact independently certified libunwind signer")
    emit(evidence,"SecureLinkUnwindAuth.json",{"package":UNWIND_PACKAGE,"keyring":k,"certifications":keys,"signature":signature,"downloaded_bytes":budget[0],"scope":"signed official raw package authority, no selected native admission yet"})
    dest=work/"selected";dest.mkdir(mode=0o700)
    inventory=extract_native_package(p,c,a,dest,(".PKGINFO",".BUILDINFO",UNWIND_REL,UNWIND_NOTICE),env)
    desc=c.prepare_metadata(read(dest/".PKGINFO",c.MAX_METADATA));buildraw=read(dest/".BUILDINFO",c.MAX_METADATA);build=c.prepare_metadata(buildraw)
    installed=[l[12:] for l in buildraw.decode("utf-8","strict").splitlines() if l.startswith("installed = ")]
    relevant=[l for l in installed if re.fullmatch(r"mingw-w64-clang-aarch64-(?:clang|clang-libs|lld|llvm|llvm-libs|llvm-tools|compiler-rt|crt|headers|gcc-compat|libwinpthread)-[A-Za-z0-9._+~-]+",l)]
    need(len(relevant)<=64 and len(set(relevant))==len(relevant),"bounded signed libunwind build dependencies")
    build["observed_relevant_installed_rows"]=relevant
    nb=read(dest/UNWIND_NOTICE,65536)
    emit(evidence,"SecureLinkUnwindInventory.json",{"inventory":inventory,"descriptor":desc,"buildinfo":build,"notice_git":git(nb),"scope":"exact signed raw package metadata and selected archive/notice identities"})
    need(desc.get("pkgname")==[UNWIND_PACKAGE["name"]] and desc.get("pkgver")==[UNWIND_PACKAGE["version"]] and desc.get("arch")==["any"] and desc.get("license")==[UNWIND_PACKAGE["raw_license"]] and build.get("pkgbuild_sha256sum")==[UNWIND_PACKAGE["recipe"]["sha256"]],"exact signed libunwind recipe/descriptor/license")
    need(ident(nb)=={k:UNWIND_PACKAGE["notice"][k] for k in ("bytes","sha256")} and git(nb)==UNWIND_PACKAGE["notice"]["git"],"exact LLVM libunwind license source bytes")
    unwind=dest/UNWIND_REL
    proof=exact_native_definitions(p,c,unwind,[(x,None) for x in UNWIND_SYMBOLS])
    need(proof["archive"]==inventory["selected"][UNWIND_REL],"exact signed libunwind static archive")
    emit(evidence,"SecureLinkUnwindDefinitions.json",proof)
    return unwind,proof["archive"]

def prepare_extra_crt(repo,root,evidence,ctx):
    p=module(repo,"scripts/maintainer-arm64-signed-provider.py");c=module(repo,"scripts/maintainer-arm64-msys2-input-custody.py")
    role,name,ver,h,bound,*_=c.PKGS[0];need(role=="crt","exact signed CRT package role")
    f=root/"scratch"/(name+"-"+ver+"-any.pkg.tar.zst")
    need(ident(read(f,bound))["sha256"]==h,"exact authenticated existing signed CRT raw package")
    observed=json.loads(read(evidence/"crt-observed.json",512<<10))
    auth=json.loads(read(evidence/"crt-auth.json",64<<10))
    need(auth["package_raw"]["sha256"]==observed["package_raw"]["sha256"]==h and auth["valid_signature"]==observed["valid_signature"],"exact signed CRT custody receipt")
    inv=extract_native_package(p,c,f,ctx["packages_root"],CRT_EXTRA,p.child_env(root/"scratch"))
    for k in ("sorted_all_entry_map_sha256","member_count","regular_expanded_bytes"):need(inv[k]==observed[k],"exact authenticated CRT full tree")
    proofs={};out=[]
    for rel,pair in CRT_EXTRA.items():
        path=ctx["packages_root"]/rel
        proof=exact_native_definitions(p,c,path,[pair])
        need(proof["archive"]==inv["selected"][rel],"exact selected signed CRT archive")
        old=observed["candidate_entries_not_linked"].get(rel)
        if old is not None:need(proof["archive"]=={k:old[k] for k in ("bytes","sha256")},"exact prior selected CRT archive raw identity")
        proofs[rel]=proof;out.append((path,proof["archive"]))
    emit(evidence,"SecureLinkExtraCrt.json",{"package_raw":auth["package_raw"],"signature":auth["valid_signature"],"inventory":inv,"definitions":proofs,"scope":"only four exact named imports from existing signed CRT package; no broader PE import authority"})
    return out

def parse_lld_contributions(raw):
    lines=raw.decode("utf-8","strict").splitlines()
    need(lines and lines[0]=="Address  Size     Align Out     In      Symbol","exact LLD contribution map header")
    out=[];section=None
    for i,line in enumerate(lines[1:],2):
        m=re.fullmatch(r"([0-9a-f]{8,16}) ([0-9a-f]{8,16}) ([ ]*[0-9]+) (.*)",line)
        need(m is not None,"exact LLD contribution map row")
        r,n,align=int(m[1],16),int(m[2],16),int(m[3]);v=m[4]
        if not v.startswith(" "):section=v;continue
        if v.startswith("                "):continue
        need(v.startswith("        ") and section is not None,"LLD contribution hierarchy")
        q=re.fullmatch(r"(.+):\(([^()]*)\)",v[8:])
        need(q is not None and len(out)<MAX_ROWS,"bounded LLD contribution roster")
        out.append({"line":i,"out":section,"rva":r,"bytes":n,"align":align,"file":q[1],"section":q[2]})
    return out

def eh_frame_records(data):
    records=[];cie={};at=0
    def leb(q,end,signed=False):
        v=0;shift=0
        while q<end and shift<64:
            a=data[q];q+=1;v|=(a&127)<<shift;shift+=7
            if not a&128:return (v-(1<<shift) if signed and a&64 else v),q
        raise RuntimeError("bounded EH frame LEB")
    while at<len(data):
        need(at+4<=len(data),"EH record extent")
        n=struct.unpack_from("<I",data,at)[0]
        if n==0:
            need(not any(data[at:]),"EH termination padding");break
        need(n<0xffffffff and n>=4 and at+4+n<=len(data),"EH record bounds")
        end=at+4+n;idv=struct.unpack_from("<I",data,at+4)[0]
        row={"offset":at,"bytes":4+n,"sha256":sha(data[at:end])};q=at+8
        if idv==0:
            need(q<end and data[q]==1,"supported EH CIE version1");q+=1
            aend=data.find(b"\0",q,end);need(aend>=q,"bounded CIE augmentation")
            aug=data[q:aend].decode("ascii");q=aend+1
            code,q=leb(q,end);d,q=leb(q,end,True);need(q<end and code>0,"CIE alignment/return register")
            ret=data[q];q+=1;enc=0
            if aug=="zR":
                k,q=leb(q,end);need(k==1 and q+k<=end,"exact CIE zR augmentation extent");enc=data[q];q+=1
            elif aug!="":enc=None  # unrelated CIE retains bounded record, is never proof for the exceptional field
            row.update({"kind":"CIE","version":1,"augmentation":aug,"code_alignment":code,"data_alignment":d,"return_register":ret,"encoding":enc});cie[at]=row
        else:
            cp=at+4-idv;need(cp in cie,"exact preceding CIE")
            enc=cie[cp]["encoding"];row.update({"kind":"FDE","cie_offset":cp,"encoding":enc})
            if enc==0:
                need(q+16<=end,"FDE absolute8 extent");initial=q;value,span=struct.unpack_from("<QQ",data,q);q+=16
                if cie[cp]["augmentation"]=="zR":
                    k,q=leb(q,end);need(k==0,"exact FDE augmentation empty")
                row.update({"initial_offset":initial,"initial_va":value,"range":span})
        records.append(row);need(len(records)<=64,"EH record count");at=end
    return records

def coff_member_sections(body):
    need(body[:2]==b"\x64\xaa" and len(body)>=20,"exact AA64 ordinary COFF")
    n=struct.unpack_from("<H",body,2)[0];op=struct.unpack_from("<H",body,16)[0]
    symoff,count=struct.unpack_from("<II",body,8);need(0<n<=1024 and op==0 and 20+n*40<=len(body) and 0<count<100000 and 20<=symoff<=len(body)-count*18-4,"COFF section/string/symbol bounds")
    st=symoff+count*18;sz=struct.unpack_from("<I",body,st)[0];need(4<=sz<=len(body)-st,"COFF string extent")
    def string(k):
        need(4<=k<sz,"COFF string offset");end=body.find(b"\0",st+k,st+sz);need(end>=0,"COFF string termination");return body[st+k:end].decode("ascii")
    sections={}
    for i in range(n):
        r=20+40*i;nm=body[r:r+8].split(b"\0",1)[0]
        name=string(int(nm[1:])) if nm.startswith(b"/") else nm.decode("ascii")
        size,off,rel=struct.unpack_from("<III",body,r+16);nr=struct.unpack_from("<H",body,r+32)[0];flags=struct.unpack_from("<I",body,r+36)[0]
        need((size==0 or 0<off<=len(body)-size or off==0 and bool(flags&0x80) and nr==0) and (nr==0 or 0<rel<=len(body)-10*nr) and not flags&0x01000000,"COFF section/relocation bounds")
        sections[i+1]={"name":name,"bytes":size,"offset":off,"reloc_offset":rel,"reloc_count":nr,"flags":flags}
    symbols={};i=0
    while i<count:
        r=symoff+18*i;name=body[r:r+8]
        name=string(struct.unpack_from("<I",name,4)[0]) if name[:4]==b"\0"*4 else name.split(b"\0",1)[0].decode("ascii","strict")
        value,section,ty,storage,aux=struct.unpack_from("<IhHBB",body,r+8);need(i+aux<count,"COFF symbol aux extent")
        symbols[i]={"name":name,"value":value,"section":section,"type":ty,"storage":storage};i+=1+aux
    return sections,symbols

def prove_eh_and_unwind(p,c,pe,sec,archive,unwind,contrib,mp,evidence):
    b=pe.b;fix=[z for z in sec["fixups"] if z["rva"]%8]
    need(len(sec["fixups"])==9251 and len(fix)==1 and fix[0]["rva"]==EH_RVA and fix[0]["entry_rva"]==20064888 and fix[0]["word"]==40988 and fix[0]["target_value"]==pe.base+EH_TARGET,"exact R4 single unaligned DIR64")
    f=fix[0];need(f["location"]["section"]==".eh_fram" and f["location"]["flags"]==0x40000040 and f["location"]["raw"],"exact readonly EH extent")
    _,vs,va,ln,off,ch=pe.sec[".eh_fram"];need((va,vs,ch)==(3252224,224,0x40000040) and vs<=ln and off+vs<=len(b),"exact reviewed EH section extent")
    frame=b[off:off+vs];emit(evidence,"SecureLinkEhObserved.json",{"section":{"rva":va,"bytes":vs,"sha256":sha(frame),"hex":frame.hex()},"fixup":f,"scope":"bounded readonly actual EH metadata bytes, no PE/object export"})
    records=eh_frame_records(frame);hits=[x for x in records if x.get("initial_offset")==EH_RVA-va]
    need(len(hits)==1 and hits[0]["initial_va"]==pe.base+EH_TARGET and hits[0]["range"]>0,"exact FDE initial-location field ownership")
    targetmap=[line for line in mp.decode("utf-8","strict").splitlines() if re.fullmatch(r"\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+"+EH_LABEL+r"\s+00000001401b8740\s+libwang_secure_stock_runtime:"+re.escape(EH_MEMBER)+r"\s*",line)]
    need(len(targetmap)==1,"exact SECURE R4 target map owner")
    ab=read(archive,ARCHIVE["bytes"]);members=[x for x in p.members(c,ab) if x["name"]==EH_MEMBER and x["kind"]=="AA64-coff"];need(len(members)==1,"exact selected Ring EH member")
    m=members[0];body=ab[m["offset"]:m["offset"]+m["bytes"]];need(sha(body)==m["sha256"],"Ring selected member raw identity")
    sections,symbols=coff_member_sections(body)
    observed=[]
    for si0,z0 in sections.items():
        if z0["name"]!=".eh_frame":continue
        need(z0["bytes"]<=4096 and z0["reloc_count"]<=128,"bounded actual original EH metadata")
        rz=[]
        for i0 in range(z0["reloc_count"]):
            rr0=struct.unpack_from("<IIH",body,z0["reloc_offset"]+10*i0)
            rz.append({"offset":rr0[0],"symbol_index":rr0[1],"type":rr0[2],"symbol":symbols.get(rr0[1])})
        observed.append({"index":si0,"section":z0,"raw_sha256":sha(body[z0["offset"]:z0["offset"]+z0["bytes"]]),"raw_hex":body[z0["offset"]:z0["offset"]+z0["bytes"]].hex(),"relocations":rz})
    emit(evidence,"SecureLinkEhCoffObserved.json",{"member":{k:m[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256")},"sections":observed,"label":[v for v in symbols.values() if v["name"]==EH_LABEL],"scope":"actual signed original readonly EH section metadata and relocation records, not code bytes"})
    owned=[x for x in contrib if x["file"] in (EH_MEMBER,m["full_name"]) and x["section"]==".eh_frame" and x["rva"]<=EH_RVA and EH_RVA+8<=x["rva"]+x["bytes"]]
    need(len(owned)==1 and owned[0]["out"] in (".eh_fram",".eh_frame"),"exact signed member EH contribution")
    eh=owned[0];ss=[(i,z) for i,z in sections.items() if z["name"]==".eh_frame" and z["bytes"]==eh["bytes"]];need(len(ss)==1,"exact owned COFF EH section");si,z=ss[0]
    relative=EH_RVA-eh["rva"];need(relative+8<=z["bytes"],"exact COFF field extent")
    rels=[struct.unpack_from("<IIH",body,z["reloc_offset"]+10*i) for i in range(z["reloc_count"])]
    matching=[v for v in rels if v[0]==relative];need(len(matching)==1 and matching[0][2]==0x000e and matching[0][1] in symbols,"genuine original AA64 ADDR64 field relocation")
    rr=matching[0];sym=symbols[rr[1]];need(sym["section"] in sections,"EH relocation symbol section")
    targetsect=sections[sym["section"]];need(targetsect["flags"]&0xe0000000==0x60000000,"EH target signed executable COFF section")
    labels=[x for x in symbols.values() if x["name"]==EH_LABEL and x["section"]==sym["section"]]
    need(len(labels)==1,"exact signed local target symbol")
    text=[x for x in contrib if x["file"] in (EH_MEMBER,m["full_name"]) and x["section"]==targetsect["name"] and x["bytes"]==targetsect["bytes"] and x["rva"]+labels[0]["value"]==EH_TARGET]
    need(len(text)==1 and text[0]["out"]==".text" and EH_TARGET+hits[0]["range"]<=text[0]["rva"]+text[0]["bytes"],"exact linked Ring executable contribution and FDE span")
    add=struct.unpack_from("<Q",body,z["offset"]+relative)[0];need(text[0]["rva"]+sym["value"]+add==EH_TARGET,"exact COFF symbol/addend to linked target")
    prior=body[z["offset"]:z["offset"]+z["bytes"]];linked=b[pe.off(eh["rva"],eh["bytes"]):pe.off(eh["rva"],eh["bytes"])+eh["bytes"]]
    # Exact byte identity outside the authenticated original ADDR64 field
    # intervals. Other original relocations must be actual aligned DIR64
    # with exact selected Ring owner/target; never mutate/normalize PE bytes.
    cursor=0;all_fields=[]
    for off,sidx,typ in sorted(rels):
        need(typ==0x000e and cursor<=off and off+8<=len(prior) and sidx in symbols,"exact EH original relocation interval")
        need(prior[cursor:off]==linked[cursor:off],"signed EH unchanged nonrelocation bytes")
        actual=[x for x in sec["fixups"] if x["rva"]==eh["rva"]+off];need(len(actual)==1 and actual[0]["word"]>>12==10,"actual linked EH base relocation")
        sy=symbols[sidx];need(sy["section"] in sections,"EH signed target section")
        st=sections[sy["section"]];ad=struct.unpack_from("<Q",prior,off)[0]
        need(st["flags"]&0xe0000000==0x60000000,"EH signed target code section")
        linked_va=struct.unpack_from("<Q",linked,off)[0]
        cc=[q for q in contrib if q["file"] in (EH_MEMBER,m["full_name"]) and q["section"]==st["name"] and q["bytes"]==st["bytes"] and pe.base+q["rva"]+sy["value"]+ad==linked_va]
        need(len(cc)==1 and cc[0]["out"]==".text" and actual[0]["target_value"]==linked_va and (actual[0]["rva"]%8==0 or actual[0]["rva"]==EH_RVA),"actual signed EH target relocation")
        all_fields.append({"offset":off,"symbol_index":sidx,"type":typ,"symbol":sy,"addend":ad,"contribution":cc[0],"linked_va":linked_va});cursor=off+8
    need(prior[cursor:]==linked[cursor:],"signed EH final unchanged bytes")
    ehproof={"records":records,"record":hits[0],"section":ident(frame),"member":{k:m[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256")},"coff_section_index":si,"coff_section":z,"coff_relocation":{"offset":rr[0],"symbol_index":rr[1],"type":rr[2],"symbol":sym,"addend":add},"target_label":labels[0],"target_contribution":text[0],"eh_contribution":eh,"target_map":targetmap[0],"fixup":f,"all_fields":all_fields}
    emit(evidence,"SecureLinkEhProof.json",ehproof)
    ub=read(unwind,32_000_000);uroster=p.members(c,ub);up=[]
    for name in UNWIND_SYMBOLS:
        mm=[x for x in uroster if x["kind"]=="AA64-coff" and name in x["external_symbols"]];need(len(mm)==1,"exact signed unwind native definition")
        r=mm[0];u=ub[r["offset"]:r["offset"]+r["bytes"]];need(sha(u)==r["sha256"],"unwind member raw identity")
        sect,syms=coff_member_sections(u);hits=[x for x in syms.values() if x["name"]==name and x["storage"]==2 and x["section"] in sect];need(len(hits)==1,"signed unwind executable symbol")
        sym=hits[0];s=sect[sym["section"]];need(s["flags"]&0xe0000000==0x60000000 and sym["value"]<s["bytes"],"signed unwind executable section")
        matches=[]
        for l in mp.decode("utf-8","strict").splitlines():
            x=re.fullmatch(r"\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+"+re.escape(name)+r"\s+([0-9A-Fa-f]{16})\s+libunwind:"+re.escape(r["name"])+r"\s*",l)
            if x:matches.append((int(x[1],16)-pe.base,l))
        need(len(matches)==1,"actual unwind map symbol owner");rv,line=matches[0]
        cs=[x for x in contrib if x["file"] in (r["name"],r["full_name"]) and x["section"]==s["name"] and x["bytes"]==s["bytes"] and x["rva"]+sym["value"]==rv]
        need(len(cs)==1 and cs[0]["out"]==".text" and pe.sec[".text"][2]<=rv<pe.sec[".text"][2]+pe.sec[".text"][1],"actual unwind executable contribution")
        up.append({"symbol":name,"rva":rv,"member":{k:r[k] for k in ("name","full_name","raw_header_hex","index","offset","bytes","sha256")},"coff_symbol":sym,"coff_section":s,"contribution":cs[0],"map":line})
    emit(evidence,"SecureLinkUnwindExecutable.json",{"definitions":up,"scope":"actual signed unwind native code ownership, no PE execution"})
    return ehproof

def link_once(p,c,signed,renderer,source_bytes,names,past,archive,packages_root,resource,ziglaunch,rustlaunch,work,evidence,ordinal,provenance,extra_native):
    p.fresh(work);env=p.child_env(work);sr=work/"src";sr.mkdir(mode=0o700)
    for n,b in source_bytes.items():(sr/n).write_bytes(b)
    hdr=packages_root/"clangarm64/include";search=[str(sr),str(resource),str(hdr)]
    objects=[];deps={};commands={}
    for unit in UNITS:
        obj=work/(unit+".obj");dep=work/(unit+".d");log=work/(unit+".log")
        cap=p.MAX_SLOT_OBJ if unit=="win_arm64_secure_slots.S" else p.MAX_OBJ
        flags=p.compiler_include_flags(work,sr,resource,hdr)
        if unit.endswith(".S"):flags+=["-x","assembler-with-cpp"]
        else:
            flags+=p.C_FLAGS
            if unit=="runtime_types.c":flags+=["-include","stddef.h"]
        args=ziglaunch+flags+["-v","-MD","-MF",str(dep),"-c",str(sr/unit),"-o",str(obj)]
        try:trace=p.run(args,work,env,log,120)
        finally:
            emit(evidence,"SecureLinkCompilerUnit"+str(ordinal)+"-"+unit.replace(".","-")+".json",{"scope":"bounded actual compiler command and file identities only","unit":unit,"argv":args,"object":p.unit_observation(obj,cap),"depfile":p.unit_observation(dep,p.MAX_LOG),"log":p.unit_observation(log,p.MAX_LOG)})
        data=read(obj,cap);need(c.object_role(data)=="AA64-coff","actual secure native AA64 source object")
        if unit=="win_arm64_secure_slots.S":p.slot_object_contract(data)
        d=p.dependency_graph(dep,obj,work,sr,resource,hdr);need(any(v["class"]=="source" and v["path"]==unit for v in d["rows"]),"secure own source dependency")
        d["search"]=p.verify_search(trace,search,not unit.endswith(".S"));deps[unit]=d;commands[unit]=args;objects.append(obj)
    native=[packages_root/x for x in p.LINK if not x.startswith("OBJ:")]
    inputs=native[:2]+objects+[archive]+[x for x,_ in extra_native]+native[2:]
    def cap(x):return ARCHIVE["bytes"] if x==archive else p.MAX_SLOT_OBJ if x.name=="win_arm64_secure_slots.S.obj" else p.MAX_OBJ
    before={str(x):ident(read(x,cap(x))) for x in inputs}
    for x in native:
        q=x.relative_to(packages_root).as_posix();need({k:p.NATIVE_PIN[q][k] for k in ("bytes","sha256")}==before[str(x)],"exact signed native input")
    need(before[str(archive)]==ARCHIVE,"exact R16 materialized archive")
    need(len(extra_native)==5 and all(before[str(x)]==v for x,v in extra_native),"exact supplemental authenticated native closure")
    exe=work/"raw.exe";mp=work/"raw.map";log=work/"link.log";lm=work/"contribution.map"
    argv=rustlaunch+["-flavor","link",*p.LINK_FLAGS,*map(str,inputs),"/out:"+str(exe),"/map:"+str(mp),"/lldmap:"+str(lm),"/verbose"]
    try:trace=bounded_run(argv,work,env,log,180)
    except Exception:
        if log.is_file() and not log.is_symlink():
            b=read(log,MAX_LOG);lines=[z.decode("utf-8","replace")[:512] for z in b.splitlines() if z.startswith(b"rust-lld: error:")];count=len(lines);lines=lines[:64]
            emit(evidence,"SecureLinkFailure"+str(ordinal)+".json",{"scope":"bounded actual linker first-red diagnostics only","log":ident(b),"error_line_count":count,"error_lines":lines,"partial":count>64})
        raise
    need(all(ident(read(P(x),cap(P(x))))==v for x,v in before.items()),"immutable actual secure link input raw identity")
    rawpe=read(exe,MAX_PE);mapbytes=read(mp,MAX_MAP);contribution_raw=read(lm,MAX_MAP)
    emit(evidence,"SecureLinkRaw"+str(ordinal)+".json",p.raw_pe_observation(rawpe,ordinal,ident(mapbytes),ident(trace)))
    need(ident(rawpe)==R4_PRIOR["raw_pe"] and ident(mapbytes)==R4_PRIOR["raw_map"],"exact R4 historical raw PE and map reproduction")
    trace_rows=[];map_rows=[]
    for i,line in enumerate(trace.splitlines(keepends=True),1):
        t=line.rstrip(b"\r\n")
        if t.startswith((b"rust-lld: Reading ",b"rust-lld: Loaded ")):
            need(len(t)<=4096 and all(32<=x<=126 for x in t) and line[len(t):] in (b"",b"\n",b"\r\n"),"bounded actual secure raw selection lines")
            trace_rows.append({"line":i,"raw_ascii":line.decode("ascii")})
    for i,line in enumerate(mapbytes.decode("utf-8","strict").splitlines(),1):
        m=re.match(r"^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)",line)
        if m and ":" in m[3]:
            need(len(line.encode("utf-8"))<=4096,"bounded actual secure archive map line")
            map_rows.append({"line":i,"raw":line})
    early_refs={"selection":chunks(evidence,"SecureLinkSelection"+str(ordinal),trace_rows),"map_rows":chunks(evidence,"SecureLinkMaprows"+str(ordinal),map_rows)}
    emit(evidence,"SecureLinkEarly"+str(ordinal)+".json",early_refs)
    pe=signed.SignedPe(rawpe);imports=sorted(signed.imports(pe));need(0<len(imports)<=512,"observed named secure PE import bound")
    mapped=native_map(pe,names,mapbytes);pdata=renderer.pdata(pe)
    roots=p.signed_security_roots(c,packages_root)
    sec=security_observe(p,pe,roots,mapbytes,trace)
    fixrefs=chunks(evidence,"SecureLinkRelocs"+str(ordinal),sec["fixups"]);sec_fields={k:v for k,v in sec.items() if k!="fixups"}
    checks=security_checks(sec,roots)
    emit(evidence,"SecureLinkSecurityRaw"+str(ordinal)+".json",{"scope":"actual secure raw signed security observations; no profile authority","roots":roots,"raw":sec_fields,"relocations":fixrefs,"structural_checks":checks})
    # Structural compact observation only, not a reviewed import list or final provider.
    compact=signed.compact(rawpe,imports,names)
    need(ident(compact)==R4_PRIOR["compact"] and imports==R4_PRIOR["imports"],"exact R4 compact and named import roster reproduction")
    emit(evidence,"SecureLinkCompactRaw"+str(ordinal)+".json",p.raw_pe_observation(compact,ordinal,ident(mapbytes),ident(trace)))
    q=signed.SignedPe(compact);qsec=security_observe(p,q,roots,mapbytes,trace)
    need(semantic(qsec)==semantic(sec) and security_checks(qsec,roots)==checks,"secure observed security metadata changed through compaction")
    emit(evidence,"SecureLinkSecurity"+str(ordinal)+".json",{"scope":"observed secure pre/post structure only; no import/provider authority","roots":roots,"raw":sec_fields,"compact":{k:v for k,v in qsec.items() if k!="fixups"},"relocations":fixrefs,"pre_post_semantic_equal":True,"structural_checks":checks})
    attr=observe_attribution(p,c,inputs,objects,pe,mapbytes,trace,provenance)
    emit(evidence,"SecureLinkExceptionalImports.json",{"rows":attr["exact_r4_exceptional_imports"],"previously_unassigned":attr["unassigned_or_ambiguous_imports"],"all_named_count":len(imports),"scope":"exact R4 cohort supplemental ownership; duplicate raw equivalence not selected occurrence"})
    emit(evidence,"SecureLinkContributionHeader.json",{"raw":ident(contribution_raw),"header":contribution_raw.splitlines()[0].decode("ascii","strict")[:512],"scope":"bounded actual optional contribution map identity before parser"})
    contribution=parse_lld_contributions(contribution_raw)
    emit(evidence,"SecureLinkContributionObserved.json",{"raw":ident(contribution_raw),"count":len(contribution),"eh":[v for v in contribution if v["rva"]<=EH_RVA<v["rva"]+v["bytes"]],"target":[v for v in contribution if v["rva"]<=EH_TARGET<v["rva"]+v["bytes"]],"scope":"actual optional LLD map contribution ranges only"})
    ehproof=prove_eh_and_unwind(p,c,pe,sec,archive,extra_native[0][0],contribution,mapbytes,evidence)
    need(ehproof["fixup"]["rva"]==EH_RVA,"exact reviewed EH field proof")
    need(attr["selection"]==trace_rows and attr["map_rows"]==map_rows,"exact early trace and map custody parity")
    arefs=early_refs.copy()
    for k in ("loads","unparsed_loads","members","reading","map_owners","iat"):arefs[k]=chunks(evidence,"SecureLink"+k.replace("_","").title()+str(ordinal),attr[k])
    summary={"scope":"actual secure signed structural link, no import/redistribution authority","ordinal":ordinal,"raw_pe":ident(rawpe),"raw_map":ident(mapbytes),"raw_log":ident(trace),
             "compact":ident(compact),"imports":imports,"historical_missing":sorted(set(past)-set(imports)),"historical_extra":sorted(set(imports)-set(past)),
             "typed_map":mapped,"unwind_rows":pdata,"objects":{x.name:ident(read(x,cap(x))) for x in objects},"exact_inputs":before,"commands":commands,"link_command":argv,
             "dependencies":deps,"security_semantic_sha256":sha(json.dumps(semantic(sec),sort_keys=True,separators=(",",":")).encode()),
             "attribute_parts":arefs,"structural_checks":checks,"unassigned_or_ambiguous_imports":attr["unassigned_or_ambiguous_imports"],"exact_r4_exceptional_import_count":len(attr["exact_r4_exceptional_imports"]),"exact_r4_eh_field_proven":True,"contribution_map":ident(contribution_raw)}
    emit(evidence,"SecureLinkPass"+str(ordinal)+".json",summary)
    return summary,rawpe,mapbytes,compact
def secure_notice_aggregate(repo,root,evidence,notices,resource):
    supplement=repo/"scripts/package-1.1.0/WindowsArm64SignedBase214NoticeSupplement.txt"
    sup=read(supplement,35026);need(ident(sup)=={"bytes":35026,"sha256":"78fa8df95d3c4ac450122bd993dfaf4929126a733dafaafc29bd798ad534b955"} and git(sup)=="3dc3762fc965bf5ccb4b75d1c0338fb7346c5e2d","exact reviewed MinGW/Clang/Zig source supplements")
    prior=read(notices,NOTICES["bytes"]);need(ident(prior)==NOTICES,"exact R16 notices")
    unw=read(root/"secure-unwind-input"/"selected"/UNWIND_NOTICE,16706);need(ident(unw)=={k:UNWIND_PACKAGE["notice"][k] for k in ("bytes","sha256")} and git(unw)==UNWIND_PACKAGE["notice"]["git"],"exact actual signed libunwind license")
    zig=read(resource.parent.parent/"LICENSE",1080);need(ident(zig)=={"bytes":1080,"sha256":"5c537d6853e005298a285d508cff9ac7192cea23576c840d485b2b586a7ff177"},"exact selected Zig upstream license")
    for text in (prior,unw,sup):text.decode("utf-8","strict");need(b"\0" not in text,"notice text not binary")
    aggregate=prior+b"\n\n=== LLVM libunwind 23.1.8 signed package license ===\n"+unw+b"\n\n=== Reviewed MinGW / Clang / Zig upstream source supplements ===\n"+sup
    emit(evidence,"SecureLinkNoticeAggregate.json",{"aggregate":ident(aggregate),"R16":ident(prior),"signed_unwind":ident(unw),"source_supplement":ident(sup),"actual_zig_license":ident(zig),"assembly":"R16 bytes + LF LF heading LF + signed libunwind + LF LF heading LF + exact reviewed BASE upstream supplement; no normalization","scope":"technical notice aggregation identity only, selected member/license review still required; no redistribution authority"})

def link(repo,root,evidence,archive,notices,provenance_path,packages_root,resource,ziglaunch,rustlaunch,extra_native):
    """Called only after the new actual one-pass archive hash and provenance gate."""
    p=module(repo,"scripts/maintainer-arm64-signed-provider.py")
    c=module(repo,"scripts/maintainer-arm64-msys2-input-custody.py")
    signed=module(repo,"scripts/maintainer-arm64-signed-profile-pe.py")
    renderer=module(repo,"scripts/build-aot-windows-arm64-base-stock.py")
    need(archive.name=="libwang_secure_stock_runtime.a" and ident(read(archive,ARCHIVE["bytes"]))==ARCHIVE and ident(read(notices,NOTICES["bytes"]))==NOTICES and ident(read(provenance_path,PROVENANCE["bytes"]))==PROVENANCE,"exact materialized R16 archive/notice/provenance")
    provenance=json.loads(read(provenance_path,PROVENANCE["bytes"]))
    secure_notice_aggregate(repo,root,evidence,notices,resource)
    originals,src,names,past=source(repo)
    work=root/"secure-link-repeat"
    need(not work.exists() and not work.is_symlink() and work.parent==root,"fresh secure link scratch")
    emit(evidence,"SecureLinkSource.json",{"source_git":PINS,"original":{k:ident(v) for k,v in originals.items()},"generated":{k:ident(v) for k,v in src.items()},"archive":ARCHIVE,"archive_notice":NOTICES,"archive_provenance":PROVENANCE,"exports":names})
    a,rawpe,mapbytes,compact=link_once(p,c,signed,renderer,src,names,past,archive,packages_root,resource,ziglaunch,rustlaunch,work,evidence,1,provenance,extra_native)
    need(source(repo)==(originals,src,names,past),"frozen secure source drift")
    shutil.rmtree(work)
    need(a["raw_pe"]==R4_PRIOR["raw_pe"] and a["raw_map"]==R4_PRIOR["raw_map"] and a["compact"]==R4_PRIOR["compact"] and a["imports"]==R4_PRIOR["imports"],"actual R4 immutable reproduction")
    checks=a["structural_checks"]
    need(checks["relocation_shape"] is False and all(v for k,v in checks.items() if k!="relocation_shape") and a["exact_r4_eh_field_proven"] is True and a["exact_r4_exceptional_import_count"]==50,"only exact observed prior EH field semantic proof; all other security guards")
    emit(evidence,"SecureLinkR4Match.json",{"scope":"one exact materialization link matches prior two raw/compact repeats; bounded additional semantic attribution, no permit","prior_run":R4_PRIOR["run"],"prior_receipt_sha256":R4_PRIOR["receipt_sha256"],"actual_archive_builds":1,"actual_c_link_passes":1,"actual_executed":0,"raw_pe":a["raw_pe"],"raw_map":a["raw_map"],"compact":a["compact"],"import_count":len(a["imports"]),"exact_exceptional_import_count":50,"exact_eh_field_proven":True})
    # No output executable or archive. Peer must independently review actual
    # import/coff selection, security fields and notice closure before custody.
    return a

def main(repo,root):
    need(repo.resolve(strict=True)==repo and root.resolve(strict=True)==root,"exact fresh owned path")
    evidence=root/"evidence";eco=module(repo,"scripts/maintainer-arm64-secure-archive-materialize-r16.py")
    # This marker is the CURRENT runner identity; the old absolute name is
    # permitted only by the reviewed materializer if fresh/absent.
    eco.owner_bytes(root)
    source(repo) # cheap exact C/map/ABI preflight before sole archive build
    try:
        unwind=prepare_unwind(repo,root,evidence)
        ctx=eco.materialize(repo,root)
        actual=json.loads(read(ctx["receipt"],128<<10))
        need(actual["format"]=="wang-win-arm64-secure-archive-materialization/1" and actual["current_run"]==os.environ["GITHUB_RUN_ID"] and actual["current_attempt"]==os.environ["GITHUB_RUN_ATTEMPT"] and actual["current_candidate"]==os.environ["CANDIDATE"] and actual["exact_prior_raw_archive"] is True and actual["build_passes"]==1 and actual["archive"]==ARCHIVE and actual["notices"]==NOTICES and actual["provenance"]==PROVENANCE and actual["executed_PE"] is False and actual["provider_release"] is False and actual["redistributionAuthorized"] is False,"exact one-pass R16 archive materialization receipt")
        emit(evidence,"SecureLinkArchiveMaterialization.json",actual)
        for leaf in ("SecureMaterializationToolObserved.json","SecureMaterializationRingObserved.json","SecureMaterializationProvenanceObserved.json","SecureMaterializationObserved.json"):
            value=json.loads(read(ctx["evidence"]/leaf,64<<10));emit(evidence,"SecureLink"+leaf,value)
        extra_native=[unwind,*prepare_extra_crt(repo,root,evidence,ctx)]
        p=module(repo,"scripts/maintainer-arm64-signed-provider.py")
        tools=root/"secure-link-tools";p.fresh(tools)
        prefix=ctx["rust_prefix"];rustlld=prefix/"lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
        ziglaunch,zl=p.tool_launch(ctx["zig"],ctx["zigroot"],None,tools,"zig")
        rustlaunch,rl=p.tool_launch(rustlld,prefix,prefix/"lib",tools,"rust-lld")
        zv=p.run(ziglaunch+["version"],tools,p.child_env(tools),tools/"secure-zig-version.log",30).decode("ascii").strip()
        lv=p.run(rustlaunch+["-flavor","link","--version"],tools,p.child_env(tools),tools/"secure-lld-version.log",30).decode("utf-8").strip()
        need(zv=="0.14.1" and re.search(r"\bLLD 22\.1\.6\b",lv,re.I) is not None,"exact authenticated secure linker/compiler versions")
        emit(evidence,"SecureLinkTools.json",{"zig":zl,"rust_lld":rl,"zig_version":zv,"lld_version":lv})
        link(repo,root,evidence,ctx["archive"],ctx["notices"],ctx["provenance"],ctx["packages_root"],ctx["zigroot"]/"lib/include",ziglaunch,rustlaunch,extra_native)
    finally:
        eco.cleanup_materialization(root)
        emit(evidence,"SecureLinkCleanup.json",{"scope":"fresh prior-anchor owned cleanup only","prior_anchor_removed":not eco.ANCHOR.exists() and not eco.ANCHOR.is_symlink()})
if __name__=="__main__":
    need(len(sys.argv)==3,"exact repo/current owner root")
    repo,root=map(P,sys.argv[1:])
    try:main(repo,root)
    except Exception:
        try:
            # Never print arbitrary exception data; actual compiler/selection
            # diagnostics and materializer first-red records are bounded.
            eco=module(repo,"scripts/maintainer-arm64-secure-archive-materialize-r16.py");eco.owner_bytes(root)
            if (root/"evidence").is_dir() and not (root/"evidence").is_symlink():
                emit(root/"evidence","SecureLinkRefusal.json",{"scope":"incomplete actual secure link; no binary custody or release"})
        except Exception:pass
        raise SystemExit("Exact secure archive/link observation failed; inspect bounded evidence") from None
