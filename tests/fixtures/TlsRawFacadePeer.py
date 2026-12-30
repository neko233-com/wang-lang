#!/usr/bin/env python3
"""Independent synthetic raw TLS1.3 local facade peer; maintainer only."""
import pathlib,ssl,sys,socket,subprocess,tempfile,threading,os,time
def certs(root):
    # Fresh throwaway synthetic identities; no user trust store or system writes.
    def run(*args):subprocess.run(['/usr/bin/openssl',*args],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=10,cwd=root)
    for stem,name in [('ca','Local Domain CA'),('bad','Independent Untrusted CA')]:
        run('req','-x509','-newkey','ec','-pkeyopt','ec_paramgen_curve:P-256','-pkeyopt','ec_param_enc:named_curve','-nodes','-days','1','-sha256','-subj',f'/CN={name}','-addext','basicConstraints=critical,CA:TRUE','-addext','keyUsage=critical,keyCertSign,cRLSign','-keyout',f'{stem}.key','-out',f'{stem}.pem')
        run('x509','-in',f'{stem}.pem','-outform','DER','-out',f'{stem}.der')
    (root/'server.ext').write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n')
    run('req','-newkey','ec','-pkeyopt','ec_paramgen_curve:P-256','-pkeyopt','ec_param_enc:named_curve','-nodes','-subj','/CN=localhost','-keyout','server.key','-out','server.csr')
    run('x509','-req','-in','server.csr','-CA','ca.pem','-CAkey','ca.key','-set_serial','1','-days','1','-sha256','-extfile','server.ext','-out','server.pem')

def receive_exact(conn,n):
    out=bytearray()
    while len(out)<n:
        x=conn.recv(n-len(out));assert x,"unexpected EOF";out.extend(x)
    return bytes(out)
def gate(root,binary,mode,runner=None):
    ca=root/('bad.der' if mode=='ca' else 'ca.der')
    ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.minimum_version=ssl.TLSVersion.TLSv1_3;ctx.maximum_version=ssl.TLSVersion.TLSv1_3;ctx.load_cert_chain(root/'server.pem',root/'server.key')
    errors=[];accepted=[];app=[]
    listener=socket.socket();listener.bind(('127.0.0.1',0));listener.listen(1);listener.settimeout(.6 if mode=='preflight' else 5)
    port=listener.getsockname()[1]
    def peer():
        raw=None;secure=None
        try:
            try:raw,_=listener.accept()
            except socket.timeout:
                assert mode=='preflight';return
            accepted.append(1);assert mode!='preflight';raw.settimeout(5)
            if mode=='deadline':assert raw.recv(1)==b'';return
            assert receive_exact(raw,1)==b'S';raw.sendall(b'Y')
            try:secure=ctx.wrap_socket(raw,server_side=True,suppress_ragged_eofs=False)
            except ssl.SSLError:
                assert mode in ('name','ca');return
            assert mode not in ('name','ca');assert secure.version()=='TLSv1.3';assert secure.selected_alpn_protocol() is None
            data=receive_exact(secure,65537);assert data==bytes((i*31+7)%251 for i in range(65537));app.append(len(data))
            if mode=='truncated':
                # A detached Windows SOCKET is not a CRT file descriptor.
                # Drop the transport without TLS close_notify on both hosts.
                secure.sendall(data[:32768]);fd=secure.detach();socket.close(fd);secure=None;return
            assert mode=='good'
            for i in range(0,len(data),4097):secure.sendall(data[i:i+4097]);time.sleep(.002)
            # Exact close_notify (ragged EOF is an exception) and no unexpected
            # plaintext/application write after Upgrade.
            assert secure.recv(1)==b''
        except BaseException as e:errors.append(repr(e))
        finally:
            if secure is not None:secure.close()
            if raw is not None:raw.close()
    worker=threading.Thread(target=peer,daemon=True);worker.start()
    try:
        if runner is None:
            child=subprocess.run([str(binary),mode,str(port),ca.read_bytes().hex()],capture_output=True,text=True,timeout=12);assert child.returncode==0 and child.stdout.strip()==mode+'-ok',(mode,child.stdout,child.stderr)
        else: runner(mode,port,ca.read_bytes().hex())
        worker.join(6);assert not worker.is_alive() and not errors,(mode,errors)
        assert len(accepted)==(0 if mode=='preflight' else 1)
        assert app==([65537] if mode in ('good','truncated') else []),(mode,app)
        print(f'{mode}: accepted={len(accepted)} authenticated_application={sum(app)} bytes')
    finally:listener.close()
def host_gate(cli,lane):
    if lane not in ('vm','wbc','both'): raise SystemExit('expected vm, wbc or both')
    fixture=pathlib.Path(__file__).with_name('TlsRawFacadeGate.wang')
    source=fixture.read_text()
    old=' const a=OperatingSystem.args();AssertEq(a.Len(),3);const mode=a.Get(0);const endpoint="127.0.0.1:"+a.Get(1);const ca=Crypto.HexDecodeBytes(a.Get(2));'
    assert source.count(old)==1 and source.count('import OperatingSystem;\n')==1 and source.count('fn main(){')==1
    source=source.replace('import OperatingSystem;\n','').replace('fn main(){','@Test\nfn ActualRawTlsFacade(){')
    with tempfile.TemporaryDirectory(prefix='wang-tlsraw-host-peer.') as folder:
        root=pathlib.Path(folder);certs(root);code=root/'TlsRawHostPeer.test.wang'
        env=os.environ.copy();env.update({'CWANG':'0','PYTHONDONTWRITEBYTECODE':'1'});env.pop('WANG_WBC_FALLBACK',None)
        for backend in (['vm','wbc'] if lane=='both' else [lane]):
            def runner(mode,port,ca):
                code.write_text(source.replace(old,f' const mode="{mode}";const endpoint="127.0.0.1:{port}";const ca=Crypto.HexDecodeBytes("{ca}");'))
                args=[str(cli),'test',str(code),'--strict','-j1','-v']
                if backend=='wbc': args+=['--wbc','--wbc-timeout-ms','9000']
                proc=subprocess.run(args,env=env,capture_output=True,text=True,timeout=14)
                assert proc.returncode==0 and ((backend=='vm' and '1 passed' in proc.stdout+proc.stderr) or (backend=='wbc' and 'pass TlsRawHostPeer.test.wang::ActualRawTlsFacade: WBC' in proc.stdout and '"passed":1' in proc.stdout and '"failed":0' in proc.stdout and '"unsupported":0' in proc.stdout)),(backend,mode,proc.stdout,proc.stderr)
            for mode in ['good','name','ca','truncated','deadline','preflight']:
                gate(root,None,mode,runner=runner)
            print(backend+' actual raw TLS facade 6/6')

if __name__=='__main__':
    if len(sys.argv)>1 and sys.argv[1]=='--host-cli':
        if len(sys.argv) not in (3,4): raise SystemExit('usage: TlsRawFacadePeer.py --host-cli WANG [vm|wbc|both]')
        host_gate(pathlib.Path(sys.argv[2]).resolve(),sys.argv[3] if len(sys.argv)==4 else 'both')
    else:
        binary=pathlib.Path(sys.argv[1]).resolve()
        with tempfile.TemporaryDirectory(prefix='wang-tlsraw-facade-peer.') as folder:
            root=pathlib.Path(folder);certs(root)
            for mode in sys.argv[2:] or ['good','name','ca','truncated','deadline','preflight']:gate(root,binary,mode)
