#!/usr/bin/env python3
"""Prepare exact final primary acceptance identity schedule, not test execution.

plan CLEAN_REPO COMMIT TREE PIN SHA256 BUILD_RECEIPT NEW_OUTPUT_DIR performs checked discovery only (12 roots).
No prior compiler result is accepted. Existing execution watchdog and strict
raw receipt validators stay authoritative; see plan.json for lane schedule.
"""
import hashlib,json,pathlib,platform,re,runpy,sys,os,tempfile
P=pathlib.Path
H=P(__file__).resolve().parent/'primary_gate_helpers.py'
F=P(__file__).resolve().parent/'primary_freeze_helpers.py'
def require(ok,msg):
 if not ok:raise ValueError(msg)
def sha(p):
 h=hashlib.sha256()
 with p.open('rb') as f:
  for chunk in iter(lambda:f.read(1048576),b''):h.update(chunk)
 return h.hexdigest()
def digest(doc):return hashlib.sha256(json.dumps(doc,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()
def expected(rows):return [list(k)+list(v) for k,v in sorted(rows.items())]
def identity(row):return (row[0],row[1],row[2])
TOOL_ROOT='tools/wang-fetch/tests'
EXPENSIVE={
 'tests/conformance/ordered/Replace.test.wang':'ordered_replace',
 'tests/conformance/schedule/Step.test.wang':'schedule_step',
 'tests/conformance/schedule/Weekdays.test.wang':'schedule_weekdays',
 'tests/conformance/structures/KeyCollision.test.wang':'structures_key_collision',
 'tests/conformance/structures/SetMembership.test.wang':'structures_set_membership'}
def load_helpers(repo=None):
 require(sha(H)=='276fc6fef5dba639df9755d2353e087a318502a94b7d3f6fe8bddd1f51794867','hardened helper changed')
 require(sha(F)=='ea7d172d67eaa0fb8e19bb1e904e08f936c8a07568e9cb0cf25cf33a2cf41abd','frozen helper changed')
 h=runpy.run_path(str(H));f=runpy.run_path(str(F))
 if repo is not None:
  # Functions share the helper module globals; override only private source
  # root, never the user checkout or any installed package path.
  h['REPO']=repo;h['actual'].__globals__['REPO']=repo;h['execute'].__globals__['REPO']=repo
 return h,f
def validate_checkout(repo,commit,tree,f):
 require(repo.is_dir() and not repo.is_symlink() and (repo/'.git').is_dir() and not (repo/'.git').is_symlink(),'private clone must have own Git directory')
 require(re.fullmatch('[0-9a-f]{40}',commit) and re.fullmatch('[0-9a-f]{40}',tree),'invalid pinned Git identity')
 hosted=os.environ.get('GITHUB_ACTIONS')=='true'
 if hosted:
  # GitHub checkout of an exact SHA is intentionally detached. Permit only
  # the current standard public workflow's own workspace and main SHA.
  require(os.environ.get('GITHUB_REPOSITORY')=='neko233-com/wang-lang' and os.environ.get('GITHUB_REPOSITORY_ID')=='1485867597' and os.environ.get('GITHUB_REF')=='refs/heads/main' and os.environ.get('GITHUB_SHA')==commit and os.environ.get('GITHUB_WORKSPACE') and repo.resolve()==P(os.environ['GITHUB_WORKSPACE']).resolve(),'not the owned hosted main checkout')
 else:
  owned=P(os.environ.get('RUNNER_TEMP',tempfile.gettempdir())).resolve()
  require(owned in repo.resolve().parents,'exact clean checkout must be in owned runner temp; not user checkout')
  require(f['git'](repo,'symbolic-ref','--short','HEAD').decode().strip()=='main','private final source must be main')
 require(f['git'](repo,'rev-parse','--verify','HEAD').decode().strip()==commit and f['git'](repo,'rev-parse','--verify','HEAD^{tree}').decode().strip()==tree,'checkout commit/tree mismatch')
 require(not f['git'](repo,'status','--porcelain=v1','-z','--untracked-files=normal'),'private source contains changes/untracked files')
def validate_build_receipt(path,repo,commit,tree,pin,compiler):
 require(path.is_file() and not path.is_symlink(),'missing exact compiler build receipt')
 r=json.loads(path.read_text())
 require(r.get('format') in ('wang-final-compiler-build/1','wang-final-compiler-build/2') and r.get('source_commit')==commit and r.get('source_tree')==tree and r.get('source_dir')==str(repo.resolve()) and r.get('source_clean') is True,'compiler build/source receipt mismatch')
 if r['format']=='wang-final-compiler-build/2':
  # The owned hosted checkout was clean before staging and is clean now.
  # The build explicitly used a derived Wasm asset; never label it a clean
  # tracked-input build or infer it from an unrelated runtime binary.
  d=r.get('derived_wasm',{}); leaf='crates/wang-core/assets/wang_wasm.wasm'
  keys={'path','baseline_sha256','source_commit','bytes','sha256','manifest_file','manifest_sha256','artifact_file','before_clean','after_restore_clean','staged_status_before','staged_status_after','staged_asset_before_sha256','staged_asset_after_sha256'}
  require(set(d)==keys and d['path']==leaf and d['source_commit']==commit and d['before_clean'] is True and d['after_restore_clean'] is True,'derived Wasm receipt scope')
  for k in ('baseline_sha256','sha256','manifest_sha256'):require(re.fullmatch('[0-9a-f]{64}',d[k]),'derived Wasm hash')
  require(d['manifest_file']=='wang-wasm-input.json' and d['artifact_file']=='wang_wasm.wasm','derived Wasm files not local canonical names')
  manifest=path.parent/d['manifest_file']; artifact=path.parent/d['artifact_file'];baseline=repo/leaf
  for item in (manifest,artifact,baseline):require(item.is_file() and not item.is_symlink(),'derived Wasm input missing or linked')
  require(manifest.stat().st_size<=4096 and sha(manifest)==d['manifest_sha256'],'derived Wasm manifest hash')
  meta=json.loads(manifest.read_text())
  require(set(meta)=={'format','source','sha256','bytes'} and meta['format']=='wang.release-wasm-input/1' and meta['source']==commit and meta['sha256']==d['sha256'] and meta['bytes']==d['bytes'],'derived Wasm manifest identity')
  require(type(d['bytes']) is int and 8<=d['bytes']<=16*1024*1024 and artifact.stat().st_size==d['bytes'] and sha(artifact)==d['sha256'] and sha(baseline)==d['baseline_sha256'],'derived Wasm actual/stored baseline hash')
  with artifact.open('rb') as f:require(f.read(8)==b'\x00asm\x01\x00\x00\x00','invalid generated Wasm magic')
  want='' if d['sha256']==d['baseline_sha256'] else ' M '+leaf
  require(d['staged_status_before']==want and d['staged_status_after']==want and d['staged_asset_before_sha256']==d['sha256']==d['staged_asset_after_sha256'],'derived Wasm staging scope/hash not exact')
 else:
  require('derived_wasm' not in r,'derived Wasm must use explicit receipt version 2')
 require(r.get('compiler_sha256')==compiler and sha(pin)==compiler and r.get('host_os')==platform.system() and r.get('host_arch')==platform.machine() and r.get('cwang')=='0' and r.get('raw_exit')==0,'compiler build pin/host/stock receipt mismatch')
 args=r.get('args',[])
 require(isinstance(args,list) and args[:2]==['cargo','build'] and '--locked' in args and '--release' in args and any(args[i:i+2]==['-p','wang-cli'] for i in range(len(args))),'compiler build is not frozen release cargo build')
 log_name=r.get('build_log_file');require(isinstance(log_name,str) and P(log_name).name==log_name and log_name not in ('.','..'),'compiler build log must be exact adjacent file')
 log=path.parent/log_name;require(log.is_file() and not log.is_symlink() and re.fullmatch('[0-9a-f]{64}',r.get('build_log_sha256','')) and sha(log)==r['build_log_sha256'],'compiler build raw log hash mismatch')
 return sha(path)
def plan(repo,commit,tree,pin,compiler,build_receipt,out):
 h,f=load_helpers(repo);validate_checkout(repo,commit,tree,f)
 build_receipt_sha=validate_build_receipt(build_receipt,repo,commit,tree,pin,compiler)
 require(sha(pin)==compiler,'compiler pin mismatch')
 tracked={p.decode() for p in f['git'](repo,'ls-files','-z','*.test.wang').split(b'\0') if p}
 roots={};seen=set()
 for root in h['ROOTS']:
  files=h['actual'](root);require(files and not(files&seen) and files<=tracked,'root overlap/untracked '+root)
  seen|=files;roots[root]=sorted(files)
 require(seen==tracked,'tracked coverage changed outside explicit roots')
 require(TOOL_ROOT in roots,'named deferred tool root missing')
 stock_roots={k:v for k,v in roots.items() if k!=TOOL_ROOT};tool_files=set(roots[TOOL_ROOT])
 source=f['frozen_source'](repo,tracked);require(not source['dirty'] and source['commit']==commit and source['tree']==tree,'dirty or wrong source freeze'); scope=repo/'tests/BackendScope.json';scope_sha=sha(scope)
 manifest=json.loads(scope.read_text());require(manifest['schema']=='wang-test-backend-scope/1','scope format')
 out.mkdir(exist_ok=False)
 rows={};discoveries=[]
 for i,(root,files) in enumerate(roots.items()):
  labels=h['expected_labels'](root,files)
  raw,rec=h['execute'](pin,['test',root,'--list','--json'],out,f'discover-{i:02d}',600)
  require(not rec['watchdog'],'discovery watchdog; stop entire plan')
  checked=h['load_inventory'](raw,labels,rec['exit'])
  file_index={P(file).name if file==root else P(file).relative_to(root).as_posix():file for file in files}
  for (label,name,module),status in checked.items():
   key=(file_index[label],name,module);require(key not in rows,'duplicate canonical identity');rows[key]=status
  discoveries.append({'root':root,'raw':raw.name,'receipt':rec,'case_sha256':digest(expected(checked))})
 validate_checkout(repo,commit,tree,f)
 require(f['frozen_source'](repo,tracked)==source and sha(scope)==scope_sha and sha(pin)==compiler and sha(build_receipt)==build_receipt_sha,'source/pin/scope/build receipt changed during discovery')
 byfile={file:{} for file in tracked}
 for k,v in rows.items():byfile[k[0]][k]=v
 control_paths={r[mode]['control'] for r in manifest['cases'] for mode in ('source','native','wbc') if 'control' in r.get(mode,{})}
 scope_control_sha256={p:sha(repo/p) for p in sorted(control_paths)}
 manifest_ids={}
 for s in manifest['cases']:
  ids=[k for k in byfile.get(s['file'],{}) if k[1]==s['case']]
  require(len(ids)==1 and ids[0] not in manifest_ids,'ambiguous/stale scope case')
  manifest_ids[ids[0]]=s
 stock_rows={k:v for k,v in rows.items() if k[0] not in tool_files}
 tool_rows={k:v for k,v in rows.items() if k[0] in tool_files}
 require(stock_rows and tool_rows,'explicit product boundary empty')
 jobs=[]
 def job(mode,root,selected,filter=None):
  require(selected,'empty planned case selection')
  args=['test',root]+([filter] if filter else [])
  run=args+({'source':['--strict','--result-jsonl','-j2'],'native':['--native','--strict','-v','-j2'],
              'wbc':['--wbc','--strict','--result-jsonl','-j1','--wbc-timeout-ms','10000']}[mode])
  job={'index':len(jobs),'mode':mode,'root':root,'filter':filter,'exact':False,'discover_args':args+['--list','--json'],
      'execution_args':run,'timeout_s':90 if filter else (240 if mode=='wbc' and (root.startswith('tests/conformance/') or root.startswith('crates/wang-core/stdlib/tests/')) else 3600),
      'expected_case_sha256':digest(expected(selected)),'cases':len(selected),'files':sorted({k[0] for k in selected}),'ids':expected(selected)}
  jobs.append(job)
 for mode in ('source','native'):
  for root,files in stock_roots.items():job(mode,root,{k:v for file in files for k,v in byfile[file].items()})
 no_case_files=sorted(file for file,cases in byfile.items() if not cases)
 for root,files in stock_roots.items():
  if root not in ('tests','crates/wang-core/stdlib/tests'):
   job('wbc',root,{k:v for file in files for k,v in byfile[file].items()});continue
  for file in files:
   selected=byfile[file]
   # A discovered leaf with zero @Test cases is called out separately: no
   # fabricated runtime pass and no per-file --strict false red.
   if not selected:continue
   if root=='crates/wang-core/stdlib/tests':
    if len(selected)<=32:job('wbc',file,selected);continue
    names={k[1] for k in selected}
    m=re.fullmatch(r'(.*)_([0-9]{2})_([0-9]{2})',min(names))
    n={64:8,256:16}.get(len(names))
    require(m is not None and n is not None and len(selected)==len(names),'new stdlib generated shape needs explicit review')
    stem=m.group(1)
    require(names=={f'{stem}_{i:02d}_{j:02d}' for i in range(n) for j in range(n)},'stdlib generated identities changed')
    for i in range(n):
     sel=f'{stem}_{i:02d}_';subset={k:v for k,v in selected.items() if sel in k[1]}
     require(len(subset)==n and all(v==(None,None) for v in subset.values()),'stdlib generated shard mismatch')
     job('wbc',file,subset,sel)
    continue
   if file not in EXPENSIVE:job('wbc',file,selected);continue
   stem=EXPENSIVE[file]
   names={k[1] for k in selected}
   require(names=={f'{stem}_{i:02d}_{j:02d}' for i in range(32) for j in range(32)} and len(selected)==1024,'known slow leaf inventory changed; review selector')
   for i in range(32):
    sel=f'{stem}_{i:02d}_';subset={k:v for k,v in selected.items() if sel in k[1]}
    require(len(subset)==32 and all(v==(None,None) for v in subset.values()),'ambiguous/nonrunnable shard')
    job('wbc',file,subset,sel)
 for mode in ('source','native','wbc'):
  found=set()
  for j in jobs:
   if j['mode']!=mode:continue
   ids={identity(x) for x in j['ids']}
   require(len(ids)==len(j['ids']) and not(found&ids),'duplicate scheduled case')
   found|=ids
  require(found==stock_rows.keys(),'stock language lane incomplete')
 lane={'compiler_sha256':compiler,'compiler_build_receipt_sha256':build_receipt_sha,'source_checkout':str(repo.resolve()),'source':source,'scope_sha256':scope_sha,'scope_json_sha256':digest(manifest),'scope_control_sha256':scope_control_sha256,'host_os':platform.system(),'host_arch':platform.machine(),
       'cwang':'0','inventory_sha256':digest(expected(stock_rows)),'all_discovery_sha256':digest(expected(rows)),
       'tool_inventory_sha256':digest(expected(tool_rows)),'roots_sha256':digest(roots),'stock_roots_sha256':digest(stock_roots),'selectors_sha256':digest(jobs),
       'root_discovery_receipts_sha256':digest(discoveries),'package_artifact_sha256':None,
       'scope_pending':sum(1 for s in manifest['cases'] if s['file'] not in tool_files for mode in ('source','native','wbc') if s.get(mode,{}).get('classification')=='pending_actual'),
       'deferred_product_scope':{'root':TOOL_ROOT,'reason':'separate unbundled WangFetch hosted tool; not invoked by stock compiler get/build, stock0 migration after release; no tool pass claim'}}
 result={'format':'wang-final-primary-plan/1','lane':lane,'lane_sha256':digest(lane),'purpose':'not-execution; no historical evidence qualifies',
    'tracked_files':len(tracked),'checked_cases':len(rows),'stock_files':sum(map(len,stock_roots.values())),'stock_checked_cases':len(stock_rows),'tool_checked_cases':len(tool_rows),'tool_checked_identities':expected(tool_rows),'tool_qualification':'not-stock-language-release; actual current discovery only; standalone tool stock0 unqualified; retain separate raw historical diagnostics','no_case_files':no_case_files,'roots':roots,'stock_roots':stock_roots,'discoveries':discoveries,'scope_manifest':manifest,'scope_control_sha256':scope_control_sha256,
    'max_parallel_wbc_roots':2,'watchdog_policy':'stop lane on unresolved owned descendants; no mixed execution pins','jobs':jobs}
 (out/'plan.json').write_text(json.dumps(result,ensure_ascii=False,separators=(',',':'))+'\n')
 print('FROZEN',lane['compiler_sha256'],lane['inventory_sha256'],len(tracked),len(rows),len(jobs))
 for mode in ('source','native','wbc'):
  print(mode,sum(j['mode']==mode for j in jobs),len(stock_rows))
 print('DEFERRED STANDALONE TOOL',TOOL_ROOT,len(tool_files),len(tool_rows),'not qualified')
 return result
def verify_union(plan,receipts):
 # Receipt producers must validate each raw stdout/reported exit via existing
 # hardened parsers, before submitting exact per-case completion rows. This
 # is a union/integrity check, not raw parser or substitute for native control.
 require(plan['lane_sha256']==digest(plan['lane']),'plan lane digest mismatch')
 require(plan['lane']['selectors_sha256']==digest(plan['jobs']),'plan selectors digest mismatch')
 wanted={j['index']:j for j in plan['jobs']};seen=set();union={}
 for r in receipts:
  idx=r['index'];require(idx in wanted and idx not in seen,'unknown/duplicate receipt');seen.add(idx)
  j=wanted[idx];require(r.get('lane_sha256')==plan['lane_sha256'] and r.get('compiler_sha256')==plan['lane']['compiler_sha256'],'mixed candidate')
  require(r.get('expected_case_sha256')==j['expected_case_sha256'] and r.get('execution_args')==j['execution_args'],'receipt selector mismatch')
  require(r.get('complete') is True and r.get('raw_exit') is not None and not r.get('watchdog'),'missing terminal')
  require(all(re.fullmatch('[0-9a-f]{64}',r.get(k,'')) for k in ('stdout_sha256','stderr_sha256','discovery_sha256')),'missing raw digest')
  got=[identity(x) for x in r['cases']];w={identity(x) for x in j['ids']}
  require(len(got)==len(set(got)) and set(got)==w,'wrong/missing case identities')
  key=j['mode'];prior=union.setdefault(key,set());require(not prior.intersection(got),'duplicate case across shards');prior.update(got)
 require(seen==wanted.keys(),'missing terminal jobs')
 # Never treat a summary or pending scope as a qualification. Raw validation,
 # exact refusal diagnostics, mandatory positive controls, package and platform
 # proof remain separate acceptance inputs.
 return {'disjoint_complete':True,'qualified':False,'counts':{k:len(v) for k,v in union.items()}}
def classify_scope(plan,raw_cases,controls):
 # raw_cases must be exact canonical case rows from an authoritative parsed
 # receipt, not arbitrary extracted stderr or guessed name. Native file
 # refusal can normalize only when every discovered runnable case in that
 # exact file is covered by the same manifest refusal and the file summary
 # proves its unsupported status; otherwise it is incomplete.
 require(plan['lane_sha256']==digest(plan['lane']),'plan lane mismatch')
 require(plan['lane']['scope_json_sha256']==digest(plan['scope_manifest']) and plan['lane']['scope_control_sha256']==plan['scope_control_sha256'],'scope mismatch')
 ids={}
 for j in plan['jobs']:
  for row in j['ids']:
   key=(j['mode'],*identity(row))
   require(key not in ids,'scope checker saw duplicate plan case')
   ids[key]=(row[3],row[4])
 scope={}
 for item in plan['scope_manifest']['cases']:
  key=(item['file'],item['case'])
  require(key not in scope,'duplicate scoped case')
  scope[key]=item
 totals={};seen=set();unqualified=[]
 for row in raw_cases:
  key=(row['mode'],row['file'],row['name'],row['module'])
  require(key in ids and key not in seen,'scope duplicate/foreign case')
  seen.add(key);mode,file,name,module=key
  require(row.get('lane_sha256')==plan['lane_sha256'] and row.get('compiler_sha256')==plan['lane']['compiler_sha256'],'scope mixed candidate')
  status=row['status'];reason,platform_id=ids[key]
  require(status in ('pass','fail','unsupported','skip') and row['skip_reason']==reason and row['platform']==platform_id,'case status/provenance')
  require((status=='skip')==(reason is not None),'unexpected skip')
  item=scope.get((file,name),{});rule=item.get(mode,{})
  category='unqualified'
  if rule.get('classification')=='pending_actual':
   category='pending_actual'
  elif status=='pass':
   # A newly supported scoped case may pass legitimately; never rewrite raw
   # evidence, and do not invent a required-lane positive from a refusal.
   category='actual_pass'
  elif status=='skip':
   category='declared_skip' if mode not in item.get('required',[]) else 'unqualified'
  elif mode not in item.get('required',[]) and rule.get('classification') in ('expected_refusal','not_applicable_with_control'):
   want=rule.get('diagnostic',{})
   if 'code' in rule:want={**want,'code':rule['code']}
   if 'message' in rule:want={**want,'message':rule['message']}
   want_status=rule.get('status','fail' if mode=='source' else None)
   ds=row.get('diagnostics',[])
   if want and want_status==status and len(ds)==1 and all(k in ds[0] and ds[0][k]==v for k,v in want.items()):
    category='expected_refusal'
    if rule['classification']=='not_applicable_with_control':
     control=controls.get((mode,rule['control']),{})
     marker=rule.get('control_stdout') or item.get('native',{}).get('control_stdout')
     # The independent control receipt must prove actual execution under
     # the same frozen compiler, same lane, exact fixture digest and marker.
     if (marker and control.get('lane_sha256')==plan['lane_sha256'] and
         control.get('compiler_sha256')==plan['lane']['compiler_sha256'] and
         control.get('exit')==0 and control.get('stdout_exact')==marker and
         control.get('fixture_sha256')==plan['scope_control_sha256'].get(rule['control']) and
         re.fullmatch('[0-9a-f]{64}',control.get('stdout_sha256',''))):
      category='expected_nonapplicable_with_control'
     else:category='unqualified'
  totals.setdefault(mode,{});totals[mode][category]=totals[mode].get(category,0)+1
  if category in ('pending_actual','unqualified'):unqualified.append({'case':key,'category':category,'raw_status':status})
 require(seen==ids.keys(),'missing case rows')
 return {'scope_categories':totals,'unqualified':unqualified,'scope_matches':not unqualified,'raw_status_unchanged':True}

if __name__=='__main__':
 require(len(sys.argv)==8,'usage: FinalPrimaryPlan.py CLEAN_REPO COMMIT TREE PIN SHA256 BUILD_RECEIPT NEW_OUTPUT_DIR')
 plan(P(sys.argv[1]).resolve(),sys.argv[2],sys.argv[3],P(sys.argv[4]).resolve(),sys.argv[5],P(sys.argv[6]).resolve(),P(sys.argv[7]).resolve())
