"""Maintainer-only temporary TTC from the two exact original OFL Noto inputs.
Do not redistribute the derived collection; preserve originals/licenses.
"""
from pathlib import Path
from struct import pack,unpack_from,pack_into
from hashlib import sha256
import sys
assert len(sys.argv)==4
pins=['d45f67f0a7c0ca3f256950777ce6a61cc7ce5f9696d02900cbbaac25f8aa7d16','c358a69de3df5f423a8946a7b03e3126fb6ba116f1130a463455b4e39e1f0742']
body=bytearray(b'ttcf'+pack('>IIII',0x10000,2,0,0));starts=[]
for name,pin in zip(sys.argv[1:3],pins):
 src=bytearray(Path(name).read_bytes());assert sha256(src).hexdigest()==pin
 base=(len(body)+3)&~3;body+=b'\0'*(base-len(body));starts.append(base);n=unpack_from('>H',src,4)[0];assert n<128
 for i in range(n):
  at=12+i*16;tag,cs,off,size=unpack_from('>4sIII',src,at);assert off+size<=len(src);pack_into('>I',src,at+8,off+base)
  if tag==b'head':pack_into('>I',src,off+8,0)
 body+=src
pack_into('>II',body,12,*starts);assert len(body)==25366940 and sha256(body).hexdigest()=='0f53c5803b8aa0ba0d4e10934892159c7c2b132e50083181dd58952289c0bd96'
with Path(sys.argv[3]).open('xb') as f:f.write(body)
print(len(body),sha256(body).hexdigest())
