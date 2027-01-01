#!/usr/bin/env python3
"""Private in-run typed AOT fixture. Only ephemeral 127.0.0.1, no binary export."""
import hashlib,json,os,re,shutil,socket,ssl,subprocess,sys,threading
from pathlib import Path
if not __debug__ or not sys.flags.isolated or not sys.flags.dont_write_bytecode:raise SystemExit("isolated Python required")
HOST="x86_64-unknown-linux-gnu"
TEST="http_stock_fixture::private_http_typed_stock_fixture"
STEM="runtime-x64-linux-http-local-musl"
def sha(b):return hashlib.sha256(b).hexdigest()
def raw(p,cap):
 assert p.is_file() and not p.is_symlink() and 0<p.stat().st_size<=cap
 return p.read_bytes()
def dump(p,x):
 assert not p.exists() and not p.is_symlink()
 b=json.dumps(x,sort_keys=True,indent=2).encode()+b"\n";assert len(b)<=65536
 with p.open("xb") as f:f.write(b)
def main(repo,root):
 assert repo.is_absolute() and root.is_absolute() and root.resolve()==root and root.is_dir() and not root.is_symlink()
 fixture=root/"typed-http-fixture";fixture.mkdir(mode=0o700)
 evidence=root/"evidence";assert evidence.is_dir() and not evidence.is_symlink()
 env={"PATH":"/usr/bin:/bin","HOME":str(root/"launch-home"),"TMPDIR":str(root/"launch-tmp"),"LANG":"C","LC_ALL":"C","TZ":"UTC","CWANG":"0"}
 stage="fixture-provider-custody";partial={};rows=[];listeners=[]
 def run(args,timeout=20,cwd=fixture,env=env,cap=16*1024*1024):
  x=subprocess.run(list(map(str,args)),cwd=cwd,env=env,capture_output=True,timeout=timeout)
  assert len(x.stdout)<=cap and len(x.stderr)<=cap,"fixture-output-cap"
  return x
 try:
  p=root/"provider-output";r=raw(p/(STEM+".diagnostic.json"),65536);receipt=json.loads(r)
  image=raw(root/"private-runtime.elf",16*1024*1024);notices=raw(p/"stock-linux-http-local-NOTICES.txt",4*1024*1024)
  assert receipt["format"]=="wang-stock-linux-http-local-diagnostic/1" and receipt["target"]=="x86_64-unknown-linux-musl" and receipt["repeat_link_equal"] is True and receipt["runtime_execution"] is False
  assert sha(image)==receipt["image_sha256"] and sha(notices)==receipt["notice_sha256"] and len(image)==receipt["image_bytes"]
  assert receipt["provider_signature_sha256"]=="dbc013e52e3730dbc424def7051f53fae4710093f16ecf5dbecc5dd627e103cc" and len(receipt["symbol_owners"])==6 and set(receipt["ordinary_symbol_owners"])=={"wang_http_response"}
  auth_raw=raw(root/"ToolAuthority.json",16*1024*1024);assert sha(auth_raw)==receipt["tool_authority_sha256"]
  auth=json.loads(auth_raw);assert auth["host"]==HOST
  def tool(n):
   row=auth["inputs"][n];p=root/row["path"];assert p.resolve(strict=True)==p and p.is_relative_to(root)
   b=raw(p,512*1024*1024);assert len(b)==row["bytes"] and sha(b)==row["sha256"];return p
  cargo,rustc=tool("cargo"),tool("rustc")
  for name,b in (("template.elf",image),("notices.txt",notices),("provider.json",r)):
   q=fixture/name;with_fd=os.open(q,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
   with os.fdopen(with_fd,"wb") as fp:fp.write(b)
  partial={"provider_sha256":sha(r),"template_sha256":sha(image),"notice_sha256":sha(notices)}
  stage="fixture-certs"
  # Test-only ephemeral local PKI, not a product root, OS trust store or signed tool.
  openssl=Path("/usr/bin/openssl");assert openssl.is_file()
  def opens(*args):
   x=run([openssl,*args]);assert x.returncode==0,"fixture-openssl"
   return x.stdout
  for n in ("ca","other"):
   opens("req","-x509","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-days","2","-sha256","-subj","/CN=Private HTTP fixture "+n,"-addext","basicConstraints=critical,CA:TRUE","-addext","keyUsage=critical,keyCertSign,cRLSign","-keyout",n+".key","-out",n+".pem")
   opens("x509","-in",n+".pem","-outform","DER","-out",n+".der")
  for n,ip,serial in (("good","127.0.0.1","1"),("wrong-san","127.0.0.2","2")):
   opens("req","-new","-newkey","ec","-pkeyopt","ec_paramgen_curve:prime256v1","-nodes","-subj","/CN=Private HTTP fixture leaf","-keyout",n+".key","-out",n+".csr")
   (fixture/(n+".ext")).write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:"+ip+"\n")
   opens("x509","-req","-in",n+".csr","-CA","ca.pem","-CAkey","ca.key","-set_serial",serial,"-days","2","-sha256","-extfile",n+".ext","-out",n+".pem")
  cases=[]
  for mode,ca,cert in (("plain",None,None),("trusted","ca","good"),("wrong-ca","other","good"),("wrong-san","ca","wrong-san")):
   s=socket.socket(socket.AF_INET,socket.SOCK_STREAM);s.bind(("127.0.0.1",0));s.listen(2);listeners.append(s)
   port=s.getsockname()[1];assert s.getsockname()[0]=="127.0.0.1"
   cases.append({"mode":mode,"port":port,"caDerHex":raw(fixture/(ca+".der"),16384).hex() if ca else ""})
  dump(fixture/"cases.json",cases)
  stage="fixture-cargo-compile"
  cache=root/"cargo-cache";assert cache.is_dir() and not cache.is_symlink()
  env2=dict(env,LD_LIBRARY_PATH=str(rustc.parent.parent/"lib"),CARGO_HOME=str(cache),CARGO_TARGET_DIR=str(root/"fixture-target"),CARGO_NET_OFFLINE="true",CARGO_BUILD_JOBS="2",CARGO_INCREMENTAL="0",CARGO_PROFILE_TEST_DEBUG="0",CARGO_TERM_COLOR="never",RUSTC=str(rustc),WANG_PRIVATE_HTTP_FIXTURE_ROOT=str(fixture))
  lock=raw(repo/"Cargo.lock",2*1024*1024);assert sha(lock)==receipt["parent_lock_sha256"]
  build=run([cargo,"test","--offline","--locked","-p","wang-aot","--lib","--target",HOST,"--no-run","-j2","--message-format=json"],timeout=1800,cwd=repo,env=env2,cap=32*1024*1024)
  partial.update({"cargo_exit":build.returncode,"cargo_stdout_sha256":sha(build.stdout),"cargo_stderr_sha256":sha(build.stderr)})
  artifacts=[];codes=[]
  for line in build.stdout.splitlines():
   try:x=json.loads(line)
   except (ValueError,UnicodeDecodeError):continue
   if x.get("reason")=="compiler-message":
    msg=x.get("message",{});code=(msg.get("code") or {}).get("code")
    if msg.get("level")=="error" and isinstance(code,str) and re.fullmatch(r"E[0-9]{4}",code):codes.append(code)
   if x.get("reason")=="compiler-artifact" and x.get("target",{}).get("name")=="wang_aot" and x["target"].get("kind")==["lib"] and x.get("profile",{}).get("test") is True and x["target"].get("src_path")==str(repo/"crates/wang-aot/src/lib.rs") and x.get("executable"):
    artifacts.append(Path(x["executable"]))
  partial["rust_error_codes"]=sorted(set(codes))[:32]
  assert build.returncode==0,"fixture-cargo-compile"
  assert raw(repo/"Cargo.lock",2*1024*1024)==lock,"fixture-lock-drift"
  assert len(artifacts)==1,"fixture-libtest-identity";exe=artifacts[0]
  assert exe.is_absolute() and exe.resolve(strict=True)==exe and exe.is_relative_to(root/"fixture-target")
  partial["libtest_sha256"]=sha(raw(exe,512*1024*1024))
  stage="fixture-typed-link"
  tested=run([exe,TEST,"--exact","--nocapture","--test-threads=1"],timeout=120,env=env2)
  partial.update({"libtest_exit":tested.returncode,"libtest_stdout_sha256":sha(tested.stdout),"libtest_stderr_sha256":sha(tested.stderr)})
  # Exact finite fixture checkpoints and bounded source/stock error classes.
  phases={"hosted","default",*(f"case-{i}" for i in range(4))}
  stages={"entry","cwang0","root-ready","provider-receipt-verified","cases-verified","hosted-refused","default-refused","complete"}|{p+"-"+q for p in phases for q in ("source-check","source-checked","compiler-init","lower","lowered","object-import","ordinary-refusal","strong-prepare","strong-prepared","repeat-prepare","repeat-equal","image-written")}
  points=[];diagnostics=[]
  for line in tested.stdout.splitlines():
   for prefix in (b"WANG_HTTP_FIXTURE_STAGE ",b"WANG_HTTP_FIXTURE_DIAG "):
    at=line.find(prefix)
    if at<0:continue
    assert not line[:at] or line[:at]==("test "+TEST+" ... ").encode(),"fixture-progress-prefix"
    tail=line[at+len(prefix):].decode("ascii")
    if prefix.endswith(b"STAGE "):
     assert tail in stages and len(points)<64,"fixture-progress-stage"
     points.append(tail)
    else:
     phase,sep,detail=tail.partition(" ")
     assert sep and phase in stages and re.fullmatch(r"[A-Za-z0-9 ._+:-]{1,120}",detail) and len(diagnostics)<32,"fixture-progress-diagnostic"
     diagnostics.append({"stage":phase,"detail":detail})
  partial["libtest_checkpoints"]=points;partial["libtest_diagnostics"]=diagnostics
  # Only bounded fixed ELF error text; no raw paths, code or log.
  for msg in re.findall(rb'stock Linux ELF: ([A-Za-z0-9 ._+:-]{1,100})',tested.stderr+tested.stdout):
   partial["stock_gate"]=msg.decode("ascii");break
  assert tested.returncode==0 and b"running 1 test" in tested.stdout and b"1 passed; 0 failed" in tested.stdout and points[-1:]==["complete"],"fixture-typed-link"
  stage="fixture-local-execution"
  response=b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nX-Trace: yes\r\nConnection: close\r\n\r\n"+bytes([0,255,128,195])
  for i,(case,s) in enumerate(zip(cases,listeners)):
   mode=case["mode"];positive=mode in ("plain","trusted");out={"accepts":0,"requests":0,"tls":None,"alpn":None,"handshake_failed":False,"server_ok":False}
   server_errors=[]
   def serve():
    try:
     s.settimeout(8)
     conn,peer=s.accept();out["accepts"]+=1;assert peer[0]=="127.0.0.1"
     with conn:
      conn.settimeout(4);stream=conn
      if mode!="plain":
       ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.minimum_version=ctx.maximum_version=ssl.TLSVersion.TLSv1_3;ctx.set_alpn_protocols(["http/1.1"])
       cert="wrong-san" if mode=="wrong-san" else "good"
       ctx.load_cert_chain(str(fixture/(cert+".pem")),str(fixture/(cert+".key")))
       try:stream=ctx.wrap_socket(conn,server_side=True)
       except ssl.SSLError:out["handshake_failed"]=True;assert not positive
      if not out["handshake_failed"]:
       with stream:
        if mode!="plain":out["tls"]=stream.version();out["alpn"]=stream.selected_alpn_protocol()
        head=bytearray()
        while not head.endswith(b"\r\n\r\n"):
         b=stream.recv(1)
         if not b:break
         head.extend(b);assert len(head)<=4096
        if head:
         assert positive and head.startswith(b"GET /binary HTTP/1.1\r\n") and head.endswith(b"\r\n\r\n")
         out["requests"]+=1;stream.sendall(response)
     s.settimeout(.3)
     try:
      extra,_=s.accept();out["accepts"]+=1;extra.close()
     except TimeoutError:pass
     out["server_ok"]=True
    except Exception as e:server_errors.append(type(e).__name__)
   binary=fixture/("case-"+str(i)+".elf");body=raw(binary,16*1024*1024);assert body[:7]==b"\x7fELF\x02\x01\x01"
   t=threading.Thread(target=serve,daemon=True);t.start()
   child=run([binary],timeout=10,cap=65536);t.join(10);assert not t.is_alive()
   row={"mode":mode,"image_sha256":sha(body),"image_bytes":len(body),"exit":child.returncode,"stdout_sha256":sha(child.stdout),"stderr_sha256":sha(child.stderr),**out}
   rows.append(row);assert not server_errors and out["server_ok"] and out["accepts"]==1,"fixture-one-accept"
   assert child.returncode==0 and child.stderr==b"","fixture-executable-exit"
   value=json.loads(child.stdout);assert set(value)=={"Body","Error","Headers","Ok","Status","Version"}
   if positive:
    assert out["requests"]==1 and value["Ok"] is True and value["Status"]==200 and value["Version"]=="HTTP/1.1"
    assert value["Body"]==bytes([0,255,128,195]).decode("utf-8","replace") and value["Headers"]["x-trace"]=="yes" and value["Error"]==""
    if mode=="trusted":assert out["tls"]=="TLSv1.3" and out["alpn"]=="http/1.1"
   else:
    assert out["requests"]==0 and out["handshake_failed"] and value["Ok"] is False and value["Status"]==0 and value["Version"] is None and value["Headers"]=={} and value["Body"]=="" and value["Error"]
   row["projection_verified"]=True
  assert len(rows)==4 and raw(repo/"Cargo.lock",2*1024*1024)==lock
  dump(evidence/"TypedHttpFixture.json",{"format":"wang-private-http-typed-native-witness/1","target":"x86_64-unknown-linux-musl","cwANG":0,"status":"success","stage":"complete","partial":partial,"cases":rows,"external_network":False,"public_httpfetch_semantics":False,"redistribution_authorized":False})
 except Exception as e:
  reason=str(e)
  if not re.fullmatch(r"[a-zA-Z0-9 ._+:-]{1,100}",reason):reason="fixture-guard-refused"
  dump(evidence/"TypedHttpFixture.json",{"format":"wang-private-http-typed-native-witness/1","target":"x86_64-unknown-linux-musl","cwANG":0,"status":"failure","stage":stage,"reason":reason,"error_type":type(e).__name__,"partial":partial,"cases":rows,"external_network":False,"public_httpfetch_semantics":False,"redistribution_authorized":False})
  raise SystemExit("private typed fixture failed; see bounded receipt") from None
 finally:
  for s in listeners:s.close()
if __name__=="__main__":
 assert len(sys.argv)==3;main(Path(sys.argv[1]).resolve(strict=True),Path(sys.argv[2]))
