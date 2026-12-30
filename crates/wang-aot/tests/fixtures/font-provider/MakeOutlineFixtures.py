"""Independent small synthetic source fixtures for WFO1 curve/closure/limits.
No third-party font or compiler dependency. Not a font to redistribute.
"""
from struct import pack,pack_into
from pathlib import Path
from hashlib import sha256
import sys
def checksum(data):
 b=bytes(data)+b'\0'*((-len(data))%4);return sum(int.from_bytes(b[i:i+4],'big') for i in range(0,len(b),4))&0xffffffff
def common(magic,num_glyphs,boxes,maps,maxp,loca_format,lsbs):
 head=bytearray(54);pack_into('>IIIIHH',head,0,0x10000,0x10000,0,0x5F0F3CF5,0,1000);pack_into('>hhhhHHhhh',head,36,*boxes,0,8,2,loca_format,0)
 hhea=bytearray(36);pack_into('>IhhhHhhhhhhh',hhea,0,0x10000,900,-200,0,700,0,0,700,1,0,0,0);pack_into('>H',hhea,34,num_glyphs)
 assert len(lsbs)==num_glyphs;hmtx=b''.join(pack('>Hh',700,v) for v in lsbs)
 seg=sorted(maps)+[(65535,0)];n=len(seg);power=1<<(n.bit_length()-1)
 fmt4=pack('>HHHHHHH',4,16+8*n,0,2*n,2*power,power.bit_length()-1,2*n-2*power)
 fmt4+=b''.join(pack('>H',c) for c,g in seg)+b'\0\0'+b''.join(pack('>H',c) for c,g in seg)
 fmt4+=b''.join(pack('>H',(g-c)&65535) for c,g in seg)+bytes(2*n)
 cmap=pack('>HHHHI',0,1,3,1,12)+fmt4
 vals=b'';records=b''
 for id,s in ((1,'Wang Outline Synthetic'),(2,'Regular'),(4,'Wang Outline Synthetic Regular'),(6,'WangOutlineSynthetic')):
  b=s.encode('utf-16be');records+=pack('>HHHHHH',3,1,0x409,id,len(b),len(vals));vals+=b
 name=pack('>HHH',0,4,6+len(records))+records+vals
 post=pack('>I',0x30000)+bytes(28);os2=bytearray(78);pack_into('>HhHH',os2,0,0,700,400,5);pack_into('>HH',os2,64,32,67);pack_into('>hhhHH',os2,68,900,-200,0,900,200)
 return {b'head':head,b'hhea':hhea,b'maxp':maxp,b'hmtx':hmtx,b'cmap':cmap,b'name':name,b'post':post,b'OS/2':os2}
def sfnt(magic,tables):
 n=len(tables);power=1<<(n.bit_length()-1);out=bytearray(magic+pack('>HHHH',n,power*16,power.bit_length()-1,n*16-power*16)+bytes(16*n));offsets={}
 for i,(tag,data) in enumerate(sorted(tables.items())):
  off=len(out);offsets[tag]=off;pack_into('>4sIII',out,12+i*16,tag,checksum(data),off,len(data));out+=data+b'\0'*((-len(data))%4)
 pack_into('>I',out,offsets[b'head']+8,(0xB1B0AFBA-checksum(out))&0xffffffff);return out
def simple(contours):
 pts=[v for c in contours for v in c];xs=[p[0] for p in pts];ys=[p[1] for p in pts]
 g=pack('>hhhhh',len(contours),min(xs),min(ys),max(xs),max(ys))
 end=0
 for c in contours:end+=len(c);g+=pack('>H',end-1)
 g+=b'\0\0'+bytes(int(p[2]) for p in pts) # on-curve flags, signed 16-bit deltas
 for values in (xs,ys):
  prior=0
  for v in values:g+=pack('>h',v-prior);prior=v
 return g
def ttf():
 # A exact quadratic, B same composite translated (100,-50), space empty,
 # C two oppositely oriented square contours.
 glyphs=[b'',simple([[(0,0,1),(250,700,0),(500,0,1)]]),
         pack('>hhhhhHHhh',-1,100,-50,600,650,3,1,100,-50),b'',
         simple([[(0,0,1),(0,500,1),(500,500,1),(500,0,1)],[(100,100,1),(400,100,1),(400,400,1),(100,400,1)]]),
         simple([[(i%2, i%3, 1) for i in range(4097)]]),
         simple([[(0,0,1),(1,0,1),(1,1,1)]]*129)]
 glyf=b'';offset=[0]
 for g in glyphs:
  glyf+=g+b'\0'*((-len(g))%4);offset.append(len(glyf))
 maxp=pack('>I14H',0x10000,7,4097,129,3,1,2,0,0,0,0,0,0,1,1)
 t=common(b'\0\1\0\0',7,(0,-50,600,700),[(32,3),(65,1),(66,2),(67,4),(68,5),(69,6)],maxp,1,[0,0,100,0,0,0,0])
 t[b'glyf']=glyf;t[b'loca']=b''.join(pack('>I',v) for v in offset)
 return sfnt(b'\0\1\0\0',t)
def index(items):
 if not items:return b'\0\0'
 offsets=[1];data=b''
 for item in items:data+=item;offsets.append(len(data)+1)
 assert offsets[-1]<256;return pack('>HB',len(items),1)+bytes(offsets)+data
def num(n):return bytes([n+139]) if -107<=n<=107 else b'\x1c'+pack('>h',n)
def cff():
 # A cubic starts (100,0), controls (100,400),(500,400), ends (500,0).
 header=b'\x01\x00\x04\x04';names=index([b'WangOutlineCFF']);strings=index([]);globals_=index([])
 charset=b'\x00'+pack('>H',34)
 charstrings=index([b'\x0e',num(100)+num(0)+b'\x15'+b''.join(num(x) for x in [0,400,400,0,0,-400])+b'\x08\x0e'])
 def top(off1,off2):return index([b'\x1d'+pack('>i',off1)+b'\x0f'+b'\x1d'+pack('>i',off2)+b'\x11'])
 start=len(header+names+top(0,0)+strings+globals_)
 t=common(b'OTTO',2,(100,0,500,400),[(65,1)],pack('>IH',0x00005000,2),0,[0,100])
 t[b'CFF ']=header+names+top(start,start+len(charset))+strings+globals_+charset+charstrings
 return sfnt(b'OTTO',t)
assert len(sys.argv)==2
root=Path(sys.argv[1]);root.mkdir()
for name,b in [('outline.ttf',ttf()),('outline.otf',cff())]:
 with (root/name).open('xb') as f:f.write(b)
 print(name,len(b),sha256(b).hexdigest())
