#!/usr/bin/env python3
"""Private maintainer AA64 secure structural diagnostic, not release admission.
Actual native archive/CRT only; no network, install, execution, fallback, or
public import authority. Optional compact requires independently reviewed rows.
"""
import argparse,hashlib,importlib.util,json,os,re,subprocess,sys,time
from pathlib import Path
sys.dont_write_bytecode=True
H=lambda b:hashlib.sha256(b).hexdigest()
def need(x,msg):
 if not x:raise ValueError(msg)
def rd(p,n=128*1024*1024):
 p=Path(p);need(p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=n,f'not exact bounded file {p}');return p.read_bytes()
def pin(p,d):
 b=rd(p);need(H(b)==d,f'digest mismatch {p}');return b
def pin_tool(p,d):
 p=Path(p);need(p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=512*1024*1024,'bounded tool input');q=hashlib.sha256()
 with p.open('rb') as f:
  for chunk in iter(lambda:f.read(1024*1024),b''):q.update(chunk)
 need(q.hexdigest()==d,f'tool digest mismatch {p}')
BOOT_SHA='a30451431aab97b781ee4ad0e929b76313a2884c0184e7a788cc79ffde658fea';ARCHIVE_RECEIPT='2a3ce921c278520e47c7e896eb3275fc5b59aa2c94dd79444029e43803a778fe';ARCHIVE_SHA='84939f7485dfd829c3713f1452d2f01e723aca027ccb0dad3a049e0ea68f7d25';WS2_SHA='c29ffe17fa4b934cf16f78b26d6a8cacb9de3a3179404b6055a79dc282eeca5e';LOCK='c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67'
ROOTS=('win_arm64_base_runtime.c','win_arm64_secure_slots.S','runtime_types.c','sync_runtime.c','log_runtime.c','tls_runtime.inc','h2_runtime.inc','h3_runtime.inc','crypto_runtime.inc')
def main():
 p=argparse.ArgumentParser()
 for n in ('repo','base-source','overlay-source','bootstrap-root','archive-root','ws2-custody','base-exports','candidate-exports','out'):p.add_argument('--'+n,type=Path,required=True)
 for n in ('base-exports-sha','candidate-exports-sha'):p.add_argument('--'+n,required=True)
 p.add_argument('--expected-imports',type=Path);p.add_argument('--expected-imports-sha');a=p.parse_args();w=a.out
 need(w.is_absolute() and w.parent.resolve()==Path('/private/tmp') and w.name.startswith('wang-arm64-secure.') and not w.exists() and not w.is_symlink(),'new owned private output only');os.umask(0o077)
 br=json.loads(pin(a.bootstrap_root/'win-arm64-bootstrap-receipt.json',BOOT_SHA));ar=json.loads(pin(a.archive_root/'win-arm64-secure-archive-receipt.json',ARCHIVE_RECEIPT));archive=a.archive_root/'libwang_secure_stock_runtime.a';need(ar['archive_sha256']==ARCHIVE_SHA and ar['native_AA64_members']==2524 and ar['target']=='aarch64-pc-windows-gnullvm' and ar['lock_sha256']==LOCK and len(pin(archive,ARCHIVE_SHA))==ar['archive_bytes'],'actual native AA64 archive')
 for rel,sha in ar['source_hashes'].items():need(re.fullmatch(r'crates/wang-[a-z0-9-]+-runtime/(?:Cargo\.(?:toml|lock)|src/[A-Za-z0-9_.-]+\.rs)',rel) is not None,'Rust source path');pin(a.repo/rel,sha)
 pin(a.repo/'crates/wang-secure-stock-runtime/Cargo.lock',LOCK);md=json.loads(pin(a.archive_root/'metadata.json',ar['metadata_sha256']));ids={n['id'] for n in md['resolve']['nodes']};need(len(ids)==69 and sum(x['id'] in ids and bool(x['source']) for x in md['packages'])==65,'actual gnullvm graph')
 tools={Path(n):sha for n,sha in br['tools'].items()};[pin_tool(t,d) for t,d in tools.items()];zig=next(t for t in tools if t.name=='zig');lld=next(t for t in tools if t.name=='rust-lld');llvm=next(t for t in tools if t.name=='libLLVM.dylib');need(tools[zig]==ar['tools'][str(zig)],'archive and CRT Zig identity')
 original=a.bootstrap_root/'win-arm64-bootstrap';selected=json.loads(pin(original/'selected-link.json',br['selected_invocation_sha256']));held={}
 for n,v in br['inputs'].items():
  f=original/'inputs'/n;s=original/v['source'];need(f.resolve().is_relative_to(original.resolve()) and s.resolve().is_relative_to(original.resolve()) and len(pin(f,v['sha256']))==v['bytes'] and H(rd(s))==v['sha256'] and v['native_members']>0,'native CRT/import custody');held[str(s)]=f
 ws=a.ws2_custody/'ws2_32.lib';wr=json.loads(rd(a.ws2_custody/'custody.json'));need(wr['sha256']==WS2_SHA and wr['native_members']==200 and len(pin(ws,WS2_SHA))==wr['bytes'],'exact Winsock custody')
 src=a.repo/'crates/wang-aot/src';abi={x.split()[0]:int(x.split()[1]) for x in rd(src/'secure_stock_abi.txt').decode().splitlines()};need(len(abi)==9,'exact nine dispatchers');base=pin(a.base_exports,a.base_exports_sha).decode().splitlines();candidate=pin(a.candidate_exports,a.candidate_exports_sha).decode().splitlines();exports=sorted(set(base)|set(candidate)|set(abi));need(len(base)==len(set(base)) and len(candidate)==len(set(candidate)) and 0<len(exports)<=256,'reviewed candidate export bounds');need(len(base)==210 and len(candidate)==9 and set(candidate)==set(abi) and not set(base)&set(candidate) and len(exports)==219,'exact complete base cohort + secure ABI');need(not any(n.startswith(('wang_plugin','wang_ptr_','wang_token_','wang_ffi_resolve','proof_')) or not re.fullmatch(r'wang_[a-z0-9_]+',n) for n in exports),'no raw/plugin authority')
 catalog=rd(src/'lib.rs',4*1024*1024).decode();dyn=rd(a.base_source/'win_arm64_runtime_authority.rs').decode();math_table=re.search(r'for \(method, arity\) in \[(.*?)\] \{\s*let symbol = format!\("wang_math_\{\}", method.to_ascii_lowercase\(\)\);',catalog,re.S);need(math_table is not None,'exact checked math declaration table');math_names={'wang_math_'+n.lower() for n,arity in re.findall(r'\("([A-Za-z0-9]+)", ([12])\)',math_table[1])};need(len(math_names)==12,'exact generated math catalog');task_defs=set(re.findall(r'"(wang_(?:task_|channel_)[a-z0-9_]+|wang_cancel_check)"',dyn[dyn.index('const ORDINARY_TASK:'):dyn.index('pub(super) struct StockArm64RuntimeAuthority')]));need(len(task_defs)==21 and task_defs=={n for n in base if n.startswith(('wang_task_','wang_channel_')) or n=='wang_cancel_check'},'exact task/channel cohort');need(all(n in abi or n in math_names or n in task_defs or re.search(r'\bdeclare\(\s*"'+n+r'"',catalog) or re.search(r'\("'+n+r'",\d+\)',dyn) for n in exports),'candidate typed catalog, actual AA64 signatures still required')
 w.mkdir(mode=0o700);c=w/'src';c.mkdir(mode=0o700)
 for n in ('home','tmp','local','global'):(w/n).mkdir(mode=0o700)
 (c/'win_arm64_secure_exports.txt').write_text('\n'.join(exports)+'\n');(c/'win_arm64_secure_map.inc').write_text('.quad '+str(len(exports))+'\n'+''.join('.quad '+n+'\n' for n in exports));todo=list(ROOTS);sources={}
 while todo:
  n=todo.pop();need(re.fullmatch(r'[A-Za-z0-9_.-]+',n) and n not in ('.','..'),'source name')
  if n in sources:continue
  if n=='win_arm64_secure_map.inc':sources[n]=H(rd(c/n));continue
  f=a.base_source/n if n=='win_arm64_base_runtime.c' else a.overlay_source/n if n=='win_arm64_secure_slots.S' else src/n;b=rd(f,16*1024*1024);sources[n]=H(b);(c/n).write_bytes(b);todo+=re.findall(r'^\s*#\s*include\s*"([^"\n]+)"',b.decode(),re.M)
 prefix='''#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\n#if !defined(_WIN32)||!(defined(__aarch64__)||defined(_M_ARM64))\n#error Windows ARM64 only\n#endif\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n_Static_assert(sizeof(void*)==8&&sizeof(long)==4&&sizeof(size_t)==8&&sizeof(int64_t)==8,"Windows ARM64 LLP64 carrier");\n_Static_assert(sizeof(TWangStr)==40&&offsetof(TWangStr,owner)==32&&offsetof(TWangStr,len)==8,"Windows ARM64 checked descriptor");\n''';actual={}
 for n,flags in [('tls','#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n'),('h2','#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n'),('h3','#define WANG_H3_DRAIN 1\n'),('crypto','')]:
  t=(c/(n+'_runtime.inc')).read_text();(c/(n+'.c')).write_text(flags+prefix+t)
  for z in re.finditer(r'(?m)^int64_t\s+(wang_[a-z0-9_]+)\(([^)]*)\)\s*\{',t):
   args=z[2].split(',');need(all(re.fullmatch(r'\s*int64_t\s+[A-Za-z_][A-Za-z0-9_]*\s*',v) for v in args) and z[1] not in actual,'exact C ABI');actual[z[1]]=len(args)
 need(actual==abi,'exact nine C signature definitions');env={'PATH':'/usr/bin:/bin','HOME':str(w/'home'),'TMPDIR':str(w/'tmp'),'LANG':'C','LC_ALL':'C','ZIG_LOCAL_CACHE_DIR':str(w/'local'),'ZIG_GLOBAL_CACHE_DIR':str(w/'global'),'SOURCE_DATE_EPOCH':'0'};deadline=time.monotonic()+120
 def run(cmd,log,extra=None):
  left=deadline-time.monotonic();need(left>0,'bounded CPU slot');q=subprocess.Popen(list(map(str,cmd)),cwd=c,env={**env,**(extra or {})},stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
  try:out,_=q.communicate(timeout=left)
  except subprocess.TimeoutExpired:
   import signal;os.killpg(q.pid,signal.SIGTERM);out,_=q.communicate(timeout=4);(w/log).write_bytes(out);raise
  (w/log).write_bytes(out);need(q.returncode==0,f'{log}: rc{q.returncode}: {out[-6000:]!r}')
 flags=[zig,'cc','-target','aarch64-windows-gnu','-O2','-std=c11','-ffreestanding','-fno-builtin','-fno-stack-protector','-ffunction-sections','-fdata-sections','-g0','-DWANG_FREESTANDING','-Werror=implicit-function-declaration','-fms-extensions','-ffile-prefix-map='+str(w)+'=/wang/build'];objs=[]
 for n in ('win_arm64_base_runtime.c','runtime_types.c','sync_runtime.c','log_runtime.c','tls.c','h2.c','h3.c','crypto.c','win_arm64_secure_slots.S'):
  o=w/(n+'.obj');objs.append(str(o));args2=[zig,'cc','-target','aarch64-windows-gnu','-g0'] if n.endswith('.S') else flags+(['-include','stddef.h'] if n=='runtime_types.c' else []);run(args2+['-c',n,'-o',o],n+'.log');need(rd(o)[:2]==b'\x64\xaa','actual native AA64 COFF')
 replay=[];consumed=set();replace=0;need(selected[0]=='lld-link','exact bootstrap flavor')
 for x in selected[1:]:
  if x in held:
   need(x not in consumed,'duplicate exact input');consumed.add(x)
   if Path(x).name=='probe.obj':replay+=objs+[str(archive)];replace+=1
   else:replay.append(str(held[x]))
  elif x=='-DEBUG' or x.startswith(('-PDB:','-PDBALTPATH:','-OUT:','-IMPLIB:')):continue
  elif x=='-BREPRO':replay.append('/timestamp:0')
  else:need(x in {'-lldmingw','-ERRORLIMIT:0','-NOLOGO','-MLLVM:-float-abi=hard','-STACK:16777216','-BASE:5368709120','-BUILD-ID:NO','-MACHINE:ARM64','-nxcompat','-ALTERNATENAME:__image_base__=__ImageBase'},f'unreviewed flag {x}');replay.append(x)
 need(replace==1 and consumed==set(held) and replay.count('/timestamp:0')==1,'exact base substitution');replay.append(str(ws));before={str(f):H(rd(f)) for f in [archive,ws,*held.values()]};outputs=[]
 for i in (1,2):
  raw=w/f'raw{i}.exe';cmd=[lld,'-flavor','link',*replay,'/nodefaultlib','/opt:ref','/dynamicbase','/nxcompat','/subsystem:console','/entry:mainCRTStartup','/out:'+str(raw),'/map:'+str(w/f'raw{i}.map'),'/verbose'];(w/f'link{i}.json').write_text(json.dumps(list(map(str,cmd)),indent=2)+'\n');run(cmd,f'link{i}.log',{'DYLD_LIBRARY_PATH':str(llvm.parent)});outputs.append(rd(raw))
 need(before=={str(f):H(rd(f)) for f in [archive,ws,*held.values()]} and outputs[0]==outputs[1],'immutable custody/repeat link');spec=importlib.util.spec_from_file_location('aa64pe',Path(__file__).with_name('win-arm64-secure-pe.py'));m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);pe=m.Pe(outputs[0]);rows=sorted(m.imports(pe));need(len(rows)<=512,'raw named import bound');(w/'observed-imports.json').write_text(json.dumps(rows,indent=2)+'\n');report={'scope':'private actual AA64 structural diagnostic; no import authority or runtime qualification','source_hashes':sources,'archive_sha256':ARCHIVE_SHA,'raw_sha256':H(outputs[0]),'raw_bytes':len(outputs[0]),'exports_candidate':exports,'observed_named_imports':rows,'exception_bytes':pe.dir(3)[1],'repeat_equal':True}
 if a.expected_imports:
  need(bool(a.expected_imports_sha),'independently reviewed exact imports digest');expected=pin(a.expected_imports,a.expected_imports_sha).decode().splitlines();need(expected==rows,'reviewed imports differ');c1=m.compact(outputs[0],expected,exports);c2=m.compact(outputs[1],expected,exports);need(c1==c2 and len(c1)<=16*1024*1024,'exact compact AA64 bounds');(w/'secure-structural.exe').open('xb').write(c1);report.update(compact_sha256=H(c1),compact_bytes=len(c1),scope='private AA64 strict structural compact; compiler/physical qualification pending')
 if a.expected_imports:
  # Reproduce only the matching sealed release; no generated authority or receipt.
  asset_root=a.repo/'crates/wang-aot/assets';stem='runtime-arm64-windows-secure'
  exact={str('crates/wang-aot/src/'+name):digest for name,digest in sources.items()}
  for name in ('win_arm64_base_exports.txt','secure_stock_abi.txt','win_arm64_secure_exports.txt','win_arm64_secure_imports.txt'):
   rel='crates/wang-aot/src/'+name;exact[rel]=H(rd(a.repo/rel))
  exact.update(ar['source_hashes'])
  for rel in ('LICENSE','scripts/build-aot-windows-arm64-secure-stock.py','scripts/win-arm64-secure-pe.py','crates/wang-aot/assets/stock-windows-arm64-NOTICES.txt'):exact[rel]=H(rd(a.repo/rel))
  for rel,digest in exact.items():pin(a.repo/rel,digest)
  manifest=(''.join(f'{digest}  {rel}\n' for rel,digest in sorted(exact.items()))).encode()
  need(rd(asset_root/(stem+'.sources'))==manifest,'sealed exact source closure')
  receipt=json.loads(rd(asset_root/(stem+'.release.json')));notice=rd(asset_root/'stock-windows-arm64-secure-NOTICES.txt')
  need(receipt['asset_sha256']==H(c1)==H(rd(asset_root/(stem+'.exe'))) and receipt['asset_bytes']==len(c1) and rd(asset_root/(stem+'.sha256'))==(H(c1)+'\n').encode() and receipt['source_manifest_sha256']==H(manifest) and receipt['notices_sha256']==H(notice) and receipt['bootstrap_sha256']==BOOT_SHA and receipt['rust_archive_sha256']==ARCHIVE_SHA and receipt['provider_signature_sha256']==exact['crates/wang-aot/src/secure_stock_abi.txt'] and receipt['exports_sha256']==exact['crates/wang-aot/src/win_arm64_secure_exports.txt'] and receipt['imports_sha256']==exact['crates/wang-aot/src/win_arm64_secure_imports.txt'],'sealed release reproduction')
  release=w/'sealed-reproduction';release.mkdir()
  for n in (stem+'.exe',stem+'.sha256',stem+'.sources',stem+'.release.json','stock-windows-arm64-secure-NOTICES.txt'):(release/n).open('xb').write(rd(asset_root/n))
 (w/'diagnostic.json').open('x').write(json.dumps(report,sort_keys=True,indent=2)+'\n');print(json.dumps(report,sort_keys=True))
if __name__=='__main__':main()
