#!/usr/bin/env python3
"""Maintainer-only, exact same-pin stock0 Mac native TLS1.3/H2/H3 peers."""
import hashlib,json,os,pathlib,platform,re,runpy,selectors,shutil,signal,subprocess,sys,time
P=pathlib.Path
def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def main():
    need(len(sys.argv)==4,'usage: VerifyMacSecure.py CLI SHA NEW_RECEIPT_DIR')
    cli=P(sys.argv[1]).resolve(strict=True);pin=sys.argv[2];out=P(sys.argv[3]);root=P.cwd().resolve();temp=P(os.environ['RUNNER_TEMP']).resolve(strict=True)
    need(platform.system()=='Darwin' and platform.machine()=='arm64' and os.environ.get('RUNNER_ARCH')=='ARM64' and os.environ.get('GITHUB_ACTIONS')=='true','exact hosted Mac arm64')
    need(out.parent.resolve()==temp and not out.exists() and not out.is_symlink() and re.fullmatch('[0-9a-f]{64}',pin) and sha(cli)==pin,'owned receipt and exact compiler')
    out.mkdir();raw=out/'raw';raw.mkdir();work=out/'work';work.mkdir();empty=work/'empty-tools';empty.mkdir();home=work/'home';home.mkdir()
    stock={'PATH':str(empty),'HOME':str(home),'WANG_HOME':str(home/'wang'),'CWANG':'0','LANG':'C','TZ':'UTC','TMPDIR':str(work)}
    receipt={'format':'wang-final-mac-secure/1','compiler_sha256':pin,'source_commit':os.environ['COMMIT'],'source_tree':os.environ['TREE'],'steps':{}}
    def save():
        (out/'receipt.json').write_text(json.dumps(receipt,sort_keys=True,indent=2)+'\n')
    def run(label,argv,env=stock,timeout=60):
        stdout=raw/(label+'.out');stderr=raw/(label+'.err')
        with stdout.open('xb') as so,stderr.open('xb') as se:
            q=subprocess.Popen(list(map(str,argv)),cwd=root,env=env,stdout=so,stderr=se,start_new_session=True)
            deadline=time.monotonic()+timeout
            while q.poll() is None:
                if time.monotonic()>deadline or stdout.stat().st_size>4*1024**2 or stderr.stat().st_size>4*1024**2:
                    os.killpg(q.pid,signal.SIGKILL);q.wait(timeout=5);raise RuntimeError(label+' timeout/log bound')
                time.sleep(.1)
        receipt['steps'][label]={'exit':q.returncode,'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr)};save()
        need(q.returncode==0,label+' failed; inspect raw receipt')
        return stdout.read_text()
    # Actual stock target selection with no external compiler/tool discovery.
    targets=json.loads(run('target-provider',[cli,'targets','--json']))
    selected=[x for x in targets['native'] if x['name']=='macos']
    need(len(selected)==1 and selected[0]['cwang']=='0' and selected[0]['toolchain']=='in-tree-macho-experimental','exact ordinary Mac provider selection')
    def build(label,source):
        dest=work/(label+'-output');run(label+'-build',[cli,'build-bin',source,'--backend','native','--target','macos','--no-plugins','-o',dest],timeout=120)
        exe=dest/source.stem;need(exe.is_file() and not exe.is_symlink() and os.access(exe,os.X_OK),'exact generated executable')
        row=json.loads((dest/'wang.pack.json').read_text());need(row['target']=='bin-aot','exact generated native pack')
        need('Mach-O 64-bit executable arm64' in run(label+'-file',['/usr/bin/file',exe]),'Mach-O ARM64 image')
        run(label+'-codesign',['/usr/bin/codesign','--verify','--strict',exe])
        receipt['steps'][label+'-build']['sha256']=sha(exe);save();return exe
    cert=work/'certs';cert.mkdir();tls=root/'tests/fixtures/TlsRawFacadePeer.py';py=sys.executable
    run('local-certificates',[py,'-I','-B','-c','import runpy,pathlib,sys;runpy.run_path(sys.argv[1])["certs"](pathlib.Path(sys.argv[2]))',tls,cert])
    run('cert-der',['/usr/bin/openssl','x509','-in',cert/'server.pem','-outform','DER','-out',cert/'server.der'])
    run('key-der',['/usr/bin/openssl','pkcs8','-topk8','-nocrypt','-in',cert/'server.key','-outform','DER','-out',cert/'server-key.der'])
    shutil.copyfile(cert/'bad.der',cert/'untrusted.der')
    tls_exe=build('tls-native',root/'tests/fixtures/TlsRawFacadeGate.wang')
    text=run('tls-native-peer',[py,'-I','-B','-c','import runpy,pathlib,sys;p,b,c=map(pathlib.Path,sys.argv[1:]);g=runpy.run_path(str(p))["gate"];[g(c,b,k) for k in ("good","name","ca","truncated","deadline","preflight")]',tls,tls_exe,cert],timeout=100)
    want=['good: accepted=1 authenticated_application=65537 bytes','name: accepted=1 authenticated_application=0 bytes','ca: accepted=1 authenticated_application=0 bytes','truncated: accepted=1 authenticated_application=65537 bytes','deadline: accepted=1 authenticated_application=0 bytes','preflight: accepted=0 authenticated_application=0 bytes'];need(text.splitlines()==want,'independent raw TLS exact cases')
    # Independent Go stdlib H2 peer; no packages fetched and no C toolchain.
    go=shutil.which('go');need(go is not None,'native Go peer compiler unavailable');peer=work/'h2-peer'
    genv={**os.environ,'GOTOOLCHAIN':'local','GOPROXY':'off','GOSUMDB':'off','GOOS':'darwin','GOARCH':'arm64','CGO_ENABLED':'0','GOCACHE':str(work/'go-cache'),'GOPATH':str(work/'go-path')}
    run('independent-h2-peer-build',[go,'build','-trimpath','-o',peer,root/'crates/wang-h2-tls-runtime/tests/peer_gate.go'],env=genv,timeout=180)
    need('Mach-O 64-bit executable arm64' in run('independent-h2-peer-file',['/usr/bin/file',peer]),'Go peer native ARM64')
    h2=build('h2-native',root/'crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang')
    text=run('h2-native-peer',[peer,h2,cert],timeout=80)
    want=['Independent Go TLS ALPN H2 client: one TCP connection, concurrent held+fast streams, exact 256KiB each way, trailers, reset isolation, graceful GOAWAY','Independent Go TLS ALPN H2 origin: client adapter multiplexed two streams on same TCP, exact 256KiB each way and trailers','TLS ALPN H2 negative client: wrong CA/name/HTTP1 ALPN/missing ALPN rejected with zero application bytes'];need(all(text.splitlines().count(x)==1 for x in want),'independent H2 exact cases')
    h3=build('h3-native',root/'crates/wang-aot/tests/fixtures/H3NativeProbe.wang')
    # Same-stack two actual native processes; not external implementation
    # interoperability. Read exact ephemeral loopback address before client.
    q=subprocess.Popen([str(h3),'server',str(cert/'server.der'),str(cert/'server-key.der')],env=stock,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True,cwd=root)
    try:
        with selectors.DefaultSelector() as sel:
            sel.register(q.stdout,selectors.EVENT_READ);deadline=time.monotonic()+5;ready=b''
            while not ready.endswith(b'\n'):
                need(len(ready)<128 and time.monotonic()<deadline and bool(sel.select(timeout=max(0,deadline-time.monotonic()))),'H3 native readiness timeout')
                ch=os.read(q.stdout.fileno(),1);need(bool(ch),'H3 native readiness EOF');ready+=ch
        m=re.fullmatch(rb'ready 127\.0\.0\.1:([1-9][0-9]{0,4})\n',ready);need(m is not None and int(m[1])<=65535,'H3 exact loopback port')
        text=run('h3-client',[h3,'client','127.0.0.1:'+m[1].decode(),cert/'ca.der','localhost'],timeout=25)
        so,se=q.communicate(timeout=20)
        need(q.returncode==0 and not se and not (raw/'h3-client.err').read_bytes() and text.strip()=='Wang native H3 client 256KiB, fast while held, trailers, cancel and after PASS' and so.decode().strip()=='Wang native H3 server 256KiB, held/fast, trailers, cancel and after PASS','native H3 same-stack exact receipt')
        (raw/'h3-server.out').write_bytes(ready+so);(raw/'h3-server.err').write_bytes(se)
        receipt['steps']['h3-server']={'exit':q.returncode,'stdout_sha256':sha(raw/'h3-server.out'),'stderr_sha256':sha(raw/'h3-server.err'),'same_stack':True};save()
    finally:
        if q.poll() is None:os.killpg(q.pid,signal.SIGKILL);q.wait(timeout=5)
    need(sha(cli)==pin,'compiler changed')
    # Never upload temporary certificates/private keys or redundant test binaries.
    need(work.parent==out and not work.is_symlink(),'owned proof work directory')
    shutil.rmtree(work);receipt['complete']=True;save();print(json.dumps(receipt,sort_keys=True))
if __name__=='__main__':main()
