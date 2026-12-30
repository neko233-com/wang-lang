#!/usr/bin/env python3
"""Maintainer-only two missing Apple font+secure profiles. Inputs are paired
verified release artifacts; no network, arbitrary runtime archive or user tools.
"""
import argparse, hashlib, json, os, re, runpy, subprocess, tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
FR='scripts/build-aot-apple-font-stock.py'; SR='scripts/build-aot-apple-secure-stock.py'; SELF='scripts/build-aot-apple-font-secure-stock.py'; BR='scripts/build-aot-apple-stock.py'; GR='scripts/build-aot-apple-gui-stock.py'
AS='crates/wang-aot/assets/'; SRC='crates/wang-aot/src/'
SEPARATOR=b'\n--- Exact Apple secure provider notice ---\n'
def sha(b): return hashlib.sha256(b).hexdigest()
def regular(p):
 assert p.is_file() and not p.is_symlink(),p
 return p.read_bytes()
def canon(d): return (json.dumps(d,sort_keys=True,indent=2)+'\n').encode()
def manifest(d):return ''.join(f'{sha(v)}  {k}\n' for k,v in sorted(d.items())).encode()
def checked_receipt(repo,stem,notice):
 p=repo/AS; raw=regular(p/(stem+'.release.json')); r=json.loads(raw);assert raw==canon(r)
 for file,key in [(stem+'.macho','asset_sha256'),(stem+'.sources','source_manifest_sha256'),(notice,'notices_sha256')]:assert sha(regular(p/file))==r[key],file
 assert regular(p/(stem+'.sha256')).decode().strip()==r['asset_sha256'] and r['target']=='aarch64-apple-darwin' and r['repeat_link_equal'] is True and r['remapped_build_paths'] is True
 return r

def source_inputs(repo,gui,secure,font):
 d=secure['inputs'](repo)
 stem='runtime-arm64-macos-gui-font' if gui else 'runtime-arm64-macos-font';note='stock-apple-gui-font-NOTICES.txt' if gui else 'stock-apple-font-NOTICES.txt'
 for rel in (FR,BR,SELF,*([GR] if gui else [])):
  d[rel]=regular(repo/rel)
 # Exact constituent source closures, plus hashes of selected receipts, notices,
 # and images. Never link a prior executable as an object.
 for line in regular(repo/AS/(stem+'.sources')).decode().splitlines():
  h,n=line.split('  ',1);assert re.fullmatch(r'[0-9a-f]{64}',h) and re.fullmatch(r'[A-Za-z0-9_.-]+',n) and n not in ('.','..')
  b=regular(repo/(SRC+n));assert sha(b)==h;assert d.get(SRC+n,b)==b;d[SRC+n]=b
 for st,nt in [(stem,note),('runtime-arm64-macos-secure','stock-apple-secure-NOTICES.txt'),('runtime-arm64-macos','stock-apple-NOTICES.txt')]:
  for n in [st+'.macho',st+'.sha256',st+'.sources',st+'.release.json',nt]:d[AS+n]=regular(repo/AS/n)
 return d

def main():
 p=argparse.ArgumentParser();p.add_argument('--maintainer',action='store_true',required=True);p.add_argument('--repo',type=Path,default=ROOT);p.add_argument('--source-archives',type=Path,required=True);p.add_argument('--verified-library-cache',type=Path,required=True);p.add_argument('--paired-secure-release',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--gui',action='store_true');p.add_argument('--cmake',default='/opt/homebrew/bin/cmake');p.add_argument('--ninja',default='/opt/homebrew/bin/ninja');a=p.parse_args();assert os.uname().sysname=='Darwin' and os.uname().machine=='arm64'
 repo=a.repo.resolve();out=a.output.resolve();source=a.source_archives.resolve();cache=a.verified_library_cache.resolve();pair=a.paired_secure_release.resolve();font=runpy.run_path(str(repo/FR));secure=runpy.run_path(str(repo/SR));
 for n,h in font['INPUTS'].items():assert sha(regular(source/n))==h,n
 frstem='runtime-arm64-macos-gui-font' if a.gui else 'runtime-arm64-macos-font';frnotice='stock-apple-gui-font-NOTICES.txt' if a.gui else 'stock-apple-font-NOTICES.txt';srstem='runtime-arm64-macos-secure';srnotice='stock-apple-secure-NOTICES.txt'
 fr=checked_receipt(repo,frstem,frnotice);sr=checked_receipt(repo,srstem,srnotice)
 assert fr['format']==('wang-stock-apple-gui-font-release/1' if a.gui else 'wang-stock-apple-font-release/1') and sr['format']=='wang-stock-apple-secure-release/1'
 for n in [srstem+'.macho',srstem+'.sha256',srstem+'.sources',srstem+'.release.json',srnotice]:assert regular(pair/n)==regular(repo/AS/n),n
 assert regular(pair/(srstem+'.sources'))==manifest(secure['inputs'](repo))
 archive=pair/'paired-secure-runtime.a';assert archive.is_file() and not archive.is_symlink();assert sha(regular(archive))==sr['inputs_sha256']['secure_archive']
 for k,tool in [('clang','/usr/bin/clang'),('ar','/usr/bin/ar')]:assert sha(Path(tool).read_bytes())==sr['inputs_sha256'][k]
 src=source_inputs(repo,a.gui,secure,font);mf=manifest(src)
 _,ss=secure['abi_check'](src);fs=font['typed_symbols'](src[SRC+'font_stock_abi.txt'],src[SRC+'FontRuntime.inc'],'wang_font_face_',11);gs=font['typed_symbols'](src[SRC+'gui_stock_abi.txt'],src[SRC+'GuiSurfaceRuntime.inc'],'wang_gui_',6) if a.gui else []
 symbols=sorted(ss+fs+gs);assert len(set(symbols))==len(symbols)==(26 if a.gui else 20)
 assert sorted(fr['provider_symbols'])==sorted(fs+gs) and sorted(sr['provider_symbols'])==sorted(ss)
 base=font['globals_defined'](repo/AS/'runtime-arm64-macos.macho');assert len(base)==273 and sha(('\n'.join(sorted(base))+'\n').encode())=='ecc5cdf57b9bca06be279f1568ceb331249d25c603761b433f38006f44775ae9' and not base&{'_'+s for s in symbols};exports=base|{'_'+s for s in symbols};export_bytes=('\n'.join(sorted(exports))+'\n').encode()
 notice=src[AS+frnotice]+SEPARATOR+src[AS+srnotice];assert 0<len(notice)<4*1024*1024
 out.mkdir(parents=False,exist_ok=False);stem='runtime-arm64-macos-gui-font-secure' if a.gui else 'runtime-arm64-macos-font-secure';nt='stock-apple-gui-font-secure-NOTICES.txt' if a.gui else 'stock-apple-font-secure-NOTICES.txt'
 try:
  with tempfile.TemporaryDirectory(prefix='.release-',dir=out) as td:
   w=Path(td).resolve();os.chmod(w,0o700);ft,hb,ftlib,hblib=font['build_libs'](w,source,a.cmake,a.ninja,w/'font-cache.log',cache)
   assert sha(regular(ftlib))==fr['freetype_archive_sha256'] and sha(regular(hblib))==fr['harfbuzz_archive_sha256']
   for n,b in src.items():
    if n.startswith(SRC):(w/n.removeprefix(SRC)).write_bytes(b)
   (w/'base.c').write_bytes(src[SRC+'runtime.c']+b'\n'+src[SRC+'log_runtime.c']);(w/'types.c').write_bytes(src[SRC+'runtime_types.c']+b'\n#include "FontRuntime.inc"\n'+(b'#include "GuiSurfaceRuntime.inc"\n' if a.gui else b''))
   prefix='#include <stdint.h>\n#include <stddef.h>\n#include <limits.h>\ntypedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;\n'
   for n,flags in [('tls','#define WANG_TLS_COMBINED 1\n#define WANG_TLS_RAW 1\n'),('h2','#define WANG_H2_COMBINED 1\n#define WANG_H2_EVENT_V2 1\n'),('h3','#define WANG_H3_DRAIN 1\n'),('crypto','')]: (w/(n+'.c')).write_text(flags+prefix+src[SRC+n+'_runtime.inc'].decode())
   env={k:v for k,v in os.environ.items() if k not in ('CC','CXX','CFLAGS','CXXFLAGS','LDFLAGS','SDKROOT','MACOSX_DEPLOYMENT_TARGET')};env.update({'ZERO_AR_DATE':'1','SOURCE_DATE_EPOCH':'1791835422','MACOSX_DEPLOYMENT_TARGET':'12.0'})
   def run(*args):return subprocess.check_output(list(map(str,args)),cwd=w,env=env,text=True)
   common=['-arch','arm64','-mmacosx-version-min=12.0','-O2','-DNDEBUG','-ffile-prefix-map='+str(w)+'=/wang-font-secure-release']
   for n in ('base','types','tls','h2','h3','crypto'):run('/usr/bin/clang',*common,'-I',w,'-c',n+'.c','-o',n+'.o')
   run('/usr/bin/clang',*common,'-std=c11','-Wall','-Wextra','-Werror','-I',w/'ft-final/include','-I',ft/'include','-I',hb/'src','-c','FontProvider.c','-o','font.o');run('/usr/bin/clang','-arch','arm64','-mmacosx-version-min=12.0','-c','apple_stock_slots.S','-o','slots.o')
   if a.gui:run('/usr/bin/clang',*common,'-fobjc-arc','-I',w,'-c','GuiMetalProvider.m','-o','gui.o')
   (w/'exports.txt').write_bytes(export_bytes);objects=['slots.o','base.o','types.o','tls.o','h2.o','h3.o','crypto.o','font.o',*(['gui.o'] if a.gui else [])];template=w/stem
   link=['/usr/bin/clang++',*common,*objects,archive,ftlib,hblib,*(['-framework','Foundation','-framework','Metal'] if a.gui else []),'-Wl,-dead_strip','-Wl,-exported_symbols_list,'+str(w/'exports.txt'),'-Wl,-fixup_chains','-Wl,-S','-Wl,-x','-Wl,-segprot,__WANG_RX,r-x,r-x','-Wl,-segprot,__WANG_RO,r--,r--','-Wl,-segprot,__WANG_RW,rw-,rw-','-Wl,-segaddr,__WANG_RX,0x100800000','-Wl,-segaddr,__WANG_RO,0x100c00000','-Wl,-segaddr,__WANG_RW,0x101000000','-Wl,-segaddr,__LINKEDIT,0x101400000','-Wl,-map,'+str(w/'link.map'),'-o',template]
   run(*link);image=regular(template);run(*link);assert image==regular(template) and 0<len(image)<=16*1024*1024;run('/usr/bin/codesign','--verify','--strict',template)
   imports=[l.strip().split(' (',1)[0] for l in run('/usr/bin/otool','-L',template).splitlines()[1:]];assert imports==fr['system_imports'],imports;assert font['globals_defined'](template)==exports
   for l in (w/'link.map').read_bytes().split(b'# Sections:',1)[0].decode('utf-8').splitlines():
    if re.match(r'^\[\s*\d+\]',l):
     v=l.split(']',1)[1].strip();assert v=='linker synthesized' or v in {str(w/n) for n in objects}|set(objects) or any(v.startswith(str(lib)+'(') and v.endswith(')') for lib in (archive,ftlib,hblib)) or v.endswith('.tbd'),v
   assert str(w).encode() not in image and str(Path.home()).encode() not in image and str(pair).encode() not in image and b'/opt/homebrew/' not in image
   assert src==source_inputs(repo,a.gui,secure,font) and sha(regular(archive))==sr['inputs_sha256']['secure_archive']
   receipt={'format':'wang-stock-apple-'+('gui-' if a.gui else '')+'font-secure-release/1','target':'aarch64-apple-darwin','layout':'sparse-virtual-user-segments/1','provider_abi':'wang-'+('gui-' if a.gui else '')+'font-secure-stock-v4','provider_symbols':symbols,'font_provider_signature_sha256':sha(src[SRC+'font_stock_abi.txt']),'secure_provider_signature_sha256':sha(src[SRC+'secure_stock_abi.txt']),'exact_export_count':len(exports),'exact_export_names_sha256':sha(export_bytes),'asset_sha256':sha(image),'asset_bytes':len(image),'notices_sha256':sha(notice),'source_manifest_sha256':sha(mf),'renderer_sha256':sha(src[SELF]),'font_receipt_sha256':sha(src[AS+frstem+'.release.json']),'secure_receipt_sha256':sha(src[AS+srstem+'.release.json']),'base_asset_sha256':sha(src[AS+'runtime-arm64-macos.macho']),'secure_archive_sha256':sr['inputs_sha256']['secure_archive'],'freetype_archive_sha256':fr['freetype_archive_sha256'],'harfbuzz_archive_sha256':fr['harfbuzz_archive_sha256'],'system_imports':imports,'minimum_macos':'12.0 declaration only','slots_bytes_each':16384,'virtual_slot_capacity_bytes_each':4194304,'repeat_link_equal':True,'remapped_build_paths':True,'sdk_stubs_redistributed':False}
   if a.gui:receipt['gui_provider_signature_sha256']=sha(src[SRC+'gui_stock_abi.txt'])
   for n,b in [(stem+'.macho',image),(stem+'.sha256',(sha(image)+'\n').encode()),(stem+'.sources',mf),(stem+'.release.json',canon(receipt)),(nt,notice)]:
    with (out/n).open('xb') as f:f.write(b)
 except Exception:
  for n in [stem+'.macho',stem+'.sha256',stem+'.sources',stem+'.release.json',nt]:(out/n).unlink(missing_ok=True)
  out.rmdir();raise
 if __name__=='__main__':pass
if __name__=='__main__':main()
