# Isolated scalable PE release/patch feasibility only, not public renderer.
import struct,hashlib,sys
from pathlib import Path
PAGE=4096; ALIGN=512; CAP=4*1024*1024; MAX=32*1024*1024; SLOTS=('.wangrx','.wangro','.wangrw','.wangrel')
def check(x,msg):
 if not x:raise ValueError(msg)
def rd(b,f,p):check(0<=p<=len(b)-struct.calcsize(f),'read bounds');return struct.unpack_from(f,b,p)
def wr(b,f,p,*v):check(0<=p<=len(b)-struct.calcsize(f),'write bounds');struct.pack_into(f,b,p,*v)
def u16(b,p):return rd(b,'<H',p)[0]
def u32(b,p):return rd(b,'<I',p)[0]
def u64(b,p):return rd(b,'<Q',p)[0]
def align(n,a):check(a>0 and a&(a-1)==0,'alignment');return(n+a-1)&-a
def sha(b):return hashlib.sha256(b).hexdigest()
def z(b,p,end=None):end=len(b) if end is None else end;check(0<=p<end<=len(b),'name range');q=b.find(b'\0',p,end);check(q>=p and q-p<=4096,'name terminator');return b[p:q].decode('ascii')
class Pe:
 def __init__(self,b):
  self.b=b;check(len(b)<=MAX and b[:2]==b'MZ','DOS');pe=u32(b,0x3c);check(b[pe:pe+4]==b'PE\0\0' and u16(b,pe+4)==0x8664,'PE machine');self.pe=pe;self.opt=opt=pe+24;check(u16(b,pe+20)==240 and u16(b,opt)==0x20b and u16(b,opt+68)==3 and u16(b,opt+70)&0x160==0x160 and u32(b,opt+32)==PAGE and u32(b,opt+36)==ALIGN,'PE32+ ASLR/NX/console');check(u32(b,pe+12)==0 and u32(b,pe+16)==0,'COFF symbol tables not stripped');n=u16(b,pe+6);header=u32(b,opt+60);self.header=header;check(0<n<=32 and opt+240+n*40<=header<=len(b) and header%ALIGN==0,'header range');self.base=u64(b,opt+24);self.image=u32(b,opt+56);self.secs={};prev=header;virt=[]
  for i in range(n):
   p=opt+240+i*40;name=b[p:p+8].split(b'\0',1)[0].decode('ascii');vs,va,ln,raw=u32(b,p+8),u32(b,p+12),u32(b,p+16),u32(b,p+20);ch=u32(b,p+36);check(name not in self.secs and va%PAGE==0 and vs>0 and va+align(max(vs,ln),PAGE)<=self.image and ch&0xa0000000!=0xa0000000,'section VA/W^X');check(ln>0 and raw%ALIGN==0 and ln%ALIGN==0 and raw>=prev and raw+ln<=len(b),'section raw order/bounds');check(not any(b[prev:raw]),'nonzero raw gap');prev=raw+ln;lo,hi=va,va+align(max(vs,ln),PAGE);check(all(hi<=a or e<=lo for a,e in virt),'overlapping VA pages');virt.append((lo,hi));self.secs[name]=(p,vs,va,ln,raw,ch)
  check(prev==len(b) and u32(b,opt+108)==16,'unexpected overlay/directory count');check(all(self.dir(i)==(0,0) for i in (0,2,4,6,7,8,10,11,13,14,15)),'unexpected directories');
  for i in (1,3,5,9,12):r,n=self.dir(i);check(r and n,'missing required directory');self.off(r,n)
 def dir(self,i):return u32(self.b,self.opt+112+8*i),u32(self.b,self.opt+116+8*i)
 def off(self,r,n):s=[s for s in self.secs.values() if s[2]<=r and r+n<=s[2]+s[3]];check(len(s)==1,'RVA outside file-backed section');return s[0][4]+r-s[0][2]
 def directory(self,i):r,n=self.dir(i);p=self.off(r,n);return self.b[p:p+n]
 def relocs(self):
  b=self.directory(5);pos=0;out={}
  while pos<len(b):
   page,size=rd(b,'<II',pos);check(page%PAGE==0 and size>=8 and size%4==0 and pos+size<=len(b),'reloc block')
   for p in range(pos+8,pos+size,2):
    v=u16(b,p)
    if not v:continue
    check(v>>12==10 and (v&4095)+8<=PAGE,'DIR64 only');at=page+(v&4095);self.off(at,8);check(at not in out,'duplicate base reloc');out[at]=True
   pos+=size
  return out

def repack(pe,replacements,compact):
 out=bytearray(pe.b[:pe.header]);wr(out,'<I',pe.pe+8,0);wr(out,'<I',pe.opt+64,0);sizecode=0;sizedata=0
 for name,(p,vs,va,ln,raw,ch) in pe.secs.items():
  data=pe.b[raw:raw+ln];newvs=vs
  if name in SLOTS:
   check(vs==CAP and ch&0xe0000000=={'.wangrx':0x60000000,'.wangro':0x40000000,'.wangrw':0xc0000000,'.wangrel':0x40000000}[name],'slot authority')
   if compact:
    check(ln==CAP,'raw template capacity');check(data[:2]==b'\x0f\x0b' and not any(data[2:]) if name=='.wangrx' else not any(data),'slot sentinel');data=data[:PAGE]
   else:
    check(name in replacements and ln==PAGE,'compact template shape');data=replacements[name];check(0<len(data)<=CAP,'slot cap');newvs=align(len(data),PAGE)
  newraw=align(len(out),ALIGN);newlen=align(len(data),ALIGN);out.extend(bytes(newraw-len(out)));out.extend(data);out.extend(bytes(newlen-len(data)));wr(out,'<I',p+8,newvs);wr(out,'<II',p+16,newlen,newraw)
  if ch&0x20:sizecode+=newlen
  if ch&0x40:sizedata+=newlen
 wr(out,'<II',pe.opt+4,sizecode,sizedata)
 return out

def compact(b):
 pe=Pe(b);out=repack(pe,{},True);q=Pe(out)
 for i in (1,3,5,9,12):check(pe.dir(i)==q.dir(i) and pe.directory(i)==q.directory(i),'runtime directory changed')
 check(pe.relocs()==q.relocs(),'runtime base reloc changed');return out

# Release-only alias canonicalization. Never called by a normal user linker.
def strict_imports(b,strict=True):
 p=Pe(b);r,n=p.dir(1);off=p.off(r,n);q=off;desc=[];rows=[];seen=set()
 def span(v,width):
  ix=p.off(v,width);check(ix+width<=off or ix>=off+n,"import referenced storage overlaps descriptors");return ix
 while True:
  check(q+20<=off+n and len(desc)<=64,"descriptor bounds");c=rd(b,"<IIIII",q);ilt,ts,fw,d,iat=c
  if not any(c):check(q+20==off+n,"descriptor terminator");break
  check(ts==fw==0 and ilt and iat and d,"unbound named descriptor");dll=z(b,p.off(d,1));span(d,len(dll)+1);k=0;items=[]
  while True:
   v=u64(b,span(ilt+k*8,8));check(v==u64(b,span(iat+k*8,8)),"IAT differs from import names")
   if v==0:break
   check(v>>63==0 and len(rows)<512,"ordinal/import bound");sym=z(b,p.off(v+2,1));span(v,len(sym)+3);row=dll+"!"+sym
   if strict:check(row not in seen,"duplicate import")
   seen.add(row);rows.append(row);items.append((sym,v,ilt+k*8,iat+k*8));k+=1
  desc.append((dll,c,items));q+=20
 return p,r,n,off,desc,rows
def normalize_secure_alias(b,exports):
 p,r,n,off,desc,rows=strict_imports(b,False);check(n==400 and len(desc)==19 and len(rows)==346 and len(set(rows))==241,"reviewed import shape")
 a,c,x=desc[2];a2,c2,x2=desc[3];check(a==a2=="kernel32.dll" and c[:3]==c2[:3] and c[4]==c2[4] and c[3]!=c2[3] and x==x2 and len(x)==105,"not exact redundant ILT/IAT alias")
 check(len(desc)==len({(z[0],z[1][0],z[1][4]) for z in desc})+1,"unexpected alias descriptors");check(all(p.dir(i)==(0,0) or i==1 or p.dir(i)[0]+p.dir(i)[1]<=r or r+n<=p.dir(i)[0] for i in range(16)),"overlapping directory");rel=p.relocs();check(all(v+8<=r or v>=r+n for v in rel),"descriptor relocation")
 out=bytearray(b);start=off+60;out[start:off+n-20]=b[start+20:off+n];out[off+n-20:off+n]=bytes(20);at=p.opt+124;wr(out,"<I",at,n-20);out=bytes(out)
 q,rr,nn,oo,dd,rows2=strict_imports(out,True);check(rr==r and nn==380 and oo==off and len(dd)==18 and len(rows2)==len(set(rows2))==241 and set(rows2)==set(rows) and dd==desc[:3]+desc[4:],"canonical import set");check(len(out)==len(b) and p.secs==q.secs and p.relocs()==q.relocs() and all(p.dir(i)==q.dir(i) for i in range(16) if i!=1) and all(p.directory(i)==q.directory(i) for i in (3,5,9,12)),"changed runtime directories/pages");check(all(x==y or at<=i<at+4 or start<=i<off+n for i,(x,y) in enumerate(zip(b,out))),"changed unauthorized bytes")
 mp=q.secs[".wangmap"];t=q.secs[".text"];check(len(exports)==len(set(exports))==69 and mp[1]==16+8*len(exports) and u64(out,mp[4])==0x00314d50474e4157 and u64(out,mp[4]+8)==len(exports),"exact export map");values=[u64(out,mp[4]+16+8*i)-q.base for i in range(len(exports))];check(len(set(values))==69 and all(t[2]<=v<t[2]+t[1] for v in values) and all(mp[2]+16+8*i in rel for i in range(69)),"RX export relocation authority");check(t[2]<=u32(out,q.opt+16)<t[2]+t[1],"real CRT entry")
 return out,sorted(rows2)
