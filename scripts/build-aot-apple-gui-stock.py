#!/usr/bin/env python3
"""Maintainer-only exact Apple arm64 GUI provider template; never user build."""
import argparse,hashlib,json,os,re,runpy,subprocess,tempfile
from pathlib import Path
EXTRA=('GuiMetalProvider.m','GuiMetalProvider.h','GuiSurfaceRuntime.inc','gui_stock_abi.txt')
IMPORTS=['/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation','/System/Library/Frameworks/Metal.framework/Versions/A/Metal','/usr/lib/libSystem.B.dylib','/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation','/usr/lib/libobjc.A.dylib']
def digest(b):return hashlib.sha256(b).hexdigest()
def command(*argv):return subprocess.run([str(a) for a in argv],check=True,capture_output=True,text=True).stdout
def main():
 p=argparse.ArgumentParser();p.add_argument('--maintainer',required=True,action='store_true');p.add_argument('--repo',type=Path,default=Path(__file__).resolve().parent.parent);p.add_argument('--out-dir',type=Path);a=p.parse_args();assert a.maintainer and os.uname().sysname=='Darwin' and os.uname().machine=='arm64'
 repo=a.repo.resolve();src=repo/'crates/wang-aot/src';assets=(a.out_dir or repo/'crates/wang-aot/assets').resolve();assert assets.is_dir();base=repo/'scripts/build-aot-apple-stock.py';base_sources=runpy.run_path(str(base))['sources'];source=base_sources(src)
 for name in EXTRA:source[name]=(src/name).read_bytes()
 manifest=''.join(f'{digest(b)}  {name}\n' for name,b in sorted(source.items()));abi=source['gui_stock_abi.txt'];expected=['_'+line.split()[0] for line in abi.decode().splitlines()];assert len(expected)==4 and len(set(expected))==4
 notice=(b'Wang compiler-owned Apple arm64 offscreen Metal provider (MIT).\nOnly Wang runtime code, exact MSL and linking metadata are embedded.\nApple Foundation, Metal, CoreFoundation, libobjc and libSystem are OS ABI dynamic imports, not redistributed SDK stubs.\nMaintainer SDK and toolchain prepare this release asset only; users do not invoke them.\n\n'+(repo/'LICENSE').read_bytes())
 with tempfile.TemporaryDirectory(prefix='wang-apple-gui-release-') as td:
  root=Path(td);os.chmod(root,0o700)
  for name,b in source.items():(root/name).write_bytes(b)
  (root/'base.c').write_bytes(source['runtime.c']+b'\n'+source['log_runtime.c']);(root/'gui_types.c').write_bytes(source['runtime_types.c']+b'\n#include "GuiSurfaceRuntime.inc"\n')
  common=['-arch','arm64','-mmacosx-version-min=12.0','-O2','-DNDEBUG']
  command('/usr/bin/clang',*common,'-I',root,'-c',root/'base.c','-o',root/'base.o');command('/usr/bin/clang',*common,'-I',root,'-c',root/'gui_types.c','-o',root/'types.o');command('/usr/bin/clang',*common,'-fobjc-arc','-I',root,'-c',root/'GuiMetalProvider.m','-o',root/'gpu.o');command('/usr/bin/clang','-arch','arm64','-mmacosx-version-min=12.0','-c',root/'apple_stock_slots.S','-o',root/'slots.o')
  template=root/'runtime-arm64-macos-gui';link=['/usr/bin/clang',*common,root/'slots.o',root/'base.o',root/'types.o',root/'gpu.o','-framework','Foundation','-framework','Metal','-Wl,-fixup_chains','-Wl,-segprot,__WANG_RX,r-x,r-x','-Wl,-segprot,__WANG_RO,r--,r--','-Wl,-segprot,__WANG_RW,rw-,rw-','-Wl,-segaddr,__WANG_RX,0x100400000','-Wl,-segaddr,__WANG_RO,0x100800000','-Wl,-segaddr,__WANG_RW,0x100c00000','-Wl,-segaddr,__LINKEDIT,0x101000000','-Wl,-map,'+str(root/'link.map'),'-o',template];command(*link);initial=template.read_bytes();command(*link);assert initial==template.read_bytes(),'non-reproducible GUI repeat link'
  command('/usr/bin/codesign','--verify','--strict',template)
  imports=[line.strip().split(' (',1)[0] for line in command('/usr/bin/otool','-L',template).splitlines()[1:]];assert imports==IMPORTS,imports
  exports=[line.split()[-1] for line in command('/usr/bin/nm','-g',template).splitlines() if ' T _wang_gui_' in line];assert sorted(exports)==sorted(expected),exports
  objects=(root/'link.map').read_text().split('# Sections:',1)[0].splitlines();records=[line for line in objects if re.match(r'^\[\s*\d+\]',line)]
  for line in records:
   value=line.split(']',1)[1].strip();assert value=='linker synthesized' or value in {str(root/n) for n in ('slots.o','base.o','types.o','gpu.o')} or value.endswith('.tbd'),value
  data=template.read_bytes();assert 0<len(data)<2*1024*1024;assert all((src/n).read_bytes()==b for n,b in source.items())
  receipt={'asset_sha256':digest(data),'notices_sha256':digest(notice),'source_manifest_sha256':digest(manifest.encode()),'renderer_sha256':digest(Path(__file__).read_bytes()),'base_renderer_sha256':digest(base.read_bytes()),'provider_abi_sha256':digest(abi),'toolchain':command('/usr/bin/clang','--version').splitlines()[0],'layout':'sparse-virtual-user-segments/1','provider':'offscreen-metal/1','slots_bytes_each':16384,'virtual_slot_capacity_bytes_each':4194304,'repeat_link_equal':True,'sdk_stubs_redistributed':False,'system_imports':imports,'scope':'explicit typed Metal offscreen profile; actual macOS arm64 only; release-time toolchain; no user FFI, SDK, compiler or fallback'}
  files={'runtime-arm64-macos-gui.macho':data,'runtime-arm64-macos-gui.sha256':(digest(data)+'\n').encode(),'runtime-arm64-macos-gui.sources':manifest.encode(),'stock-apple-gui-NOTICES.txt':notice,'runtime-arm64-macos-gui.release.json':(json.dumps(receipt,indent=2)+'\n').encode()}
  for name,b in files.items():
   path=assets/name;tmp=assets/(name+'.candidate-'+str(os.getpid()));tmp.write_bytes(b);os.replace(tmp,path)
  print(json.dumps(receipt,sort_keys=True))
if __name__=='__main__':main()
