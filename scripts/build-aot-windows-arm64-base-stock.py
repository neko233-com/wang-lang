"""Private maintainer ARM64 PE compaction; no asset or import admission implied."""
import struct,hashlib
PAGE=4096; ALIGN=512; CAP=4*1024*1024; MAX=32*1024*1024; SLOTS=('.wangrx','.wangro','.wangrw','.wangrel')
def check(x,msg):
 if not x:raise ValueError(msg)
def rd(b,f,p):check(0<=p<=len(b)-struct.calcsize(f),'read bounds');return struct.unpack_from(f,b,p)
def wr(b,f,p,*v):check(0<=p<=len(b)-struct.calcsize(f),'write bounds');struct.pack_into(f,b,p,*v)
def u16(b,p):return rd(b,'<H',p)[0]
def u32(b,p):return rd(b,'<I',p)[0]
def u64(b,p):return rd(b,'<Q',p)[0]
def align(n,a):check(a>0 and a&(a-1)==0,'alignment');return(n+a-1)&-a
def sha(b):return hashlib.sha256(b).hexdigest()
def z(b,p,end=None):end=len(b) if end is None else end;check(0<=p<end<=len(b),'name range');q=b.find(b'\0',p,end);check(0<q-p<=255,'name terminator');return b[p:q].decode('ascii')

class Pe:
 def __init__(self,b):
  self.b=b;check(0<len(b)<=MAX and b[:2]==b'MZ','DOS/range');p=u32(b,0x3c);o=p+24
  check(b[p:p+4]==b'PE\0\0' and u16(b,p+4)==0xaa64,'AA64 only')
  check(u32(b,p+12)==u32(b,p+16)==0 and u16(b,p+20)==240,'stripped COFF/optional header')
  check(u16(b,o)==0x20b and u16(b,o+68)==3 and u16(b,o+70)&0x160==0x160 and u32(b,o+32)==PAGE and u32(b,o+36)==ALIGN and u32(b,o+108)==16,'PE32+ console/ASLR/NX/alignment')
  self.pe=p;self.opt=o;self.header=u32(b,o+60);self.base=u64(b,o+24);self.image=u32(b,o+56);n=u16(b,p+6)
  check(0<n<=32 and o+240+40*n<=self.header<=len(b) and self.header%ALIGN==0,'header')
  self.sec={};ranges=[];virtual=[]
  for i in range(n):
   q=o+240+40*i;name=b[q:q+8].split(b'\0',1)[0].decode('ascii');vs,va,ln,raw,_,_,nr,nl,ch=rd(b,'<IIIIIIHHI',q+8)
   check(name not in self.sec and vs>0 and va>=self.header and va%PAGE==0 and va+align(max(vs,ln),PAGE)<=self.image and ch&0xa0000000!=0xa0000000 and nr==nl==0,'section bounds/rights')
   check((ln==raw==0) or (ln>0 and raw>=self.header and raw%ALIGN==ln%ALIGN==0 and raw+ln<=len(b)),'raw bounds')
   if ln:ranges.append((raw,raw+ln))
   virtual.append((va,va+align(max(vs,ln),PAGE)));self.sec[name]=(q,vs,va,ln,raw,ch)
  prev=self.header
  for a,z in sorted(ranges):check(a>=prev and not any(b[prev:a]),'raw overlap/nonzero gap');prev=z
  check(prev==len(b),'overlay');prev=0
  for a,z in sorted(virtual):check(a>=prev,'virtual overlap');prev=z
  for i in range(16):
   r,n=self.dir(i)
   if i in (1,3,5,9,12):check(r>0 and n>0,'required directory');self.off(r,n)
   else:check(r==n==0,'unadmitted directory')
 def dir(self,i):return rd(self.b,'<II',self.opt+112+8*i)
 def off(self,r,n):
  rows=[s for s in self.sec.values() if s[2]<=r and r+n<=s[2]+s[3]];check(len(rows)==1,'RVA outside raw section');return rows[0][4]+r-rows[0][2]
 def directory(self,i):r,n=self.dir(i);p=self.off(r,n);return self.b[p:p+n]
 def name(self,r):
  start=self.off(r,1);end=next(s[4]+s[3] for s in self.sec.values() if s[4]<=start<s[4]+s[3]);return z(self.b,start,end)
 def relocs(self):
  data=self.directory(5);out=set();at=0
  while at<len(data):
   page,n=rd(data,'<II',at);check(page%PAGE==0 and 8<=n<=len(data)-at and n%4==0,'relocation block')
   for pos in range(at+8,at+n,2):
    v=u16(data,pos)
    if not v:continue
    check(v>>12==10 and (v&4095)+8<=PAGE,'DIR64 only');r=page+(v&4095);self.off(r,8);check(r not in out,'duplicate relocation');out.add(r)
   at+=n
  return out

def imports(p):
 b=p.b;r,n=p.dir(1);start=p.off(r,n);rows=set();count=0
 for q in range(start,start+n,20):
  check(q+20<=start+n and count<=64,'import descriptors');ilt,ts,fw,d,iat=rd(b,'<IIIII',q)
  if not any((ilt,ts,fw,d,iat)):check(q+20==start+n,'import terminator');return rows
  check(ts==fw==0 and ilt and d and iat,'named unbound imports');dll=p.name(d);check(dll.endswith('.dll'),'DLL name');count+=1
  k=0
  while True:
   v=u64(b,p.off(ilt+k*8,8));check(v==u64(b,p.off(iat+k*8,8)),'IAT/ILT mismatch')
   if not v:break
   check(v<2**32 and len(rows)<512,'ordinal/range');sym=p.name(v+2);row=dll+'!'+sym;check(row not in rows,'duplicate import');rows.add(row);k+=1
 raise ValueError('missing import terminator')

def compact(b,expected_imports,export_names):
 p=Pe(b);check(expected_imports and imports(p)==set(expected_imports) and len(expected_imports)==len(set(expected_imports)),'reviewed exact import set')
 check(0<len(export_names)<=1024 and len(set(export_names))==len(export_names),'reviewed exports')
 _,vs,va,ln,raw,ch=p.sec['.wangmap'];check(vs==16+8*len(export_names) and ln>=vs and ch&0xe0000000==0x40000000 and u64(b,raw)==0x00314d50474e4157 and u64(b,raw+8)==len(export_names),'map bounds')
 _,textvs,textva,_,_,_=p.sec['.text'];targets=[u64(b,raw+16+8*i)-p.base for i in range(len(export_names))];check(all(textva<=x<textva+textvs and x%4==0 for x in targets) and len(set(targets))==len(targets),'exact map RX targets')
 fixes=p.relocs();check(all(va+16+8*i in fixes for i in range(len(export_names))),'map DIR64 authority');out=bytearray(b[:p.header]);wr(out,'<I',p.pe+8,0);wr(out,'<I',p.opt+64,0);code=data=0
 for name,(q,vs,va,ln,raw,ch) in p.sec.items():
  if not ln:continue
  payload=b[raw:raw+ln]
  if name in SLOTS:
   check(vs==ln==CAP and ch&0xe0000000=={'.wangrx':0x60000000,'.wangro':0x40000000,'.wangrw':0xc0000000,'.wangrel':0x40000000}[name],'slot contract')
   check(payload[:4]==b'\0\0\x20\xd4' and not any(payload[4:]) if name=='.wangrx' else not any(payload),'slot sentinel');payload=payload[:PAGE]
  dest=align(len(out),ALIGN);out.extend(bytes(dest-len(out)));out.extend(payload);wr(out,'<II',q+16,len(payload),dest)
  if ch&0x20:code+=len(payload)
  if ch&0x40:data+=len(payload)
 wr(out,'<II',p.opt+4,code,data);q=Pe(bytes(out));check(set(SLOTS)<=set(q.sec) and q.image==p.image and q.base==p.base,'virtual image unchanged')
 for name,s in p.sec.items():
  t=q.sec[name];check((s[1],s[2],s[5])==(t[1],t[2],t[5]),'section rights/RVA changed')
  if s[3]:check(q.b[t[4]:t[4]+t[3]]==b[s[4]:s[4]+t[3]],'retained bytes changed')
 for i in (1,3,5,9,12):check(q.dir(i)==p.dir(i) and q.directory(i)==p.directory(i),'directory changed')
 check(imports(q)==set(expected_imports) and p.relocs()==q.relocs(),'import/relocation set changed');return bytes(out)

# Maintainer-time only; ordinary stock compilation never runs this C/LLVM path.
import argparse,json,os,re,subprocess,time
from pathlib import Path
P=Path
RECEIPT='0d2c0dc451fd5756c210d22d2cbd8fa7ad7b0be9c93d65fc46319364d589b6d3'
WS2='c29ffe17fa4b934cf16f78b26d6a8cacb9de3a3179404b6055a79dc282eeca5e'
WS2_RECEIPT='b3cea2d17959faea5b33bfd983c2562913acd210c4e20740528254f6ff8784d4'
STEM='runtime-arm64-windows-base'
SOURCE='crates/wang-aot/src/'
RENDERER='scripts/build-aot-windows-arm64-base-stock.py'
ROOTS=('win_arm64_base_runtime.c','win_arm64_base_slots.S','runtime_types.c','sync_runtime.c','log_runtime.c')
EXPORTS=SOURCE+'win_arm64_base_exports.txt';MAP=SOURCE+'win_arm64_base_map.inc';IMPORTS=SOURCE+'win_arm64_base_imports.txt'
def file(path,limit=32*1024*1024):
 check(path.is_file() and not path.is_symlink() and 0<path.stat().st_size<=limit,'nonregular/bounded input: '+str(path));return path.read_bytes()
def digest(path):
 check(path.is_file() and not path.is_symlink(),'nonregular digest input');h=hashlib.sha256()
 with path.open('rb') as f:
  for b in iter(lambda:f.read(1024*1024),b''):h.update(b)
 return h.hexdigest()
def json_write(p,v):
 with p.open('x',encoding='utf-8') as f:f.write(json.dumps(v,indent=2,sort_keys=True)+'\n')
def safe_rows(b):
 a=b.decode('ascii').splitlines();check(0<len(a)<=1024 and len(set(a))==len(a) and a==sorted(a) and b==('\n'.join(a)+'\n').encode('ascii'),'noncanonical exact rows');return a
def source_snapshot(repo,seal=False):
 source={};todo=list(ROOTS);seen=set()
 while todo:
  n=todo.pop();check(bool(re.fullmatch(r'[A-Za-z0-9_.-]+',n)) and n not in ('.','..'),'quoted include path')
  if n in seen:continue
  seen.add(n);name=SOURCE+n;path=repo/name;check(path.resolve().is_relative_to(repo),'external source');b=file(path,16*1024*1024);source[name]=b;todo.extend(re.findall(r'^\s*#\s*include\s*"([^"\n]+)"',b.decode('utf-8'),re.M))
 for name in (EXPORTS,RENDERER,'LICENSE',*((IMPORTS,) if seal else ())):source[name]=file(repo/name,16*1024*1024)
 check(MAP in source,'missing exact typed map source');names=safe_rows(source[EXPORTS]);check(all(re.fullmatch(r'wang_[A-Za-z0-9_]+',n) for n in names),'typed compiler runtime symbols only');expected=('.quad '+str(len(names))+'\n'+''.join('.quad '+n+'\n' for n in names)).encode();check(source[MAP]==expected,'ordered typed export map mismatch');return source,names

def custody(boot,ws2):
 b=file(boot/'win-arm64-bootstrap-receipt.json',1024*1024);check(sha(b)==RECEIPT,'bootstrap receipt hash');r=json.loads(b);original=boot/'win-arm64-bootstrap';selected=file(original/'selected-link.json',1024*1024);check(sha(selected)==r['selected_invocation_sha256'],'selected exact driver invocation');tools={P(k):v for k,v in r['tools'].items()};check(all(digest(p)==h for p,h in tools.items()),'tool/source notice pin');zig=next(p for p in tools if p.name=='zig');lld=next(p for p in tools if p.name=='rust-lld');llvm=next(p for p in tools if p.name=='libLLVM.dylib');held={};ordered={}
 for name,row in r['inputs'].items():
  src=original/row['source'];path=original/'inputs'/name;check(src.resolve().is_relative_to(original) and path.resolve().is_relative_to(original) and digest(src)==digest(path)==row['sha256'] and path.stat().st_size==row['bytes'] and row['native_members']>0,'native archive custody');held[str(src)]=path;ordered[name]={'sha256':row['sha256'],'bytes':row['bytes'],'native_members':row['native_members']}
 check(sha(file(ws2/'custody.json',1024*1024))==WS2_RECEIPT,'Winsock receipt');wpath=ws2/'ws2_32.lib';wr=json.loads(file(ws2/'custody.json',1024*1024));check(digest(wpath)==WS2==wr['sha256'] and wr['native_members']==200 and wpath.stat().st_size==wr['bytes'],'Winsock custody');ordered['ws2_32.lib']={k:wr[k] for k in ('sha256','bytes','native_members')}
 args=json.loads(selected);check(args[0]=='lld-link','selected linker flavor');replay=[];count=0;consumed=set()
 for a in args[1:]:
  if a in held:
   check(a not in consumed,'selected duplicate archive');consumed.add(a)
   if P(a).name=='probe.obj':replay.append(None);count+=1
   else:replay.append(str(held[a]))
  elif a in ('-DEBUG','-BREPRO') or a.startswith(('-PDB:','-PDBALTPATH:','-OUT:','-IMPLIB:')):continue
  else:
   check(a in {'-lldmingw','-ERRORLIMIT:0','-NOLOGO','-MLLVM:-float-abi=hard','-STACK:16777216','-BASE:5368709120','-BUILD-ID:NO','-MACHINE:ARM64','-nxcompat','-ALTERNATENAME:__image_base__=__ImageBase'},'unreviewed selected flag: '+a);replay.append(a)
 check(count==1 and consumed==set(held),'selected native input graph');replay.append(str(wpath));replay.extend(['/nodefaultlib','/opt:ref','/dynamicbase','/nxcompat','/subsystem:console','/entry:mainCRTStartup','/timestamp:0']);return zig,lld,llvm,replay,ordered,tools

def verify_replay_inputs(replay,archives):
 for a in replay:
  if a is None or a in {"/nodefaultlib","/opt:ref","/dynamicbase","/nxcompat","/subsystem:console","/entry:mainCRTStartup","/timestamp:0"} or not P(a).is_absolute():continue
  path=P(a);name=path.name;check(name in archives and digest(path)==archives[name]['sha256'] and path.stat().st_size==archives[name]['bytes'],'replay input custody drift')

def bind_map(p,names,mapfile):
 entries={}
 for line in file(mapfile,16*1024*1024).decode('utf-8').splitlines():
  m=re.match(r'^\s+[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}\s+(\S+)\s+([0-9A-Fa-f]{16})\s+(\S+)',line)
  if m and m[1] in names:
   check(m[1] not in entries and P(m[3]).name in {n+'.obj' for n in ROOTS},'unqualified defining object');entries[m[1]]=int(m[2],16)
 check(set(entries)==set(names),'missing exact linked runtime exports');sec=p.sec['.wangmap'];check(sec[1]==16+8*len(names) and sec[3]>=sec[1],'map range');check(all(u64(p.b,sec[4]+16+8*i)==entries[n] for i,n in enumerate(names)),'ordered typed map address mismatch')
 return entries

def pdata(p):
 data=p.directory(3);check(len(data)%8==0 and data,'ARM64 exception table');prev=0
 for begin,unwind in struct.iter_unpack('<II',data):
  check(begin%4==0 and begin>=prev,'ARM64 overlapping/unsorted runtime exception ranges');kind=unwind&3
  if kind==0:
   h=u32(p.b,p.off(unwind,4));check((h>>18)&3==0,'ARM64 unwind version');count=(h>>22)&31;words=(h>>27)&31;header=4
   if count==words==0:
    ext=u32(p.b,p.off(unwind+4,4));check(ext>>24==0,'ARM64 extended unwind header');count=ext&65535;words=(ext>>16)&255;header=8
   check(words>0,'empty ARM64 unwind codes');total=header+(count*4 if h&(1<<21)==0 else 0)+words*4;check(any(va<=unwind and unwind+total<=va+ln and ch&0xe0000000==0x40000000 for _,vs,va,ln,raw,ch in p.sec.values()),'runtime xdata readonly ownership');length=(h&0x3ffff)*4
  elif kind in (1,2):length=((unwind>>2)&0x7ff)*4
  else:raise ValueError('reserved runtime unwind format')
  prev=begin+length;check(length>0 and any(ch&0xe0000000==0x60000000 and va<=begin and prev<=va+vs for _,vs,va,ln,raw,ch in p.sec.values()),'runtime exception RX extent')
 return len(data)//8

def raw_pair(work,names):
 a=file(work/'raw1.exe');b=file(work/'raw2.exe');check(a==b,'repeat raw linker outputs differ');p=Pe(a);rows=sorted(imports(p));check(0<len(rows)<=512,'named import rows');maps=[bind_map(p,names,work/f'raw{i}.map') for i in (1,2)];check(maps[0]==maps[1],'link map address mismatch');count=pdata(p);fixed=compact(a,rows,names);check(fixed==compact(b,rows,names),'repeat compact outputs differ');return a,fixed,rows,count

def inspect(repo,work,inputs):
 zig,lld,llvm,replay,archives,tools=inputs;check(not work.exists(),'private work already exists');work.mkdir(mode=0o700);c=work/'src';c.mkdir(mode=0o700);source,names=source_snapshot(repo)
 for k,b in source.items():
  if k.startswith(SOURCE):(c/P(k).name).write_bytes(b)
 for n in ('home','tmp','local','global'):(work/n).mkdir(mode=0o700)
 env={'PATH':'/usr/bin:/bin','HOME':str(work/'home'),'TMPDIR':str(work/'tmp'),'LANG':'C','LC_ALL':'C','ZIG_LOCAL_CACHE_DIR':str(work/'local'),'ZIG_GLOBAL_CACHE_DIR':str(work/'global'),'SOURCE_DATE_EPOCH':'0','DYLD_LIBRARY_PATH':str(llvm.parent)};deadline=time.monotonic()+120
 def run(args,log):
  left=deadline-time.monotonic();check(left>0,'render deadline');p=subprocess.run(list(map(str,args)),cwd=c,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=left);(work/log).write_bytes(p.stdout);check(p.returncode==0,f'{log}: failed: {p.stdout[-3000:]!r}')
 flags=[zig,'cc','-target','aarch64-windows-gnu','-O2','-std=c11','-ffreestanding','-fno-builtin','-fno-stack-protector','-ffunction-sections','-fdata-sections','-g0','-DWANG_FREESTANDING','-Werror=implicit-function-declaration','-fms-extensions','-ffile-prefix-map='+str(work)+'=/wang/build'];objects=[]
 for name in ROOTS:
  obj=work/(name+'.obj');objects.append(str(obj));args=[zig,'cc','-target','aarch64-windows-gnu','-g0'] if name.endswith('.S') else flags+(['-include','stddef.h'] if name=='runtime_types.c' else []);run(args+['-c',name,'-o',obj],name+'.log');check(file(obj)[:2]==b'\x64\xaa','native AA64 source object')
 link=[]
 for a in replay:link.extend(objects if a is None else [a])
 for i in (1,2):run([lld,'-flavor','link',*link,'/out:'+str(work/f'raw{i}.exe'),'/map:'+str(work/f'raw{i}.map'),'/verbose'],f'link{i}.log')
 raw,image,rows,exception_rows=raw_pair(work,names);check(source_snapshot(repo)[0]==source,'source drift');check(all(digest(p)==h for p,h in tools.items()),'tool drift');verify_replay_inputs(replay,archives);json_write(work/'observed-imports.json',rows);json_write(work/'inspect.json',{'scope':'diagnostic only; separate reviewed exact source import allowlist needed before release custody','source_sha256':{n:sha(b) for n,b in source.items()},'raw_sha256':sha(raw),'compact_sha256':sha(image),'raw_bytes':len(raw),'compact_bytes':len(image),'map_sha256':{str(i):digest(work/f'raw{i}.map') for i in (1,2)},'archive_inputs':archives,'object_sha256':{P(n).name:digest(P(n)) for n in objects},'exception_rows':exception_rows,'repeat_equal':True});print('diagnostic only:',sha(image),len(image),len(rows),exception_rows)

def seal(repo,work,inputs):
 zig,lld,llvm,replay,archives,tools=inputs;source,names=source_snapshot(repo,True);expected=safe_rows(source[IMPORTS]);old=json.loads(file(work/'inspect.json',1024*1024));check(old['repeat_equal'] is True and old['archive_inputs']==archives and old['source_sha256']=={n:sha(b) for n,b in source.items() if n!=IMPORTS},'diagnostic source/input drift');check(all(digest(work/f'raw{i}.map')==old['map_sha256'][str(i)] for i in (1,2)),'diagnostic link map drift');check(all(digest(work/n)==h for n,h in old['object_sha256'].items()),'diagnostic objects drift');raw,image,rows,n=raw_pair(work,names);check(sha(raw)==old['raw_sha256'] and sha(image)==old['compact_sha256'] and expected==rows,'exact reviewed imports/diagnostic output mismatch')
 notice=b'Wang optional Windows ARM64 base profile: maintainer-built freestanding runtime, Zig 0.14.1 and MinGW GNU CRT/compiler_rt; Windows OS named imports recorded separately. No Windows SDK stubs or external user compiler shipped.\n\n'
 for label,k in [('Wang MIT','LICENSE'),('Zig distribution MIT',None),('MinGW distribution COPYING',None)]:
  b=source[k] if k else file(zig.parent/('LICENSE' if label.startswith('Zig') else 'lib/libc/mingw/COPYING'),4*1024*1024);notice+=('--- '+label+' ---\n').encode()+b+b'\n\n'
 manifest=''.join(sha(source[n])+'  '+n+'\n' for n in sorted(source)).encode();receipt={'kind':'official-win-arm64-base-template','target':'aarch64-pc-windows-msvc','format':'PE32+/ARM64','provider_abi':'wang-win-arm64-base-v1','asset_sha256':sha(image),'asset_bytes':len(image),'source_manifest_sha256':sha(manifest),'notices_sha256':sha(notice),'exports_sha256':sha(source[EXPORTS]),'imports_sha256':sha(source[IMPORTS]),'slots_bytes_each':CAP,'raw_seed_bytes_each':PAGE,'repeat_link_equal':True,'remapped_build_paths':True,'sdk_stubs_redistributed':False,'bootstrap_receipt_sha256':RECEIPT,'winsock_receipt_sha256':WS2_RECEIPT,'archive_inputs':archives,'runtime_exception_rows':n,'runtime_import_rows':len(rows),'typed_export_rows':len(names),'raw_template_sha256':sha(raw),'tool_inputs':{p.name:h for p,h in tools.items()},'scope':'structurally validated maintainer PE template; native OS execution qualification separate'}
 out=work/'sealed';out.mkdir(mode=0o700)
 for name,b in [(STEM+'.exe',image),(STEM+'.sha256',(sha(image)+'\n').encode()),(STEM+'.sources',manifest),('stock-windows-arm64-NOTICES.txt',notice)]:
  with (out/name).open('xb') as f:f.write(b)
 json_write(out/(STEM+'.release.json'),receipt);print('sealed private candidate',sha(image),len(image))


def main():
 os.umask(0o077);a=argparse.ArgumentParser(description='Maintainer-only exact Windows ARM64 stock base profile renderer');a.add_argument('--phase',choices=('inspect','seal'),required=True);a.add_argument('--repo',type=P,required=True);a.add_argument('--work',type=P,required=True);a.add_argument('--bootstrap',type=P,required=True);a.add_argument('--winsock',type=P,required=True);args=a.parse_args();repo=args.repo.resolve(strict=True);work=args.work;check(work.is_absolute() and work.parent.resolve()==P('/private/tmp') and work.name.startswith('wang-arm64-release.'),'exact private output root');check(P(__file__).resolve()==(repo/RENDERER).resolve(),'renderer must be exact frozen repository source');inputs=custody(args.bootstrap.resolve(strict=True),args.winsock.resolve(strict=True));(inspect if args.phase=='inspect' else seal)(repo,work,inputs)
if __name__=='__main__':main()
