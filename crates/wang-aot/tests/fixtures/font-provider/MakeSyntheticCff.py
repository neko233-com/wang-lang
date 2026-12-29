from struct import pack,pack_into
from pathlib import Path
from hashlib import sha256
import sys

def index(items):
    if not items:return b'\0\0'
    offsets=[1];data=b''
    for item in items:data+=item;offsets.append(len(data)+1)
    assert offsets[-1]<256
    return pack('>HB',len(items),1)+bytes(offsets)+data

def num(n):
    if -107<=n<=107:return bytes([n+139])
    return b'\x1c'+pack('>h',n)

def dictint(n):return b'\x1d'+pack('>i',n)
header=b'\x01\x00\x04\x04'; names=index([b'WangSyntheticCFF']); strings=index([]); globals_=index([])
charset=b'\x00'+pack('>H',34) # Standard String A
charstrings=index([b'\x0e',num(100)+num(0)+b'\x15'+b''.join(num(x) for x in [400,0,0,700,-400,0,0,-700])+b'\x05\x0e'])
def top(off1,off2):return index([dictint(off1)+b'\x0f'+dictint(off2)+b'\x11'])
start=len(header+names+top(0,0)+strings+globals_);cff=header+names+top(start,start+len(charset))+strings+globals_+charset+charstrings
head=bytearray(54);pack_into('>IIIIHH',head,0,0x10000,0x10000,0,0x5F0F3CF5,0,1000);pack_into('>hhhhHHhhh',head,36,0,0,500,700,0,8,2,0,0)
hhea=bytearray(36);pack_into('>IhhhHhhhhhhh',hhea,0,0x10000,900,-200,0,600,0,0,500,1,0,0,0);pack_into('>H',hhea,34,2)
maxp=pack('>IH',0x00005000,2);hmtx=pack('>HhHh',600,0,600,100)
fmt4=pack('>HHHHHHH',4,32,0,4,4,1,0)+pack('>HHH',65,65535,0)+pack('>HH',65,65535)+pack('>hh',-64,1)+pack('>HH',0,0)
cmap=pack('>HHHHI',0,1,3,1,12)+fmt4
entries=[(1,'Wang Synthetic CFF'),(2,'Regular'),(4,'Wang Synthetic CFF Regular'),(6,'WangSyntheticCFF')];records=b'';vals=b''
for id,s in entries:
    b=s.encode('utf-16be');records+=pack('>HHHHHH',3,1,0x409,id,len(b),len(vals));vals+=b
name=pack('>HHH',0,len(entries),6+len(records))+records+vals
post=pack('>I',0x30000)+bytes(28);os2=bytearray(78);pack_into('>HhHH',os2,0,0,600,400,5);pack_into('>HH',os2,64,65,65);pack_into('>hhhHH',os2,68,900,-200,0,900,200)
tables={b'CFF ':cff,b'head':head,b'hhea':hhea,b'maxp':maxp,b'hmtx':hmtx,b'cmap':cmap,b'name':name,b'post':post,b'OS/2':os2}
def checksum(data):
    b=bytes(data)+b'\0'*((-len(data))%4);return sum(int.from_bytes(b[i:i+4],'big') for i in range(0,len(b),4))&0xffffffff
n=len(tables);power=1<<(n.bit_length()-1);out=bytearray(b'OTTO'+pack('>HHHH',n,power*16,power.bit_length()-1,n*16-power*16)+bytes(16*n));offsets={}
for i,(tag,data) in enumerate(sorted(tables.items())):
    off=len(out);offsets[tag]=off;pack_into('>4sIII',out,12+i*16,tag,checksum(data),off,len(data));out+=data+b'\0'*((-len(data))%4)
pack_into('>I',out,offsets[b'head']+8,(0xB1B0AFBA-checksum(out))&0xffffffff)
assert len(sys.argv)==2
p=Path(sys.argv[1]);assert sha256(out).hexdigest()=='6c3b8f2b90dfcb4d515c02511f18d0a767b9916f2c4101880287b7e55273a9cb'
with p.open('xb') as f:f.write(out)
print(len(out),sha256(out).hexdigest())
