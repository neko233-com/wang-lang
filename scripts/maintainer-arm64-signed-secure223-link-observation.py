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
            "iat":iat_rows,"unassigned_or_ambiguous_imports":unresolved}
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
    desc=c.prepare_metadata(read(dest/".PKGINFO",c.MAX_METADATA));build=c.prepare_metadata(read(dest/".BUILDINFO",c.MAX_METADATA))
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
    exe=work/"raw.exe";mp=work/"raw.map";log=work/"link.log"
    argv=rustlaunch+["-flavor","link",*p.LINK_FLAGS,*map(str,inputs),"/out:"+str(exe),"/map:"+str(mp),"/verbose"]
    try:trace=bounded_run(argv,work,env,log,180)
    except Exception:
        if log.is_file() and not log.is_symlink():
            b=read(log,MAX_LOG);lines=[z.decode("utf-8","replace")[:512] for z in b.splitlines() if z.startswith(b"rust-lld: error:")];count=len(lines);lines=lines[:64]
            emit(evidence,"SecureLinkFailure"+str(ordinal)+".json",{"scope":"bounded actual linker first-red diagnostics only","log":ident(b),"error_line_count":count,"error_lines":lines,"partial":count>64})
        raise
    need(all(ident(read(P(x),cap(P(x))))==v for x,v in before.items()),"immutable actual secure link input raw identity")
    rawpe=read(exe,MAX_PE);mapbytes=read(mp,MAX_MAP)
    emit(evidence,"SecureLinkRaw"+str(ordinal)+".json",p.raw_pe_observation(rawpe,ordinal,ident(mapbytes),ident(trace)))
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
    emit(evidence,"SecureLinkCompactRaw"+str(ordinal)+".json",p.raw_pe_observation(compact,ordinal,ident(mapbytes),ident(trace)))
    q=signed.SignedPe(compact);qsec=security_observe(p,q,roots,mapbytes,trace)
    need(semantic(qsec)==semantic(sec) and security_checks(qsec,roots)==checks,"secure observed security metadata changed through compaction")
    emit(evidence,"SecureLinkSecurity"+str(ordinal)+".json",{"scope":"observed secure pre/post structure only; no import/provider authority","roots":roots,"raw":sec_fields,"compact":{k:v for k,v in qsec.items() if k!="fixups"},"relocations":fixrefs,"pre_post_semantic_equal":True,"structural_checks":checks})
    attr=observe_attribution(p,c,inputs,objects,pe,mapbytes,trace,provenance)
    need(attr["selection"]==trace_rows and attr["map_rows"]==map_rows,"exact early trace and map custody parity")
    arefs=early_refs.copy()
    for k in ("loads","unparsed_loads","members","reading","map_owners","iat"):arefs[k]=chunks(evidence,"SecureLink"+k.replace("_","").title()+str(ordinal),attr[k])
    summary={"scope":"actual secure signed structural link, no import/redistribution authority","ordinal":ordinal,"raw_pe":ident(rawpe),"raw_map":ident(mapbytes),"raw_log":ident(trace),
             "compact":ident(compact),"imports":imports,"historical_missing":sorted(set(past)-set(imports)),"historical_extra":sorted(set(imports)-set(past)),
             "typed_map":mapped,"unwind_rows":pdata,"objects":{x.name:ident(read(x,cap(x))) for x in objects},"exact_inputs":before,"commands":commands,"link_command":argv,
             "dependencies":deps,"security_semantic_sha256":sha(json.dumps(semantic(sec),sort_keys=True,separators=(",",":")).encode()),
             "attribute_parts":arefs,"structural_checks":checks,"unassigned_or_ambiguous_imports":attr["unassigned_or_ambiguous_imports"]}
    emit(evidence,"SecureLinkPass"+str(ordinal)+".json",summary)
    return summary,rawpe,mapbytes,compact
def link(repo,root,evidence,archive,notices,provenance_path,packages_root,resource,ziglaunch,rustlaunch,extra_native):
    """Called only after the new actual one-pass archive hash and provenance gate."""
    p=module(repo,"scripts/maintainer-arm64-signed-provider.py")
    c=module(repo,"scripts/maintainer-arm64-msys2-input-custody.py")
    signed=module(repo,"scripts/maintainer-arm64-signed-profile-pe.py")
    renderer=module(repo,"scripts/build-aot-windows-arm64-base-stock.py")
    need(archive.name=="libwang_secure_stock_runtime.a" and ident(read(archive,ARCHIVE["bytes"]))==ARCHIVE and ident(read(notices,NOTICES["bytes"]))==NOTICES and ident(read(provenance_path,PROVENANCE["bytes"]))==PROVENANCE,"exact materialized R16 archive/notice/provenance")
    provenance=json.loads(read(provenance_path,PROVENANCE["bytes"]))
    originals,src,names,past=source(repo)
    work=root/"secure-link-repeat"
    need(not work.exists() and not work.is_symlink() and work.parent==root,"fresh secure link scratch")
    emit(evidence,"SecureLinkSource.json",{"source_git":PINS,"original":{k:ident(v) for k,v in originals.items()},"generated":{k:ident(v) for k,v in src.items()},"archive":ARCHIVE,"archive_notice":NOTICES,"archive_provenance":PROVENANCE,"exports":names})
    passes=[]
    for ordinal in (1,2):
        v=link_once(p,c,signed,renderer,src,names,past,archive,packages_root,resource,ziglaunch,rustlaunch,work,evidence,ordinal,provenance,extra_native)
        passes.append(v)
        need(source(repo)==(originals,src,names,past),"frozen secure source drift")
        shutil.rmtree(work)
    a,b=passes[0][0],passes[1][0]
    same_raw=all(x==y for x,y in zip(passes[0][1:],passes[1][1:]))
    comparable=("raw_pe","raw_map","compact","imports","typed_map","unwind_rows","objects","exact_inputs","commands","link_command","dependencies","security_semantic_sha256","structural_checks","unassigned_or_ambiguous_imports")
    same_meta=all(a[k]==b[k] for k in comparable) and all(a["attribute_parts"][k]["rows_sha256"]==b["attribute_parts"][k]["rows_sha256"] for k in a["attribute_parts"])
    emit(evidence,"SecureLinkRepeat.json",{"scope":"actual two same-path C/PE link passes reusing one verified R16 archive; no import/provider authority or release","raw_equal":same_raw,"metadata_equal":same_meta,"actual_archive_builds":1,"actual_c_link_passes":2,"actual_executed":0,"raw_pe":a["raw_pe"],"compact":a["compact"],"observed_imports":a["imports"],"unassigned_or_ambiguous_imports":a["unassigned_or_ambiguous_imports"]})
    need(same_raw and same_meta,"independent exact secure link repeated raw bytes and metadata")
    need(all(a["structural_checks"].values()),"actual signed secure structural role held; inspect retained evidence")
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
