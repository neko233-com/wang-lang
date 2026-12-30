#!/usr/bin/env python3
"""Maintainer-only official scalable Apple arm64 secure stock release asset.

No user build calls this script. Exact checked C/Rust/lock, cached toolchain,
canonical paths and target notices. No downloads or SDK stub redistribution.
"""
import argparse,hashlib,json,os,re,shlex,subprocess,tempfile
from pathlib import Path
from collections import defaultdict
ROOT=Path(__file__).resolve().parent.parent
CRATES=('wang-tls-runtime','wang-h2-runtime','wang-h3-runtime','wang-secure-stock-runtime')
C_NAMES=('runtime.c','runtime_types.c','log_runtime.c','apple_stock_slots.S','tls_runtime.inc','h2_runtime.inc','h3_runtime.inc','crypto_runtime.inc')
ABI='crates/wang-aot/src/secure_stock_abi.txt';RENDERER='scripts/build-aot-apple-secure-stock.py';BASE_NOTICE='crates/wang-aot/assets/stock-apple-NOTICES.txt';STEM='runtime-arm64-macos-secure'
def sha(b):return hashlib.sha256(b).hexdigest()
def tool(x):
 p=Path(x);assert p.is_absolute() and p.is_file();return p.resolve(strict=True)
def inputs(repo):
 out={};todo=list(C_NAMES)
 while todo:
  n=todo.pop();assert re.fullmatch('[A-Za-z0-9_.-]+',n) and n not in ('.','..');rel='crates/wang-aot/src/'+n
  if rel in out:continue
  p=repo/rel;assert p.is_file() and not p.is_symlink();b=p.read_bytes();out[rel]=b;todo.extend(x.decode() for x in re.findall(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"',b))
 for crate in CRATES:
  base=repo/'crates'/crate
  for p in [base/'Cargo.toml',base/'Cargo.lock',*sorted((base/'src').rglob('*.rs'))]:assert p.is_file() and not p.is_symlink();out[str(p.relative_to(repo))]=p.read_bytes()
 for rel in ('LICENSE',ABI,RENDERER,BASE_NOTICE):out[rel]=(repo/rel).read_bytes()
 return out

def abi_check(src):
 rows=[l.split() for l in src[ABI].decode().splitlines()];expected={r[0]:int(r[1]) for r in rows if len(r)==4 and r[2:]==['i64','i64']};assert len(rows)==len(expected)==9
 actual={}
 for name in ('tls','h2','h3','crypto'):
  s=src['crates/wang-aot/src/'+name+'_runtime.inc'].decode()
  for m in re.finditer(r'(?m)^int64_t\s+(wang_[a-z0-9_]+)\(([^)]*)\)\s*\{',s):
   args=m[2].split(',');assert all(re.fullmatch(r'\s*int64_t\s+[A-Za-z_][A-Za-z0-9_]*\s*',a) for a in args);assert m[1] not in actual;actual[m[1]]=len(args)
 assert actual==expected,'secure typed C ABI mismatch';return sha(src[ABI]),list(expected)

def notices(metadata,sysroot,source):
 texts={};labels=defaultdict(list);rows=[];ids={v['id'] for v in metadata['resolve']['nodes']}
 def put(b,label):h=sha(b);texts[h]=b;labels[h].append(label);return h
 for p in sorted(metadata['packages'],key=lambda p:(p['name'],p['version'])):
  if not p['source'] or p['id'] not in ids:continue
  base=Path(p['manifest_path']).parent;name=p['name']+'-'+p['version'];files=[]
  for f in sorted(base.rglob('*')):
   if f.is_file() and not f.is_symlink() and re.match(r'(?i)^(license|licence|copying|copyright|notice|unlicense)',f.name):
    rel=str(f.relative_to(base));files.append([rel,put(f.read_bytes(),name+'/'+rel)])
  assert files and p['license'],name;rows.append({'package':name,'license':p['license'],'registry_source':p['source'],'notices':files})
 rust=sysroot/'share/doc/rust';put((rust/'COPYRIGHT-library.html').read_bytes(),'Rust target toolchain COPYRIGHT-library.html')
 for p in sorted((rust/'licenses').glob('*.txt')):put(p.read_bytes(),'Rust toolchain licenses/'+p.name)
 put(source['LICENSE'],'Wang MIT license');put(source[BASE_NOTICE],'Ordinary Apple stock OS ABI and MIT notice')
 assert rows and any(r['package'].startswith('ring-') and any('LICENSE-BoringSSL' in f[0] for f in r['notices']) for r in rows)
 data=bytearray(b'Wang official Apple arm64 secure stock runtime notices\nResolved aarch64 Apple target graph, exact upstream notices deduplicated by byte hash. Apple OS libSystem is a system ABI import; no SDK stub redistribution.\n'+json.dumps(rows,indent=2,sort_keys=True).encode()+b'\n')
 for h,b in sorted(texts.items()):data.extend(('\n\n----- '+h+' '+', '.join(labels[h])+' -----\n').encode());data.extend(b)
 assert 0<len(data)<=4*1024*1024;return bytes(data),len(rows)

def main():
 p=argparse.ArgumentParser();p.add_argument('--repo',type=Path,default=ROOT)
 for n in ('rustc','cargo','clang','ar'):p.add_argument('--'+n,required=True,type=tool)
 p.add_argument('--cargo-home',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--retain-paired-archive',action='store_true',help='maintainer output only; exact fresh archive for paired GUI release, not a distributed asset');a=p.parse_args();assert os.uname().sysname=='Darwin' and os.uname().machine=='arm64';repo=a.repo.resolve();a.cargo_home=a.cargo_home.resolve();assert a.cargo_home.is_dir();out=a.output.resolve();out.mkdir(parents=False,exist_ok=False)
 src=inputs(repo);fingerprint,symbols=abi_check(src);manifest=''.join(f'{sha(b)}  {n}\n' for n,b in sorted(src.items())).encode();sysroot=Path(subprocess.check_output([str(a.rustc),'--print','sysroot'],text=True).strip()).resolve()
 try:
  with tempfile.TemporaryDirectory(prefix='.release-',dir=out) as temp:
   w=Path(temp).resolve();source=w/'source';source.mkdir()
   for n,b in src.items():f=source/n;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b)
   c=w/'c';c.mkdir();base=source/'crates/wang-aot/src'
   for f in base.iterdir():(c/f.name).write_bytes(f.read_bytes())
   (c/'base.c').write_bytes((c/'runtime.c').read_bytes()+b'\n'+(c/'log_runtime.c').read_bytes())
   prefix='#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n'
   for name,flags in [('tls','#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n'),('h2','#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n'),('h3','#define WANG_H3_DRAIN 1\n'),('crypto','')]: (c/(name+'.c')).write_text(flags+prefix+(c/(name+'_runtime.inc')).read_text())
   maps=[(source,'/wang/source'),(w,'/wang/build'),(a.cargo_home,'/wang/registry'),(sysroot,'/wang/rust-toolchain')]
   # Apple /tmp is a symlink; cover canonical and lexical spellings.
   for path,to in tuple(maps):
    if str(path).startswith('/private/tmp/'):maps.append((Path(str(path)[8:]),to))
   rflags=' '.join('--remap-path-prefix='+str(path)+'='+to for path,to in maps);cflags=' '.join('-ffile-prefix-map='+str(path)+'='+to for path,to in maps)
   env={k:v for k,v in os.environ.items() if not(k.startswith(('CARGO_TARGET_','CARGO_PROFILE_','RUSTC_','CARGO_BUILD_')) or k in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','CC','AR','CFLAGS'))};env.update({'CARGO_HOME':str(a.cargo_home),'CARGO_NET_OFFLINE':'true','CARGO_TARGET_DIR':str(w/'target'),'RUSTC':str(a.rustc),'RUSTC_WRAPPER':'','CC_aarch64_apple_darwin':str(a.clang),'AR_aarch64_apple_darwin':str(a.ar),'RUSTFLAGS':rflags,'CFLAGS_aarch64_apple_darwin':'-mmacosx-version-min=12.0 '+cflags,'MACOSX_DEPLOYMENT_TARGET':'12.0','SOURCE_DATE_EPOCH':'0'})
   def run(args,cwd=c):subprocess.run(list(map(str,args)),cwd=cwd,env=env,check=True)
   def report(args,cwd=c):return subprocess.check_output(list(map(str,args)),cwd=cwd,env=env,text=True).strip()
   pkg=source/'crates/wang-secure-stock-runtime';run([a.cargo,'build','--offline','--locked','--release','--target','aarch64-apple-darwin','-j2'],pkg);md=json.loads(report([a.cargo,'metadata','--offline','--locked','--format-version','1','--filter-platform','aarch64-apple-darwin'],pkg));notice,count=notices(md,sysroot,src)
   archive=w/'target/aarch64-apple-darwin/release/libwang_secure_stock_runtime.a';assert archive.is_file();flags=['-arch','arm64','-mmacosx-version-min=12.0','-O2','-DNDEBUG']
   for n in ('base','runtime_types','tls','h2','h3','crypto'):run([a.clang,*flags,'-c',n+'.c','-o',n+'.o'])
   run([a.clang,'-arch','arm64','-mmacosx-version-min=12.0','-c','apple_stock_slots.S','-o','slots.o'])
   template=w/'runtime-arm64-macos-secure';command=[a.clang,*flags,'slots.o','base.o','runtime_types.o','tls.o','h2.o','h3.o','crypto.o',archive,'-Wl,-fixup_chains','-Wl,-S','-Wl,-x','-Wl,-segprot,__WANG_RX,r-x,r-x','-Wl,-segprot,__WANG_RO,r--,r--','-Wl,-segprot,__WANG_RW,rw-,rw-','-Wl,-segaddr,__WANG_RX,0x100800000','-Wl,-segaddr,__WANG_RO,0x100c00000','-Wl,-segaddr,__WANG_RW,0x101000000','-Wl,-segaddr,__LINKEDIT,0x101400000','-Wl,-map,'+str(w/'link.map'),'-o',template]
   run(command);image=template.read_bytes();run(command);assert image==template.read_bytes() and 0<len(image)<=16*1024*1024;run(['/usr/bin/codesign','--verify','--strict',template]);imports=report(['/usr/bin/otool','-L',template]).splitlines()[1:];assert len(imports)==1 and imports[0].lstrip().startswith('/usr/lib/libSystem.B.dylib '),imports
   assert all(str(path).encode() not in image for path,_ in maps) and str(Path.home()).encode() not in image,'private maintainer path retained in binary';assert src==inputs(repo),'release inputs changed'
   # The final dynamic imports are OS libSystem only. Link map must contain own
   # objects, exact specified Rust archive members, SDK .tbd import metadata
   # or synthesized records; no unreviewed static framework/archive.
   for line_bytes in (w/'link.map').read_bytes().split(b'# Sections:',1)[0].splitlines():
    line=line_bytes.decode('utf-8')
    if re.match(r'^\[\s*\d+\]',line):
     value=line.split(']',1)[1].strip();assert value=='linker synthesized' or value.startswith(str(archive)+'(') or value.endswith('.tbd') or value in {v for n in ('base','runtime_types','slots','tls','h2','h3','crypto') for v in (n+'.o',str(c/(n+'.o')))},value
   inputs_hash={n:sha(getattr(a,n).read_bytes()) for n in ('rustc','cargo','clang','ar')};inputs_hash['secure_archive']=sha(archive.read_bytes());inputs_hash['unified_cargo_lock']=sha(src['crates/wang-secure-stock-runtime/Cargo.lock']);target_lib=Path(report([a.rustc,'--print','target-libdir','--target','aarch64-apple-darwin']));
   for f in sorted(target_lib.glob('*.rlib')):inputs_hash['rust-target:'+f.name]=sha(f.read_bytes())
   sdk=Path(report(['/usr/bin/xcrun','--sdk','macosx','--show-sdk-path']));settings=sdk/'SDKSettings.json'
   if settings.is_file():inputs_hash['apple-sdk-settings']=sha(settings.read_bytes())
   receipt={'format':'wang-stock-apple-secure-release/1','target':'aarch64-apple-darwin','kind':'official-secure-template','layout':'sparse-virtual-user-segments/1','provider_abi':'wang-secure-stock-v1','provider_symbols':symbols,'provider_signature_sha256':fingerprint,'asset_sha256':sha(image),'asset_bytes':len(image),'notices_sha256':sha(notice),'source_manifest_sha256':sha(manifest),'inputs_sha256':inputs_hash,'rustc':report([a.rustc,'-Vv']),'toolchain':report([a.clang,'--version']).splitlines()[0],'sdk_version':report(['/usr/bin/xcrun','--sdk','macosx','--show-sdk-version']),'minimum_macos':'12.0 declaration only','slots_bytes_each':16384,'virtual_slot_capacity_bytes_each':4194304,'system_imports':['/usr/lib/libSystem.B.dylib'],'sdk_stubs_redistributed':False,'registry_notice_packages':count,'repeat_link_equal':True,'remapped_build_paths':True}
   for name,b in ((STEM+'.macho',image),(STEM+'.sha256',(sha(image)+'\n').encode()),(STEM+'.sources',manifest),(STEM+'.release.json',(json.dumps(receipt,sort_keys=True,indent=2)+'\n').encode()),('stock-apple-secure-NOTICES.txt',notice)):(out/name).write_bytes(b)
   if a.retain_paired_archive:
    with (out/'paired-secure-runtime.a').open('xb') as f:f.write(archive.read_bytes())
   print(json.dumps(receipt,sort_keys=True))
 except Exception:
  for name in (STEM+'.macho',STEM+'.sha256',STEM+'.sources',STEM+'.release.json','stock-apple-secure-NOTICES.txt','paired-secure-runtime.a'):(out/name).unlink(missing_ok=True)
  out.rmdir();raise
if __name__=='__main__':main()
