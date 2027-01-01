"""Versioned signed-only ARM64 PE structural profile. No release/import authority.
Derived from immutable historical base renderer 50e7c95a; legacy renderer untouched.
Call the exact security observation before/after compact; no raw PE execution."""
import struct,hashlib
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
def z(b,p,end=None):end=len(b) if end is None else end;check(0<=p<end<=len(b),'name range');q=b.find(b'\0',p,end);check(0<q-p<=255,'name terminator');return b[p:q].decode('ascii')

class SignedPe:
 def __init__(self,b):
  self.b=b;check(0<len(b)<=MAX and b[:2]==b'MZ','DOS/range');p=u32(b,0x3c);o=p+24
  check(b[p:p+4]==b'PE\0\0' and u16(b,p+4)==0xaa64,'AA64 only')
  check(u32(b,p+12)==u32(b,p+16)==0 and u16(b,p+20)==240,'stripped COFF/optional header')
  check(u32(b,p+8)==0 and u32(b,o+64)==0,'signed raw timestamp/checksum must already be zero')
  check(u16(b,o)==0x20b and u16(b,o+68)==3 and u16(b,o+70)&0x160==0x160 and u32(b,o+32)==PAGE and u32(b,o+36)==ALIGN and u32(b,o+108)==16,'PE32+ console/ASLR/NX/alignment')
  self.pe=p;self.opt=o;self.header=u32(b,o+60);self.base=u64(b,o+24);self.image=u32(b,o+56);n=u16(b,p+6)
  check(0<n<=32 and o+240+40*n<=self.header<=len(b) and self.header%ALIGN==0,'header')
  self.sec={};ranges=[];virtual=[]
  for i in range(n):
   q=o+240+40*i;name=b[q:q+8].split(b'\0',1)[0].decode('ascii');vs,va,ln,raw,_,_,nr,nl,ch=rd(b,'<IIIIIIHHI',q+8)
   check(name not in self.sec and vs>0 and va>=self.header and va%PAGE==0 and va+align(max(vs,ln),PAGE)<=self.image and ch&0xa0000000!=0xa0000000 and nr==nl==0,'section bounds/rights')
   check((ln==raw==0) or (ln>0 and raw>=self.header and raw%ALIGN==ln%ALIGN==0 and raw+ln<=len(b)),'raw bounds')
   if ln:ranges.append((raw,raw+ln))
   virtual.append((va,va+align(max(vs,ln),PAGE)));self.sec[name]=(q,vs,va,ln,raw,ch)
  prev=self.header
  for a,z in sorted(ranges):check(a>=prev and not any(b[prev:a]),'raw overlap/nonzero gap');prev=z
  check(prev==len(b),'overlay');prev=0
  for a,z in sorted(virtual):check(a>=prev,'virtual overlap');prev=z
  for i in range(16):
   r,n=self.dir(i)
   if i in (1,3,5,9,10,12):check(r>0 and n>0,'required directory');self.off(r,n)
   else:check(r==n==0,'unadmitted directory')
 def dir(self,i):return rd(self.b,'<II',self.opt+112+8*i)
 def off(self,r,n):
  rows=[s for s in self.sec.values() if s[2]<=r and r+n<=s[2]+s[3]];check(len(rows)==1,'RVA outside raw section');return rows[0][4]+r-rows[0][2]
 def directory(self,i):r,n=self.dir(i);p=self.off(r,n);return self.b[p:p+n]
 def name(self,r):
  start=self.off(r,1);end=next(s[4]+s[3] for s in self.sec.values() if s[4]<=start<s[4]+s[3]);return z(self.b,start,end)
 def relocs(self):
  data=self.directory(5);out=set();at=0
  while at<len(data):
   page,n=rd(data,'<II',at);check(page%PAGE==0 and 8<=n<=len(data)-at and n%4==0,'relocation block')
   for pos in range(at+8,at+n,2):
    v=u16(data,pos)
    if not v:continue
    check(v>>12==10 and (v&4095)+8<=PAGE,'DIR64 only');r=page+(v&4095);self.off(r,8);check(r not in out,'duplicate relocation');out.add(r)
   at+=n
  return out

def imports(p):
 b=p.b;r,n=p.dir(1);start=p.off(r,n);rows=set();count=0
 for q in range(start,start+n,20):
  check(q+20<=start+n and count<=64,'import descriptors');ilt,ts,fw,d,iat=rd(b,'<IIIII',q)
  if not any((ilt,ts,fw,d,iat)):check(q+20==start+n,'import terminator');return rows
  check(ts==fw==0 and ilt and d and iat,'named unbound imports');dll=p.name(d);check(dll.endswith('.dll'),'DLL name');count+=1
  k=0
  while True:
   v=u64(b,p.off(ilt+k*8,8));check(v==u64(b,p.off(iat+k*8,8)),'IAT/ILT mismatch')
   if not v:break
   check(v<2**32 and len(rows)<512,'ordinal/range');sym=p.name(v+2);row=dll+'!'+sym;check(row not in rows,'duplicate import');rows.add(row);k+=1
 raise ValueError('missing import terminator')

def compact(b,expected_imports,export_names):
 p=SignedPe(b);check(expected_imports and imports(p)==set(expected_imports) and len(expected_imports)==len(set(expected_imports)),'reviewed exact import set')
 check(0<len(export_names)<=1024 and len(set(export_names))==len(export_names),'reviewed exports')
 _,vs,va,ln,raw,ch=p.sec['.wangmap'];check(vs==16+8*len(export_names) and ln>=vs and ch&0xe0000000==0x40000000 and u64(b,raw)==0x00314d50474e4157 and u64(b,raw+8)==len(export_names),'map bounds')
 _,textvs,textva,_,_,_=p.sec['.text'];targets=[u64(b,raw+16+8*i)-p.base for i in range(len(export_names))];check(all(textva<=x<textva+textvs and x%4==0 for x in targets) and len(set(targets))==len(targets),'exact map RX targets')
 fixes=p.relocs();check(all(va+16+8*i in fixes for i in range(len(export_names))),'map DIR64 authority');out=bytearray(b[:p.header]);wr(out,'<I',p.pe+8,0);wr(out,'<I',p.opt+64,0);code=data=0
 for name,(q,vs,va,ln,raw,ch) in p.sec.items():
  if not ln:continue
  payload=b[raw:raw+ln]
  if name in SLOTS:
   check(vs==ln==CAP and ch&0xe0000000=={'.wangrx':0x60000000,'.wangro':0x40000000,'.wangrw':0xc0000000,'.wangrel':0x40000000}[name],'slot contract')
   check(payload[:4]==b'\0\0\x20\xd4' and not any(payload[4:]) if name=='.wangrx' else not any(payload),'slot sentinel');payload=payload[:PAGE]
  dest=align(len(out),ALIGN);out.extend(bytes(dest-len(out)));out.extend(payload);wr(out,'<II',q+16,len(payload),dest)
  if ch&0x20:code+=len(payload)
  if ch&0x40:data+=len(payload)
 wr(out,'<II',p.opt+4,code,data);q=SignedPe(bytes(out));check(set(SLOTS)<=set(q.sec) and q.image==p.image and q.base==p.base,'virtual image unchanged')
 for name,s in p.sec.items():
  t=q.sec[name];check((s[1],s[2],s[5])==(t[1],t[2],t[5]),'section rights/RVA changed')
  if s[3]:
   check(t[3]==(PAGE if name in SLOTS else s[3]),'non-slot raw extent changed')
   check(q.b[t[4]:t[4]+t[3]]==b[s[4]:s[4]+t[3]],'retained bytes changed')
 for i in (1,3,5,9,10,12):check(q.dir(i)==p.dir(i) and q.directory(i)==p.directory(i),'directory changed')
 check(imports(q)==set(expected_imports) and p.relocs()==q.relocs(),'import/relocation set changed');return bytes(out)

