#!/usr/bin/env python3
"""Maintainer-only exact Apple text asset. Verified local source archives only.
No download, package manager, user build invocation or external runtime font.
"""
import argparse,hashlib,json,os,re,runpy,subprocess,tarfile,tempfile
from pathlib import Path
STEM='runtime-arm64-macos-font'; EXTRAS=('FontProvider.c','FontProvider.h','FontRuntime.inc','font_stock_abi.txt')
INPUTS={'freetype-2.15.0.tar.xz':'93cd47eb719c325107f2d3cf087d06299e944c3b48a40b55537302304dea1dd5','harfbuzz-15.2.0.tar.xz':'e2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb','Unicode-LICENSE.txt':'e7a93b009565cfce55919a381437ac4db883e9da2126fa28b91d12732bc53d96'}
IMPORTS=['/usr/lib/libc++.1.dylib','/usr/lib/libSystem.B.dylib']
GUI_EXTRAS=('GuiMetalProvider.m','GuiMetalProvider.h','GuiSurfaceRuntime.inc','gui_stock_abi.txt')
GUI_IMPORTS=['/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation','/System/Library/Frameworks/Metal.framework/Versions/A/Metal',*IMPORTS,'/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation','/usr/lib/libobjc.A.dylib']
PATCHES={'ftoption.h':('2115ceb051433d1596a63649923ace29441debd9f10de43c4c61259fc7b81384','9d1a44111c66736ac3cba9ae98d5f30cca95753dfd5b605024943672e6280e24'),'ftmodule.h':('f695657e4a8b02427296414d144d9dafc5b073538718d5e0c4290ba9d318c579','f7161fc43a39175c4f2353c743cf2d6fc194220675b5090aef1b353b37edb3b9')}
LIBRARY_HASHES={'ft-final/libfreetype.a':'7e60da25e8a3662dfc535628a9f48833c286c1ac772613ac7ecfe132bf2dc609','hb-restricted/libharfbuzz.a':'dfef7f48bedf628c397fdf83290fc0f788d5f9f908af95721c5857cfa60e0dfc','ft-final/include/freetype/config/ftoption.h':'874f52a5f5de48e51083c3b8cb3df034cef0096d69ae515dde8f12eee9a5cfa1','ft-final/include/freetype/config/ftconfig.h':'2f8c64d2eaaaff98966291b17fe1ac9c4f286143989c770112d294bee8ae8bda'}
HB_FLAGS='-DHB_CUSTOM_MALLOC -DHB_NO_GETENV -DHB_NO_SETLOCALE -DHB_NO_OPEN -DHB_NO_MMAP -DHB_BUFFER_MAX_LEN_FACTOR=8 -DHB_BUFFER_MAX_LEN_MIN=1024 -DHB_BUFFER_MAX_LEN_DEFAULT=8192 -DHB_BUFFER_MAX_OPS_FACTOR=8192 -DHB_BUFFER_MAX_OPS_MIN=524288 -DHB_BUFFER_MAX_OPS_DEFAULT=8388608'
def sha(b):return hashlib.sha256(b).hexdigest()
def run(*a,cwd=None,log=None):
 if log:
  with log.open('ab') as f:subprocess.run([str(x) for x in a],cwd=cwd,check=True,stdout=f,stderr=subprocess.STDOUT)
  return ''
 return subprocess.run([str(x) for x in a],cwd=cwd,check=True,capture_output=True,text=True).stdout
def typed_symbols(abi,shim,prefix,count):
 rows=[l.split() for l in abi.decode().splitlines()];expected={r[0]:int(r[1]) for r in rows if len(r)==4 and r[2:]==['i64','i64'] and r[0].startswith(prefix)};assert len(rows)==len(expected)==count
 actual={}
 for m in re.finditer(r'(?m)^int64_t\s+(wang_[a-z0-9_]+)\(([^)]*)\)\s*\{',shim.decode()):
  args=m[2].split(',');assert all(re.fullmatch(r'\s*int64_t\s+[A-Za-z_][A-Za-z0-9_]*\s*',arg) for arg in args);assert m[1] not in actual;actual[m[1]]=len(args)
 assert actual==expected,'typed C ABI width/arity mismatch';return list(expected)
def globals_defined(p):
 rows=[]
 for line in run('/usr/bin/nm','-gU',p).splitlines():
  fields=line.split();assert len(fields)==3 and re.fullmatch(r'[a-fA-F0-9]+',fields[0]) and fields[1] in ('T','D','B','S','R'),line;rows.append(fields[2])
 assert len(set(rows))==len(rows);return set(rows)
def extract(p,dst):
 base=p.name.removesuffix('.tar.xz');total=0;members=[]
 with tarfile.open(p) as t:
  for m in t.getmembers():
   bits=m.name.split('/');assert bits[0]==base and '..' not in bits and not m.name.startswith('/')
   if len(bits)>1 and bits[1] in ('test','tests','perf','.github','.ci'):continue
   assert m.isfile() or m.isdir() or m.issym() or m.islnk();total+=m.size;assert total<=100*1024*1024;members.append(m)
  t.extractall(dst,members=members,filter='data')
def restr(ft):
 r=ft/'include/freetype/config';p=r/'ftoption.h';q=r/'ftmodule.h'
 for f in (p,q):assert sha(f.read_bytes())==PATCHES[f.name][0]
 s=p.read_text()
 for n in ('FT_CONFIG_OPTION_USE_LZW','FT_CONFIG_OPTION_USE_ZLIB','FT_CONFIG_OPTION_MAC_FONTS','FT_CONFIG_OPTION_SVG'):
  old='#define '+n;assert s.count(old)==1;s=s.replace(old,'/* '+old+' */')
 p.write_text(s)
 keep={'autofit_module_class','tt_driver_class','cff_driver_class','psaux_module_class','psnames_module_class','pshinter_module_class','sfnt_module_class','ft_smooth_renderer_class','ft_raster1_renderer_class'}
 q.write_text(''.join(l for l in q.read_text().splitlines(keepends=True) if not l.startswith('FT_USE_MODULE') or any((' '+n+' ') in l for n in keep)))
 for f in (p,q):assert sha(f.read_bytes())==PATCHES[f.name][1]
def build_libs(root,source,cmake,ninja,log,cache):
 ft=root/'source/freetype-2.15.0';hb=root/'source/harfbuzz-15.2.0';(root/'source').mkdir();extract(source/'freetype-2.15.0.tar.xz',root/'source');extract(source/'harfbuzz-15.2.0.tar.xz',root/'source');restr(ft)
 if cache:
  # Maintainer-only exact cache: no arbitrary archive flag. Every byte of
  # both independently rebuilt archives and generated config is pinned.
  for name,expected in LIBRARY_HASHES.items():
   data=(cache/name).read_bytes();assert sha(data)==expected,name;dst=root/name;dst.parent.mkdir(parents=True,exist_ok=True);dst.write_bytes(data)
  log.write_text('Reused exact independently rebuilt FT/HB archives and generated headers, verified pinned byte hashes.\n')
  return ft,hb,root/'ft-final/libfreetype.a',root/'hb-restricted/libharfbuzz.a'
 flags=f'-O2 -g0 -ffile-prefix-map={root}=/wang-font-release -fmacro-prefix-map={root}=/wang-font-release -DNDEBUG';common=['-G','Ninja',f'-DCMAKE_MAKE_PROGRAM={ninja}','-DCMAKE_BUILD_TYPE=Release','-DCMAKE_OSX_ARCHITECTURES=arm64','-DCMAKE_OSX_DEPLOYMENT_TARGET=12.0','-DCMAKE_C_COMPILER=/usr/bin/clang','-DCMAKE_CXX_COMPILER=/usr/bin/clang++','-DBUILD_SHARED_LIBS=OFF','-DPKG_CONFIG_EXECUTABLE=/usr/bin/false',f'-DCMAKE_C_FLAGS_RELEASE={flags}',f'-DCMAKE_CXX_FLAGS_RELEASE={flags}']
 ftopts=['-DFT_DISABLE_ZLIB=ON','-DFT_DISABLE_BZIP2=ON','-DFT_DISABLE_PNG=ON','-DFT_DISABLE_BROTLI=ON','-DFT_DISABLE_HVF=ON','-DFT_DISABLE_STREAM_SUPPORT=ON','-DFT_DYNAMIC_HARFBUZZ=OFF']
 run(cmake,'-S',ft,'-B',root/'ft-build',*common,*ftopts,'-DFT_DISABLE_HARFBUZZ=ON',f'-DCMAKE_INSTALL_PREFIX={root}/ft-prefix',log=log);run(cmake,'--build',root/'ft-build','--target','freetype','--parallel','1',log=log);run(cmake,'--install',root/'ft-build',log=log)
 hbo=[f'-DFREETYPE_LIBRARY={root}/ft-prefix/lib/libfreetype.a',f'-DFREETYPE_INCLUDE_DIR_ft2build={root}/ft-prefix/include/freetype2',f'-DFREETYPE_INCLUDE_DIR_freetype2={root}/ft-prefix/include/freetype2','-DHB_HAVE_FREETYPE=ON']+[f'-DHB_HAVE_{n}=OFF' for n in ('CORETEXT','GLIB','GRAPHITE2','ICU','CAIRO','GOBJECT','INTROSPECTION')]+[f'-DHB_BUILD_{n}=OFF' for n in ('UTILS','SUBSET','RASTER','VECTOR','GPU','GPU_DEMO')]
 run(cmake,'-S',hb,'-B',root/'hb-restricted',*common,f'-DCMAKE_CXX_FLAGS_RELEASE={flags} {HB_FLAGS}',*hbo,log=log);run(cmake,'--build',root/'hb-restricted','--target','harfbuzz','--parallel','1',log=log)
 run(cmake,'-S',ft,'-B',root/'ft-final',*common,*ftopts,'-DFT_DISABLE_HARFBUZZ=OFF','-DFT_REQUIRE_HARFBUZZ=ON',f'-DHarfBuzz_LIBRARY={root}/hb-restricted/libharfbuzz.a',f'-DHarfBuzz_INCLUDE_DIR={hb}/src',log=log);run(cmake,'--build',root/'ft-final','--target','freetype','--parallel','1',log=log)
 for name,expected in LIBRARY_HASHES.items():assert sha((root/name).read_bytes())==expected,name
 return ft,hb,root/'ft-final/libfreetype.a',root/'hb-restricted/libharfbuzz.a'
def notice_text(repo,ft,hb,source):
 entries=[('Wang MIT',repo/'LICENSE'),('FreeType license selector',ft/'LICENSE.TXT'),('FreeType FTL',ft/'docs/FTL.TXT'),('HarfBuzz Old MIT',hb/'COPYING'),('HarfBuzz Microsoft USE',hb/'src/ms-use/COPYING'),('Unicode data license',source/'Unicode-LICENSE.txt')]
 out=bytearray(b'Wang official compiler-owned Apple arm64 font provider.\nThis software is based in part on the work of the FreeType Team.\nFreeType 2.15.0 (FTL) and HarfBuzz 15.2.0 (Old MIT) from exact verified source.\nSystem libSystem and libc++ are OS ABI dependencies, not redistributed SDK stubs.\nNo system font discovery, external runtime font libraries, or user toolchain.\n')
 for title,p in entries:out+=b'\n--- '+title.encode()+b' ---\n'+p.read_bytes().replace(b'\r\n',b'\n')+b'\n'
 for name in ('src/base/fthash.c','include/freetype/internal/fthash.h','src/autofit/ft-hb-ft.c','src/autofit/ft-hb-decls.h','src/autofit/ft-hb-types.h','src/autofit/hb-script-list.h'):
  b=(ft/name).read_bytes();comments=re.findall(rb'/\*.*?\*/',b,re.S);notes=[c for c in comments[:8] if b'Copyright' in c or b'Permission' in c];assert notes,name;out+=b'\n--- FreeType bundled source notice '+name.encode()+b' ---\n'+b'\n'.join(notes)+b'\n'
 return bytes(out)
def main():
 p=argparse.ArgumentParser();p.add_argument('--maintainer',action='store_true',required=True);p.add_argument('--source-archives',type=Path,required=True);p.add_argument('--out-dir',type=Path,required=True);p.add_argument('--log',type=Path,required=True);p.add_argument('--repo',type=Path,default=Path(__file__).resolve().parent.parent);p.add_argument('--verified-library-cache',type=Path);p.add_argument('--retain-verified-library-cache',type=Path,help='exclusive maintainer cache output for paired current font profiles');p.add_argument('--gui',action='store_true',help='exact typed Metal + font profile');p.add_argument('--cmake',default='/opt/homebrew/bin/cmake');p.add_argument('--ninja',default='/opt/homebrew/bin/ninja');a=p.parse_args();assert a.maintainer and os.uname().sysname=='Darwin' and os.uname().machine=='arm64';repo=a.repo.resolve();source=a.source_archives.resolve();out=a.out_dir.resolve();assert out.is_dir() and a.log.parent.is_dir();assert not a.log.exists();
 for n,h in INPUTS.items():assert sha((source/n).read_bytes())==h,n
 src=repo/'crates/wang-aot/src';base=repo/'scripts/build-aot-apple-stock.py';sources=runpy.run_path(str(base))['sources'](src)
 for n in (*EXTRAS,*(GUI_EXTRAS if a.gui else ())):sources[n]=(src/n).read_bytes()
 manifest=''.join(f'{sha(b)}  {n}\n' for n,b in sorted(sources.items())).encode();abi=sources['font_stock_abi.txt'];symbols=typed_symbols(abi,sources['FontRuntime.inc'],'wang_font_face_',11)
 stem='runtime-arm64-macos-gui-font' if a.gui else STEM;notice_name='stock-apple-gui-font-NOTICES.txt' if a.gui else 'stock-apple-font-NOTICES.txt'
 if a.gui:
  gui_abi=sources['gui_stock_abi.txt'];gui_symbols=typed_symbols(gui_abi,sources['GuiSurfaceRuntime.inc'],'wang_gui_',6);assert not set(symbols)&set(gui_symbols);symbols=sorted(symbols+gui_symbols)
 os.environ['ZERO_AR_DATE']='1';os.environ['SOURCE_DATE_EPOCH']='1791835422'
 with tempfile.TemporaryDirectory(prefix='wang-apple-font-release-') as td:
  root=Path(td);os.chmod(root,0o700);ft,hb,ftlib,hblib=build_libs(root,source,a.cmake,a.ninja,a.log,a.verified_library_cache.resolve() if a.verified_library_cache else None)
  if a.retain_verified_library_cache:
   cache=a.retain_verified_library_cache.resolve();assert not a.verified_library_cache and not cache.exists();cache.mkdir(parents=False,mode=0o700)
   for n,h in LIBRARY_HASHES.items():
    b=(root/n).read_bytes();assert sha(b)==h;npath=cache/n;npath.parent.mkdir(parents=True,exist_ok=True)
    with npath.open('xb') as f:f.write(b)
  for n,b in sources.items():(root/n).write_bytes(b)
  (root/'base.c').write_bytes(sources['runtime.c']+b'\n'+sources['log_runtime.c']);(root/'font_types.c').write_bytes(sources['runtime_types.c']+b'\n#include "FontRuntime.inc"\n'+(b'\n#include "GuiSurfaceRuntime.inc"\n' if a.gui else b''))
  common=['-arch','arm64','-mmacosx-version-min=12.0','-O2','-DNDEBUG',f'-ffile-prefix-map={root}=/wang-font-release']
  run('/usr/bin/clang',*common,'-I',root,'-c',root/'base.c','-o',root/'base.o');run('/usr/bin/clang',*common,'-I',root,'-c',root/'font_types.c','-o',root/'types.o');run('/usr/bin/clang',*common,'-std=c11','-Wall','-Wextra','-Werror','-I',root/'ft-final/include','-I',ft/'include','-I',hb/'src','-c',root/'FontProvider.c','-o',root/'font.o');run('/usr/bin/clang','-arch','arm64','-mmacosx-version-min=12.0','-c',root/'apple_stock_slots.S','-o',root/'slots.o')
  if a.gui:run('/usr/bin/clang',*common,'-fobjc-arc','-I',root,'-c',root/'GuiMetalProvider.m','-o',root/'gui.o')
  ordinary=globals_defined(repo/'crates/wang-aot/assets/runtime-arm64-macos.macho');assert len(ordinary)==273 and sha(('\n'.join(sorted(ordinary))+'\n').encode())=='ecc5cdf57b9bca06be279f1568ceb331249d25c603761b433f38006f44775ae9';typed={'_'+s for s in symbols};assert not ordinary&typed;expected=ordinary|typed;exports=('\n'.join(sorted(expected))+'\n').encode();(root/'exports.txt').write_bytes(exports)
  template=root/stem;link=['/usr/bin/clang++',*common,root/'slots.o',root/'base.o',root/'types.o',root/'font.o',ftlib,hblib,*([root/'gui.o','-framework','Foundation','-framework','Metal'] if a.gui else []),'-Wl,-dead_strip','-Wl,-exported_symbols_list,'+str(root/'exports.txt'),'-Wl,-fixup_chains','-Wl,-S','-Wl,-x','-Wl,-segprot,__WANG_RX,r-x,r-x','-Wl,-segprot,__WANG_RO,r--,r--','-Wl,-segprot,__WANG_RW,rw-,rw-','-Wl,-segaddr,__WANG_RX,0x100800000','-Wl,-segaddr,__WANG_RO,0x100c00000','-Wl,-segaddr,__WANG_RW,0x101000000','-Wl,-segaddr,__LINKEDIT,0x101400000','-Wl,-map,'+str(root/'link.map'),'-o',template]
  run(*link);image=template.read_bytes();run(*link);assert image==template.read_bytes() and 0<len(image)<8*1024*1024;run('/usr/bin/codesign','--verify','--strict',template)
  imports=[l.strip().split(' (',1)[0] for l in run('/usr/bin/otool','-L',template).splitlines()[1:]];assert imports==(GUI_IMPORTS if a.gui else IMPORTS),imports;assert globals_defined(template)==expected,(sorted(globals_defined(template)-expected),sorted(expected-globals_defined(template)))
  objects=(root/'link.map').read_text().split('# Sections:',1)[0].splitlines()
  for l in objects:
   if re.match(r'^\[\s*\d+\]',l):
    v=l.split(']',1)[1].strip();assert v=='linker synthesized' or v in {str(root/n) for n in ('slots.o','base.o','types.o','font.o',*(['gui.o'] if a.gui else []))} or any(v.startswith(str(lib)+'(') and v.endswith(')') for lib in (ftlib,hblib)) or v.endswith('.tbd'),v
  for b in (image,ftlib.read_bytes(),hblib.read_bytes()):assert str(root).encode() not in b and b'/opt/homebrew/' not in b and b'/Users/solarisneko/' not in b
  for n,b in sources.items():assert (src/n).read_bytes()==b
  notice=notice_text(repo,ft,hb,source);receipt={'format':'wang-stock-apple-font-release/1','target':'aarch64-apple-darwin','layout':'sparse-virtual-user-segments/1','provider_abi':'wang-font-stock-v4','provider_signature_sha256':sha(abi),'provider_symbols':symbols,'exact_export_count':len(expected),'exact_export_names_sha256':sha(exports),'asset_sha256':sha(image),'asset_bytes':len(image),'notices_sha256':sha(notice),'source_manifest_sha256':sha(manifest),'renderer_sha256':sha(Path(__file__).read_bytes()),'base_renderer_sha256':sha(base.read_bytes()),'base_asset_sha256':sha((repo/'crates/wang-aot/assets/runtime-arm64-macos.macho').read_bytes()),'source_archives':INPUTS,'library_config_hashes':{n:LIBRARY_HASHES[n] for n in LIBRARY_HASHES if n.endswith('.h')},'maintainer_exact_cache_reused':a.verified_library_cache is not None,'restricted_ft_options':PATCHES,'hb_compile_flags':HB_FLAGS,'freetype_archive_sha256':sha(ftlib.read_bytes()),'harfbuzz_archive_sha256':sha(hblib.read_bytes()),'toolchain':run('/usr/bin/clang','--version').splitlines()[0],'minimum_macos':'12.0 declaration only','slots_bytes_each':16384,'virtual_slot_capacity_bytes_each':4194304,'system_imports':imports,'sdk_stubs_redistributed':False,'repeat_link_equal':True,'remapped_build_paths':True}
  if a.gui:
   gui_notice=(repo/'crates/wang-aot/assets/stock-apple-gui-NOTICES.txt').read_bytes();notice+=b'\n--- Exact Metal provider notice ---\n'+gui_notice;receipt.update({'format':'wang-stock-apple-gui-font-release/1','provider_abi':'wang-gui-font-stock-v4','gui_provider_signature_sha256':sha(gui_abi),'gui_renderer_sha256':sha((repo/'scripts/build-aot-apple-gui-stock.py').read_bytes()),'gui_asset_sha256':sha((repo/'crates/wang-aot/assets/runtime-arm64-macos-gui.macho').read_bytes()),'gui_notices_sha256':sha(gui_notice),'font_asset_sha256':sha((repo/'crates/wang-aot/assets/runtime-arm64-macos-font.macho').read_bytes()),'notices_sha256':sha(notice)})
  files={stem+'.macho':image,stem+'.sha256':(sha(image)+'\n').encode(),stem+'.sources':manifest,stem+'.release.json':(json.dumps(receipt,sort_keys=True,indent=2)+'\n').encode(),notice_name:notice}
  for n,b in files.items():
   tmp=out/(n+'.candidate-'+str(os.getpid()));tmp.write_bytes(b);os.replace(tmp,out/n)
  print(json.dumps(receipt,sort_keys=True))
if __name__=='__main__':main()
