#!/usr/bin/env python3
"""Execute one frozen primary stock-language plan exactly once.
Run only after explicit final candidate freeze. Never reuse old compiler
receipts. The separate WangFetch discovery is recorded but not executed.
Usage: FinalPrimaryRun.py CLEAN_REPO PLAN_JSON PIN SHA256 BUILD_RECEIPT NEW_RUN_DIR
"""
import concurrent.futures,hashlib,json,os,pathlib,runpy,shutil,subprocess,sys,time,platform
P=pathlib.Path
PLAN=P(__file__).resolve().parent/'FinalPrimaryPlan.py'
RAW=P(__file__).resolve().parent/'FinalPrimaryRawVerify.py'
def require(ok,msg):
 if not ok:raise ValueError(msg)
def sha(p):
 h=hashlib.sha256()
 with p.open('rb') as f:
  for chunk in iter(lambda:f.read(1048576),b''):h.update(chunk)
 return h.hexdigest()
def atomic_json(path,doc):
 tmp=path.with_suffix(path.suffix+'.pending')
 with tmp.open('x',encoding='utf-8') as f:json.dump(doc,f,ensure_ascii=False,separators=(',',':'));f.write('\n')
 os.replace(tmp,path)
def add_paths(rec,stdout):
 return dict(rec,stdout=stdout.name,stderr=stdout.with_suffix('.err').name)
def strict_child(exe,args,cwd,out,label,deadline):
 # Same direct-child-owned watchdog rules as existing primary helper.
 # Never scan/kill by name or signal an unknown group. On any watchdog,
 # stop all further scheduling: descendants cannot be proven retired.
 so=out/(label+'.out');se=out/(label+'.err');start=time.monotonic();reason=None
 env={**os.environ,'CWANG':'0'}
 with so.open('xb') as stdout,se.open('xb') as stderr:
  child=subprocess.Popen([str(exe),*args],cwd=cwd,env=env,stdout=stdout,stderr=stderr)
  while child.poll() is None:
   if time.monotonic()-start>=deadline:reason='root-deadline'
   elif so.stat().st_size>64*1024*1024 or se.stat().st_size>64*1024*1024:reason='root-output-budget'
   if reason:
    try:child.kill();child.wait(timeout=5)
    except (OSError,subprocess.TimeoutExpired):reason+='-direct-child-reap-unconfirmed'
    break
   time.sleep(.2)
  rc=child.returncode
 if so.stat().st_size>64*1024*1024 or se.stat().st_size>64*1024*1024:reason=reason or 'root-output-budget'
 return add_paths({'exit':rc,'watchdog':reason,'seconds':round(time.monotonic()-start,3),
    'stdout_bytes':so.stat().st_size,'stderr_bytes':se.stat().st_size,
    'stdout_sha256':sha(so),'stderr_sha256':sha(se)},so)
def link_captured(src,dst):
 require(src.is_file() and not src.is_symlink(),'checked discovery artifact missing')
 try:os.link(src,dst)
 except OSError:shutil.copyfile(src,dst)
def main(repo,planpath,pin,compiler,build_receipt,out):
 require(sha(PLAN)=='74096164f6fa9c62aa80ae324bd9c23c82889a26fbb2d716bfb079c98b260c75','planner changed')
 require(sha(RAW)=='15d255287288f3787d26a8a86ad33933d7a1ea542df75865a15b60d1918ca0f2','raw verifier changed')
 planner=runpy.run_path(str(PLAN));raw=runpy.run_path(str(RAW));h,f=planner['load_helpers'](repo);D=f['digest_json']
 plan=json.loads(planpath.read_text());lane=plan['lane'];lane_id=plan['lane_sha256']
 require(plan['format']=='wang-final-primary-plan/1' and lane_id==D(lane) and lane['selectors_sha256']==D(plan['jobs']),'plan identity')
 require(compiler==lane['compiler_sha256'] and sha(pin)==compiler and lane['source_checkout']==str(repo.resolve()),'compiler/source pin mismatch')
 planner['validate_checkout'](repo,lane['source']['commit'],lane['source']['tree'],f)
 require(planner['validate_build_receipt'](build_receipt,repo,lane['source']['commit'],lane['source']['tree'],pin,compiler)==lane['compiler_build_receipt_sha256'],'compiler build receipt mismatch')
 require(lane['host_os']==platform.system() and lane['host_arch']==platform.machine(),'host changed')
 require(lane['scope_json_sha256']==D(plan['scope_manifest']) and lane['scope_control_sha256']==plan['scope_control_sha256'],'scope identity')
 require(lane['deferred_product_scope']['root']=='tools/wang-fetch/tests' and len(plan['roots'])==12 and len(plan['stock_roots'])==11 and plan['stock_roots']=={k:v for k,v in plan['roots'].items() if k!='tools/wang-fetch/tests'},'stock scope mismatch')
 tracked={x for files in plan['roots'].values() for x in files};require(len(tracked)==plan['tracked_files'],'tracked inventory duplicate')
 def frozen():
  planner['validate_checkout'](repo,lane['source']['commit'],lane['source']['tree'],f)
  require(planner['validate_build_receipt'](build_receipt,repo,lane['source']['commit'],lane['source']['tree'],pin,compiler)==lane['compiler_build_receipt_sha256'] and f['frozen_source'](repo,tracked)==lane['source'] and sha(repo/'tests/BackendScope.json')==lane['scope_sha256'],'compiler/source/scope changed')
 frozen()
 out.mkdir(exist_ok=False)
 # A fresh run directory only. If an interrupt leaves state=running, do not
 # resume or clean without exact process custody; this prevents mixed prefix.
 state={'lane_sha256':lane_id,'compiler_sha256':compiler,'plan_sha256':sha(planpath),'state':'running',
        'tool_scope':lane['deferred_product_scope'],'tool_qualification':'not-executed; no stock0 claim'}
 atomic_json(out/'state.json',state)
 receipts={'jobs':[],'native_singletons':[],'controls':[]}
 scopes={(v['file'],v['case']):v for v in plan['scope_manifest']['cases']}
 prep={}
 for discovery in plan['discoveries']:
  root=discovery['root'];r=discovery['receipt'];source=planpath.parent/discovery['raw']
  require(root not in prep and r['exit']==0 and not r['watchdog'] and sha(source)==r['stdout_sha256'] and sha(source.with_suffix('.err'))==r['stderr_sha256'],'frozen discovery changed')
  label='root-discover-'+str(len(prep)).zfill(2)
  dst=out/(label+'.out');link_captured(source,dst);link_captured(source.with_suffix('.err'),dst.with_suffix('.err'))
  prep[root]=add_paths(r,dst)
 require(prep.keys()==plan['roots'].keys(),'missing root discovery')
 flushed={k:0 for k in receipts}
 def save():
  with (out/'receipts.jsonl').open('a',encoding='utf-8') as journal:
   for kind,entries in receipts.items():
    for row in entries[flushed[kind]:]:journal.write(json.dumps({'kind':kind,'receipt':row},ensure_ascii=False,separators=(',',':'))+'\n')
    flushed[kind]=len(entries)
 save()
 watchdog=False;errors=[]
 def stop(reason):
  nonlocal watchdog
  watchdog=True;errors.append(reason)
 def capture_wang(args,label,cwd=repo,deadline=120):
  if cwd==repo:
   path,receipt=h['execute'](pin,args,out,label,deadline)
   return add_paths(receipt,path)
  return strict_child(pin,args,cwd,out,label,deadline)
 # Exact independent ordinary blocking positive fixtures, source/native. Both
 # execute copied hash-matched small fixture, not the scoped negative test.
 seen_controls=set()
 for item in plan['scope_manifest']['cases']:
  if item['file'].startswith('tools/wang-fetch/'):continue
  for mode in ('source','native'):
   rule=item.get(mode,{})
   if 'control' not in rule:continue
   fixture=rule['control'];key=(mode,fixture)
   if key in seen_controls:continue
   seen_controls.add(key);src=repo/fixture;require(sha(src)==plan['scope_control_sha256'][fixture] and not src.is_symlink(),'control fixture changed')
   basename='Control'+str(len(seen_controls)).zfill(2)+'.wang';copy=out/basename;shutil.copyfile(src,copy)
   e={'mode':mode,'fixture':fixture,'source_copy':basename,'lane_sha256':lane_id,'compiler_sha256':compiler}
   try:
    if mode=='source':
     e['args']=['run',basename];e['execution']=capture_wang(e['args'],'scope-control-source',out,60)
    else:
     e['out_dir']='scope-control-native';e['build_args']=['build',basename,'--target','native','--no-plugins','--out',e['out_dir']]
     e['build']=capture_wang(e['build_args'],'scope-native-build',out,120)
     if e['build']['watchdog']:stop('native control build watchdog')
     elif e['build']['exit']==0:
      binary=P(basename).stem+('.exe' if os.name=='nt' else '')
      exe=out/e['out_dir']/binary;require(exe.is_file() and not exe.is_symlink(),'native control output missing')
      e['binary']=binary;e['binary_sha256']=sha(exe);e['args']=[str(P(e['out_dir'])/binary)]
      e['execution']=strict_child(exe,[],out,out,'scope-native-execute',60)
    if e.get('execution',{}).get('watchdog'):stop('scope control watchdog')
    if not watchdog:raw['qualified_control'](out,e,plan)
   except (OSError,KeyError,ValueError,subprocess.SubprocessError) as ex:
    e['error']=str(ex)[:1000];errors.append('control:'+str(ex)[:200])
    if isinstance(ex,(OSError,subprocess.SubprocessError)):stop('control custody uncertain')
   receipts['controls'].append(e);save()
   if watchdog:break
  if watchdog:break
 # Native text loses per-case stderr association. Exact one named scoped
 # failure proof is independently necessary; runtime union still counted once.
 if not watchdog:
  for item in plan['scope_manifest']['cases']:
   if item['file'].startswith('tools/wang-fetch/') or item.get('native',{}).get('status')!='fail':continue
   ids={tuple(r[:3]) for j in plan['jobs'] if j['mode']=='native' for r in j['ids'] if r[:2]==[item['file'],item['case']]}
   require(len(ids)==1,'native scoped failure identity ambiguous')
   file,name,module=next(iter(ids));i=len(receipts['native_singletons']);e={'file':file,'name':name,'module':module,'lane_sha256':lane_id,'compiler_sha256':compiler}
   try:
    e['args']=['test',file,name,'--exact','--native','--strict','-v','-j1']
    e['discovery']=capture_wang(['test',file,name,'--exact','--list','--json'],f'scope-singleton-{i}-discover',deadline=60)
    if e['discovery']['watchdog']:stop('native singleton discovery watchdog')
    else:
     e['execution']=capture_wang(e['args'],f'scope-singleton-{i}-test',deadline=120)
     if e['execution']['watchdog']:stop('native singleton execution watchdog')
     else:raw['native_failure_proof'](out,e,plan)
   except (OSError,KeyError,ValueError,subprocess.SubprocessError) as ex:
    e['error']=str(ex)[:1000];errors.append('singleton:'+str(ex)[:200])
    if isinstance(ex,(OSError,subprocess.SubprocessError)):stop('native singleton custody uncertain')
   receipts['native_singletons'].append(e);save()
   if watchdog:break
 proofs={}
 for e in receipts['native_singletons']:
  if not e.get('error') and 'execution' in e and not e['execution'].get('watchdog'):
   k,ds=raw['native_failure_proof'](out,e,plan);proofs[k]=ds
 def one(job):
  idx=job['index'];e={'index':idx,'lane_sha256':lane_id,'compiler_sha256':compiler,
    'discovery_args':job['discover_args'],'execution_args':job['execution_args']}
  try:
   if job['root'] in prep and job['filter'] is None:
    e['discovery']=prep[job['root']]
   else:e['discovery']=capture_wang(job['discover_args'],f'{idx:04d}-discover',deadline=90)
   d,_=raw['raw_capture'](out,e['discovery'])
   files=plan['roots'].get(job['root'],job['files'])
   want,labels=raw['discovery'](d,job,e['discovery']['exit'],files)
   # WBC leaf work is bounded; small root timeout is 180s, slow
   # generated leaf 240s, selected prefix 90s. Never retry timeout.
   deadline=job['timeout_s']
   if job['mode']=='wbc' and deadline>240:deadline=180
   e['execution']=capture_wang(job['execution_args'],f'{idx:04d}-execute',deadline=deadline)
   so,_=raw['raw_capture'](out,e['execution']);rc=e['execution']['exit']
   if job['mode']=='native':cases,counts=raw['native'](so,job,want,rc,scopes,proofs)
   else:cases,counts=raw['stream'](so,job,want,labels,rc)
   # Compact diagnostics for hosted red triage, even if later packaging
   # never runs. Raw files remain the only qualification authority.
   nonpass=[c for c in cases if c['status'] in ('fail','unsupported')]
   e['nonpassing_count']=len(nonpass)
   e['nonpassing']=[{'file':c['file'],'name':c['name'],'module':c['module'],'status':c['status'],
       'diagnostics':[{'code':x.get('code'),'message':str(x.get('message',''))[:500]} for x in c['diagnostics'][:4]]}
       for c in nonpass[:64]]
   e['counts']=counts;e['raw_complete']=True
  except (OSError,ValueError,KeyError,TypeError,subprocess.SubprocessError) as ex:
   e['error']=str(ex)[:1000]
   # OSError within capture may indicate child ownership uncertain.
   if isinstance(ex,(OSError,subprocess.SubprocessError)):e['custody_unknown']=True
  return e
 def accept(e):
  receipts['jobs'].append(e);save()
  job=plan['jobs'][e['index']]
  print('RECEIPT',e['index'],job['mode'],job['root'],job['filter'],e.get('counts'),e.get('error',''),flush=True)
  if e.get('nonpassing_count'):print('NONPASS',e['index'],e['nonpassing_count'],json.dumps(e['nonpassing'],ensure_ascii=False),flush=True)
  if e.get('error'):errors.append(f"job {e['index']}: "+e['error'])
  if e.get('custody_unknown') or any(e.get(k,{}).get('watchdog') for k in ('discovery','execution')):stop(f"job {e['index']} unresolved owned child")
 # Source/native root groups have two internal workers; serialize them to
 # avoid oversaturating Mac disk and compiler builds. WBC max2 files/shards
 # (each one internal job), with stop-on-watchdog and no hidden broad replay.
 for mode in ('source','native','wbc'):
  if watchdog:break
  pending=iter([j for j in plan['jobs'] if j['mode']==mode])
  if mode!='wbc':
   for job in pending:
    accept(one(job))
    if watchdog:break
   continue
  with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
   active={}
   def submit():
    j=next(pending,None)
    if j is not None:active[pool.submit(one,j)]=j
   submit();submit()
   while active:
    done,_=concurrent.futures.wait(active,return_when=concurrent.futures.FIRST_COMPLETED)
    for fut in done:
     j=active.pop(fut)
     try:accept(fut.result())
     except Exception as ex:stop(f"worker {j['index']} custody/result uncertain: {ex}")
    if not watchdog:
     for _ in done:submit()
 try:frozen()
 except (OSError,ValueError,subprocess.SubprocessError) as ex:errors.append('final freeze mismatch: '+str(ex)[:400])
 atomic_json(out/'receipts.json',receipts)
 state.update(state='terminal',watchdog_stop=watchdog,raw_complete_jobs=sum(r.get('raw_complete',False) for r in receipts['jobs']),
    planned_jobs=len(plan['jobs']),attempted_jobs=len(receipts['jobs']),errors=errors)
 if not watchdog and not errors and len(receipts['jobs'])==len(plan['jobs']):
  try:
   result=raw['qualify'](plan,out,receipts['jobs'],receipts['native_singletons'],receipts['controls'])
   atomic_json(out/'qualification.json',result);state['primary_cases_scope_complete']=result['primary_cases_scope_complete']
  except (ValueError,KeyError,TypeError,OSError) as ex:state['qualification_error']=str(ex)[:1000]
 atomic_json(out/'state.json',state)
 print(json.dumps(state,ensure_ascii=False),flush=True)
 return 0 if state.get('primary_cases_scope_complete') is True else 1
if __name__=='__main__':
 require(len(sys.argv)==7,'usage: FinalPrimaryRun.py CLEAN_REPO PLAN_JSON PIN SHA256 BUILD_RECEIPT NEW_RUN_DIR')
 raise SystemExit(main(P(sys.argv[1]).resolve(),P(sys.argv[2]).resolve(),P(sys.argv[3]).resolve(),sys.argv[4],P(sys.argv[5]).resolve(),P(sys.argv[6]).resolve()))
