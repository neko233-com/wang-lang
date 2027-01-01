#!/usr/bin/env python3
"""Private metadata-only Linux x64 musl tool-input custody. Never executes ELF.
Reuses the exact R16 signed Rust component and Zig resource extraction routines.
"""
import base64,hashlib,importlib.util,io,json,lzma,os,re,shlex,ssl,struct,subprocess,sys,tarfile,tomllib,urllib.request
from pathlib import Path as P
if not __debug__ or not sys.flags.isolated or not sys.flags.dont_write_bytecode:
 raise SystemExit("requires nonoptimized isolated Python -I -B")
HOST="x86_64-unknown-linux-gnu"
TARGET="x86_64-unknown-linux-musl"
VERSION="1.97.0"
COMMIT="2d8144b7880597b6e6d3dfd63a9a9efae3f533d3"
BASE="scripts/maintainer-arm64-authenticated-base214.py"
BASE_GIT="75d234f9ca1185c58a25525fbd571d18d3a59596"
SECURE="scripts/maintainer-arm64-authenticated-secure-archive.py"
SECURE_GIT="841433f96d2d1b11f75e1fe4c43046e94d4a8a9d"
R4_GIT="a96769326a475aef887ba858c75a4f7e10e0a814"
ZIG_PUB="RWSGOq2NVecA2UPNdBUZykf1CCb147pkmdtYxgb3Ti+JO/wCYvhbAb/U"
def sha(b):return hashlib.sha256(b).hexdigest()
def git(b):return hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()
def canonical(x):return json.dumps(x,sort_keys=True,separators=(",",":")).encode()
def exact_module(repo,name,rel,oid):
 p=repo/rel;assert p.is_file() and not p.is_symlink()
 b=p.read_bytes();assert len(b)<=512*1024 and git(b)==oid
 spec=importlib.util.spec_from_file_location(name,p);assert spec and spec.loader
 m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def info(p,cap=512*1024*1024,empty=False):
 assert p.is_file() and not p.is_symlink() and (empty or p.stat().st_size>0) and p.stat().st_size<=cap
 h=hashlib.sha256()
 with p.open("rb") as f:
  for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
 return {"bytes":p.stat().st_size,"sha256":h.hexdigest()}
def full_tree(root,details=False):
 files={};aliases={};size=0
 for p in sorted(root.rglob("*")):
  rel=p.relative_to(root).as_posix()
  if p.is_symlink():
   alias=os.readlink(p);assert re.fullmatch(r"[-A-Za-z0-9_.+]+",alias) and alias not in (".","..")
   assert p.resolve(strict=True).is_file() and p.resolve(strict=True).parent==p.parent
   aliases[rel]=alias
  elif p.is_file():
   row=info(p,empty=True);size+=row["bytes"];assert size<=3*1024*1024*1024
   files[rel]=row
  else:assert p.is_dir()
  assert len(files)+len(aliases)<=50000
 assert files
 summary={"files":len(files),"aliases":len(aliases),"bytes":size,"map_sha256":sha(canonical({"files":files,"aliases":aliases}))}
 return (summary,files,aliases) if details else summary
def write(path,d):
 b=json.dumps(d,sort_keys=True,indent=2).encode()+b"\n";assert len(b)<=1024*1024
 path.write_bytes(b)
def arch(p,elf=False):
 b=p.read_bytes();assert 0<len(b)<=256*1024*1024
 def obj(x):
  assert len(x)>=64 and x[:7]==b"\x7fELF\x02\x01\x01" and struct.unpack_from("<HH",x,16)==(1,62),"not x64 ELF REL"
 if elf:obj(b);return {"objects":1,"special":0}
 assert b[:8]==b"!<arch>\n";i=8;n=0;special=0
 while i<len(b):
  assert i+60<=len(b);h=b[i:i+60];assert h[58:60]==b"`\n"
  name=h[:16].decode("ascii").rstrip();size=int(h[48:58].decode("ascii").strip());i+=60
  assert size>=0 and i+size<=len(b)
  raw=b[i:i+size]
  if name in ("/","//","/SYM64/"):special+=1
  else:
   if name.startswith("#1/"):nbytes=int(name[3:]);assert nbytes<len(raw);raw=raw[nbytes:]
   obj(raw);n+=1
  i+=size
  if size&1:assert i<len(b) and b[i:i+1]==b"\n";i+=1
  assert n+special<=50000
 assert i==len(b) and n>0
 return {"objects":n,"special":special}
def fetch_signed_musl_std(base,secure,row,path):
 # The historical exact helper admits only GNU host and Windows ARM64.
 # This one new route is constrained to the already GPG-verified musl std row.
 url="https://static.rust-lang.org/dist/2026-07-09/rust-std-1.97.0-x86_64-unknown-linux-musl.tar.xz"
 assert row["available"] is True and row["xz_url"]==url and re.fullmatch("[0-9a-f]{64}",row["xz_hash"])
 assert not path.exists() and not path.is_symlink()
 op=urllib.request.build_opener(base.NoRedirect(),urllib.request.ProxyHandler({}),urllib.request.HTTPSHandler(context=ssl.create_default_context()))
 import time
 total=0;h=hashlib.sha256();deadline=time.monotonic()+180
 with op.open(urllib.request.Request(url,headers={"User-Agent":"Wang-linux-http-tool-custody/1"}),timeout=45) as r,path.open("xb") as f:
  assert r.status==200 and r.geturl()==url
  declared=r.headers.get("Content-Length")
  assert declared is None or declared.isdigit() and 0<int(declared)<=secure.CAP
  while True:
   assert time.monotonic()<deadline
   b=r.read(1<<20)
   if not b:break
   total+=len(b);assert total<=secure.CAP;h.update(b);f.write(b)
 assert total>0 and (declared is None or total==int(declared)) and h.hexdigest()==row["xz_hash"]
 return {"bytes":total,"sha256":h.hexdigest()}
def signature_fetch(base,url,path):
 assert url==base.ZIG_URL+".minisig" and not path.exists()
 op=urllib.request.build_opener(base.NoRedirect(),urllib.request.ProxyHandler({}),urllib.request.HTTPSHandler(context=ssl.create_default_context()))
 with op.open(urllib.request.Request(url,headers={"User-Agent":"Wang-linux-http-tool-custody/1"}),timeout=30) as f:
  assert f.status==200 and f.geturl()==url
  b=f.read(4097);assert 0<len(b)<=4096
 path.write_bytes(b)
 lines=b.decode("ascii").splitlines();assert len(lines)==4 and lines[0].startswith("untrusted comment: ") and lines[2].startswith("trusted comment: ")
 pk=base64.b64decode(ZIG_PUB,validate=True);sig=base64.b64decode(lines[1],validate=True);global_sig=base64.b64decode(lines[3],validate=True)
 assert len(pk)==42 and pk[:2]==b"Ed" and len(sig)==74 and sig[:2]==b"ED" and sig[2:10]==pk[2:10] and len(global_sig)==64
 comment=lines[2][len("trusted comment: "):].split("\t")
 assert [x for x in comment if x.startswith("file:")]==["file:"+base.ZIG_STEM+".tar.xz"],"ZSF trusted filename mismatch"
 return {"file":info(path,4096),"key_id":pk[2:10].hex(),"trusted_file":base.ZIG_STEM+".tar.xz","algorithm":"ED"}
UBUNTU="https://archive.ubuntu.com/ubuntu/"
UBUNTU_FP="F6ECB3762474EDA9D21B7022871920D1991BC93C"
PACKAGES={"minisign":("0.11-1","universe"),"strace":("6.8-0ubuntu2","main")}
NOBLE_INRELEASE=(255850,"cdb2f31d809f589719a53c6ad15f255b27569c4059542ada282aaa21b8e164b0")
NOBLE_INDEX={
 "main/binary-amd64/Packages.xz":(1401160,"2a6a199e1031a5c279cb346646d594993f35b1c03dd4a82aaa0323980dd92451"),
 "universe/binary-amd64/Packages.xz":(15037908,"ba9057fa1b91438cc8a1d26808d00c85389fe101d0c1496254df97236405599a")}
def selected_index_rows(text):
 assert "Suite: noble" in text.splitlines() and "Codename: noble" in text.splitlines() and "Origin: Ubuntu" in text.splitlines(),"ubuntu-release-envelope"
 assert text.splitlines().count("SHA256:")==1,"ubuntu-sha256-section-count"
 sums={};active=False
 for line in text.splitlines():
  if line=="SHA256:":active=True;continue
  if active:
   if not line.startswith(" "):break
   fields=line.split()
   # Only exact selected input routes are interpreted. The signed release
   # includes unrelated legitimate metadata names such as icons-128x128@2.
   if not fields or fields[-1] not in NOBLE_INDEX:continue
   path=fields[-1]
   assert len(fields)==3 and re.fullmatch("[0-9a-f]{64}",fields[0]) and fields[1].isascii() and fields[1].isdigit(),"ubuntu-selected-index-shape"
   assert path not in sums,"ubuntu-selected-index-duplicate"
   n=int(fields[1]);assert 0<n<=40*1024*1024,"ubuntu-selected-index-size"
   sums[path]=(n,fields[0])
 assert set(sums)==set(NOBLE_INDEX),"ubuntu-selected-index-missing"
 assert sums==NOBLE_INDEX,"ubuntu-selected-index-pin"
 return sums
def selected_package_row(txt,tool,ver):
 assert tool in PACKAGES and PACKAGES[tool][0]==ver,"ubuntu-selected-package-version"
 required={"Package","Version","Architecture","Filename","Size","SHA256"};matches=[]
 for stanza in txt.split("\n\n"):
  if "Package: "+tool not in stanza.splitlines():continue
  row={}
  for line in stanza.splitlines():
   if not line or line[0].isspace():continue
   k,sep,v=line.partition(":")
   if k not in required:continue
   assert sep and v.startswith(" ") and k not in row,"ubuntu-selected-package-field-duplicate"
   row[k]=v[1:]
  assert required==set(row),"ubuntu-selected-package-field-missing"
  if row["Package"]==tool and row["Version"]==ver and row["Architecture"]=="amd64":matches.append(row)
 assert len(matches)==1,"ubuntu-selected-package-row-count"
 row=matches[0];area=PACKAGES[tool][1];name=f"{tool}_{ver}_amd64.deb"
 rel=row["Filename"]
 assert re.fullmatch(r"[-A-Za-z0-9_./+~]+",rel) and all(x not in ("",".","..") for x in rel.split("/")) and rel.startswith("pool/"+area+"/") and rel.endswith("/"+name),"ubuntu-selected-package-path"
 assert row["Size"].isascii() and row["Size"].isdigit() and 0<int(row["Size"])<=5*1024*1024,"ubuntu-selected-package-size"
 assert re.fullmatch("[0-9a-f]{64}",row["SHA256"]),"ubuntu-selected-package-digest"
 return row
def distro_fetch(base,rel,path,cap,expected=None):
 assert re.fullmatch(r"[-A-Za-z0-9_./+~]+",rel) and not rel.startswith("/") and ".." not in rel.split("/") and not path.exists(),"ubuntu-fetch-path"
 op=urllib.request.build_opener(base.NoRedirect(),urllib.request.ProxyHandler({}),urllib.request.HTTPSHandler(context=ssl.create_default_context()))
 with op.open(urllib.request.Request(UBUNTU+rel,headers={"User-Agent":"Wang-http-native-custody/1"}),timeout=30) as f:
  assert f.status==200 and f.geturl()==UBUNTU+rel,"ubuntu-fetch-authority"
  b=f.read(cap+1);assert 0<len(b)<=cap,"ubuntu-fetch-cap"
 if expected is not None:assert len(b)==expected[0] and sha(b)==expected[1],"ubuntu-fetch-exact-digest"
 path.write_bytes(b);return b
def exact_index(data,cap):
 # XZ spec allows complete concatenated streams and 4-byte stream padding.
 # The exact signed Noble main index has a nonempty CRC64 stream followed
 # by one valid empty 32-byte CRC64 stream; do not accept arbitrary junk.
 assert 0<len(data)<=40*1024*1024 and 0<cap<=192*1024*1024,"ubuntu-index-input-cap"
 magic=b"\xfd7zXZ\x00";off=0;streams=0;out=bytearray()
 while off<len(data):
  assert data[off:off+6]==magic,"ubuntu-index-xz-header-or-junk"
  streams+=1;assert streams<=64,"ubuntu-index-xz-stream-cap"
  start=off;d=lzma.LZMADecompressor(format=lzma.FORMAT_XZ,memlimit=128*1024*1024)
  try:
   while not d.eof:
    if d.needs_input:
     assert off<len(data),"ubuntu-index-truncated"
     chunk=data[off:off+65536];off+=len(chunk)
    else:chunk=b""
    out.extend(d.decompress(chunk,max_length=min(1<<20,cap+1-len(out))))
    assert len(out)<=cap,"ubuntu-index-expand-cap"
  except lzma.LZMAError:
   raise AssertionError("ubuntu-index-xz-corrupt") from None
  # The decompressor reports bytes after its validated stream footer.
  # Move back to that exact offset and interpret only format-level padding
  # or another independently validated XZ stream on the next iteration.
  off-=len(d.unused_data)
  assert start<off<=len(data) and (off-start)%4==0,"ubuntu-index-xz-stream-extent"
  assert d.check in (lzma.CHECK_CRC32,lzma.CHECK_CRC64,lzma.CHECK_SHA256),"ubuntu-index-xz-integrity-check"
  pad=off
  while off<len(data) and data[off]==0:off+=1
  assert (off-pad)%4==0,"ubuntu-index-xz-padding"
 assert streams>0 and off==len(data),"ubuntu-index-xz-eof"
 return bytes(out)
def distro_tools(base,t,missing,env):
 assert missing and set(missing)<=set(PACKAGES),"ubuntu-exact-missing-tool-set"
 d=t/"ubuntu-custody";d.mkdir(mode=0o700)
 keyring=P("/usr/share/keyrings/ubuntu-archive-keyring.gpg").resolve(strict=True);assert keyring.is_file() and keyring.is_relative_to(P("/usr/share/keyrings")),"ubuntu-keyring-file"
 ir=d/"InRelease";distro_fetch(base,"dists/noble/InRelease",ir,2*1024*1024,NOBLE_INRELEASE)
 clear=d/"Release"
 g=subprocess.run(["/usr/bin/gpgv","--keyring",str(keyring),"--status-fd","1","--output",str(clear),str(ir)],cwd=d,env=env,capture_output=True,timeout=60)
 if g.returncode:raise RuntimeError(("tool exit","gpgv",g.returncode,sha(g.stderr)))
 assert clear.is_file() and clear.stat().st_size<=2*1024*1024,"ubuntu-gpg-cleartext"
 status=g.stdout.decode("ascii").splitlines();valid=[x.split() for x in status if x.startswith("[GNUPG:] VALIDSIG ")]
 assert len(valid)==1 and valid[0][-1]==UBUNTU_FP and valid[0][2]==UBUNTU_FP,"ubuntu-gpg-primary-signer"
 assert not any(any(z in x for z in ("BADSIG","ERRSIG","REVKEYSIG","EXPKEYSIG","EXPSIG","KEYEXPIRED","NO_PUBKEY")) for x in status),"ubuntu-gpg-bad-status"
 sums=selected_index_rows(clear.read_text("utf-8"))
 paths={};receipts={}
 for tool in missing:
  ver,area=PACKAGES[tool];rel=area+"/binary-amd64/Packages.xz";size,digest=sums[rel]
  b=distro_fetch(base,"dists/noble/"+rel,d/(area+".Packages.xz"),size,(size,digest))
  txt=exact_index(b,192*1024*1024).decode("utf-8")
  row=selected_package_row(txt,tool,ver);name=f"{tool}_{ver}_amd64.deb"
  size=int(row["Size"]);deb=d/name;distro_fetch(base,row["Filename"],deb,size,(size,row["SHA256"]))
  q=subprocess.run(["/usr/bin/dpkg-deb","--fsys-tarfile",str(deb)],cwd=d,env=env,capture_output=True,timeout=30)
  if q.returncode:raise RuntimeError(("tool exit","dpkg-deb",q.returncode,sha(q.stderr)))
  assert len(q.stdout)<=16*1024*1024,"ubuntu-deb-data-cap"
  with tarfile.open(fileobj=io.BytesIO(q.stdout),mode="r:") as tar:
   wanted=[m for m in tar if m.name in ("./usr/bin/"+tool,"usr/bin/"+tool)]
   assert len(wanted)==1 and wanted[0].isfile() and 0<wanted[0].size<=8*1024*1024 and wanted[0].mode&0o111,"ubuntu-deb-executable-member"
   f=tar.extractfile(wanted[0]);assert f is not None,"ubuntu-deb-executable-read";raw=f.read(wanted[0].size+1);assert len(raw)==wanted[0].size,"ubuntu-deb-executable-extent"
  p=d/tool;p.write_bytes(raw);p.chmod(0o700);paths[tool]=p
  receipts[tool]={"version":ver,"arch":"amd64","deb":info(deb),"index_sha256":digest,"signed_filename":row["Filename"],"executable":info(p)}
 return paths,{"signer":UBUNTU_FP,"inrelease":info(ir),"release":info(clear),"keyring":info(keyring),"tools":receipts}
def probe_elf(b):
 # Actual link-only output: x86-64 ET_DYN, no dynamic loader or shared dependency.
 assert 64<=len(b)<=16*1024*1024 and b[:7]==b"\x7fELF\x02\x01\x01","probe-elf-ident"
 typ,machine,version=struct.unpack_from("<HHI",b,16)
 entry,phoff=struct.unpack_from("<QQ",b,24)
 ehsize,phsize,phnum=struct.unpack_from("<HHH",b,52)
 assert (typ,machine,version)==(3,62,1) and entry>0,"probe-not-x64-et-dyn"
 assert ehsize==64 and phsize==56 and 1<=phnum<=128 and 64<=phoff<=len(b)-56*phnum,"probe-program-header-bound"
 dynamic=[];relro=[];entryowners=0
 for i in range(phnum):
  kind,flags,off,va,pa,filesz,memsz,align=struct.unpack_from("<II6Q",b,phoff+i*56)
  assert off<=len(b) and filesz<=len(b)-off,"probe-program-file-bound"
  assert kind!=3,"probe-interpreter-present"
  if kind==1:
   assert memsz>=filesz and (flags&3)!=3,"probe-load-wx-or-size"
   if flags&5==5 and va<=entry<va+filesz:entryowners+=1
  elif kind==2:dynamic.append((off,filesz))
  elif kind==0x6474e552:relro.append((va,memsz))
 assert entryowners==1 and len(dynamic)==1 and len(relro)==1 and relro[0][1]>0,"probe-entry-dynamic-relro"
 off,size=dynamic[0];assert size>=16 and size%16==0 and size<=64*1024,"probe-dynamic-bound"
 found=False
 for i in range(off,off+size,16):
  tag,value=struct.unpack_from("<qQ",b,i)
  if tag==0:found=True;break
  assert tag!=1,"probe-needed-library"
 assert found,"probe-dynamic-null"
 return {"elf_type":typ,"machine":machine,"interpreter":False,"needed":False,"relro":True,"entry_rx_owners":entryowners}
def traced_link(rows,zigpath,output):
 # strace -v expands arrays; only complete successful execve argv is accepted.
 # Raw trace/argv/environment stays in owned scratch and is never emitted.
 candidates=[];executed=0;lld_count=0
 for line in rows:
  if line.startswith("<... execve") or "<unfinished" in line:
   raise AssertionError("trace-unfinished-or-unparsed")
  if not line.startswith(("execve(","execveat(")):continue
  assert len(line)<=256*1024 and " = " in line,"trace-row-bound-or-shape"
  if not line.endswith(" = 0"):
   assert re.search(r" = -1 [A-Z0-9]+ \(",line),"trace-exec-result-shape"
   continue
  m=re.fullmatch(r'execve\("([-A-Za-z0-9_./+]+)", (\[(?:"(?:[^"\\\x00-\x1f]|\\["\\])*"(?:, "(?:[^"\\\x00-\x1f]|\\["\\])*")*)?\]), .+\) = 0',line)
  assert m,"trace-successful-exec-argv-shape"
  assert m[1]==zigpath,"ambient-or-noncanonical-executable"
  argv=json.loads(m[2])
  assert 1<=len(argv)<=1024 and all(isinstance(a,str) and len(a)<=4096 for a in argv),"trace-argv-bound"
  assert argv[0]==zigpath,"trace-signed-zig-argv0-mismatch"
  executed+=1;assert executed<=4096,"trace-exec-count-bound"
  if len(argv)>1 and argv[1]=="ld.lld":
   lld_count+=1
   slots=[i for i,a in enumerate(argv) if a=="-o"]
   assert len(slots)==1 and slots[0]+1<len(argv),"trace-lld-output-option-shape"
   if argv[slots[0]+1]==output:candidates.append(argv[1:])
 assert executed>0,"trace-zig-not-seen"
 assert len(candidates)==1,"trace-target-lld-missing-or-ambiguous"
 return candidates[0],executed,lld_count
R7_CANONICAL_PINS={"rust_authority":"28e8c9bd32b2cbaf4c260d398c0c7a84edb7cab67a45349e771d6fdd7fc597e9","components":"d297e85540b90ea9c056ff83b2a68c02e9dacb4c10f57d885a5194b72cf46869","zig_auth":"f74ebab69851bce19eeebffe24fcd715528679170be5a946da5a9e33e94a879f","runner_tool_custody":"c8ff2442fcec6962925fcfaf73939b00005d67353ad8bb8eb1dfe1c88c80e619","host_tools":"5cc4dd2375d4de67b42e8825f3289b17240a6ef59118efb1188eeec1c44b9210","host_libraries":"593c11f018041bb7e07157ede516816fa40bddd09567a2b578e45465941fd00d","native_inputs":"11f3e8bda66d12a761297f117d5758c09de550e8e51f50fd6b1f29e66ab95c03","executed_tools":"b2ebfa2f2e406b9b05a51de62dfd2e2637d7860278d9437fe21957a0cfb50b46","rust_full_tree":"de0caae9bc31d08154d8e715bd377b70aa0768fbc87aa8d689a162b02ff223f6","zig_full_tree":"0160bd0badd275b9fd49833e04b9f391c3e180f37cc54d78679395d5f44ffc3f"}
R7_RECEIPT_SHA="da67d888f397d06ec92d136aa1a453dfbae4e133522267bd06ba5621a9f99bde"
R7_PROBE_ELF={"elf_type":3,"machine":62,"interpreter":False,"needed":False,"relro":True,"entry_rx_owners":1}
def verify_prior_receipt(result):
 for k,h in R7_CANONICAL_PINS.items():
  if k in ("rust_full_tree","zig_full_tree"):assert result[k]["map_sha256"]==h,"prior-signed-tree-drift-"+k
  else:assert sha(canonical(result[k]))==h,"prior-custody-drift-"+k
 assert result["probe_elf"]==R7_PROBE_ELF
 assert result["executed_target"] is False and result["redistribution_authorized"] is False
def materialize_authority(root,t,result,tools,paths,inputs,prefix,zigroot):
 verify_prior_receipt(result)
 rows={}
 for name,tree,expected in (("rust_tree",prefix,result["rust_full_tree"]),("zig_tree",zigroot,result["zig_full_tree"])):
  summary,files,aliases=full_tree(tree,details=True);assert summary==expected,"materialized-signed-resource-tree-drift"
  rows[name]={"root":tree.relative_to(root).as_posix(),"files":files,"aliases":aliases,"map_sha256":summary["map_sha256"]}
 records=root/"authority-records";records.mkdir(mode=0o700)
 def evidence(name,obj):
  p=records/name;write(p,obj);return {"path":p.relative_to(root).as_posix(),**info(p,8*1024*1024)}
 manifest=t/"Manifest.toml";manifestrow=info(manifest,8*1024*1024)
 assert manifestrow==result["rust_authority"]["metadata"]["Manifest.toml"]
 provenance={"rust_signed_manifest":{"path":manifest.relative_to(root).as_posix(),**manifestrow},
  "rust_signature_verification_receipt":evidence("rust-signature.json",{"authority":result["rust_authority"],"components":result["components"]}),
  "zig_official_archive_receipt":evidence("zig-signature.json",{"signature":result["zig_auth"],"tree":result["zig_full_tree"]}),
  "native_build_receipt":evidence("native-build.json",{"prior_r7_receipt_sha256":R7_RECEIPT_SHA,"native_inputs":result["native_inputs"],"actual_link":result["link_trace_identity"],"probe_elf":result["probe_elf"]}),
  "notice_custody_receipt":evidence("notice-custody.json",result["notice"])}
 selected={k:tools[k].resolve(strict=True) for k in ("zig","rustc","cargo","lld","strace","readelf","loader","bash","sh","python")}
 for k,v in inputs.items():
  selected[k]=(t/v["owned_cache_path"]).resolve(strict=True);assert info(selected[k],256*1024*1024)==v["file"]
 selected["zig_license"]=zigroot/"LICENSE";selected["musl_license"]=zigroot/"lib/libc/musl/COPYRIGHT"
 assert info(selected["zig_license"])==result["notice"]["zig"] and info(selected["musl_license"])==result["notice"]["musl"]
 tool_inputs={}
 for k,p in selected.items():
  row=info(p)
  if k in result["host_tools"]:assert row==result["host_tools"][k]["file"]
  path=str(p) if k in ("strace","readelf","loader","bash","sh","python") else p.relative_to(root).as_posix()
  tool_inputs[k]={"path":path,**row}
 authority={"format":"wang-http-stock-host-tools/1","target":TARGET,"host":HOST,"rustc_commit":COMMIT,"zig_version":"0.14.1","inputs":tool_inputs,**rows,"host_runtime":{k:v["sha256"] for k,v in result["host_libraries"].items()},"provenance":provenance}
 q=root/"ToolAuthority.json";b=canonical(authority);assert len(b)<=16*1024*1024;q.write_bytes(b)
 return q,sha(b)
def acquire_exact_parent_registry(repo,root,cargo,rustc,prefix):
 # Only locked public registry acquisition, not build/run. Native build is later offline.
 lock=repo/"Cargo.lock";raw=lock.read_bytes()
 assert sha(raw)=="2e67552dfafc8f2d357ad808226eea91906820a095392fc0b40657242b72262d"
 packages=tomllib.loads(raw.decode())["package"]
 pinned={}
 for p in packages:
  if "source" not in p:continue
  assert p["source"]=="registry+https://github.com/rust-lang/crates.io-index" and re.fullmatch("[0-9a-f]{64}",p["checksum"])
  k=p["name"]+"-"+p["version"]+".crate";assert k not in pinned;pinned[k]=p["checksum"]
 assert len(pinned)==312
 for q in (repo,*repo.parents,root,*root.parents):
  for name in ("config","config.toml"):
   p=q/".cargo"/name
   if q==repo and name=="config.toml":
    assert p.is_file() and not p.is_symlink() and git(p.read_bytes())=="91e7e944e65d2afa6e797bdcc514f8725d49fdab","exact-fetch-only-repo-config-drift"
   else:assert not p.exists() and not p.is_symlink(),"ancestor-cargo-config-refused"
 cache=root/"cargo-cache";cache.mkdir(mode=0o700)
 home=root/"cargo-home";home.mkdir(mode=0o700)
 env={"PATH":"/usr/bin:/bin","HOME":str(home),"TMPDIR":str(root/"tools/tmp"),"LC_ALL":"C","LANG":"C","TZ":"UTC","LD_LIBRARY_PATH":str(prefix/"lib"),"CARGO_HOME":str(cache),"CARGO_REGISTRIES_CRATES_IO_PROTOCOL":"sparse","RUSTC":str(rustc),"CARGO_TARGET_DIR":str(root/"unused-acquire-target"),"CARGO_NET_RETRY":"0","CARGO_HTTP_TIMEOUT":"60"}
 p=subprocess.run([str(cargo),"fetch","--locked","--target",HOST,"--target",TARGET],cwd=repo,env=env,capture_output=True,timeout=600)
 assert len(p.stdout)<=8*1024*1024 and len(p.stderr)<=8*1024*1024
 if p.returncode:raise RuntimeError(("tool exit","cargo",p.returncode,sha(p.stderr)))
 assert lock.read_bytes()==raw
 rows={};total=0
 for path in sorted((cache/"registry/cache").glob("*/*.crate")):
  row=info(path,64*1024*1024);assert path.name in pinned and row["sha256"]==pinned[path.name] and path.name not in rows,"registry-archive-identity"
  total+=row["bytes"];assert total<=256*1024*1024,"registry-archive-cap";rows[path.name]=row
 assert rows and len(rows)<=312
 total=0
 for p in cache.rglob("*"):
  assert not p.is_symlink(),"registry-cache-symlink"
  if p.is_file():total+=p.stat().st_size;assert total<=2*1024*1024*1024,"registry-cache-expanded-cap"
 for name in ("config","config.toml","credentials","credentials.toml"):assert not (cache/name).exists() and not (cache/name).is_symlink()
 write(root/"evidence"/"RegistryAcquisition.json",{"format":"wang-http-stock-locked-acquisition/1","parent_lock_sha256":sha(raw),"registry_rows":len(rows),"compressed_bytes":sum(r["bytes"] for r in rows.values()),"archive_set_sha256":sha(canonical(rows)),"stdout_sha256":sha(p.stdout),"stderr_sha256":sha(p.stderr),"no_build":True})
 return cache
def main(repo,root,producer_git=None,source_sha=None):
 assert root.is_absolute() and root.is_dir() and not root.is_symlink()
 assert sys.version_info>=(3,12)
 out=root/"evidence";out.mkdir(mode=0o700)
 stage="preflight"
 partial={}
 try:
  base=exact_module(repo,"http_signed_base",BASE,BASE_GIT)
  secure=exact_module(repo,"http_signed_secure",SECURE,SECURE_GIT)
  assert secure.HOST==HOST and secure.VERSION==VERSION and secure.COMMIT==COMMIT
  r4=exact_module(repo,"http_signed_zig",base.R4,R4_GIT)
  t=root/"tools";base.fresh(t);env=base.child_env(t)
  def run(args,cwd=t,timeout=30,cap=8*1024*1024):
   x=subprocess.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,timeout=timeout)
   assert len(x.stdout)<=cap and len(x.stderr)<=cap
   if x.returncode:raise RuntimeError(("tool exit",P(str(args[0])).name,x.returncode,sha(x.stderr)))
   return x.stdout,x.stderr
  # Refuse absent verifier before any signed distribution acquisition.
  paths={};missing=[];verifier_receipts={}
  for name,p in {"minisign":"/usr/bin/minisign","gpg":"/usr/bin/gpg","gpgv":"/usr/bin/gpgv","dpkg":"/usr/bin/dpkg","dpkg_query":"/usr/bin/dpkg-query","dpkg_deb":"/usr/bin/dpkg-deb","readelf":"/usr/bin/readelf","strace":"/usr/bin/strace","loader":"/lib64/ld-linux-x86-64.so.2","python":sys.executable,"bash":"/bin/bash","sh":"/bin/sh"}.items():
   q=P(p)
   if not q.is_file():
    if name in PACKAGES:missing.append(name);continue
    stage="missing-installed-"+name;raise RuntimeError("required installed runner tool unavailable")
   paths[name]=q.resolve(strict=True)
  for name in ("minisign","strace"):
   if name in missing:continue
   pkg=run(["/usr/bin/dpkg-query","-W","-f=${Package}\t${Version}\n",name])[0].decode("ascii").strip()
   assert re.fullmatch(name+r"\t[-A-Za-z0-9.+:~]+",pkg)
   assert not run(["/usr/bin/dpkg","-V",name])[0],"installed runner tool package differs"
   verifier_receipts[name]={"kind":"installed-runner-package","package":pkg,"file":info(paths[name])}
  if missing:
   stage="signed-ubuntu-tool-custody"
   recovered,ubuntu=distro_tools(base,t,missing,env);paths.update(recovered)
   verifier_receipts["signed-ubuntu-extraction"]=ubuntu
  # Exact loader resolution before any Rust or Zig archive acquisition.
  for name in ("minisign","strace"):
   run([paths["loader"],"--list",paths[name]])
  pkg=verifier_receipts
  stage="signed-rust"
  auth=base.rust_authority(t)
  signed=tomllib.loads((t/"Manifest.toml").read_text())
  prefix=t/"prefix";prefix.mkdir(mode=0o700);components={}
  for pkgname,triple,comp in (("rustc",HOST,"rustc"),("cargo",HOST,"cargo"),("rust-std",HOST,"rust-std-"+HOST),("rust-std",TARGET,"rust-std-"+TARGET)):
   row=signed["pkg"][pkgname]["target"][triple];stem=pkgname+"-"+VERSION+"-"+triple
   assert row["available"] is True and row["xz_url"]=="https://static.rust-lang.org/dist/2026-07-09/"+stem+".tar.xz"
   raw=t/(stem+".tar.xz")
   if triple==TARGET:
    assert pkgname=="rust-std";fetch_signed_musl_std(base,secure,row,raw)
   else:secure.fetch_component(base,row["xz_url"],row["xz_hash"],raw)
   components[stem]=secure.component(base,raw,stem,comp,prefix);raw.unlink()
  rusttree=full_tree(prefix)
  env["LD_LIBRARY_PATH"]=str(prefix/"lib")
  stage="signed-zig"
  sig=t/"zig.minisig";signature=signature_fetch(base,base.ZIG_URL+".minisig",sig)
  archive=t/(base.ZIG_STEM+".tar.xz")
  base.fetch(base.ZIG_URL,archive,base.ZIG_BYTES,base.ZIG_SHA,base.ZIG_BYTES)
  verify=run([paths["minisign"],"-V","-H","-m",archive,"-x",sig,"-P",ZIG_PUB],timeout=60)
  signature["verifier_package"]=pkg;signature["verifier_sha256"]=info(paths["minisign"])["sha256"]
  signature["verification_stdout_sha256"]=sha(verify[0]);signature["verification_stderr_sha256"]=sha(verify[1])
  zigroot=t/"zig";zr=base.tool_unpack(archive,zigroot,base.ZIG_STEM,"zig",r4,base.MAX_TOOL_EXPANDED);base.tool_tree_identity(zigroot,zr)
  zigtree=full_tree(zigroot);archive.unlink()
  zig=zigroot/"zig";rustc=prefix/"bin/rustc";cargo=prefix/"bin/cargo";lld=prefix/"lib/rustlib"/HOST/"bin/rust-lld"
  stage="host-tool-mapping"
  tools={**paths,"zig":zig,"rustc":rustc,"cargo":cargo,"lld":lld}
  runtime={};toolrows={}
  for name,p in tools.items():
   elf=run([paths["readelf"],"-l","-d",p])[0].decode("ascii")
   mapped={}
   if "Requesting program interpreter" in elf:
    assert "/lib64/ld-linux-x86-64.so.2" in elf
    listing=run([paths["loader"],"--list",p])[0].decode("ascii")
    for line in listing.splitlines():
     line=line.strip()
     if re.fullmatch(r"linux-vdso\.so\.1 \(0x[0-9a-f]+\)",line):continue
     m=re.fullmatch(r"(?:\S+ => )?(/\S+) \(0x[0-9a-f]+\)",line);assert m
     q=P(m[1]).resolve(strict=True);assert q.is_relative_to(prefix) or q.is_relative_to(zigroot) or q.is_relative_to(P("/usr/lib/x86_64-linux-gnu"))
     row=info(q);mapped[str(q.relative_to(root)) if q.is_relative_to(root) else str(q)]=row
     if not q.is_relative_to(root):runtime[str(q)]=row
    assert mapped
   toolrows[name]={"file":info(p),"maps":mapped,"elf_sha256":sha(elf.encode())}
  rv=run([rustc,"-Vv"])[0].decode();cv=run([cargo,"-Vv"])[0].decode();zv=run([zig,"version"])[0].decode().strip();lv=run([lld,"-flavor","gnu","--version"])[0].decode().strip()
  assert "commit-hash: "+COMMIT in rv.splitlines() and "host: "+HOST in rv.splitlines() and cv.startswith("cargo "+VERSION+" ") and zv=="0.14.1" and "LLD" in lv
  partial.update({"rust_authority":sha(canonical(auth)),"rust_components":sha(canonical(components)),"rust_tree":rusttree["map_sha256"],"zig_signature":sha(canonical(signature)),"zig_tree":zigtree["map_sha256"],"verifier_custody":sha(canonical(verifier_receipts)),"host_tools":sha(canonical(toolrows)),"host_libraries":sha(canonical(runtime))})
  stage="zig-link-command"
  probe=t/"probe.c";probe.write_text("int main(void) { return 0; }\n")
  trace=t/"link-exec";exe=t/"probe-static-pie"
  args=[str(zig),"cc","-target","x86_64-linux-musl","-static","-fPIE","-pie","-lunwind","-O2","-v",str(probe),"-o",str(exe)]
  x=run([paths["strace"],"-ff","-qq","-v","-s","4096","-e","trace=execve,execveat","-o",trace,*args],timeout=600)
  partial.update({"link_stdout":sha(x[0]),"link_stderr":sha(x[1])})
  # Link-only actual compiler output. Never execute the resulting ELF.
  stage="zig-link-output"
  assert exe.is_file() and info(exe,16*1024*1024),"missing-or-invalid-link-output"
  partial["probe"]=info(exe,16*1024*1024)["sha256"]
  stage="zig-link-trace-bounds"
  traces=sorted(t.glob(trace.name+".*"));assert traces and len(traces)<=4096 and sum(p.stat().st_size for p in traces)<=64*1024*1024,"trace-count-or-size"
  partial["trace_set"]=sha(canonical([info(p,64*1024*1024,empty=True) for p in traces]))
  stage="zig-link-trace-parse"
  # Confirm executable's real absolute identity before trusting traced argv.
  assert zig.resolve(strict=True)==zig,"signed-zig-path-not-canonical"
  def trace_rows():
   for p in traces:
    with p.open("r",encoding="utf-8") as stream:
     for line in stream:yield line.rstrip("\n")
  link,exec_count,lld_count=traced_link(trace_rows(),str(zig),str(exe))
  executed={"zig":info(zig)}
  partial["executed_tools"]=sha(canonical(executed))
  stage="zig-link-argv"
  partial["link_argv"]=sha(canonical(link))
  # Verbose is corroborating metadata, never the selecting authority.
  verbose=(x[0]+b"\n"+x[1]).decode("utf-8")
  matching_verbose=sum(line==" ".join(link) for line in verbose.splitlines())
  trace_identity={"source":"signed-zig-successful-execve","exec_count":exec_count,"lld_count":lld_count,"selected_count":1,"verbose_exact_count":matching_verbose,"trace_sha256":partial["trace_set"],"argv_sha256":partial["link_argv"]}
  assert "-static" in link,"lld-static-missing"
  assert "-pie" in link,"lld-pie-missing"
  assert "elf_x86_64" in link,"lld-machine-missing"
  assert str(exe) in link,"lld-output-path-mismatch"
  stage="zig-probe-static-pie-elf"
  probe_identity=probe_elf(exe.read_bytes())
  inputs={}
  for label,basename in (("crt","rcrt1.o"),("libc","libc.a"),("compiler_rt","libcompiler_rt.a"),("unwind","libunwind.a")):
   stage="zig-native-"+label+"-selection"
   selected=[P(a) for a in link if P(a).name==basename]
   assert len(selected)==1,("missing/ambiguous actual native link input",basename)
   p=selected[0];stage="zig-native-"+label+"-path"
   assert p.is_absolute() and p.resolve(strict=True)==p and (p.is_relative_to(t/"global") or p.is_relative_to(t/"local")),"native-input-path-not-owned-canonical"
   stage="zig-native-"+label+"-identity"
   row=info(p,256*1024*1024);partial["native_"+label]=row["sha256"]
   stage="zig-native-"+label+"-archive"
   inputs[label]={"file":row,"archive_members":arch(p,label=="crt"),"name":p.name,"owned_cache_path":p.relative_to(t).as_posix()}
  # Check exact unchanged authenticated resource trees after actual link.
  stage="zig-resource-recheck"
  base.tool_tree_identity(zigroot,zr);assert rusttree==full_tree(prefix) and zigtree==full_tree(zigroot),"resource-tree-changed"
  stage="notice"
  musl=[p for p in zigroot.glob("lib/libc/musl/COPYRIGHT") if p.is_file() and not p.is_symlink()]
  assert len(musl)==1,"exact musl notice source"
  notice={"zig":info(zigroot/"LICENSE",1024*1024),"musl":info(musl[0],1024*1024),"rust_copyright":info(prefix/"share/doc/rust/COPYRIGHT-library.html",1024*1024),"rust_licenses":{p.name:info(p,1024*1024) for p in sorted((prefix/"share/doc/rust/licenses").glob("*.txt"))}}
  assert notice["rust_licenses"]
  result={"format":"wang-http-linux-x64-tool-custody-observation/1","target":TARGET,"host":HOST,"rust_authority":auth,"components":components,"rust_full_tree":rusttree,"zig_auth":signature,"zig_selected_tree":zr,"zig_full_tree":zigtree,"versions":{"rustc":rv.strip(),"cargo":cv.strip(),"zig":zv,"lld":lv},"host_tools":toolrows,"runner_tool_custody":verifier_receipts,"host_libraries":runtime,"native_inputs":inputs,"executed_tools":executed,"link_argv_sha256":sha(canonical(link)),"link_trace_identity":trace_identity,"probe_sha256":info(exe)["sha256"],"probe_elf":probe_identity,"notice":notice,"executed_target":False,"redistribution_authorized":False}
  if producer_git is None:
   write(out/"ToolCustody.json",result)
  else:
   stage="provider-materialize-authority"
   q,h=materialize_authority(root,t,result,tools,paths,inputs,prefix,zigroot)
   write(out/"ToolCustody.json",result)
   stage="provider-registry-acquisition"
   cache=acquire_exact_parent_registry(repo,root,cargo,rustc,prefix)
   stage="provider-load"
   producer=exact_module(repo,"http_linux_stock_producer","scripts/build-aot-linux-http-stock-local.py",producer_git)
   try:producer.main(["--tool-authority",str(q),"--tool-authority-sha256",h,"--source-sha256",source_sha,"--cargo-home",str(cache),"--output",str(root/"provider-output")])
   except Exception:
    stage=producer.PROGRESS
    raise
 except Exception as e:
  # Public receipt only fixed stage, error class. No raw command/path/log.
  detail={"reason":"guard-refused"}
  if e.args:
   a=e.args[0]
   if isinstance(a,str) and re.fullmatch(r"[A-Za-z0-9 ._+:-]{1,120}",a):detail["reason"]=a
   elif isinstance(a,tuple) and a:
    if a[0] in ("tool exit","tool failed") and len(a)==4 and isinstance(a[1],str) and re.fullmatch(r"[-A-Za-z0-9_.+]{1,64}",a[1]) and isinstance(a[2],int) and re.fullmatch("[0-9a-f]{64}",a[3]):
     detail={"reason":"tool-exit","tool":a[1],"exit":a[2],"stderr_sha256":a[3]}
    elif a[0]=="missing/ambiguous actual native link input" and len(a)==2 and a[1] in ("rcrt1.o","libc.a","libcompiler_rt.a","libunwind.a"):
     detail={"reason":"missing-native-link-input-"+a[1]}
    elif a[0] in ("tool mismatch","provenance record drift","authenticated tree drift","ordinary source drift","missing include","unpacked source differs","tool resource execution","unapproved generated host executable","unadmitted host executable","unadmitted host loader library","unattributed executed build script"):
     detail={"reason":a[0]} # fixed safe role only, never raw argv or paths
  write(out/"ToolFailure.json",{"format":"wang-http-linux-x64-tool-custody-failure/1","stage":stage,"error_type":type(e).__name__,"detail":detail,"partial_sha256":partial,"executed_target":False})
  raise SystemExit("private tool custody failed; see bounded stage receipt") from None
if __name__=="__main__":
 assert len(sys.argv)==5 and re.fullmatch("[0-9a-f]{40}",sys.argv[3]) and re.fullmatch("[0-9a-f]{64}",sys.argv[4])
 main(P(sys.argv[1]).resolve(strict=True),P(sys.argv[2]),sys.argv[3],sys.argv[4])
