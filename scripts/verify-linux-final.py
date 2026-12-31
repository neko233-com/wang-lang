#!/usr/bin/env python3
"""Manual standard-public native Linux qualification; no release/publication.
One native musl release build, same exact Mac-built Wasm input. Generated
stock executable gates use empty PATH and isolated HOME; independent loopback
peers and package checks do not confuse maintainer tooling with CWANG=0.
"""
import hashlib, json, os, pathlib, re, shutil, signal, stat, struct, subprocess, sys, tarfile, tempfile, time, zipfile, gzip
P=pathlib.Path
E=os.environ
VERSION='1.0.11'; TAG='v'+VERSION; REPO='neko233-com/wang-lang'
ARCH=E['QUAL_ARCH']; NAME=E['QUAL_NAME']; TARGET=ARCH+'-unknown-linux-musl'; MACHINE={'x86_64':62,'aarch64':183}[ARCH]
NATIVE={'x86_64':'linux','aarch64':'linux-arm64'}[ARCH]; HOST=ARCH+'-unknown-linux-gnu'
ROOT=P.cwd().resolve(); TEMP=P(E['RUNNER_TEMP']).resolve(strict=True); WORK=TEMP/'wang-linux-final-work'; UP=TEMP/'wang-linux-final-upload'; LOG=UP/'receipts'
COMMIT=E['CANDIDATE_COMMIT']; TREE=E['CANDIDATE_TREE']; EXPECT=E['EXPECTED_STOCK_PROVIDER']
def need(c,m):
    if not c: raise RuntimeError(m)
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def exact(x,n=64):return isinstance(x,str) and re.fullmatch('[0-9a-f]{'+str(n)+'}',x) is not None
def save():
    (UP/'qualification.json').write_text(json.dumps(receipt,sort_keys=True,indent=2)+'\n')
def disk(n):
    free=shutil.disk_usage(WORK).free;need(free>=n,'runner disk floor');return free
def shell(argv,cwd=ROOT,env=None,timeout=30):
    return subprocess.check_output(list(map(str,argv)),cwd=cwd,env=env,timeout=timeout,text=True).strip()
def clean_source():
    need(shell(['git','--no-replace-objects','rev-parse','HEAD'])==COMMIT and shell(['git','rev-parse','HEAD^{tree}'])==TREE and shell(['git','status','--porcelain'])=='','candidate identity changed')
def gate_identity():
    gate=E['WANG_GATE_COMMIT'];tree=E['WANG_GATE_TREE'];sha=E['WANG_GATE_VERIFIER_SHA256'];workflow_sha=E['WANG_GATE_WORKFLOW_SHA256']
    need(exact(gate,40) and exact(tree,40) and exact(sha) and exact(workflow_sha) and gate==E['GITHUB_SHA']==E['GITHUB_WORKFLOW_SHA'],'gate-only revision identity')
    need(shell(['git','--no-replace-objects','rev-list','--parents','-n1',gate])==gate+' '+COMMIT and shell(['git','rev-parse',gate+'^{tree}'])==tree,'gate direct product parent/tree')
    changes=shell(['git','diff','--no-renames','--name-status',COMMIT,gate]).splitlines()
    enrolled={'.github/workflows/linux-final.yml','scripts/verify-linux-final.py'}
    allowed=enrolled|{'.github/workflows/windows-arm64-final.yml','.github/workflows/windows-x64-final.yml','scripts/acquire-final-wasm-input.ps1','scripts/verify-windows-final.ps1'}
    need(len(changes)==6 and set(changes)=={'M\t'+x for x in allowed},'exact six reviewed gate modifications only')
    path=P(__file__).resolve(strict=True);need(path==TEMP/'wang-linux-gate/verify-linux-final.py' and path.is_file() and digest(path)==sha,'exact staged gate verifier')
    blob=subprocess.check_output(['git','show',gate+':scripts/verify-linux-final.py'],cwd=ROOT,timeout=30)
    need(hashlib.sha256(blob).hexdigest()==sha,'gate verifier blob identity')
    workflow=subprocess.check_output(['git','show',gate+':.github/workflows/linux-final.yml'],cwd=ROOT,timeout=30)
    need(hashlib.sha256(workflow).hexdigest()==workflow_sha,'gate workflow blob identity')
    return {'commit':gate,'tree':tree,'verifier_sha256':sha,'workflow_sha256':workflow_sha,'changed_paths':sorted(allowed)}

def run(label,argv,cwd=ROOT,env=None,timeout=120,expected=0):
    out=LOG/(label+'.out');err=LOG/(label+'.err')
    with out.open('xb') as so,err.open('xb') as se:
        q=subprocess.Popen(list(map(str,argv)),cwd=cwd,env=env,stdout=so,stderr=se,start_new_session=True)
        deadline=time.monotonic()+timeout
        while q.poll() is None:
            if time.monotonic()>deadline or shutil.disk_usage(WORK).free<1024**3 or out.stat().st_size>16*1024*1024 or err.stat().st_size>16*1024*1024 or sum(p.stat().st_size for p in LOG.iterdir() if p.is_file())>64*1024*1024:
                os.killpg(q.pid,signal.SIGKILL);q.wait(timeout=5);raise RuntimeError(label+' time/disk/log bound')
            time.sleep(.2)
        rc=q.returncode
    need(out.stat().st_size<=16*1024*1024 and err.stat().st_size<=16*1024*1024,label+' log bound')
    receipt['steps'][label]={'exit':rc,'stdout_sha256':digest(out),'stderr_sha256':digest(err)};save()
    need(rc==expected,label+' failed, exact logs retained');return out.read_text()
def elf(p,stock=False,library=False):
    need(p.is_file() and not p.is_symlink(),'ELF input is not regular')
    b=p.read_bytes();need(64<=len(b)<=256*1024*1024 and b[:7]==b'\x7fELF\x02\x01\x01','ELF64 little-endian')
    typ,isa=struct.unpack_from('<HH',b,16);need(isa==MACHINE and typ in (2,3),'wrong ELF target/type');need(not (stock or library) or typ==3,'PIE/shared ET_DYN required')
    phoff=struct.unpack_from('<Q',b,32)[0];ents,count=struct.unpack_from('<HH',b,54);need(ents==56 and 0<count<=128 and phoff+count*56<=len(b),'ELF program headers')
    rows=[struct.unpack_from('<IIQQQQQQ',b,phoff+i*56) for i in range(count)];load=[];dynamic=[];relro=[];stack=[]
    for t,f,o,v,pa,fs,ms,al in rows:
        need(o+fs<=len(b) and fs<=ms and (f&3)!=3,'ELF invalid extent/W^X')
        if t==1: load.append((v,v+ms,f,al,o,fs))
        if t==2: dynamic.append((o,fs))
        if t==0x6474e552:relro.append((v,ms))
        if t==0x6474e551:stack.append(f)
        if not library:need(t!=3,'static executable has PT_INTERP')
    need(bool(load) and len(stack)==1 and stack[0]&1==0,'ELF load/NX stack')
    if stock:
        need(len(relro)==1 and len(dynamic)==1,'stock PIE RELRO/dynamic extent')
        need(all(x[3] in (4096,65536) and x[0]%x[3]==x[4]%x[3] for x in load),'stock load-page congruence')
        require_page=65536 if ARCH=='aarch64' else 4096;need(all(x[3]==require_page for x in load),'stock architecture page envelope')
        for a,c in zip(sorted(load),sorted(load)[1:]):need(a[1]<=c[0],'ELF overlapping loads')
    tags={}
    for o,fs in dynamic:
        need(fs%16==0,'ELF dynamic table')
        for i in range(0,fs,16):
            k,v=struct.unpack_from('<QQ',b,o+i)
            if k==0:break
            if not library:need(k!=1,'static executable DT_NEEDED')
            if stock:need(k not in (17,18,19,23) and k not in tags,'stock relocation/dependency tag');tags[k]=v
        else:raise RuntimeError('dynamic table not terminated')
    relative=0
    if stock:
        need({7,8,9}<=tags.keys() and tags[9]==24 and tags[8]%24==0 and 0<tags[8]<=4*1024*1024,'stock RELA envelope')
        def mapping(v,n,file):
            found=[r for r in load if r[0]<=v and v+n<=(r[0]+r[5] if file else r[1])];need(len(found)==1,'stock relocation address outside unique segment');r=found[0];return r[4]+v-r[0],r[2]
        at,f=mapping(tags[7],tags[8],True);need(f&2==0,'readonly RELA');seen=set()
        for i in range(0,tags[8],24):
            address,info,addend=struct.unpack_from('<QQq',b,at+i);need(info==(8 if ARCH=='x86_64' else 1027) and address%8==0 and address not in seen,'exact sole RELATIVE relocation');seen.add(address);need(mapping(address,8,False)[1]==6,'RELATIVE target must be RW')
            if addend:need(addend>0,'RELATIVE addend');mapping(addend,1,False)
        relative=len(seen);need(mapping(relro[0][0],relro[0][1],False)[1]==6,'RELRO extent')
    return {'machine':isa,'type':typ,'static_executable':not library,'stock_pie':stock,'relative_relocations':relative,'sha256':digest(p),'bytes':len(b)}
def native_process(label,exe,args,env):
    elf(exe,stock=(label=='generated-process-isa'))
    q=subprocess.Popen([str(exe),*map(str,args)],env=env,cwd=ROOT,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
    try:
        for _ in range(100):
            if q.poll() is not None:break
            try:
                if P('/proc') .joinpath(str(q.pid),'exe').samefile(exe):break
            except FileNotFoundError:pass
            time.sleep(.01)
        need(q.poll() is None and P('/proc').joinpath(str(q.pid),'exe').samefile(exe),'native process is substituted/emulated')
        b=P('/proc').joinpath(str(q.pid),'exe').open('rb').read(20);need(struct.unpack_from('<H',b,18)[0]==MACHINE,'actual process ISA')
        so,se=q.communicate(timeout=10);need(q.returncode==0 and so.decode().splitlines()==['native-start','native-ok'] and not se,'runtime platform probe')
        (LOG/(label+'.out')).write_bytes(so);(LOG/(label+'.err')).write_bytes(se);receipt['steps'][label]={'exit':q.returncode,'machine':MACHINE,'actual_proc_exe':True,'stdout_sha256':digest(LOG/(label+'.out')),'stderr_sha256':digest(LOG/(label+'.err'))};save()
    finally:
        if q.poll() is None:os.killpg(q.pid,signal.SIGKILL);q.wait(timeout=5)
def acquire_wasm():
    runid=E['MAC_WASM_RUN_ID'];need(re.fullmatch('[1-9][0-9]{0,19}',runid) is not None,'Mac run ID')
    gh=shutil.which('gh');curl='/usr/bin/curl';need(gh is not None,'GitHub CLI unavailable')
    # Authentication is scoped to this actions:read job. curl strips Authorization
    # on redirects to another host; no credential forwarding override.
    meta=json.loads(shell([gh,'api',f'repos/{REPO}/actions/runs/{runid}']))
    # Independent platform candidates can start as soon as the exact named
    # producer job succeeded; the overall Mac primary still needs separate
    # final receipt before any release publication.
    need(str(meta['id'])==runid and meta['head_sha']==COMMIT and meta['head_branch']=='main' and meta['path']=='.github/workflows/final-primary.yml' and meta['event']=='workflow_dispatch' and meta['head_repository']['full_name']==REPO,'exact primary source run identity')
    # GitHub's aggregate run can be queued while the exact named producer
    # already succeeded. Another lane's terminal failure also cannot undo
    # this independent witness. A supplied primary receipt remains stricter.
    need((meta['status'] in ('queued','in_progress') and meta['conclusion'] is None) or
         (meta['status']=='completed' and meta['conclusion'] in ('success','failure')),'primary run state not eligible for independent candidate')
    attempt=meta['run_attempt'];need(type(attempt) is int and attempt>0,'exact primary attempt')
    jobs=json.loads(shell([gh,'api',f'repos/{REPO}/actions/runs/{runid}/attempts/{attempt}/jobs?per_page=100']));need(jobs['total_count']<=100 and len(jobs['jobs'])==jobs['total_count'],'exact attempt job inventory')
    producer=[j for j in jobs['jobs'] if j['name']=='wasm'];need(len(producer)==1,'exact named wasm producer job missing/ambiguous');job=producer[0]
    need(type(job['id']) is int and job['id']>0 and str(job['run_id'])==runid and job['head_sha']==COMMIT and job['status']=='completed' and job['conclusion']=='success','exact same-head wasm producer job did not succeed')
    name='wang-final-wasm-input-'+COMMIT
    inventory=json.loads(shell([gh,'api',f'repos/{REPO}/actions/runs/{runid}/artifacts?per_page=100']));need(inventory['total_count']<=100,'unexpected Mac artifact inventory')
    rows=[a for a in inventory['artifacts'] if a['name']==name];need(len(rows)==1 and rows[0]['expired'] is False,'exact Mac Wasm artifact missing/ambiguous/expired');a=rows[0]
    need(a['digest']=='sha256:'+E['MAC_WASM_ARTIFACT_SHA256'] and 0<a['size_in_bytes']<=32*1024*1024,'artifact custody digest/size')
    f=WORK/'mac-wasm.zip'; token=E['GH_TOKEN'];subprocess.run([curl,'-q','--proto','=https','--proto-redir','=https','--fail','--silent','--show-error','--location','--max-time','120','--max-filesize',str(32*1024*1024),'-H','Authorization: Bearer '+token,'-o',str(f),f'https://api.github.com/repos/{REPO}/actions/artifacts/{a["id"]}/zip'],check=True,timeout=130)
    need(digest(f)==E['MAC_WASM_ARTIFACT_SHA256'] and f.stat().st_size==a['size_in_bytes'],'exact downloaded artifact digest/size')
    out=WORK/'wasm-input';out.mkdir()
    with zipfile.ZipFile(f) as z:
        members=z.infolist();want={'wang_wasm.wasm','wang-wasm-input.json','wang-wasm-custody.json'};need(len(members)==3 and {m.filename for m in members}==want,'exact Mac artifact members')
        for m in members:
            need(not m.is_dir() and (m.external_attr>>16)&0o170000 in (0,stat.S_IFREG) and 0<m.file_size<=(16*1024*1024 if m.filename.endswith('.wasm') else 4096),'bounded regular artifact member');(out/m.filename).write_bytes(z.read(m))
    mf=out/'wang-wasm-input.json';wf=out/'wang_wasm.wasm';manifest=json.loads(mf.read_text());cust=json.loads((out/'wang-wasm-custody.json').read_text());size=int(E['MAC_WASM_RUNTIME_BYTES'])
    need(8<=size<=16*1024*1024 and digest(mf)==E['MAC_WASM_MANIFEST_SHA256'] and digest(wf)==E['MAC_WASM_RUNTIME_SHA256'] and wf.stat().st_size==size and wf.read_bytes()[:8]==b'\0asm\x01\0\0\0','Mac Wasm bytes identity')
    need(manifest=={'format':'wang.release-wasm-input/1','source':COMMIT,'bytes':size,'sha256':E['MAC_WASM_RUNTIME_SHA256']},'exact official Wasm manifest')
    need(cust['format']=='wang-final-wasm-custody/1' and cust['source_commit']==COMMIT and cust['source_tree']==TREE and str(cust['run_id'])==runid and int(cust['run_attempt'])==attempt and cust['manifest_sha256']==digest(mf) and cust['runtime_sha256']==digest(wf) and cust['runtime_bytes']==size and cust['host_os']=='Linux' and cust['host_arch']=='aarch64' and cust['rustc_version']=='1.100.1','Mac Wasm custody fields')
    receipt['wasm']={'run_id':runid,'run_attempt':attempt,'producer_job_id':job['id'],'producer_job_conclusion':'success','primary_run_status_at_acquisition':meta['status'],'primary_run_conclusion_at_acquisition':meta['conclusion'],'artifact_id':a['id'],'artifact_sha256':digest(f),'manifest_sha256':digest(mf),'runtime_sha256':digest(wf),'runtime_bytes':size,'custody_sha256':digest(out/'wang-wasm-custody.json')}
    # Optional completed primary receipt is exact if provided. Absence is
    # never qualification, even if the primary run completes meanwhile.
    primary_sha=E.get('MAC_PRIMARY_RECEIPT_SHA256','')
    if primary_sha:
        need(exact(primary_sha) and meta['status']=='completed' and meta['conclusion']=='success','supplied primary receipt requires a completed successful primary run')
        # Verify the independently supplied complete-primary receipt, not only a
        # caller-provided hash string. Do not re-download large raw Mac evidence.
        primary_name='wang-final-mac-primary-receipt-'+COMMIT
        rows=[z for z in inventory['artifacts'] if z['name']==primary_name];need(len(rows)==1 and rows[0]['expired'] is False,'exact primary receipt absent/ambiguous/expired');r=rows[0]
        need(r['digest'].startswith('sha256:') and exact(r['digest'][7:]) and 0<r['size_in_bytes']<=1024*1024,'primary receipt artifact bound/digest')
        rf=WORK/'mac-primary-receipt.zip';subprocess.run([curl,'-q','--proto','=https','--proto-redir','=https','--fail','--silent','--show-error','--location','--max-time','30','--max-filesize',str(1024*1024),'-H','Authorization: Bearer '+token,'-o',str(rf),f'https://api.github.com/repos/{REPO}/actions/artifacts/{r["id"]}/zip'],check=True,timeout=40)
        need(digest(rf)==r['digest'][7:] and rf.stat().st_size==r['size_in_bytes'],'primary receipt ZIP identity')
        with zipfile.ZipFile(rf) as z:
            rows=z.infolist();need(len(rows)==1 and rows[0].filename=='primary-complete.json' and not rows[0].is_dir() and (rows[0].external_attr>>16)&0o170000 in (0,stat.S_IFREG) and 0<rows[0].file_size<=4096,'exact bounded primary receipt member');b=z.read(rows[0])
        need(hashlib.sha256(b).hexdigest()==E['MAC_PRIMARY_RECEIPT_SHA256'],'approved primary receipt file SHA mismatch');r=json.loads(b)
        need(r['format']=='wang-final-mac-primary/1' and r['source_commit']==COMMIT and r['source_tree']==TREE and str(r['run_id'])==runid and int(r['run_attempt'])==attempt and exact(r['evidence_sha256']) and r['required_jobs']==['wasm','runtime','rust'] and r['qualification']=='all hosted primary jobs exited zero; raw receipts independently reviewable','exact completed Mac primary receipt authority')
        receipt['mac_primary_evidence_sha256']=r['evidence_sha256'];(LOG/'mac-primary-complete.json').write_bytes(b)
        receipt['mac_primary_qualified']=True
    else:
        receipt['mac_primary_qualified']=False;receipt['mac_primary_evidence_sha256']=None
    receipt['global_release_qualified']=False # only independent release coordinator can combine all target receipts
    E.pop('GH_TOKEN',None);E.pop('GITHUB_TOKEN',None);save();return wf,cust

def archive_payload(archive):
    with tarfile.open(archive,'r:gz') as t:
        members=t.getmembers();names=[m.name for m in members];need(len(members) in (1,2) and len(set(names))==len(names) and 'wang' in names and set(names)<={'wang','libwang_host.so'},'exact release flat payload')
        result={}
        for m in members:
            need(m.isfile() and 0<m.size<=256*1024*1024,'bounded regular release member');f=t.extractfile(m);need(f is not None,'release leaf');result[m.name]=hashlib.file_digest(f,'sha256').hexdigest()
        return result

def build_and_runtime(wasm,cust):
    receipt['initial_free_bytes']=disk(8*1024**3)
    env={k:v for k,v in E.items() if k not in ('GH_TOKEN','GITHUB_TOKEN','RUSTFLAGS','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','CARGO_TARGET_DIR','CARGO_ENCODED_RUSTFLAGS','CC','CXX','WANG_AOT_CC','WANG_WBC_FALLBACK','WANG_AOT_SDK','WANG_AOT_LINKER')}
    # Existing native toolchain is the official release compiler host, not a
    # GNU-built binary relabelled as musl. Use native official musl std and
    # native distribution musl toolchain for this maintainer build only.
    rustup=shutil.which('rustup');need(rustup is not None,'native rustup missing')
    required={'host: '+HOST,'release: 1.100.1','commit-hash: 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf'}
    need(cust['rustc_version']=='1.100.1','exact Mac Rust release')
    toolchain='stable-'+HOST;probe=subprocess.run([rustup,'run',toolchain,'rustc','-vV'],env=env,capture_output=True,text=True,timeout=30)
    if probe.returncode!=0 or not required<=set(probe.stdout.splitlines()):
        toolchain='1.100.1-'+HOST
        if not any(line.split()[0]==toolchain for line in shell([rustup,'toolchain','list'],env=env).splitlines() if line):
            run('exact-native-rust-toolchain',[rustup,'toolchain','install',toolchain,'--profile','minimal'],env=env,timeout=240)
    rv=shell([rustup,'run',toolchain,'rustc','-vV'],env=env);need(required<=set(rv.splitlines()),'exact native Rust release/commit/host; no fallback');receipt['rustc']=rv;receipt['rustup_toolchain']=toolchain
    if TARGET not in shell([rustup,'target','list','--installed','--toolchain',toolchain],env=env).splitlines():
        run('native-musl-standard-library',[rustup,'target','add','--toolchain',toolchain,TARGET],env=env,timeout=180)
    if not shutil.which('musl-gcc'):
        run('maintainer-musl-index',['sudo','apt-get','update'],env=env,timeout=180)
        run('maintainer-musl-tools',['sudo','apt-get','install','-y','--no-install-recommends','musl-tools'],env=env,timeout=180)
    musl=shutil.which('musl-gcc');need(musl is not None,'native musl linker missing')
    receipt['maintainer_musl']={'linker':musl,'version':shell([musl,'--version'],env=env).splitlines()[0],'packages':shell(['dpkg-query','-W','musl','musl-dev','musl-tools'],env=env)};save()
    # Exact separate derived source copy, only one staged Mac-built Wasm file.
    build=WORK/'build-source';run('derive-build-source',['git','-c','core.autocrlf=false','clone','--no-hardlinks','--no-tags','--no-checkout',str(ROOT),str(build)],env=env)
    run('derive-exact-product-checkout',['git','-c','advice.detachedHead=false','checkout','--detach',COMMIT],cwd=build,env=env)
    need(shell(['git','rev-parse','HEAD'],cwd=build)==COMMIT and shell(['git','rev-parse','HEAD^{tree}'],cwd=build)==TREE and shell(['git','status','--porcelain'],cwd=build)=='','derived source identity')
    destination=build/'crates/wang-core/assets/wang_wasm.wasm';need(destination.is_file() and not destination.is_symlink(),'derived Wasm destination');shutil.copyfile(wasm,destination);need(digest(destination)==digest(wasm),'staged exact Wasm hash')
    diff=subprocess.check_output(['git','status','--porcelain'],cwd=build,text=True,timeout=30).splitlines();need(diff in ([],[' M crates/wang-core/assets/wang_wasm.wasm']),'unreviewed derived source mutation')
    targetdir=WORK/'cargo';env.update({'RUSTUP_TOOLCHAIN':toolchain,'CARGO_TARGET_DIR':str(targetdir),'CARGO_INCREMENTAL':'0','CARGO_BUILD_JOBS':'2','CWANG':'0','RUSTC_WRAPPER':'','CARGO_TARGET_'+TARGET.upper().replace('-','_')+'_LINKER':musl,'CC_'+TARGET.replace('-','_'):musl})
    cargo=[rustup,'run',toolchain,'cargo'];meta=json.loads(run('locked-workspace-meta',cargo+['metadata','--locked','--no-deps','--format-version','1'],cwd=build,env=env));need([x['version'] for x in meta['packages'] if x['name']=='wang-cli']==[VERSION],'exact compiler version')
    args=cargo+['build','--locked','--release','-p','wang-cli','-p','wang-host','--target',TARGET,'-j2'];receipt['build_args']=args;save();run('release-build',args,cwd=build,env=env,timeout=1800)
    # Execute the reviewed non-primary harness on its one assigned native
    # architecture; never treat a cfg-disabled zero-test result as passing.
    receipt['platform_integration']={'assigned_lane':'linux-x64','executed':False}
    if ARCH=='x86_64':
        scope=build/'scripts/release-primary/PlatformTestScope.json';helper=build/'scripts/release-primary/PlatformTestScope.py'
        need(scope.is_file() and not scope.is_symlink() and helper.is_file() and not helper.is_symlink(),'exact reviewed platform scope files')
        selected=run('platform-integration-scope',[sys.executable,'-I','-B',helper,scope,LOG/'locked-workspace-meta.out','linux-x64'],cwd=build,env=env)
        rows=[json.loads(x) for x in selected.splitlines() if x]
        need(len(rows)==1 and rows[0]['package']=='wang-cli' and rows[0]['target']=='wbc_build_session_platform' and rows[0]['lane']=='linux-x64' and rows[0]['features']==[],'exact one assigned Linux integration')
        receipt['platform_integration'].update({'scope_sha256':digest(scope),'helper_sha256':digest(helper),'row':rows[0]});save()
        testargs=cargo+['test','--locked','--release','--target',TARGET,'-p','wang-cli','--test','wbc_build_session_platform','-j2','--','--test-threads=1']
        result=run('platform-wbc-build-session',testargs,cwd=build,env=env,timeout=1200)
        need(len(re.findall(r'(?m)^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;',result))==1,'exact nonzero Linux integration result')
        receipt['platform_integration'].update({'executed':True,'tests_passed':1,'args':testargs});save()
    else:
        receipt['platform_integration']['not_assigned_reason']='reviewed single Linux-x64 harness; ARM64 native runtime qualification separate';save()
    need(digest(destination)==digest(wasm) and subprocess.check_output(['git','status','--porcelain'],cwd=build,text=True,timeout=30).splitlines()==diff,'derived source changed');clean_source()
    payload=WORK/'payload';payload.mkdir();src=targetdir/TARGET/'release';cli=payload/'wang';need((src/'wang').is_file() and not (src/'wang').is_symlink(),'exact release CLI file');shutil.copy2(src/'wang',cli);receipt['compiler']=elf(cli);need(os.access(cli,os.X_OK),'release CLI executable')
    lib=src/'libwang_host.so';receipt['host_library']=None
    if lib.exists() or lib.is_symlink():
        need(lib.is_file() and not lib.is_symlink(),'exact release host library file');host=payload/lib.name;shutil.copy2(lib,host);receipt['host_library']=elf(host,library=True)
    # Existing release workflow explicitly allows no Linux cdylib for a
    # static musl build. Record absence, never invent/glibc-relabel a host.
    need(targetdir.parent==WORK and not targetdir.is_symlink(),'owned build cache');shutil.rmtree(targetdir);receipt['postbuild_free_bytes']=disk(2*1024**3);save()
    # Build independent Go stdlib peer before removing all C/Cargo tools.
    go=shutil.which('go');need(go is not None,'independent H2 peer Go missing');peer=WORK/'h2-peer';genv={**env,'GOTOOLCHAIN':'local','GOPROXY':'off','GOSUMDB':'off','GOOS':'linux','GOARCH':('amd64' if ARCH=='x86_64' else 'arm64'),'CGO_ENABLED':'0','GOCACHE':str(WORK/'go-cache'),'GOPATH':str(WORK/'go-path')}
    run('independent-h2-peer-build',[go,'build','-trimpath','-o',peer,ROOT/'crates/wang-h2-tls-runtime/tests/peer_gate.go'],env=genv,timeout=180);pb=peer.read_bytes()[:20];need(pb[:7]==b'\x7fELF\x02\x01\x01' and struct.unpack_from('<H',pb,18)[0]==MACHINE,'independent Go peer actual native ELF machine')
    empty=WORK/'empty-tools';empty.mkdir();home=WORK/'stock-home';home.mkdir();stock={'PATH':str(empty),'HOME':str(home),'WANG_HOME':str(home/'wang'),'CWANG':'0','LANG':'C.UTF-8','TZ':'UTC','TMPDIR':str(WORK)}
    need(run('compiler-version',[cli,'version'],env=stock).strip()=='wang '+VERSION,'compiler version');targets=json.loads(run('actual-targets',[cli,'targets','--json'],env=stock));row=[x for x in targets['native'] if x['name']==NATIVE];need(len(row)==1 and row[0]['cwang']=='0' and row[0]['toolchain']==EXPECT,'exact native stock provider selection');receipt['actual_stock_provider']=row[0]['toolchain'];save()
    probe=WORK/'NativeProbe.wang';probe.write_text('fn main(){const p=Runtime.Platform();AssertEq(Json.AsString(Json.Get(p,"os")),"linux");AssertEq(Json.AsString(Json.Get(p,"arch")),"'+ARCH+'");AssertEq(Json.AsString(Json.Get(p,"target")),"'+TARGET+'");AssertEq(Json.AsI64(Json.Get(p,"pointer_bits")),64);const c=Runtime.Cpu();AssertEq(Json.AsString(Json.Get(c,"arch")),"'+ARCH+'");AssertEq(Json.AsString(Json.Get(c,"simd_baseline")),"vector-baseline+runtime-dispatch");Io.Println("native-start");Time.SleepMs(1200);Io.Println("native-ok");}\n')
    native_process('cli-process-isa',cli,['run',probe],stock)
    def native_build(label,path):
        output=WORK/(label+'-output');run(label+'-build',[cli,'build-bin',path,'--backend','native','--target',NATIVE,'--no-plugins','-o',output],env=stock,timeout=120);exe=output/P(path).stem;meta=json.loads((output/'wang.pack.json').read_text());need(meta['target']=='bin-aot','native pack target');receipt['steps'][label+'-build']['elf']=elf(exe,stock=True);save();return exe
    probe_elf=native_build('probe',probe);native_process('generated-process-isa',probe_elf,[],stock)
    for leaf in ('F2ArrayElementInference.test.wang','F2VoidValueSlots.test.wang','NativeFs.test.wang','NativeLog.test.wang','Ed25519Verify.test.wang'):
        path=ROOT/'tests'/leaf
        for lane in ('source','wbc'):
            args=[cli,'test',path,'--strict','--result-json','-j1']+(['--wbc','--wbc-timeout-ms','10000'] if lane=='wbc' else [])
            doc=json.loads(run(leaf+'-'+lane,args,env=stock));c=doc['counts'];need(doc['ok'] and c['passed']>0 and c['failed']==c['unsupported']==0 and c['files']==1,'exact strict source/WBC result')
        result=run(leaf+'-native',[cli,'test',path,'--native','--strict','-v','-j1','--native-timeout-ms','30000'],env=stock);need(len(re.findall(r'(?m)^native: [1-9][0-9]* passed, 0 failed, 0 unsupported, 1 file\(s\)$',result))==1,'exact native aggregate')
    # Small scalar owned Task + local Channel. No unverified broad coroutine claims.
    task=WORK/'OwnedTaskChannel.wang';task.write_text('fn work(value:int64){Io.Println(value);} fn run(value:int64){const task=Task.Launch(work,value);Assert(task.Join());Assert(task.IsCompleted());Assert(task.IsDone());Assert(!task.Cancel());Assert(task.Join());} fn main(){const value:int64=7;const fallback:int64=-9;const q:Channel<int64>=Channel.Create(2);AssertEq(q.Capacity(),2);Assert(q.TrySend(value));Assert(q.TrySend(fallback));Assert(!q.TrySend(value));AssertEq(q.ReceiveOr(fallback),value);q.Close();Assert(!q.TrySend(value));AssertEq(q.ReceiveOr(value),fallback);AssertEq(q.ReceiveOr(fallback),fallback);run(value);run(fallback);}\n')
    task.write_text(task.read_text().replace('q:Channel<int64>=','q:Channel<int64> = '));task_exe=native_build('ordinary-task-channel',task);need(run('ordinary-task-channel-run',[task_exe],env=stock).splitlines()==['7','-9'],'actual owned task/channel result')
    # Exact existing TLS peer generates only synthetic local certs. H2/H3
    # share these same certs; the independent H2 Go proof and same-stack H3
    # pair are distinguished in the receipt.
    cert=WORK/'certs';cert.mkdir();tls=ROOT/'tests/fixtures/TlsRawFacadePeer.py';py=sys.executable
    run('local-certificates',[py,'-I','-B','-c','import runpy,pathlib,sys;runpy.run_path(sys.argv[1])["certs"](pathlib.Path(sys.argv[2]))',tls,cert],env=stock,timeout=30)
    run('cert-der',['/usr/bin/openssl','x509','-in',cert/'server.pem','-outform','DER','-out',cert/'server.der'],env=stock)
    run('key-der',['/usr/bin/openssl','pkcs8','-topk8','-nocrypt','-in',cert/'server.key','-outform','DER','-out',cert/'server-key.der'],env=stock);shutil.copyfile(cert/'bad.der',cert/'untrusted.der')
    # Only the synthetic peer execution needs an explicit capability root:
    # owned certificates and executables are below WORK, checkout is not.
    secure_stock={**stock,'WANG_SANDBOX':str(WORK)}
    receipt['secure_sandbox']='owned runner work root';save()
    tls_exe=native_build('tls-native',ROOT/'tests/fixtures/TlsRawFacadeGate.wang');text=run('tls-native-peer',[py,'-I','-B','-c','import runpy,pathlib,sys;p,b,c=map(pathlib.Path,sys.argv[1:]);g=runpy.run_path(str(p))["gate"];[g(c,b,k) for k in ("good","name","ca","truncated","deadline","preflight")]',tls,tls_exe,cert],env=secure_stock,timeout=100)
    want=['good: accepted=1 authenticated_application=65537 bytes','name: accepted=1 authenticated_application=0 bytes','ca: accepted=1 authenticated_application=0 bytes','truncated: accepted=1 authenticated_application=65537 bytes','deadline: accepted=1 authenticated_application=0 bytes','preflight: accepted=0 authenticated_application=0 bytes'];need(text.splitlines()==want,'independent TLS exact cases')
    h2=native_build('h2-native',ROOT/'crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang');text=run('h2-native-peer',[peer,h2,cert],env=secure_stock,timeout=80)
    want=['Independent Go TLS ALPN H2 client: one TCP connection, concurrent held+fast streams, exact 256KiB each way, trailers, reset isolation, graceful GOAWAY','Independent Go TLS ALPN H2 origin: client adapter multiplexed two streams on same TCP, exact 256KiB each way and trailers','TLS ALPN H2 negative client: wrong CA/name/HTTP1 ALPN/missing ALPN rejected with zero application bytes'];need(all(text.splitlines().count(x)==1 for x in want),'independent H2 exact cases')
    h3=native_build('h3-native',ROOT/'crates/wang-aot/tests/fixtures/H3NativeProbe.wang');h3_pair(h3,cert,secure_stock)
    receipt['runtime_tested']=True;save();return payload,env

def h3_pair(exe,cert,env):
    import selectors
    q=subprocess.Popen([str(exe),'server',str(cert/'server.der'),str(cert/'server-key.der')],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True,cwd=ROOT)
    try:
        with selectors.DefaultSelector() as sel:
            sel.register(q.stdout,selectors.EVENT_READ);deadline=time.monotonic()+5;ready=b''
            while not ready.endswith(b'\n'):
                need(len(ready)<128 and time.monotonic()<deadline and bool(sel.select(timeout=max(0,deadline-time.monotonic()))),'H3 native readiness timeout')
                ch=os.read(q.stdout.fileno(),1);need(bool(ch),'H3 native readiness EOF');ready+=ch
        m=re.fullmatch(rb'ready 127\.0\.0\.1:([1-9][0-9]{0,4})\n',ready);need(m is not None and int(m[1])<=65535,'H3 exact local port')
        label='h3-client';out=run(label,[exe,'client','127.0.0.1:'+m[1].decode(),cert/'ca.der','localhost'],env=env,timeout=25)
        so,se=q.communicate(timeout=20);need(q.returncode==0 and not se and not (LOG/(label+'.err')).read_bytes() and out.strip()=='Wang native H3 client 256KiB, fast while held, trailers, cancel and after PASS' and so.decode().strip()=='Wang native H3 server 256KiB, held/fast, trailers, cancel and after PASS','native H3 same-stack actual receipt')
        (LOG/'h3-server.out').write_bytes(ready+so);(LOG/'h3-server.err').write_bytes(se);receipt['steps']['h3-server']={'exit':q.returncode,'stdout_sha256':digest(LOG/'h3-server.out'),'stderr_sha256':digest(LOG/'h3-server.err'),'same_stack':True};save()
    finally:
        if q.poll() is None:os.killpg(q.pid,signal.SIGKILL);q.wait(timeout=5)

def package(payload,env):
    name=f'wang-{VERSION}-{TARGET}.tar.gz';candidate=UP/name
    with candidate.open('xb') as f,gzip.GzipFile(filename='',fileobj=f,mode='wb',mtime=0) as gz,tarfile.open(fileobj=gz,mode='w') as t:
        for p in sorted(payload.iterdir()):
            need(p.name in ('wang','libwang_host.so') and p.is_file() and not p.is_symlink(),'exact candidate payload');i=t.gettarinfo(str(p),arcname=p.name);i.mtime=i.uid=i.gid=0;i.uname=i.gname='';i.mode=0o755 if p.name=='wang' else 0o644
            with p.open('rb') as f2:t.addfile(i,f2)
    payload_hash=archive_payload(candidate);need(payload_hash=={p.name:digest(p) for p in payload.iterdir()},'package exact contents');(UP/'SHA256SUMS').write_text(f'{digest(candidate)}  {name}\n');receipt['package']={'asset':name,'sha256':digest(candidate),'bytes':candidate.stat().st_size,'payload':payload_hash};save()
    prev=E['PREVIOUS_TAG'];need(re.fullmatch(r'v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)',prev) and prev!=TAG,'previous stable tag');oldname=f'wang-{prev[1:]}-{TARGET}.tar.gz'
    prior=json.loads(shell(['/usr/bin/curl','-q','--proto','=https','--fail','--silent','--show-error','--max-time','30','--max-filesize','1048576',f'https://api.github.com/repos/{REPO}/releases/tags/{prev}']));need(prior['tag_name']==prev and prior['draft'] is False and prior['prerelease'] is False,'previous official stable release')
    releases=WORK/'releases';releases.mkdir();old=releases/prev;old.mkdir();new=releases/TAG;new.mkdir();curl='/usr/bin/curl'
    for leaf,h,limit in [(oldname,E['PREVIOUS_ARCHIVE_SHA256'],256*1024*1024),('SHA256SUMS',E['PREVIOUS_SUMS_SHA256'],1024*1024)]:
        rows=[x for x in prior['assets'] if x['name']==leaf];url=f'https://github.com/{REPO}/releases/download/{prev}/{leaf}';need(len(rows)==1 and rows[0]['digest']=='sha256:'+h and rows[0]['browser_download_url']==url and 0<rows[0]['size']<=limit,'previous official asset identity')
        subprocess.run([curl,'-q','--proto','=https','--proto-redir','=https','--fail','--silent','--show-error','--location','--max-time','180','--max-filesize',str(limit),'-o',str(old/leaf),url],check=True,timeout=190);need(digest(old/leaf)==h and (old/leaf).stat().st_size==rows[0]['size'],'previous archive hash/size')
    need((old/'SHA256SUMS').read_text().splitlines().count(E['PREVIOUS_ARCHIVE_SHA256']+'  '+oldname)==1,'previous exact archive checksum row');old_hash=archive_payload(old/oldname)
    shutil.copyfile(candidate,new/name);shutil.copyfile(UP/'SHA256SUMS',new/'SHA256SUMS')
    prefix=WORK/'install-prefix';home=WORK/'install-home';home.mkdir();ienv={**env,'HOME':str(home),'TMPDIR':str(WORK),'CWANG':'0'}
    install=ROOT/'scripts/install.sh';cli=prefix/'current/wang'
    def installed_hash():
        elf(cli.resolve(strict=True));r={'wang':digest(cli)};host=prefix/'current/libwang_host.so';
        if host.exists():r[host.name]=digest(host)
        return r
    for tag,expected,sums in [(prev,old_hash,E['PREVIOUS_SUMS_SHA256']),(TAG,payload_hash,digest(new/'SHA256SUMS'))]:
        run('install-'+tag,['/bin/sh',install,'--prefix',prefix,'--version',tag,'--offline-release-root',releases,'--offline-sums-sha256',sums],env=ienv,timeout=90);need(installed_hash()==expected and run('installed-version-'+tag,[cli,'version'],env=ienv).strip()=='wang '+tag[1:],'installed exact payload')
    need(run('installed-hello',[cli,'run',ROOT/'examples/Hello.wang'],env=ienv).strip()=='hello wang, total = 10','installed actual Hello')
    # Installed actual stock build under empty PATH, not merely version/smoke.
    installed_stock={'PATH':str(WORK/'empty-tools'),'HOME':str(WORK/'stock-home'),'WANG_HOME':str(WORK/'stock-home/wang'),'CWANG':'0','LANG':'C.UTF-8','TMPDIR':str(WORK)}
    installed_out=WORK/'installed-native';run('installed-stock-build',[cli,'build-bin',ROOT/'examples/Hello.wang','--backend','native','--target',NATIVE,'--no-plugins','-o',installed_out],env=installed_stock);installed_elf=installed_out/'Hello';elf(installed_elf,stock=True);need(run('installed-stock-run',[installed_elf],env=installed_stock).strip()=='hello wang, total = 10','installed actual native')
    result=run('installed-match-snapshot',[cli,'run',ROOT/'examples/MatchSnapshot.wang'],env=ienv).splitlines();need(len(result)==7 and result[0]=='frame 42 leader 7' and result[-1]=='frame 47 rejected too many players','installed deterministic replay')
    run('rollback',['/bin/sh',install,'--prefix',prefix,'--rollback',prev],env=ienv);need(installed_hash()==old_hash and run('rollback-version',[cli,'version'],env=ienv).strip()=='wang '+prev[1:],'rollback payload')
    run('restore',['/bin/sh',install,'--prefix',prefix,'--use',TAG],env=ienv);need(installed_hash()==payload_hash and run('restore-version',[cli,'version'],env=ienv).strip()=='wang '+VERSION,'restore payload')
    receipt['package_tested']=True;receipt['previous']={'tag':prev,'archive_sha256':E['PREVIOUS_ARCHIVE_SHA256'],'sums_sha256':E['PREVIOUS_SUMS_SHA256'],'payload':old_hash};receipt['installed_payload']=payload_hash;receipt['rollback_payload']=old_hash;receipt['restored_payload']=payload_hash;save()

if __name__=='__main__':
    need(E['GITHUB_REPOSITORY']==REPO and E['GITHUB_EVENT_NAME']=='workflow_dispatch' and E['RUNNER_OS']=='Linux' and E['RUNNER_ARCH']=={'x86_64':'X64','aarch64':'ARM64'}[ARCH] and os.uname().machine==ARCH,'native standard Linux manual scope')
    # Actual Python process ISA, not just runner labels.
    with open('/proc/self/exe','rb') as f:b=f.read(20)
    need(b[:7]==b'\x7fELF\x02\x01\x01' and struct.unpack_from('<H',b,18)[0]==MACHINE,'runner process architecture mismatch')
    need(exact(COMMIT,40) and exact(TREE,40) and EXPECT in ('in-tree-elf-experimental','in-tree-elf'),'candidate source/provider identity')
    need(not E.get('MAC_PRIMARY_RECEIPT_SHA256','') or exact(E['MAC_PRIMARY_RECEIPT_SHA256']),'optional MAC_PRIMARY_RECEIPT_SHA256 invalid')
    for key in ('MAC_WASM_ARTIFACT_SHA256','MAC_WASM_MANIFEST_SHA256','MAC_WASM_RUNTIME_SHA256','PREVIOUS_SUMS_SHA256','PREVIOUS_ARCHIVE_SHA256'):need(exact(E[key]),key+' invalid')
    need(re.fullmatch(r'[1-9][0-9]{0,7}',E['MAC_WASM_RUNTIME_BYTES']) is not None,'invalid Wasm count');clean_source();WORK.mkdir(mode=0o700);UP.mkdir(mode=0o700);LOG.mkdir()
    receipt={'format':'wang-linux-final-candidate/1','source_commit':COMMIT,'source_tree':TREE,'mac_primary_receipt_sha256':E.get('MAC_PRIMARY_RECEIPT_SHA256') or None,'mac_primary_qualified':False,'global_release_qualified':False,'version':VERSION,'target':TARGET,'cwang':'0','expected_stock_provider':EXPECT,'candidate_only':EXPECT=='in-tree-elf-experimental','runtime_tested':False,'package_tested':False,'release_published':False,'runner_arch':E['RUNNER_ARCH'],'os':os.uname().release,'steps':{}};save()
    receipt['gate_revision']=gate_identity();save()
    wasm,cust=acquire_wasm();payload,env=build_and_runtime(wasm,cust);package(payload,env);clean_source();receipt['final_free_bytes']=disk(0);save();(UP/'qualification.sha256').write_text(digest(UP/'qualification.json')+'  qualification.json\n')
