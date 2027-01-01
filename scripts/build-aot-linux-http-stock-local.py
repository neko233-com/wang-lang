#!/usr/bin/env python3
"""Private maintainer-only Linux x64 HTTP-only static PIE diagnostic.
Requires a separately approved exact authenticated host-tool custody manifest.
No release authorization, no old asset mutation, no network acquisition.
"""
import argparse,hashlib,json,os,re,shlex,struct,subprocess,sys,tarfile,tempfile,tomllib
from pathlib import Path
from collections import defaultdict
if not __debug__ or not sys.flags.isolated or not sys.flags.dont_write_bytecode:
 raise SystemExit("requires isolated nonoptimized Python -I -B")
ROOT=Path(__file__).resolve().parents[1]
TARGET="x86_64-unknown-linux-musl"
STEM="runtime-x64-linux-http-local-musl"
AOT="crates/wang-aot/src/"
BASE_MANIFEST="crates/wang-aot/assets/runtime-x64-linux-musl.sources"
BASE_NOTICE="crates/wang-aot/assets/stock-linux-NOTICES.txt"
ABI="crates/wang-aot/src/http_stock_local_abi.txt"
RENDERER="scripts/build-aot-linux-http-stock-local.py"
YASNA_NOTICE="scripts/http-stock-linux-yasna-notices.json"
PROVIDER=("wang_http_begin_v1","wang_http_fetch_h1_checked","wang_http_provider_version_v1","wang_http_result_copy_v1","wang_http_result_drop_v1","wang_http_result_size_v1")
ORDINARY_HTTP="wang_http_response"
# Place fixed slots after ordinary sections; explicit identity LMA forces a
# distinct PT_LOAD even when preceding .bss has the same permissions.
SLOT_LAYOUT=b"""SECTIONS {
 .wang_user_got 0x1000000 : AT(0x1000000) { *(.wang_user_got) }
 .wang_user_rx  0x2000000 : AT(0x2000000) { *(.wang_user_rx) }
 .wang_user_r   0x4000000 : AT(0x4000000) { *(.wang_user_r) }
 .wang_user_rw  0x6000000 : AT(0x6000000) { *(.wang_user_rw) }
 .wang_http_slot_fence 0x7000000 : AT(0x7000000) { *(.wang_http_slot_fence) }
} INSERT AFTER .bss;
"""
OLD_SECURE=("wang_crypto_verify_ed25519","wang_h2_event_v2","wang_h2_op","wang_h2_op_https","wang_h3_drain_op","wang_h3_op","wang_tls_h2_config","wang_tls_op","wang_tls_raw_config")
SOURCE_FILES=("Cargo.lock","LICENSE",BASE_MANIFEST,BASE_NOTICE,ABI,RENDERER,YASNA_NOTICE,AOT+"http_stock_local.inc",
 "crates/wang-http-client-runtime/Cargo.toml","crates/wang-http-client-runtime/src/lib.rs","crates/wang-http-client-runtime/src/stock_local_http1.rs",
 "crates/wang-http-stock-runtime/Cargo.toml","crates/wang-http-stock-runtime/src/lib.rs")
TOOLS=("zig","lld","crt","libc","compiler_rt","rustc","cargo","unwind","zig_license","musl_license","strace","readelf","loader","bash","sh","python")
MAX_IMAGE=16*1024*1024
def sha(b): return hashlib.sha256(b).hexdigest()
def filehash(p,cap=512*1024*1024):
 assert p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=cap,(p.name,"file bounds")
 d=hashlib.sha256()
 with p.open("rb") as f:
  for b in iter(lambda:f.read(1024*1024),b""):d.update(b)
 return d.hexdigest()
def safe_path(root,rel):
 assert isinstance(rel,str) and re.fullmatch(r"[-A-Za-z0-9_./+]+",rel) and not rel.startswith("/")
 parts=Path(rel).parts;assert parts and Path(rel).as_posix()==rel and all(p not in (".","..") for p in parts)
 q=root
 for p in parts:
  q=q/p;assert not q.is_symlink(),("symlink",rel)
 assert q.is_file() and q.resolve().is_relative_to(root.resolve()),rel
 return q
def source():
 base=(ROOT/BASE_MANIFEST).read_bytes();rows={}
 for line in base.decode("ascii").splitlines():
  h,n=line.split("  ",1);assert re.fullmatch("[0-9a-f]{64}",h) and re.fullmatch("[-A-Za-z0-9_.]+",n) and n not in rows
  rows[n]=h
 expected={"runtime.c","runtime_types.c","log_runtime.c","linux_stock_start.c","linux_stock_slots.S","linux_stock_seal.c"}
 assert expected<=rows.keys()
 out={}
 for n,h in rows.items():
  b=safe_path(ROOT,AOT+n).read_bytes();assert sha(b)==h,("ordinary source drift",n);out[AOT+n]=b
 for p in SOURCE_FILES:
  out[p]=safe_path(ROOT,p).read_bytes()
 # Exact base includes are closed; new bridge has only typed private externs.
 for p,b in out.items():
  if p.startswith(AOT) and p.endswith((".c",".inc",".h")):
   for name in re.findall(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"',b):
    assert AOT+name.decode() in out,("missing include",p,name)
 assert out[ABI].decode("ascii").splitlines()==[
  "wang_http_begin_v1 ptr u64 u16 ptr u64 u32 u32 -> u64",
  "wang_http_fetch_h1_checked i64 i64 i64 i64 i64 -> i64",
  "wang_http_provider_version_v1 -> u32",
  "wang_http_result_copy_v1 u64 u64 ptr u64 -> u32",
  "wang_http_result_drop_v1 u64 -> u32",
  "wang_http_result_size_v1 u64 -> u64"]
 assert re.search(rb"(?m)^int64_t wang_http_fetch_h1_checked\(int64_t url_h,int64_t port,int64_t ca_hex_h,int64_t timeout,int64_t limit\) \{",out[AOT+"http_stock_local.inc"])
 return out
def manifest(src): return "".join(f"{sha(b)}  {p}\n" for p,b in sorted(src.items())).encode()
def custody(p,expected):
 assert filehash(p,16*1024*1024)==expected,"reviewed tool authority SHA mismatch"
 a=json.loads(p.read_bytes())
 assert set(a)=={"format","target","host","rustc_commit","zig_version","inputs","rust_tree","zig_tree","host_runtime","provenance"} 
 assert a["format"]=="wang-http-stock-host-tools/1" and a["target"]==TARGET and a["host"]=="x86_64-unknown-linux-gnu"
 assert a["rustc_commit"]=="2d8144b7880597b6e6d3dfd63a9a9efae3f533d3" and a["zig_version"]=="0.14.1"
 # Authority is NOT established by a caller-created JSON alone. The exact SHA
 # must have been separately reviewed against official authenticated manifests.
 assert isinstance(a["provenance"],dict) and set(a["provenance"])=={"rust_signed_manifest","rust_signature_verification_receipt","zig_official_archive_receipt","native_build_receipt","notice_custody_receipt"}
 root=p.parent.resolve()
 for name,row in a["provenance"].items():
  assert set(row)=={"path","sha256","bytes"} and isinstance(row["bytes"],int)
  q=safe_path(root,row["path"]);assert q.stat().st_size==row["bytes"] and filehash(q,8*1024*1024)==row["sha256"],("provenance record drift",name)
 assert set(a["inputs"])==set(TOOLS)
 tools={}
 for name,row in a["inputs"].items():
  assert set(row)=={"path","sha256","bytes"} and isinstance(row["bytes"],int)
  if name in ("strace","readelf","loader","bash","sh","python"):
   f=Path(row["path"]);assert f.is_absolute() and f.resolve(strict=True)==f and f.is_file() and not f.is_symlink()
  else:f=safe_path(root,row["path"])
  assert f.stat().st_size==row["bytes"] and filehash(f)==row["sha256"],("tool mismatch",name)
  tools[name]=f
 assert tools["python"]==Path(sys.executable).resolve(strict=True)
 for n in ("bash","sh"):assert tools[n]==Path("/bin/"+n).resolve(strict=True)
 def tree_rows(label):
  row=a[label];assert set(row)=={"root","files","aliases","map_sha256"} and isinstance(row["files"],dict) and isinstance(row["aliases"],dict)
  rel=row["root"];assert isinstance(rel,str) and re.fullmatch(r"[-A-Za-z0-9_./]+",rel) and not rel.startswith("/") and ".." not in Path(rel).parts and Path(rel).as_posix()==rel
  d=(root/rel).resolve(strict=True);assert d.is_dir() and d.is_relative_to(root) and not (root/rel).is_symlink()
  files={};aliases={};total=0
  for q in sorted(d.rglob("*")):
   k=q.relative_to(d).as_posix()
   if q.is_symlink():
    link=os.readlink(q);assert re.fullmatch(r"[-A-Za-z0-9_.+]+",link) and link not in (".","..")
    assert q.resolve(strict=True).is_file() and q.resolve(strict=True).parent==q.parent
    aliases[k]=link
   elif q.is_file():
    n=q.stat().st_size;assert 0<=n<=512*1024*1024;total+=n;assert total<=3*1024*1024*1024
    h=hashlib.sha256()
    with q.open("rb") as f:
     for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
    files[k]={"bytes":n,"sha256":h.hexdigest()}
   else:assert q.is_dir()
   assert len(files)+len(aliases)<=50000
  assert files==row["files"] and aliases==row["aliases"],("authenticated tree drift",label)
  assert sha(json.dumps({"files":files,"aliases":aliases},sort_keys=True,separators=(",",":")).encode())==row["map_sha256"]
  return d
 rustroot=tree_rows("rust_tree");zigroot=tree_rows("zig_tree")
 assert tools["rustc"]==rustroot/"bin/rustc" and tools["cargo"]==rustroot/"bin/cargo" and tools["zig"]==zigroot/"zig"
 assert tools["lld"]==rustroot/"lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
 assert tools["zig_license"]==zigroot/"LICENSE" and tools["musl_license"].is_relative_to(zigroot/"lib")
 assert (zigroot/"lib/std/std.zig").is_file() and (zigroot/"lib/include").is_dir() and (zigroot/"lib/libc").is_dir()
 allowed={}
 assert isinstance(a["host_runtime"],dict) and 0<len(a["host_runtime"])<=1024
 for k,h in a["host_runtime"].items():
  f=Path(k);assert f.is_absolute() and f.resolve(strict=True)==f and re.fullmatch("[0-9a-f]{64}",h) and filehash(f)==h
  assert f.is_relative_to(Path("/usr/lib")) or f.is_relative_to(Path("/usr/bin")) or f.is_relative_to(Path("/lib"))
  allowed[k]=h
 return a,tools,rustroot,zigroot,allowed
def graph_receipt(parent_lock,child_lock,metadata,cache):
 parent=tomllib.loads(parent_lock.decode())["package"];child=tomllib.loads(child_lock.decode())["package"]
 key=lambda p:(p["name"],p["version"],p["source"])
 known={key(p):p["checksum"] for p in parent if "source" in p}
 reg={key(p):p["checksum"] for p in child if "source" in p}
 assert reg and all(k in known and known[k]==v for k,v in reg.items()),"registry lock drift"
 assert {(p["name"],p["version"]) for p in child if "source" not in p}=={("wang_http_stock_runtime","0.1.0"),("wang_http_client_runtime","0.1.0")}
 pkgs={p["id"]:p for p in metadata["packages"]};nodes={n["id"]:n for n in metadata["resolve"]["nodes"]};active={pkgs[i]["name"] for i in nodes}
 assert not {"aws-lc-rs","aws-lc-sys","wang-core","wang_tls_static_proof","h3-quinn","brotli","flate2"} & active
 def features(name):
  rows=[nodes[i] for i in nodes if pkgs[i]["name"]==name];assert len(rows)==1,name;return set(rows[0]["features"])
 assert features("wang_http_client_runtime")=={"stock-local-client"}
 assert "rustls-no-provider" in features("reqwest") and not {"rustls","__rustls-aws-lc-rs","http2"}&features("reqwest")
 assert "ring" in features("rustls") and not {"aws_lc_rs","aws-lc-rs"}&features("rustls")
 # Verify active registry archive and extracted tree from exact parent checksum.
 source_receipt=[];total=0;all_expanded=0
 for p in sorted((pkgs[i] for i in nodes if pkgs[i]["source"]),key=lambda x:(x["name"],x["version"])):
  k=key(p);assert k in reg and p["source"]=="registry+https://github.com/rust-lang/crates.io-index"
  name=p["name"]+"-"+p["version"];folder=Path(p["manifest_path"]).parent.resolve()
  assert folder.name==name and folder.is_relative_to((cache/"registry/src").resolve())
  files=sorted((cache/"registry/cache").glob("*/"+name+".crate"))
  assert len(files)==1,name;archive=files[0];digest=filehash(archive,64*1024*1024);assert digest==reg[k],name
  total+=archive.stat().st_size;assert total<=256*1024*1024
  actual={};expanded=0
  with tarfile.open(archive,"r:gz") as tar:
   for ti in tar:
    if ti.name==name and ti.isdir():continue
    assert ti.name.startswith(name+"/")
    rel=ti.name[len(name)+1:];parts=Path(rel).parts
    assert parts and Path(rel).as_posix()==rel and "\\" not in rel and not Path(rel).is_absolute() and all(x not in (".","..") for x in parts) and not ti.issym() and not ti.islnk()
    if ti.isdir():continue
    assert ti.isfile() and 0<=ti.size<=64*1024*1024 and rel not in actual
    expanded+=ti.size;all_expanded+=ti.size;assert expanded<=256*1024*1024 and all_expanded<=1024*1024*1024
    f=tar.extractfile(ti);assert f is not None;b=f.read(ti.size+1);assert len(b)==ti.size
    path=folder/rel;assert path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(folder) and path.stat().st_size==len(b)
    assert sha(path.read_bytes())==sha(b),("unpacked source differs",name,rel);actual[rel]=sha(b)
  observed=set()
  for q in folder.rglob("*"):
   assert not q.is_symlink()
   if q.is_file():observed.add(q.relative_to(folder).as_posix())
  assert observed-set(actual)<={".cargo-ok"} and set(actual)<=observed,name
  source_receipt.append({"package":name,"archive_sha256":digest,"files":len(actual),"tree_sha256":sha(json.dumps(actual,sort_keys=True,separators=(",",":")).encode())})
 assert source_receipt
 return source_receipt
def observe_elf_metadata(image):
 # Bounded, read-only metadata for first-red diagnosis, never admission.
 out={"state":"short","ident":None,"header":None,"program_headers":[],"fixed_slots":[],"relevant_symbols":[],"dynamic_security_tags":[],"dynamic_terminated":False}
 if len(image)<64:return out
 out["ident"]={"magic_elf":image[:4]==b"\x7fELF","class":image[4],"data":image[5],"version":image[6],"osabi":image[7],"abi_version":image[8],"remaining_ident_zero":image[9:16]==bytes(7)}
 if image[:7]!=b"\x7fELF\x02\x01\x01":out["state"]="invalid-ident";return out
 vals=struct.unpack_from("<HHIQQQIHHHHHH",image,16);keys=("type","machine","version","entry","phoff","shoff","flags","ehsize","phents","phnum","shents","shnum","shstr")
 out["header"]=dict(zip(keys,vals));h=out["header"];out["state"]="header"
 if h["phents"]!=56 or not 1<=h["phnum"]<=128 or h["phoff"]+56*h["phnum"]>len(image):return out
 rows=[struct.unpack_from("<IIQQQQQQ",image,h["phoff"]+i*56) for i in range(h["phnum"])]
 out["program_headers"]=[dict(zip(("type","flags","offset","vaddr","paddr","filesz","memsz","align"),r)) for r in rows];out["state"]="program"
 dyn=[r for r in rows if r[0]==2]
 if len(dyn)==1:
  r=dyn[0]
  if r[2]+r[5]<=len(image) and r[5]%16==0 and r[5]<=65536:
   for off in range(r[2],r[2]+r[5],16):
    tag,value=struct.unpack_from("<QQ",image,off)
    if tag==0:out["dynamic_terminated"]=True;break
    if tag in (1,15,22,29,30) and len(out["dynamic_security_tags"])<32:out["dynamic_security_tags"].append({"tag":tag,"value":value})
 if h["shents"]!=64 or not 1<=h["shnum"]<=16384 or h["shstr"]>=h["shnum"] or h["shoff"]+64*h["shnum"]>len(image):return out
 sections=[struct.unpack_from("<IIQQQQIIQQ",image,h["shoff"]+i*64) for i in range(h["shnum"])]
 ss=sections[h["shstr"]]
 if ss[1]!=3 or ss[4]+ss[5]>len(image):return out
 names=image[ss[4]:ss[4]+ss[5]]
 slot_names={b".wang_user_got",b".wang_user_rx",b".wang_user_r",b".wang_user_rw"}
 for i,r in enumerate(sections):
  if not 0<r[0]<len(names):continue
  end=names.find(b"\0",r[0])
  if end<r[0]:continue
  name=names[r[0]:end]
  if name.startswith(b".wang_user_") and len(out["fixed_slots"])<16:
   out["fixed_slots"].append({"name":name.decode("ascii") if name in slot_names else None,"name_sha256":sha(name),"section":i,"type":r[1],"flags":r[2],"vaddr":r[3],"offset":r[4],"bytes":r[5]})
 out["state"]="sections"
 approved={n.encode() for n in (*PROVIDER,*OLD_SECURE,ORDINARY_HTTP)};budget=0
 for tab in sections:
  if tab[1] not in (2,11) or tab[9]!=24 or tab[5]%24 or tab[4]+tab[5]>len(image) or tab[6]>=len(sections):continue
  st=sections[tab[6]]
  if st[1]!=3 or st[4]+st[5]>len(image):continue
  names=image[st[4]:st[4]+st[5]]
  budget+=tab[5]//24
  if budget>100000:out["state"]="symbol-budget";return out
  for off in range(tab[4],tab[4]+tab[5],24):
   no,info,other,sec,val,size=struct.unpack_from("<IBBHQQ",image,off)
   if not 0<no<len(names):continue
   end=names.find(b"\0",no)
   if end<no:continue
   name=names[no:end]
   if name in approved or name.startswith(b"wang_http_"):
    if len(out["relevant_symbols"])>=64:out["state"]="symbol-cap";return out
    out["relevant_symbols"].append({"name":name.decode("ascii") if name in approved else None,"name_sha256":sha(name),"table_type":tab[1],"info":info,"other":other,"section":sec,"value":val,"bytes":size})
 out["state"]="complete"
 return out
def elf_inventory(image):
 assert 0<len(image)<=MAX_IMAGE and image[:16]==b"\x7fELF\x02\x01\x01\x00"+b"\x00"*8,"elf-guard-01"
 H=struct.unpack_from("<HHIQQQIHHHHHH",image,16)
 et,machine,version,entry,phoff,shoff,flags,ehsize,phents,phnum,shents,shnum,shstr=H
 assert (et,machine,version,ehsize,phents,shents)==(3,62,1,64,56,64) and 0<phnum<128 and 0<shnum<16384 and shstr<shnum,"elf-guard-02"
 assert phoff+phnum*phents<=len(image) and shoff+shnum*shents<=len(image),"elf-guard-03"
 rows=[struct.unpack_from("<IIQQQQQQ",image,phoff+i*phents) for i in range(phnum)]
 assert not any(r[0]==3 for r in rows),"elf-guard-04"
 relro=[r for r in rows if r[0]==0x6474e552];assert len(relro)==1 and relro[0][6]>0,"elf-guard-05"
 assert len([r for r in rows if r[0]==0x6474e551])==1 and all(not(r[1]&1) for r in rows if r[0]==0x6474e551),"elf-guard-06"
 ptloads=[r for r in rows if r[0]==1]
 assert all(r[2]+r[5]<=len(image) and r[5]<=r[6] and r[6]>0 and r[7]>=4096 and r[7]&(r[7]-1)==0 and r[3]%r[7]==r[2]%r[7] and not(r[1]&1 and r[1]&2) for r in ptloads),"elf-guard-07"
 assert all(a[3]+a[6]<=b[3] or b[3]+b[6]<=a[3] for i,a in enumerate(ptloads) for b in ptloads[i+1:]),"elf-guard-08"
 page=lambda v:v//4096
 for i,a in enumerate(ptloads):
  for b in ptloads[i+1:]:
   shared=page(a[3])<=page(b[3]+b[6]-1) and page(b[3])<=page(a[3]+a[6]-1)
   assert not(shared and ((a[1]&1 and b[1]&2) or (b[1]&1 and a[1]&2))),"elf-guard-09"
 loads=[r for r in rows if r[0]==1 and r[1]&1 and not r[1]&2 and r[1]&4]
 writable=[r for r in rows if r[0]==1 and r[1]&2 and not r[1]&1]
 assert sum(r[3]<=relro[0][3] and relro[0][3]+relro[0][6]<=r[3]+r[6] for r in writable)==1,"elf-guard-10"
 assert sum(r[3]<=entry<r[3]+r[5] for r in loads)==1,"elf-guard-11"
 dyn=[r for r in rows if r[0]==2];assert len(dyn)==1,"elf-guard-12"
 x=dyn[0];assert x[2]+x[5]<=len(image) and x[5]%16==0,"elf-guard-13"
 assert sum(r[2]<=x[2] and x[2]+x[5]<=r[2]+r[5] and x[3]==r[3]+x[2]-r[2] for r in writable)==1,"elf-guard-14"
 found_end=False
 for off in range(x[2],x[2]+x[5],16):
  tag,val=struct.unpack_from("<QQ",image,off)
  if tag==0:found_end=True;break
  assert tag not in (1,15,22,29) and not(tag==30 and val&4),"elf-guard-15"
 assert found_end,"elf-guard-16"
 sections=[struct.unpack_from("<IIQQQQIIQQ",image,shoff+i*shents) for i in range(shnum)]
 for r in sections:
  if r[1]!=8:assert r[4]+r[5]<=len(image),"elf-guard-17"
 shn=sections[shstr];assert shn[1]==3,"elf-guard-18";shnames=image[shn[4]:shn[4]+shn[5]]
 slots={};fence=[]
 for r in sections:
  if r[0]==0:continue
  assert r[0]<len(shnames),"elf-guard-19";end=shnames.find(b"\0",r[0]);assert end>=r[0],"elf-guard-20"
  label=shnames[r[0]:end]
  if label==b".wang_http_slot_fence":
   assert not fence and (r[1],r[2],r[3],r[5])==(1,2,0x7000000,1),"elf-fence-section"
   assert image[r[4]:r[4]+1]==b"\0","elf-fence-byte"
   owners=[p for p in ptloads if p[3]<=r[3] and r[3]+1<=p[3]+p[6]]
   assert len(owners)==1,"elf-fence-owner"
   f=owners[0]
   assert (f[1],f[3],f[4],f[5],f[6],f[7])==(4,0x7000000,0x7000000,1,1,4096) and r[4]==f[2],"elf-fence-mapping"
   fence.append(f)
  if label.startswith(b".wang_user_"):
   assert label not in slots,"elf-guard-21"
   slots[label]=(r[1],r[2],r[3],r[5])
   needflags=4 | (2 if r[2]&1 else 0) | (1 if r[2]&4 else 0)
   owners=[p for p in ptloads if p[3]<=r[3] and r[3]+r[5]<=p[3]+p[6]]
   assert len(owners)==1 and owners[0][1]==needflags,"elf-guard-22"
   p=owners[0];delta=r[3]-p[3]
   if r[1]==8:
    assert delta>=p[5] and r[4]==p[2]+delta,"elf-guard-23"
   else:
    assert r[1]==1 and delta+r[5]<=p[5] and r[4]==p[2]+delta,"elf-guard-24"
 assert slots=={b".wang_user_got":(8,3,0x1000000,4096),b".wang_user_rx":(1,6,0x2000000,1),b".wang_user_r":(1,2,0x4000000,1),b".wang_user_rw":(8,3,0x6000000,0x1000000)},"elf-guard-25"
 assert len(fence)==1 and min(p[3] for p in ptloads if p[3]>0x6000000)==0x7000000,"elf-fence-bound"
 syms=[r for r in sections if r[1]==2];assert len(syms)==1,"elf-guard-26"
 for dynsym in (r for r in sections if r[1]==11):
  assert dynsym[9]==24 and dynsym[5]%24==0,"elf-guard-27"
  for off in range(dynsym[4],dynsym[4]+dynsym[5],24):
   no,info,other,sec,val,size=struct.unpack_from("<IBBHQQ",image,off)
   assert no==0 or sec!=0,"elf-guard-28"
 st=syms[0];assert st[9]==24 and st[5]%24==0 and st[6]<shnum,"elf-guard-29"
 strings=sections[st[6]];assert strings[1]==3,"elf-guard-30"
 names=image[strings[4]:strings[4]+strings[5]];out={};ordinary={}
 for off in range(st[4],st[4]+st[5],24):
  no,info,other,sec,val,size=struct.unpack_from("<IBBHQQ",image,off)
  if no==0:continue
  assert no<len(names),"elf-guard-31";end=names.find(b"\0",no);assert end>=no,"elf-guard-32"
  name=names[no:end]
  if name.startswith(b"wang_http_") or name in [n.encode() for n in OLD_SECURE]:
   text=name.decode("ascii")
   if text not in PROVIDER and text!=ORDINARY_HTTP:
    # Compiler-local FILE/OBJECT metadata cannot be callable exports.
    # Do not let a local or weak symbol impersonate an admitted ABI name.
    assert text not in OLD_SECURE and name.startswith(b"wang_http_"),"elf-guard-33"
    if info==4:
     assert sec==0xfff1 and val==size==0 and other==0,"elf-local-file"
    elif info==1:
     assert 0<sec<shnum and size>0 and other==0,"elf-local-object"
     owner=sections[sec]
     assert owner[1]==1 and owner[2]&2 and not owner[2]&5 and owner[3]<=val and val+size<=owner[3]+owner[5],"elf-local-object-owner"
     assert sum(r[1]==4 and r[3]<=owner[3] and owner[3]+owner[5]<=r[3]+r[5] and owner[4]==r[2]+owner[3]-r[3] for r in ptloads)==1,"elf-local-object-mapping"
    else:raise AssertionError("elf-guard-33")
    continue
   assert text not in out and text not in ordinary,"elf-guard-33"
   assert info==0x12 and sec>0 and sec<shnum and size>0 and val+size<=0x1000000,"elf-guard-34"
   owner=sections[sec];assert owner[2]&4 and not owner[2]&1 and owner[3]<=val and val+size<=owner[3]+owner[5],"elf-guard-35"
   owning=[r for r in loads if r[3]<=val and val+size<=r[3]+r[5]]
   assert len(owning)==1 and owner[1]==1,"elf-guard-36"
   p=owning[0];delta=val-owner[3]
   assert p[3]<=owner[3] and owner[3]+owner[5]<=p[3]+p[5] and owner[4]==p[2]+owner[3]-p[3] and owner[4]+delta==p[2]+val-p[3] and owner[4]+delta+size<=len(image),"elf-guard-37"
   (ordinary if text==ORDINARY_HTTP else out)[text]={"value":val,"size":size,"section":sec,"raw_offset":owner[4]+delta}
 assert set(out)==set(PROVIDER) and set(ordinary)=={ORDINARY_HTTP},"elf-guard-38"
 return out,ordinary

def exact_missing_yasna_notice(p,folder,src,put,provenance):
 # Only this exact checksum-pinned crate has been shown to omit the files
 # through its upstream package include list. Never skip other package notices.
 assert p["name"]=="yasna" and p["version"]=="0.5.2" and p["source"]=="registry+https://github.com/rust-lang/crates.io-index",p["name"]+"-"+p["version"]
 assert p["license"]=="MIT OR Apache-2.0" and p["repository"]=="https://github.com/qnighy/yasna.rs","yasna license repository identity"
 expected_sha="e17bb3549cc1321ae1296b9cdc2698e2b6cb1992adfa19a8c72e5b7a738f44cd"
 lock=[x for x in tomllib.loads(src["Cargo.lock"].decode())["package"] if x["name"]=="yasna" and x["version"]=="0.5.2"]
 assert len(lock)==1 and lock[0]["source"]==p["source"] and lock[0]["checksum"]==expected_sha,"yasna parent lock identity"
 verified=[r for r in provenance if r["package"]=="yasna-0.5.2"]
 assert len(verified)==1 and verified[0]["archive_sha256"]==expected_sha,"yasna actual checksum-verified source closure"
 vcs=folder/".cargo_vcs_info.json";orig=folder/"Cargo.toml.orig"
 assert filehash(vcs,4096)=="87fde6d591c515f607a72a75f6f0455bdfcb773e8402a9bc76be75d3fdf0b8c1" and filehash(orig,4096)=="63bc1c2f1068769c3d95361fc72fc2e81594a12c9a3f2a36712596297745e0fc"
 commit="b7e65f9a4c317494cce2d18ea02b3d6eaaea7985"
 assert json.loads(vcs.read_bytes())=={"git":{"sha1":commit},"path_in_vcs":""},"yasna exact crate VCS"
 q=json.loads(src[YASNA_NOTICE]);assert set(q)=={"format","package","version","registry","crate_sha256","crate_bytes","vcs_commit","vcs_sha256","manifest_sha256","repository","license","files"}
 assert q["format"]=="wang-http-stock-yasna-exact-upstream-notice/1" and q["package"]==p["name"] and q["version"]==p["version"] and q["registry"]==p["source"] and q["license"]==p["license"] and q["repository"]==p["repository"]
 assert q["crate_sha256"]==expected_sha and q["crate_bytes"]==34859 and q["vcs_commit"]==commit and q["vcs_sha256"]==filehash(vcs,4096) and q["manifest_sha256"]==filehash(orig,4096)
 pins={"LICENSE-MIT":("eaa67b3cb827ab4ece77b37e2de875657fc3cdee","2a7df90e60fd5512b8bca35d3ce90e068f21c52d962855053fd1d9e2e7ca0f16",1055),"LICENSE-APACHE":("16fe87b06e802f094b3fbb0894b137bca2b16ef1","a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2",10847)}
 seen=set();out=[]
 for row in q["files"]:
  assert set(row)=={"path","git","sha256","bytes","text"} and row["path"] in pins and row["path"] not in seen
  path=row["path"];seen.add(path);b=row["text"].encode("utf-8")
  blob=hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()
  assert (blob,sha(b),len(b))==pins[path]==(row["git"],row["sha256"],row["bytes"]),"yasna upstream license bytes"
  label="yasna-0.5.2 upstream https://github.com/qnighy/yasna.rs/blob/"+commit+"/"+path
  out.append([label,put(b,label)])
 assert seen==set(pins)
 return out
def notices(md,sysroot,src,tools,provenance):
 texts={};labels=defaultdict(list);rows=[];active={x["id"] for x in md["resolve"]["nodes"]}
 def put(b,label):
  assert 0<len(b)<=1024*1024
  t=b.decode("utf-8");assert all((ord(c)>=32 and ord(c)!=127) or c in "\r\n\t" for c in t),label
  h=sha(b);texts[h]=b;labels[h].append(label);return h
 for p in sorted(md["packages"],key=lambda p:(p["name"],p["version"])):
  if not p["source"] or p["id"] not in active:continue
  folder=Path(p["manifest_path"]).parent;name=p["name"]+"-"+p["version"];files=[]
  for q in sorted(folder.rglob("*")):
   if q.is_file() and not q.is_symlink() and re.match(r"(?i)^(license|licence|copying|copyright|notice|unlicense)",q.name):
    rel=q.relative_to(folder).as_posix();files.append([rel,put(q.read_bytes(),name+"/"+rel)])
  if not files:files=exact_missing_yasna_notice(p,folder,src,put,provenance)
  assert files and p["license"],name
  rows.append({"package":name,"license":p["license"],"source":p["source"],"notices":files})
 rust=sysroot/"share/doc/rust";put((rust/"COPYRIGHT-library.html").read_bytes(),"Rust target toolchain COPYRIGHT-library.html")
 for p in sorted((rust/"licenses").glob("*.txt")):put(p.read_bytes(),"Rust toolchain licenses/"+p.name)
 put(src["LICENSE"],"Wang MIT");put(src[BASE_NOTICE],"Exact previously approved ordinary Zig/musl notices")
 put(tools["zig_license"].read_bytes(),"Exact selected Zig source license");put(tools["musl_license"].read_bytes(),"Exact selected musl source license")
 assert rows and any(r["package"].startswith("ring-") and any("LICENSE-BoringSSL" in q[0] for q in r["notices"]) for r in rows)
 data=bytearray(b"Wang private HTTP-only Linux x64 static PIE diagnostic notice inventory\nExact active Cargo metadata graph (conservative, not per-object linked census).\n"+json.dumps(rows,sort_keys=True,indent=2).encode()+b"\n")
 for h,b in sorted(texts.items()):data.extend(("\n\n----- "+h+" "+", ".join(labels[h])+" -----\n").encode());data.extend(b)
 assert len(data)<=4*1024*1024
 return bytes(data),rows
PROGRESS="provider-entry"
def main(argv=None):
 global PROGRESS
 ap=argparse.ArgumentParser()
 ap.add_argument("--tool-authority",required=True,type=Path);ap.add_argument("--tool-authority-sha256",required=True)
 ap.add_argument("--source-sha256",required=True);ap.add_argument("--cargo-home",required=True,type=Path);ap.add_argument("--output",required=True,type=Path)
 ap.add_argument("--private-fixture-template",type=Path)
 a=ap.parse_args(argv)
 for h in (a.tool_authority_sha256,a.source_sha256):assert re.fullmatch("[0-9a-f]{64}",h)
 assert a.tool_authority.is_absolute() and not a.tool_authority.is_symlink()
 PROGRESS="provider-tool-authority"
 authority,tools,rustroot,zigroot,host_runtime=custody(a.tool_authority,a.tool_authority_sha256)
 cache=a.cargo_home;assert cache.is_absolute() and cache.is_dir() and not cache.is_symlink()
 assert all(not(cache/n).exists() and not(cache/n).is_symlink() for n in ("config","config.toml","credentials","credentials.toml"))
 out=a.output;assert out.is_absolute() and not out.exists() and not out.is_symlink() and not out.resolve().is_relative_to(ROOT)
 assert out.parent.is_dir() and not out.parent.is_symlink()
 # Caller isolation is part of reviewed runner authority; do not use a
 # developer checkout or arbitrary host cache. Refuse inherited Cargo config.
 for p in (out.parent,*out.parent.parents):
  for n in ("config","config.toml"):assert not (p/".cargo"/n).exists() and not (p/".cargo"/n).is_symlink()
 PROGRESS="provider-source-closure"
 src=source();source_manifest=manifest(src);assert sha(source_manifest)==a.source_sha256
 out.mkdir(mode=0o700)
 try:
  with tempfile.TemporaryDirectory(prefix=".http-local-",dir=out) as td:
   w=Path(td);assert re.fullmatch(r"[-A-Za-z0-9_./]+",str(w))
   sd=w/"source";sd.mkdir()
   for p,b in src.items():
    q=sd/p;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(b)
   c=w/"c";c.mkdir()
   for p,b in src.items():
    if p.startswith(AOT): (c/Path(p).name).write_bytes(b)
   (c/"base.c").write_bytes(src[AOT+"runtime.c"]+b"\n"+src[AOT+"log_runtime.c"])
   (c/"types.c").write_bytes(src[AOT+"runtime_types.c"]+b"\n"+src[AOT+"http_stock_local.inc"])
   cc=w/"cc";ar=w/"ar";hostcc=w/"host-cc"
   cc.write_text('#!/bin/bash\nset -euo pipefail\nargs=()\nseen=0\nfor a in "$@"; do case "$a" in --target=x86_64-unknown-linux-musl) ((seen==0)) || exit 1; seen=1;; --target*|-target* ) exit 1;; *) args+=("$a");; esac; done\nexec '+shlex.quote(str(tools["zig"]))+' cc -target x86_64-linux-musl "${args[@]}"\n')
   ar.write_text('#!/bin/sh\nexec '+shlex.quote(str(tools["zig"]))+' ar "$@"\n')
   hostcc.write_text('#!/bin/bash\nset -euo pipefail\nargs=()\nseen=0\nfor a in "$@"; do case "$a" in --target=x86_64-unknown-linux-gnu) ((seen==0)) || exit 1; seen=1;; --target*|-target*) exit 1;; *) args+=("$a");; esac; done\nexec '+shlex.quote(str(tools["zig"]))+' cc -target x86_64-linux-gnu "${args[@]}"\n')
   cc.chmod(0o700);ar.chmod(0o700);hostcc.chmod(0o700)
   for n in ("home","tmp","zig-global","zig-local","target"):(w/n).mkdir(mode=0o700)
   env={"PATH":"/usr/bin:/bin","LD_LIBRARY_PATH":str(rustroot/"lib"),"HOME":str(w/"home"),"TMPDIR":str(w/"tmp"),"LANG":"C","LC_ALL":"C","TZ":"UTC",
    "SOURCE_DATE_EPOCH":"0","CARGO_HOME":str(cache),"CARGO_NET_OFFLINE":"true","CARGO_TARGET_DIR":str(w/"target"),
    "RUSTC":str(tools["rustc"]),"CARGO_BUILD_JOBS":"2","CARGO_INCREMENTAL":"0","CARGO_PROFILE_RELEASE_DEBUG":"0",
    "CARGO_PROFILE_RELEASE_PANIC":"unwind","CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER":str(hostcc),
    "CC_x86_64_unknown_linux_gnu":str(hostcc),"AR_x86_64_unknown_linux_gnu":str(ar),
    "CC_x86_64_unknown_linux_musl":str(cc),"AR_x86_64_unknown_linux_musl":str(ar),
    "ZIG_GLOBAL_CACHE_DIR":str(w/"zig-global"),"ZIG_LOCAL_CACHE_DIR":str(w/"zig-local")}
   preexisting={str(p.resolve()):filehash(p.resolve()) for p in tools.values()}
   wrappers={str(p):filehash(p) for p in (cc,ar,hostcc)}
   execution=[];pending=[]
   traces=w/"traces";traces.mkdir(mode=0o700);counter=0
   def checked_tool_path(p):
    p=p.resolve(strict=True);key=str(p)
    if key in preexisting:assert filehash(p)==preexisting[key];return "pinned-input"
    if key in wrappers:assert filehash(p)==wrappers[key];return "owned-wrapper"
    for label,root in (("rust_tree",rustroot),("zig_tree",zigroot)):
     if p.is_relative_to(root):
      rel=p.relative_to(root).as_posix();row=authority[label]["files"].get(rel)
      assert row and filehash(p)==row["sha256"],("tool resource execution",rel)
      return label
    if p.is_relative_to(w/"target") and re.fullmatch(r"[-A-Za-z0-9_./]+",p.relative_to(w/"target").as_posix()):
     assert p.name in ("build-script-build","build_script_build") or re.fullmatch(r"build_script_build-[0-9a-f]+",p.name),("unapproved generated host executable",p.name)
     return "generated-build-script"
    raise AssertionError(("unadmitted host executable",p.name))
   def traced(args,cwd,timeout):
    nonlocal counter
    counter+=1;prefix=traces/f"exec-{counter}"
    argv=list(map(str,args))
    z=subprocess.run([str(tools["strace"]),"-ff","-qq","-s","4096","-e","trace=execve,execveat","-o",str(prefix),*argv],cwd=cwd,env=env,capture_output=True,timeout=timeout)
    files=sorted(traces.glob(prefix.name+".*"));assert files and len(files)<=4096
    total=sum(q.stat().st_size for q in files);assert total<=64*1024*1024
    for q in files:
     for line in q.read_text("utf-8").splitlines():
      if not line.startswith(("execve(","execveat(")):continue
      assert " = " in line and "<unfinished" not in line,"unclassified exec trace"
      if not line.endswith(" = 0"):continue
      m=re.match(r'^execve\("([-A-Za-z0-9_./+]+)",',line)
      assert m,"unsupported successful execveat/path trace"
      p=Path(m[1]);assert p.is_absolute()
      real=p.resolve(strict=True);role=checked_tool_path(real)
      item={"role":role,"name":real.name,"sha256":filehash(real)}
      if role=="generated-build-script":pending.append((real,item))
      else:execution.append(item)
    assert len(z.stdout)<=16*1024*1024 and len(z.stderr)<=16*1024*1024
    if z.returncode:
     raise RuntimeError(("tool failed",Path(argv[0]).name,z.returncode,sha(z.stderr)))
    return z.stdout,z.stderr
   def run(args,cwd=c):traced(args,cwd,900)
   def report(args,cwd=c):return traced(args,cwd,120)[0].decode("utf-8")
   def loader_identity(p):
    p=p.resolve(strict=True);elf=report([tools["readelf"],"-l","-d",p])
    if "Requesting program interpreter" not in elf:return {}
    assert "/lib64/ld-linux-x86-64.so.2" in elf and Path("/lib64/ld-linux-x86-64.so.2").resolve(strict=True)==tools["loader"]
    listing=report([tools["loader"],"--list",p]);mapped={}
    for line in listing.splitlines():
     line=line.strip()
     if re.fullmatch(r"linux-vdso\.so\.1 \(0x[0-9a-f]+\)",line):continue
     m=re.fullmatch(r"(?:\S+ => )?(/\S+) \(0x[0-9a-f]+\)",line);assert m,"host loader mapping"
     q=Path(m[1]).resolve(strict=True);key=str(q);h=filehash(q)
     if q.is_relative_to(rustroot):assert authority["rust_tree"]["files"][q.relative_to(rustroot).as_posix()]["sha256"]==h
     elif q.is_relative_to(zigroot):assert authority["zig_tree"]["files"][q.relative_to(zigroot).as_posix()]["sha256"]==h
     else:assert host_runtime.get(key)==h,("unadmitted host loader library",q.name)
     mapped[q.name]=h
    assert mapped,"empty dynamic mapping"
    return mapped
   PROGRESS="provider-loader"
   loader_receipt={n:loader_identity(tools[n]) for n in ("rustc","cargo","zig","lld","strace","readelf","loader","bash","sh","python")}
   rustv=report([tools["rustc"],"-Vv"]);assert "commit-hash: "+authority["rustc_commit"] in rustv.splitlines() and "host: "+authority["host"] in rustv.splitlines()
   sysroot=Path(report([tools["rustc"],"--print","sysroot"]).strip()).resolve()
   assert sysroot==rustroot
   libdir=Path(report([tools["rustc"],"--print","target-libdir","--target",TARGET]).strip()).resolve();assert libdir.is_relative_to(sysroot)
   signed_files=authority["rust_tree"]["files"];assert isinstance(signed_files,dict) and 0<len(signed_files)<=50000
   # All target .rlib and toolchain notice rows must be present. Additional
   # independently reviewed host runtime libraries are checked too.
   required={p.relative_to(sysroot).as_posix() for p in libdir.glob("*.rlib")}
   doc=sysroot/"share/doc/rust";required|={(doc/"COPYRIGHT-library.html").relative_to(sysroot).as_posix()}|{p.relative_to(sysroot).as_posix() for p in (doc/"licenses").glob("*.txt")}
   assert len(required)>10 and required<=set(signed_files)
   for rel in required:assert filehash(safe_path(sysroot,rel))==signed_files[rel]["sha256"],rel
   assert report([tools["zig"],"version"]).strip()==authority["zig_version"]
   lldv=report([tools["lld"],"-flavor","gnu","--version"]).strip()
   assert "LLD" in lldv
   env["RUSTFLAGS"]=f"-C relocation-model=pic --remap-path-prefix={sd}=/wang/source --remap-path-prefix={cache}=/wang/registry --remap-path-prefix={w}=/wang/build --remap-path-prefix={sysroot}=/wang/rust-toolchain"
   env["CFLAGS_x86_64_unknown_linux_musl"]=f"-fPIC -ffile-prefix-map={w}=/wang/build -ffile-prefix-map={cache}=/wang/registry"
   PROGRESS="provider-locked-graph"
   pkg=sd/"crates/wang-http-stock-runtime";(pkg/"Cargo.lock").write_bytes(src["Cargo.lock"])
   # Exact cached registry only. Diagnostic child lock derived offline and
   # recorded; later actual signed product requires committing this exact lock.
   report([tools["cargo"],"metadata","--offline","--format-version","1","--filter-platform",TARGET],pkg)
   lock=(pkg/"Cargo.lock").read_bytes()
   md=json.loads(report([tools["cargo"],"metadata","--offline","--locked","--format-version","1","--filter-platform",TARGET],pkg))
   provenance=graph_receipt(src["Cargo.lock"],lock,md,cache)
   PROGRESS="provider-notices"
   notice,notice_rows=notices(md,sysroot,src,tools,provenance)
   # One cross Rust archive build; two independently linked exact same inputs.
   PROGRESS="provider-rust-build"
   cargo_out,_=traced([tools["cargo"],"build","--offline","--locked","--release","--lib","--target",TARGET,"-j2","--message-format=json-render-diagnostics"],pkg,900)
   PROGRESS="provider-build-script-custody"
   build_outputs={}
   active_ids={v["id"] for v in md["resolve"]["nodes"]}
   for line in cargo_out.splitlines():
    x=json.loads(line)
    if x.get("reason")!="compiler-artifact" or x.get("target",{}).get("kind")!=["custom-build"]:continue
    assert x["package_id"] in active_ids
    for n in x.get("filenames",[]):
     p=Path(n)
     if p.is_file() and p.resolve().is_relative_to(w/"target") and (p.name in ("build-script-build","build_script_build") or re.fullmatch(r"build_script_build-[0-9a-f]+",p.name)):
      build_outputs[str(p.resolve())]={"package_id":x["package_id"],"sha256":filehash(p.resolve())}
   for p,row in pending:
    assert str(p) in build_outputs and build_outputs[str(p)]["sha256"]==row["sha256"],("unattributed executed build script",p.name)
    row["package_id"]=build_outputs[str(p)]["package_id"]
    row["loader"]=loader_identity(p);execution.append(row)
   assert all(row["role"]!="generated-build-script" or row.get("package_id") for row in execution)
   archive=w/"target"/TARGET/"release/libwang_http_stock_runtime.a";archive_sha=filehash(archive)
   assert provenance==graph_receipt(src["Cargo.lock"],lock,md,cache) and (pkg/"Cargo.lock").read_bytes()==lock
   PROGRESS="provider-c-compile"
   for n in ("base","types"):run([tools["zig"],"cc","-target","x86_64-linux-musl","-O2","-DNDEBUG","-fPIE","-c",n+".c","-o",n+".o"])
   run([tools["zig"],"cc","-target","x86_64-linux-musl","-O2","-fPIE","-c","linux_stock_start.c","-o","start.o"])
   # The legacy template's ordinary runtime began at 0x7000000, providing
   # the existing stock linker an upper PT_LOAD bound after the RW slot.
   # This separate profile moves runtime low, so preserve that exact bound
   # with one read-only byte in the owned assembly, never altering old assets.
   slot_source=c/"linux_stock_slots.S"
   assert slot_source.read_bytes()==src[AOT+"linux_stock_slots.S"]
   slot_source.write_bytes(slot_source.read_bytes()+b'\n.section .wang_http_slot_fence,"a",@progbits\n.byte 0\n')
   run([tools["zig"],"cc","-target","x86_64-linux-musl","-c","linux_stock_slots.S","-o","slots.o"])
   run([tools["zig"],"cc","-target","x86_64-linux-musl","-O2","-fPIE","-ffreestanding","-fno-stack-protector","-fno-builtin","-c","linux_stock_seal.c","-o","seal.o"])
   PROGRESS="provider-repeat-link"
   (c/"slots.ld").write_bytes(SLOT_LAYOUT)
   command=[tools["lld"],"-flavor","gnu","-m","elf_x86_64","-static","-pie","--image-base=0","-e","_start","--wrap=__libc_start_main","-z","now","-z","relro","--no-gc-sections","--strip-debug","-z","noexecstack","-z","separate-loadable-segments","-T","slots.ld",tools["crt"],"start.o","slots.o","seal.o","base.o","types.o","--start-group",archive,tools["unwind"],tools["libc"],tools["compiler_rt"],"--end-group"]
   run(command+["-o","template"]);run(command+["-o","template-repeat"])
   for name in ("template","template-repeat"):assert 0<(c/name).stat().st_size<=MAX_IMAGE
   image=(c/"template").read_bytes();assert image==(c/"template-repeat").read_bytes(),"raw link mismatch"
   assert all(str(x).encode() not in image for x in (w,sd,cache,sysroot,a.tool_authority.parent))
   PROGRESS="provider-build-observation"
   evidence=a.tool_authority.parent/"evidence"
   assert evidence.is_dir() and not evidence.is_symlink(),"observation-evidence-directory"
   obs={"format":"wang-http-linux-provider-build-observation/1","image_sha256":sha(image),"image_bytes":len(image),"repeat_sha256":sha((c/"template-repeat").read_bytes()),"repeat_link_equal":True,"raw_archive_sha256":archive_sha,"raw_archive_bytes":archive.stat().st_size,"c_objects":{n:{"sha256":filehash(c/(n+".o")),"bytes":(c/(n+".o")).stat().st_size} for n in ("base","types","start","slots","seal")},"prebuild_source_manifest_sha256":sha(source_manifest),"derived_lock_sha256":sha(lock),"notice_sha256":sha(notice),"runtime_execution":False,"elf_metadata":observe_elf_metadata(image)}
   payload=json.dumps(obs,sort_keys=True,indent=2).encode()+b"\n";assert len(payload)<=65536,"observation-metadata-cap"
   q=evidence/"ProviderBuildObservation.json";assert not q.exists() and not q.is_symlink();q.write_bytes(payload)
   PROGRESS="provider-elf-inventory"
   symbols,ordinary_symbols=elf_inventory(image)
   PROGRESS="provider-post-source-closure"
   assert src==source(),"source changed during diagnostic"
   PROGRESS="provider-post-tool-custody"
   custody(a.tool_authority,a.tool_authority_sha256)
   exec_receipt=sorted({json.dumps(v,sort_keys=True,separators=(",",":")) for v in execution})
   assert exec_receipt and len(exec_receipt)<=4096
   full_source=dict(src);full_source["crates/wang-http-stock-runtime/Cargo.lock"]=lock
   full_manifest=manifest(full_source)
   receipt={"format":"wang-stock-linux-http-local-diagnostic/1","target":TARGET,"kind":"private-http-only-template-observation","provider_abi":"wang-http-local-typed-v1","provider_symbols":list(PROVIDER),"provider_signature_sha256":sha(src[ABI]),"source_manifest_sha256":sha(full_manifest),"prebuild_source_manifest_sha256":sha(source_manifest),"parent_lock_sha256":sha(src["Cargo.lock"]),"derived_lock_sha256":sha(lock),"tool_authority_sha256":a.tool_authority_sha256,"host_execution_sha256":sha(json.dumps(exec_receipt,separators=(",",":")).encode()),"host_loader_sha256":sha(json.dumps(loader_receipt,sort_keys=True,separators=(",",":")).encode()),"registry_source_receipt_sha256":sha(json.dumps(provenance,sort_keys=True,separators=(",",":")).encode()),"registry_source_packages":len(provenance),"raw_archive_sha256":archive_sha,"image_sha256":sha(image),"image_bytes":len(image),"repeat_link_equal":True,"symbol_owners":symbols,"ordinary_symbol_owners":ordinary_symbols,"notice_sha256":sha(notice),"notice_packages":len(notice_rows),"rustc":rustv.strip(),"lld":lldv,"zig":authority["zig_version"],"runtime_execution":False,"source_promoted":False,"redistribution_authorized":False}
   PROGRESS="provider-metadata-retention"
   # Metadata-only diagnostic. Raw archive, ELF, target registry contents and
   # old signed assets are never exported or copied to repository assets.
   for name,b in ((STEM+".diagnostic.json",json.dumps(receipt,sort_keys=True,indent=2).encode()+b"\n"),(STEM+".sources",full_manifest),(STEM+".Cargo.lock",lock),(STEM+".registry.json",json.dumps(provenance,sort_keys=True,indent=2).encode()+b"\n"),("stock-linux-http-local-NOTICES.txt",notice)):
    assert len(b)<=4*1024*1024;(out/name).write_bytes(b)
   if a.private_fixture_template is not None:
    # Only the current owned runner root; never in the metadata output tree
    # or the source tree, never an upload candidate. No execution here.
    dst=a.private_fixture_template
    assert dst==out.parent/"private-runtime.elf" and dst.is_absolute() and not dst.exists() and not dst.is_symlink()
    assert out.parent.resolve()==out.parent and not out.parent.is_symlink()
    fd=os.open(dst,os.O_CREAT|os.O_EXCL|os.O_WRONLY|os.O_NOFOLLOW,0o600)
    with os.fdopen(fd,"wb") as fp:fp.write(image)
    assert filehash(dst,MAX_IMAGE)==receipt["image_sha256"]
 finally:
  # Only owned TemporaryDirectory above removes native binaries/archives.
  # No mutation of current repository or existing release artifacts.
  pass
if __name__=="__main__":main()
