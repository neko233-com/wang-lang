#!/usr/bin/env python3
"""Maintainer-only Apple arm64 stock template renderer. Never run on user build."""
import argparse,hashlib,json,os,pathlib,re,shutil,subprocess,tempfile
from pathlib import Path
NAMES=('runtime.c','runtime_types.c','log_runtime.c','apple_stock_slots.S')

def digest(b):return hashlib.sha256(b).hexdigest()
def command(*argv,cwd=None):return subprocess.run([str(a) for a in argv],cwd=cwd,check=True,capture_output=True,text=True).stdout

def sources(src):
 todo=list(NAMES);out={}
 while todo:
  name=todo.pop()
  if name in out:continue
  assert re.fullmatch(r'[A-Za-z0-9_.-]+',name) and name not in ('.','..')
  b=(src/name).read_bytes();out[name]=b
  todo.extend(re.findall(r'^\s*#\s*include\s*"([^"\n]+)"',b.decode(),re.M))
 return out

def main():
 p=argparse.ArgumentParser();p.add_argument('--maintainer',action='store_true',required=True);p.add_argument('--repo',type=Path,default=Path(__file__).resolve().parent.parent);p.add_argument('--out-dir',type=Path);a=p.parse_args();assert a.maintainer and os.uname().sysname=='Darwin' and os.uname().machine=='arm64','release renderer requires Apple arm64 maintainer machine'
 repo=a.repo.resolve();src=repo/'crates/wang-aot/src';assets=a.out_dir or repo/'crates/wang-aot/assets';assets=assets.resolve();assert assets.is_dir();source=sources(src);manifest=''.join(f'{digest(b)}  {n}\n' for n,b in sorted(source.items()))
 notice=(b'Wang Apple arm64 compiler-owned runtime (MIT).\n'
         b'Only Wang runtime code and compiler-generated linking metadata are embedded;\n'
         b'Apple system dyld/libSystem are OS ABI imports, not redistributed SDK stubs.\n'
         b'Maintainer SDK and toolchain are used only to prepare this release asset.\n\n'+(repo/'LICENSE').read_bytes())
 with tempfile.TemporaryDirectory(prefix='wang-apple-release-template-') as td:
  root=Path(td);os.chmod(root,0o700)
  for name,b in source.items():(root/name).write_bytes(b)
  (root/'base.c').write_bytes(source['runtime.c']+b'\n'+source['log_runtime.c'])
  common=['-arch','arm64','-mmacosx-version-min=12.0','-O2','-DNDEBUG']
  command('/usr/bin/clang',*common,'-I',root,'-c',root/'base.c','-o',root/'base.o')
  command('/usr/bin/clang',*common,'-c',root/'runtime_types.c','-o',root/'types.o')
  command('/usr/bin/clang','-arch','arm64','-mmacosx-version-min=12.0','-c',root/'apple_stock_slots.S','-o',root/'slots.o')
  template=root/'runtime-arm64-macos';link=['/usr/bin/clang',*common,root/'slots.o',root/'base.o',root/'types.o','-Wl,-fixup_chains','-Wl,-segprot,__WANG_RX,r-x,r-x','-Wl,-segprot,__WANG_RO,r--,r--','-Wl,-segprot,__WANG_RW,rw-,rw-','-Wl,-segaddr,__WANG_RX,0x100400000','-Wl,-segaddr,__WANG_RO,0x100800000','-Wl,-segaddr,__WANG_RW,0x100c00000','-Wl,-segaddr,__LINKEDIT,0x101000000','-Wl,-map,'+str(root/'link.map'),'-o',template];command(*link);initial=template.read_bytes();command(*link);assert initial==template.read_bytes(),'non-reproducible repeat link'
  command('/usr/bin/codesign','--verify','--strict',template)
  imports=command('/usr/bin/otool','-L',template).splitlines()[1:];assert len(imports)==1 and imports[0].lstrip().startswith('/usr/lib/libSystem.B.dylib '),imports
  # Link-map object provenance: the three own compiled objects, linker
  # synthesized records, and SDK dynamic .tbd metadata only. Do not copy
  # proprietary SDK stubs or static compiler runtime archives into the asset.
  objects=(root/'link.map').read_text().split('# Sections:',1)[0].splitlines();records=[line for line in objects if re.match(r'^\[\s*\d+\]',line)]
  for line in records:
   value=line.split(']',1)[1].strip();assert value=='linker synthesized' or value in {str(root/'slots.o'),str(root/'base.o'),str(root/'types.o')} or value.endswith('.tbd'),value
  data=template.read_bytes();assert 0<len(data)<2*1024*1024;assert source==sources(src),'runtime sources changed during maintainer build'
  receipt={'asset_sha256':digest(data),'notices_sha256':digest(notice),'source_manifest_sha256':digest(manifest.encode()),'toolchain':command('/usr/bin/clang','--version').splitlines()[0], 'minimum_macos':'12.0 (deployment target only; physical earlier versions unverified)','layout':'sparse-virtual-user-segments/1','slots_bytes_each':16384,'virtual_slot_capacity_bytes_each':4194304,'repeat_link_equal':True,'renderer_sha256':digest(Path(__file__).read_bytes()),'system_imports':['/usr/lib/libSystem.B.dylib'],'sdk_stubs_redistributed':False,'scope':'Apple arm64 PIE scalable sparse virtual slots; file grows only with actual sections; no user toolchain dependency; release-time only'}
  files={'runtime-arm64-macos.macho':data,'runtime-arm64-macos.sha256':(digest(data)+'\n').encode(),'runtime-arm64-macos.sources':manifest.encode(),'stock-apple-NOTICES.txt':notice,'runtime-arm64-macos.release.json':(json.dumps(receipt,indent=2)+'\n').encode()}
  for name,b in files.items():
   path=assets/name;tmp=assets/(name+'.candidate-'+str(os.getpid()));tmp.write_bytes(b);os.replace(tmp,path)
  print(json.dumps(receipt,sort_keys=True))
if __name__=='__main__':main()
