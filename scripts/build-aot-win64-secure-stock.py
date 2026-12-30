#!/usr/bin/env python3
"""Maintainer-only Windows x64 secure stock renderer. No user build invokes it.
Uses one already verified current locked Rust archive and exact pinned release
compilers. Output in new isolated directory only. No download/install/fallback.
See WindowsSecureReleasePlan.md for exact prior archive custody/build command.
"""
import argparse,hashlib,importlib.util,json,os,re,subprocess,tempfile,sys
sys.dont_write_bytecode=True
from pathlib import Path
SHA=lambda b:hashlib.sha256(b).hexdigest()
ROOT=Path(__file__).resolve().parent.parent
C_ROOTS=('win_ed_runtime.c','runtime_types.c','sync_runtime.c','log_runtime.c','tls_runtime.inc','h2_runtime.inc','h3_runtime.inc','crypto_runtime.inc','win_ed_exports.txt','secure_stock_abi.txt','win_ed_slots.S','WinSecureExports.txt','WinSecureImports.txt','WinSecureSlots.S')
CRATES=('wang-secure-stock-runtime','wang-tls-runtime','wang-h2-runtime','wang-h3-runtime')
def canonical(p):
 assert p.is_file() and not p.is_symlink();return p.read_bytes().decode('utf-8').replace('\r\n','\n').encode()
def input_files(repo):
 src=repo/'crates/wang-aot/src';todo=list(C_ROOTS);out={}
 while todo:
  n=todo.pop();assert re.fullmatch(r'[A-Za-z0-9_.-]+',n) and n not in ('.','..');p=src/n;rel=str(p.relative_to(repo))
  if rel in out:continue
  data=canonical(p);out[rel]=data;todo+=list(x.decode() for x in re.findall(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"',data))
 for name in CRATES:
  d=repo/'crates'/name
  for p in [d/'Cargo.toml',d/'Cargo.lock',*sorted((d/'src').rglob('*.rs'))]:out[str(p.relative_to(repo))]=canonical(p)
 for n in ('LICENSE','scripts/build-aot-win64-secure-stock.py','scripts/win64-secure-pe.py','crates/wang-aot/assets/stock-windows-ed25519-NOTICES.txt'):
  out[n]=canonical(repo/n)
 return out
def target_graph(md):
 p={x['id']:x for x in md['packages']};key=lambda x:(p[x]['name'],p[x]['version'],p[x]['source'] or 'local');rows=[]
 for n in md['resolve']['nodes']:
  rows.append({'package':key(n['id']),'features':sorted(n['features']),'deps':sorted((key(x['pkg']),x['name'],sorted((y['kind'] or 'normal',y['target'] or '') for y in x['dep_kinds'])) for x in n['deps'])})
 return json.dumps(sorted(rows,key=lambda r:r['package']),sort_keys=True,separators=(',',':')).encode()
def main():
 p=argparse.ArgumentParser();p.add_argument('--repo',type=Path,default=ROOT);p.add_argument('--archive',required=True,type=Path);p.add_argument('--metadata',required=True,type=Path);p.add_argument('--out',required=True,type=Path);p.add_argument('--zig',required=True,type=Path);p.add_argument('--gcc-libdir',required=True,type=Path);p.add_argument('--sync-lib',required=True,type=Path);p.add_argument('--private-root',required=True,type=Path);p.add_argument('--zig-cache',required=True,type=Path);args=p.parse_args();repo=args.repo.resolve();os.umask(0o077)
 private=args.private_root;assert private.is_absolute() and private.resolve()==private and private.is_dir() and not private.is_symlink() and private.stat().st_uid==os.getuid() and private.stat().st_mode&0o077==0 and not private.is_relative_to(repo) and not repo.is_relative_to(private),'maintainer private root must be real, owned0700, outside checkout'
 out=args.out;cache=args.zig_cache;assert out.is_absolute() and out.parent==private and not out.exists() and not out.is_symlink() and cache.is_absolute() and cache.parent==private and cache!=out and not cache.is_symlink(),'output/cache must be exact direct private children';args.zig_cache=cache; out.mkdir(mode=0o700,exist_ok=False)
 marker=cache/'wang-secure-private-owner';want=('wang-win64-secure-cache/1\n'+str(private)+'\n'+str(os.getuid())+'\n'+'b3de43be2f2a65738c11d6bba5520e3e2f75a3aadbedd4ac3640a6a107fcd593\n').encode()
 if cache.exists():assert cache.is_dir() and cache.stat().st_uid==os.getuid() and cache.stat().st_mode&0o077==0 and marker.is_file() and not marker.is_symlink() and marker.read_bytes()==want,'unverified existing cache; refuse'
 else:cache.mkdir(mode=0o700);marker.open('xb').write(want)
 for n in ('local','global'):
  d=cache/n
  if d.exists():assert d.is_dir() and not d.is_symlink() and d.stat().st_uid==os.getuid() and d.stat().st_mode&0o077==0
  else:d.mkdir(mode=0o700)
 pins={args.zig:'b3de43be2f2a65738c11d6bba5520e3e2f75a3aadbedd4ac3640a6a107fcd593',args.gcc_libdir/'libgcc.a':'878621299b0d32d45aad15b0e6f70a4fe1830d1d80a55f766f3d4bd23caa14d0',args.gcc_libdir/'libgcc_eh.a':'6d2acc44e47f2540f285400bbbf17483f23e4b84637d68cf75de5b01637b78cd',args.sync_lib:'f39569d1b524380974779abe92b64ae37308ec6d72f061902db49d2513b80822',args.archive:'5c7f13bcfa5dbd8cb417f82024eeba89303d436d1d1addace51b6bd1cbdb437b'}
 for path,sha in pins.items():assert path.is_absolute() and path.is_file() and SHA(path.read_bytes())==sha,path
 inputs=input_files(repo);manifest=''.join(f'{SHA(b)}  {n}\n' for n,b in sorted(inputs.items())).encode(); expected=repo/'crates/wang-aot/assets/runtime-x64-windows-secure.sources';assert manifest==canonical(expected),'source freeze differs; render must review exact source/lock before changing identity'
 assert SHA(inputs['crates/wang-secure-stock-runtime/Cargo.lock'])=='c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67'; md=json.loads(args.metadata.read_text());assert len(md['resolve']['nodes'])==70 and SHA(target_graph(md))=='3c6ba0e4d836d72a798594f46bdb87c5579bf3d761f0fac7535c436f4e92ee62'
 # Bind exact registry notice metadata to the actual target graph, with all
 # 66 upstream packages and target-specific license text. The current exact
 # notice asset was made from the receipt and must be independently reviewed.
 notice=canonical(repo/'crates/wang-aot/assets/stock-windows-secure-NOTICES.txt');assert SHA(notice)=='5c33a4032f001c1effcccc1d499c08bc23b72c29e8488ff7841f1f5a03878b30'
 spec=importlib.util.spec_from_file_location('win_secure_pe',repo/'scripts/win64-secure-pe.py');mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod)
 with tempfile.TemporaryDirectory(prefix='.release-',dir=out) as raw:
  w=Path(raw);c=w/'src';c.mkdir();exports=inputs['crates/wang-aot/src/WinSecureExports.txt'].decode().splitlines();expected_imports=inputs['crates/wang-aot/src/WinSecureImports.txt'].decode().splitlines()
  for n,b in inputs.items():
   if n.startswith('crates/wang-aot/src/'):(c/Path(n).name).write_bytes(b)
  prefix='#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n'
  for n,flags in [('tls','#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n'),('h2','#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n'),('h3','#define WANG_H3_DRAIN 1\n'),('crypto','')]: (c/(n+'.c')).write_text(flags+prefix+(c/(n+'_runtime.inc')).read_text())
  (w/'home').mkdir(mode=0o700);(w/'tmp').mkdir(mode=0o700);env={'PATH':'/usr/bin:/bin:/usr/sbin:/sbin','HOME':str(w/'home'),'TMPDIR':str(w/'tmp'),'LANG':'C','LC_ALL':'C','ZIG_LOCAL_CACHE_DIR':str(args.zig_cache/'local'),'ZIG_GLOBAL_CACHE_DIR':str(args.zig_cache/'global'),'SOURCE_DATE_EPOCH':'0'}
  def run(cmd):subprocess.run(list(map(str,cmd)),cwd=c,env=env,check=True,timeout=45)
  flags=[args.zig,'cc','-target','x86_64-windows-gnu','-O2','-std=c11','-ffreestanding','-fno-builtin','-fno-stack-protector','-ffunction-sections','-fdata-sections','-g0','-DWANG_FREESTANDING','-Werror=implicit-function-declaration','-fms-extensions','-ffile-prefix-map='+str(w)+'=/wang/build']
  names=('win_ed_runtime','runtime_types','sync_runtime','log_runtime','tls','h2','h3','crypto')
  for n in names:run(flags+(['-include','stddef.h'] if n=='runtime_types' else [])+['-c',n+'.c','-o',w/(n+'.obj')])
  run([args.zig,'cc','-target','x86_64-windows-gnu','-c','WinSecureSlots.S','-o',w/'slots.obj']);objs=[w/(n+'.obj') for n in (*names,'slots')];images=[]
  for i in (1,2):
   raw=w/f'raw{i}.exe';run([args.zig,'cc','-target','x86_64-windows-gnu','-static','-g0','-s','-Wl,--gc-sections','-Wl,--dynamicbase','-Wl,--nxcompat',*objs,args.archive,args.gcc_libdir/'libgcc_eh.a',args.gcc_libdir/'libgcc.a',args.sync_lib,'-lws2_32','-lbcrypt','-luserenv','-lntdll','-ladvapi32','-o',raw]);image,imports=mod.normalize_secure_alias(mod.compact(raw.read_bytes()),exports);assert imports==expected_imports;images.append(image)
  assert images[0]==images[1] and SHA(images[0])=='5ded494f0b42682b68b46c6d33d3d0cc8873202308d55c61be86983df81d809a';assert input_files(repo)==inputs;assert SHA(args.archive.read_bytes())==pins[args.archive]
  receipt=canonical(repo/'crates/wang-aot/assets/runtime-x64-windows-secure.release.json'); record=json.loads(receipt);assert record['asset_sha256']==SHA(images[0]) and record['asset_bytes']==len(images[0]) and record['source_manifest_sha256']==SHA(manifest) and record['notices_sha256']==SHA(notice) and record['provider_signature_sha256']==SHA(inputs['crates/wang-aot/src/secure_stock_abi.txt']) and record['exports_sha256']==SHA(inputs['crates/wang-aot/src/WinSecureExports.txt']) and record['imports_sha256']==SHA(inputs['crates/wang-aot/src/WinSecureImports.txt']) and record['rust_archive_sha256']==pins[args.archive] and record['target_graph_sha256']==SHA(target_graph(md))
  for n,b in [('runtime-x64-windows-secure.exe',images[0]),('runtime-x64-windows-secure.sha256',(SHA(images[0])+'\n').encode()),('runtime-x64-windows-secure.sources',manifest),('runtime-x64-windows-secure.release.json',receipt),('stock-windows-secure-NOTICES.txt',notice)]: (out/n).open('xb').write(b)
  print('exact private release template reproduced',len(images[0]),SHA(images[0]))
if __name__=='__main__':main()
