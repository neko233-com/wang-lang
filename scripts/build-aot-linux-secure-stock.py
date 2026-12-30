#!/usr/bin/env python3
"""Maintainer-only official secure stock provider; explicit cached inputs, offline."""
import argparse,hashlib,json,os,re,shlex,subprocess,sys,tempfile
from pathlib import Path
from collections import defaultdict
ROOT=Path(__file__).resolve().parents[1]
NAMES=('runtime.c','runtime_types.c','log_runtime.c','linux_stock_start.c','linux_stock_slots.S','linux_stock_seal.c','tls_runtime.inc','h2_runtime.inc','h3_runtime.inc','crypto_runtime.inc')
CRATES=('wang-tls-runtime','wang-h2-runtime','wang-h3-runtime','wang-secure-stock-runtime')
ABI=('wang_crypto_verify_ed25519','wang_h2_event_v2','wang_h2_op','wang_h2_op_https','wang_h3_drain_op','wang_h3_op','wang_tls_h2_config','wang_tls_op','wang_tls_raw_config')
ABI_FILE='crates/wang-aot/src/secure_stock_abi.txt'
RENDERER='scripts/build-aot-linux-secure-stock.py'
STEM='runtime-x64-linux-secure-musl'
def sha(b):return hashlib.sha256(b).hexdigest()
def file(p):
 p=Path(p);assert p.is_absolute() and p.is_file();return p.resolve(strict=True)
def source():
 out={};todo=list(NAMES)
 while todo:
  n=todo.pop();assert re.fullmatch('[A-Za-z0-9_.-]+',n) and n not in ('.','..');p='crates/wang-aot/src/'+n
  if p in out:continue
  b=(ROOT/p).read_bytes();out[p]=b;todo.extend(x.decode() for x in re.findall(rb'(?m)^\s*#\s*include\s*"([A-Za-z0-9_.-]+)"',b))
 for crate in CRATES:
  base=ROOT/'crates'/crate
  for p in [base/'Cargo.toml',base/'Cargo.lock',*sorted((base/'src').rglob('*.rs'))]:
   assert p.is_file() and not p.is_symlink();out[str(p.relative_to(ROOT))]=p.read_bytes()
 for p in ('LICENSE',RENDERER,ABI_FILE,'crates/wang-aot/assets/stock-linux-NOTICES.txt'):out[p]=(ROOT/p).read_bytes()
 return out

def checked_abi(src):
 table=src[ABI_FILE];rows=[line.split() for line in table.decode().splitlines()];assert [r[0] for r in rows]==list(ABI) and all(len(r)==4 and r[2:]==['i64','i64'] and r[1].isdigit() for r in rows)
 actual={}
 for name in ('tls','h2','h3','crypto'):
  text=src['crates/wang-aot/src/'+name+'_runtime.inc'].decode()
  for m in re.finditer(r'(?m)^int64_t\s+(wang_[a-z0-9_]+)\(([^)]*)\)\s*\{',text):
   args=m[2].split(',');assert all(re.fullmatch(r'\s*int64_t\s+[A-Za-z_][A-Za-z0-9_]*\s*',a) for a in args);assert m[1] not in actual;actual[m[1]]=len(args)
 assert actual=={r[0]:int(r[1]) for r in rows},'typed secure runtime C ABI mismatch';return sha(table)

def refresh_abi_metadata(old,new):
 # Candidate originally compiled in the same exact body/source graph; this is
 # metadata-only, not a false recompilation. Refuse any changed runtime input.
 old=old.resolve();new=new.resolve();receipt=json.loads((old/(STEM+'.release.json')).read_text());assert receipt['format']=='wang-stock-linux-secure-release/1' and receipt['provider_symbols']==list(ABI) and 'provider_signature_sha256' not in receipt
 image=(old/(STEM+'.elf')).read_bytes();notice=(old/'stock-linux-secure-NOTICES.txt').read_bytes();manifest=(old/(STEM+'.sources')).read_bytes();assert sha(image)==receipt['asset_sha256'] and (old/(STEM+'.sha256')).read_text().strip()==sha(image) and sha(notice)==receipt['notices_sha256'] and sha(manifest)==receipt['source_manifest_sha256']
 src=source();prev={n:h for h,n in (line.split('  ',1) for line in manifest.decode().splitlines())};assert set(src)==set(prev)|{ABI_FILE};assert all(sha(src[n])==h for n,h in prev.items() if n!=RENDERER),'runtime source/body changed; rebuild required'
 fingerprint=checked_abi(src);new_manifest=''.join(f'{sha(b)}  {n}\n' for n,b in sorted(src.items())).encode();receipt['metadata_lineage']={'previous_source_manifest_sha256':receipt['source_manifest_sha256'],'previous_renderer_sha256':prev[RENDERER],'asset_unchanged':True};receipt['source_manifest_sha256']=sha(new_manifest);receipt['provider_signature_sha256']=fingerprint
 new.mkdir(parents=False,exist_ok=False)
 for name,b in ((STEM+'.elf',image),(STEM+'.sha256',(sha(image)+'\n').encode()),(STEM+'.sources',new_manifest),(STEM+'.release.json',(json.dumps(receipt,sort_keys=True,indent=2)+'\n').encode()),('stock-linux-secure-NOTICES.txt',notice)):(new/name).write_bytes(b)
 print(json.dumps({'asset_sha256':sha(image),'provider_signature_sha256':fingerprint,'source_manifest_sha256':sha(new_manifest),'metadata_lineage':receipt['metadata_lineage']},sort_keys=True))

def notices(metadata,rust_sysroot,src):
 texts={};labels=defaultdict(list);rows=[];ids={v['id'] for v in metadata['resolve']['nodes']}
 def put(b,label):
  h=sha(b);texts[h]=b;labels[h].append(label);return h
 for package in sorted(metadata['packages'],key=lambda p:(p['name'],p['version'])):
  if not package['source'] or package['id'] not in ids:continue
  base=Path(package['manifest_path']).parent;name=package['name']+'-'+package['version'];files=[]
  for p in sorted(base.rglob('*')):
   if p.is_file() and not p.is_symlink() and re.match(r'(?i)^(license|licence|copying|copyright|notice|unlicense)',p.name):
    rel=str(p.relative_to(base));files.append([rel,put(p.read_bytes(),name+'/'+rel)])
  assert files and package['license'],name
  rows.append({'package':name,'license':package['license'],'registry_source':package['source'],'notices':files})
 rust=rust_sysroot/'share/doc/rust';put((rust/'COPYRIGHT-library.html').read_bytes(),'Rust target toolchain COPYRIGHT-library.html')
 for p in sorted((rust/'licenses').glob('*.txt')):put(p.read_bytes(),'Rust toolchain licenses/'+p.name)
 put(src['LICENSE'],'Wang MIT license');put(src['crates/wang-aot/assets/stock-linux-NOTICES.txt'],'Ordinary stock Zig/musl distribution notices')
 assert rows and any(r['package'].startswith('ring-') and any('LICENSE-BoringSSL' in f[0] for f in r['notices']) for r in rows)
 data=bytearray(b'Wang official secure stock runtime notices\nResolved x86_64 Linux musl build graph; exact notice files and deduplication by byte hash.\n'+json.dumps(rows,indent=2,sort_keys=True).encode()+b'\n')
 for h,b in sorted(texts.items()):data.extend(('\n\n----- '+h+' '+', '.join(labels[h])+' -----\n').encode());data.extend(b)
 assert len(data)<=4*1024*1024;return bytes(data),rows

def main():
 if len(sys.argv)==4 and sys.argv[1]=="--refresh-abi-metadata":refresh_abi_metadata(Path(sys.argv[2]),Path(sys.argv[3]));return
 p=argparse.ArgumentParser();
 for n in ('zig','lld','crt','libc','compiler-rt','rustc','cargo','unwind'):p.add_argument('--'+n,required=True,type=file)
 p.add_argument('--cargo-home',required=True,type=Path);p.add_argument('--output',required=True,type=Path);a=p.parse_args();assert a.cargo_home.is_absolute() and a.cargo_home.is_dir() and not a.cargo_home.is_symlink();assert not (a.cargo_home/'config').exists() and not (a.cargo_home/'config.toml').exists();a.output=a.output.resolve();a.output.mkdir(parents=False,exist_ok=False)
 rust_sysroot=Path(subprocess.check_output([str(a.rustc),'--print','sysroot'],text=True).strip());src=source();fingerprint=checked_abi(src);manifest=''.join(f'{sha(b)}  {n}\n' for n,b in sorted(src.items())).encode()
 try:
  with tempfile.TemporaryDirectory(prefix='.release-',dir=a.output) as td:
   w=Path(td);source_dir=w/'source';source_dir.mkdir();
   for n,b in src.items():q=source_dir/n;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(b)
   c=w/'c';c.mkdir();base=source_dir/'crates/wang-aot/src'
   for f in base.iterdir():(c/f.name).write_bytes(f.read_bytes())
   (c/'base.c').write_bytes((c/'runtime.c').read_bytes()+b'\n'+(c/'log_runtime.c').read_bytes());(c/'types.c').write_bytes((c/'runtime_types.c').read_bytes())
   prefix='#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n'
   for name,flags in [('tls','#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n'),('h2','#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n'),('h3','#define WANG_H3_DRAIN 1\n'),('crypto','')]: (c/(name+'.c')).write_text(flags+prefix+(c/(name+'_runtime.inc')).read_text())
   cc=w/'cc';cc.write_text('#!/bin/bash\nargs=()\nfor arg in "$@";do case "$arg" in --target=x86_64-unknown-linux-musl) ;; *) args+=("$arg");;esac;done\nexec '+shlex.quote(str(a.zig))+' cc -target x86_64-linux-musl "${args[@]}"\n');cc.chmod(0o700)
   ar=w/'ar';ar.write_text('#!/bin/sh\nexec '+shlex.quote(str(a.zig))+' ar "$@"\n');ar.chmod(0o700)
   env={k:v for k,v in os.environ.items() if not (k.startswith(('CARGO_TARGET_','CARGO_PROFILE_','RUSTC_','CARGO_BUILD_')) or k in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','CC','AR','CFLAGS'))};env.update({'CARGO_HOME':str(a.cargo_home),'CARGO_NET_OFFLINE':'true','CARGO_TARGET_DIR':str(w/'target'),'RUSTC':str(a.rustc),'RUSTC_WRAPPER':'','CC_x86_64_unknown_linux_musl':str(cc),'AR_x86_64_unknown_linux_musl':str(ar),'RUSTFLAGS':f'-C relocation-model=pic --remap-path-prefix={source_dir}=/wang/source --remap-path-prefix={a.cargo_home}=/wang/registry --remap-path-prefix={w}=/wang/build --remap-path-prefix={rust_sysroot}=/wang/rust-toolchain','CFLAGS_x86_64_unknown_linux_musl':f'-fPIC -ffile-prefix-map={w}=/wang/build -ffile-prefix-map={a.cargo_home}=/wang/registry','ZIG_GLOBAL_CACHE_DIR':str(w/'zig-global'),'ZIG_LOCAL_CACHE_DIR':str(w/'zig-local'),'SOURCE_DATE_EPOCH':'0'});env.pop('CARGO_ENCODED_RUSTFLAGS',None)
   def run(args,cwd=c): subprocess.run(list(map(str,args)),cwd=cwd,env=env,check=True)
   def report(args,cwd=c):return subprocess.check_output(list(map(str,args)),cwd=cwd,env=env,text=True)
   pkg=source_dir/'crates/wang-secure-stock-runtime';run([a.cargo,'build','--offline','--locked','--release','--target','x86_64-unknown-linux-musl','-j2'],pkg)
   md=json.loads(report([a.cargo,'metadata','--offline','--locked','--format-version','1','--filter-platform','x86_64-unknown-linux-musl'],pkg));notice,rows=notices(md,Path(report([a.rustc,'--print','sysroot']).strip()),src)
   archive=w/'target/x86_64-unknown-linux-musl/release/libwang_secure_stock_runtime.a';assert archive.is_file()
   for n in ('base','types','tls','h2','h3','crypto'):run([a.zig,'cc','-target','x86_64-linux-musl','-O2','-DNDEBUG','-fPIE','-c',n+'.c','-o',n+'.o'])
   run([a.zig,'cc','-target','x86_64-linux-musl','-O2','-fPIE','-c','linux_stock_start.c','-o','start.o']);run([a.zig,'cc','-target','x86_64-linux-musl','-c','linux_stock_slots.S','-o','slots.o'])
   run([a.zig,'cc','-target','x86_64-linux-musl','-O2','-fPIE','-ffreestanding','-fno-stack-protector','-fno-builtin','-c','linux_stock_seal.c','-o','seal.o'])
   command=[a.lld,'-flavor','gnu','-m','elf_x86_64','-static','-pie','--image-base=0','-e','_start','--wrap=__libc_start_main','-z','now','-z','relro','--no-gc-sections','--strip-debug','-z','noexecstack','-z','separate-loadable-segments','--section-start=.wang_user_got=0x1000000','--section-start=.wang_user_rx=0x2000000','--section-start=.wang_user_r=0x4000000','--section-start=.wang_user_rw=0x6000000',a.crt,'start.o','slots.o','seal.o','base.o','types.o','tls.o','h2.o','h3.o','crypto.o','--start-group',archive,a.unwind,a.libc,a.compiler_rt,'--end-group']
   run(command+['-o','template']);run(command+['-o','template-repeat']);image=(c/'template').read_bytes();assert image==(c/'template-repeat').read_bytes() and 0<len(image)<=16*1024*1024;assert all(str(p).encode() not in image for p in (Path.home(),w,source_dir)), 'private maintainer build path retained in image';assert src==source(), 'source changed during release build'
   inputs={n:sha(getattr(a,n).read_bytes()) for n in ('zig','lld','crt','libc','compiler_rt','rustc','cargo','unwind')};inputs['secure_archive']=sha(archive.read_bytes());inputs['unified_cargo_lock']=sha(src['crates/wang-secure-stock-runtime/Cargo.lock']);sysroot=Path(report([a.rustc,'--print','sysroot']).strip());target_lib=Path(report([a.rustc,'--print','target-libdir','--target','x86_64-unknown-linux-musl']).strip());
   for f in sorted(target_lib.glob('*.rlib')):inputs['rust-target:'+f.name]=sha(f.read_bytes())
   if (sysroot/'lib/libLLVM.dylib').is_file():inputs['rust-lld-support:libLLVM.dylib']=sha((sysroot/'lib/libLLVM.dylib').read_bytes())
   receipt={'format':'wang-stock-linux-secure-release/1','target':'x86_64-unknown-linux-musl','kind':'official-secure-template','linux_layout':'static-pie-relro/1','provider_abi':'wang-secure-stock-v1','provider_symbols':ABI,'provider_signature_sha256':fingerprint,'asset_sha256':sha(image),'asset_bytes':len(image),'notices_sha256':sha(notice),'source_manifest_sha256':sha(manifest),'inputs_sha256':inputs,'rustc':report([a.rustc,'-Vv']).strip(),'zig_version':report([a.zig,'version']).strip(),'lld_version':report([a.lld,'-flavor','gnu','--version']).strip(),'registry_notice_packages':len(rows),'repeat_link_equal':True,'remapped_build_paths':True}
   for name,b in ((STEM+'.elf',image),(STEM+'.sha256',(sha(image)+'\n').encode()),(STEM+'.sources',manifest),(STEM+'.release.json',(json.dumps(receipt,sort_keys=True,indent=2)+'\n').encode()),('stock-linux-secure-NOTICES.txt',notice)):(a.output/name).write_bytes(b)
   print(json.dumps(receipt,sort_keys=True))
 except Exception:
  # Only our fresh output directory and its exact known outputs.
  for name in (STEM+'.elf',STEM+'.sha256',STEM+'.sources',STEM+'.release.json','stock-linux-secure-NOTICES.txt'):(a.output/name).unlink(missing_ok=True)
  a.output.rmdir();raise
if __name__=='__main__':main()
