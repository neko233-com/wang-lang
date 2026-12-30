#!/usr/bin/env python3
"""Raw receipt checker for final same-pin primary gate.
Does not run tests. All paths relative to one owned receipt directory.
Producer uses exact planned CLI args and watchdog, preserving raw stdout/err.
Native text lacks structured failed-case diagnostics: require a same-pin exact
one-case proof for a named failure, never infer from an unrelated stderr line.
"""
import collections,hashlib,json,pathlib,re,runpy,sys
P=pathlib.Path
PLAN_HELPER=P(__file__).resolve().parent/'FinalPrimaryPlan.py'
def require(ok,msg):
 if not ok:raise ValueError(msg)
def sha(p):
 h=hashlib.sha256()
 with p.open('rb') as f:
  for chunk in iter(lambda:f.read(1048576),b''):h.update(chunk)
 return h.hexdigest()
MAP={'pass':'passed','fail':'failed','skip':'skipped','unsupported':'unsupported'}
FIELDS=('passed','failed','skipped','unsupported','total')
def key(row):return (row['file'],row['name'],row['module'])
def owned_file(directory,name):
 require(isinstance(name,str) and P(name).name==name and name not in ('.','..'),'nonlocal receipt path')
 p=directory/name; require(p.is_file() and not p.is_symlink(),'missing/symlink raw artifact')
 return p
def raw_capture(directory,e):
 require(isinstance(e.get('exit'),int) and not e.get('watchdog'),'unresolved watchdog/no terminal exit')
 so=owned_file(directory,e['stdout']);se=owned_file(directory,e['stderr'])
 for path,k in ((so,'stdout'),(se,'stderr')):
  require(path.stat().st_size==e[k+'_bytes'] and sha(path)==e[k+'_sha256'],'raw '+k+' changed')
 return so,se
def label_for(root,file):
 p=P(file)
 return p.name if file==root else p.relative_to(root).as_posix()
def selected_expected(job):
 want={(label_for(job['root'],r[0]),r[1],r[2]):(r[0],r[3],r[4]) for r in job['ids']}
 require(len(want)==job['cases'],'duplicate planned identities')
 return want
def discovery(path,job,rc,files):
 d=json.loads(path.read_text());want=selected_expected(job)
 labels={label_for(job['root'],f) for f in files}
 require(rc==0 and d.get('format')=='wang-tests/1' and d.get('ok') is True and not d.get('excluded') and not d.get('diagnostics'),'discovery not checked')
 require(d.get('files')==len(labels),'discovery leaf count mismatch')
 found={}
 for r in d['tests']:
  k=(r['file'],r['function'],r['module'])
  require(k in want and k not in found,'discovery wrong/duplicate identity')
  require((r['skip_reason'],r['platform'])==want[k][1:],'discovery metadata mismatch')
  found[k]=True
 sk=sum(v[1] is not None for v in want.values())
 require(found.keys()==want.keys() and d['total']==len(want) and d['runnable']==len(want)-sk and d['skipped']==sk,'discovery counts mismatch')
 return want,labels
def stream(path,job,want,labels,rc):
 # Exact planned concurrency is part of the frozen selector. The CLI
 # serializes the requested clamped worker count, not actual live workers.
 workers=[arg for arg in job['execution_args'] if re.fullmatch(r'-j[1-8]',arg)]
 require(len(workers)==1 and job['mode'] in ('source','wbc'),'invalid planned stream worker selector')
 expected_workers=int(workers[0][2:])
 require(expected_workers==(1 if job['mode']=='wbc' else 2),'unreviewed stream worker count')
 seen_files=set();seen={};total=collections.Counter();summary=None;header=False
 for i,line in enumerate(path.open(encoding='utf-8')):
  r=json.loads(line);require(summary is None,'record after terminal summary')
  if i==0:
   require(r.get('kind')=='header' and r.get('format')=='wang-tests-jsonl/1' and
    r.get('scope')==('executed-wbc-tests' if job['mode']=='wbc' else 'executed-vm-tests') and
    r.get('selected_files')==len(labels) and r.get('filter')==job['filter'] and r.get('exact') is False and
    r.get('group') is None and r.get('profile') is None and r.get('order')=='file-completion' and
    r.get('file_identity')=='portable-root-relative-test-file' and r.get('jobs')==expected_workers,'stream header mismatch')
   header=True;continue
  if r.get('kind')=='summary':summary=r;continue
  require(r.get('kind')=='file','unexpected raw row')
  label=r['file_id'];report=r['report']
  require(label in labels and label not in seen_files and report['file']==label and not report['excluded'] and not report['diagnostics'] and report['status']!='build-error','file identity/build error')
  seen_files.add(label);counts=collections.Counter()
  for c in report['cases']:
   k=(label,c['name'],c['module']);status=c['status']
   require(k in want and k not in seen and status in MAP and (c['skip_reason'],c['platform'])==want[k][1:] and (status=='skip')==(c['skip_reason'] is not None),'case identity/metadata')
   require(status!='pass' or not c['diagnostics'],'pass with diagnostics')
   seen[k]={'file':want[k][0],'name':k[1],'module':k[2],'skip_reason':c['skip_reason'],'platform':c['platform'],
       'status':status,'diagnostics':c['diagnostics']}
   counts[MAP[status]]+=1;counts['total']+=1
  require(all(report['counts'].get(k)==counts[k] for k in FIELDS),'raw file counts')
  total.update(counts)
 require(header and summary is not None and seen_files==labels and seen.keys()==want.keys(),'missing exact terminal cases/files')
 require(summary.get('complete') is True and summary['counts']['files']==len(labels) and all(summary['counts'].get(k)==total[k] for k in FIELDS),'summary mismatch')
 # A complete strict shard containing only declared skips and/or
 # unsupported cases exits 1 with this exact zero-executed diagnostic.
 # Keep raw statuses/exit; the separate exact case scope classifier must
 # still reject every unscoped unsupported/required-lane skip. This is
 # receipt completeness, never a test pass or a blanket diagnostic waiver.
 no_executed=total['passed']+total['failed']==0
 expected_diagnostics=[{'code':None,'severity':'error','message':'strict test run has no executed cases',
  'file':None,'line':None,'column':None,'end_line':None,'end_column':None,'notes':[],'span':None}] if no_executed else []
 require(summary.get('diagnostics')==expected_diagnostics,'summary diagnostics mismatch')
 ok=total['passed']>0 and not total['failed'] and not total['unsupported']
 require(summary.get('ok') is ok and rc==(0 if ok else 1),'strict exit mismatch')
 return list(seen.values()),{k:total[k] for k in FIELDS}
def native(path,job,want,rc,scopes,proofs):
 # Actual native runner checks private framed rows before rendering; its
 # final aggregate counts are authoritative. Text alone cannot bind a
 # failed case's stderr to exact name; named same-pin singleton resolves.
 rows_by_file=collections.defaultdict(dict);runnable=collections.defaultdict(dict)
 for (label,name,module),(file,reason,platform) in want.items():
  require(name not in rows_by_file[label],'native names ambiguous across module')
  row={'file':file,'name':name,'module':module,'skip_reason':reason,'platform':platform,'status':'skip' if reason else None,'diagnostics':[]}
  rows_by_file[label][name]=row
  if reason is None:runnable[label][name]=row
 expected_files={f for f,v in runnable.items() if v};file_labels={v:first for v,first in rows_by_file.items()}
 current=None;seen_files=set();unsupported=set();summary=None
 for line in path.open(encoding='utf-8'):
  line=line.rstrip('\r\n')
  m=re.fullmatch(r'== (.+) ==',line)
  if m:
   require(summary is None,'native file row after summary')
   file=P(m.group(1)).as_posix();label=label_for(job['root'],file)
   require(label in expected_files and label not in seen_files,'native unknown/duplicate file header')
   current=label;seen_files.add(label);continue
  m=re.fullmatch(r'native: (.+) unsupported: (.+)',line)
  if m:
   require(summary is None and current is not None,'native unsupported not scoped')
   label=label_for(job['root'],P(m.group(1)).as_posix())
   require(label==current and label not in unsupported and all(r['status'] is None for r in runnable[label].values()),'native unsupported duplicate/mixed')
   unsupported.add(label);message=m.group(2)
   for name,row in runnable[label].items():
    # Raw native unsupported is FILE status. Only derive precise named
    # case unsupported when EVERY runnable case has exact same refusal rule.
    rule=scopes.get((row['file'],name),{}).get('native',{})
    require(rule.get('classification')=='expected_refusal' and rule.get('status')=='unsupported' and rule.get('code') and rule.get('message') and message==rule['code']+': '+rule['message'],'native unsupported file lacks exact complete manifest scope')
    row.update(status='unsupported',diagnostics=[{'code':rule['code'],'message':rule['message']}])
   continue
  m=re.fullmatch(r'test (\S+) \.\.\. (ok|FAILED)',line)
  if m:
   require(summary is None and current is not None and current not in unsupported,'native case outside file receipt')
   name,status=m.groups();row=runnable[current].get(name)
   require(row is not None and row['status'] is None,'native unknown/duplicate case')
   row['status']='pass' if status=='ok' else 'fail'
   if status=='FAILED':
    proof=proofs.get((row['file'],name,row['module']))
    if proof:row['diagnostics']=proof
   continue
  m=re.fullmatch(r'native: (\d+) passed, (\d+) failed, (\d+) unsupported, (\d+) file\(s\)(?:, (\d+) file error\(s\))?',line)
  if m:
   require(summary is None,'duplicate native summary')
   summary=tuple(int(x or 0) for x in m.groups());continue
 require(summary is not None and seen_files==expected_files,'native missing file summary')
 result=[r for group in rows_by_file.values() for r in group.values()]
 require(all(r['status'] in MAP for r in result),'native missing cases')
 counts=collections.Counter(MAP[r['status']] for r in result);counts['total']=len(result)
 passed,failed,unsupported_files,attempted,errors=summary
 require(not errors and (passed,failed,unsupported_files,attempted)==(counts['passed'],counts['failed'],len(unsupported),len(expected_files)),'native raw summary mismatch')
 ok=passed>0 and not failed and not unsupported_files
 require((rc==0)==ok,'native terminal exit mismatch')
 return result,{**{k:counts[k] for k in FIELDS},'unsupported_files':unsupported_files,'attempted_files':attempted,'file_errors':errors}
def native_failure_proof(directory,entry,plan):
 # Exact one-case CLI run (not broad rerun), bound to the same frozen
 # compiler, selector, raw stdout+stderr digests and actual exit1. Requires
 # a trusted expected-refusal rule; unknown output never becomes a pass.
 require(entry['lane_sha256']==plan['lane_sha256'] and entry['compiler_sha256']==plan['lane']['compiler_sha256'],'native scope proof mixed pin')
 file,name,module=entry['file'],entry['name'],entry['module']
 require(entry['args']==['test',file,name,'--exact','--native','--strict','-v','-j1'],'native proof exact selector')
 so,se=raw_capture(directory,entry['execution'])
 rules=[r for r in plan['scope_manifest']['cases'] if r['file']==file and r['case']==name]
 require(len(rules)==1 and rules[0].get('native',{}).get('status')=='fail','unscoped native singleton')
 rule=rules[0]['native'];want=rule.get('diagnostic',{})
 require(entry['execution']['exit']==1 and want.get('code') is None and want.get('message') and want['message'] in se.read_text().splitlines(),'singleton diagnostic mismatch')
 text=so.read_text().splitlines()
 require(text.count(f'test {name} ... FAILED')==1 and text.count('native: 0 passed, 1 failed, 0 unsupported, 1 file(s)')==1 and sum(line.startswith('test ') and (' ... ok' in line or ' ... FAILED' in line) for line in text)==1,'native singleton result mismatch')
 # Caller also validates exact singleton checked discovery identity.
 job={'root':file,'cases':1,'ids':[[file,name,module,None,None]]}
 ds,_=raw_capture(directory,entry['discovery']);discovery(ds,job,entry['discovery']['exit'],[file])
 return ((file,name,module),[want])
def qualified_control(directory,entry,plan):
 fixture=entry['fixture'];mode=entry['mode']
 require(entry['lane_sha256']==plan['lane_sha256'] and entry['compiler_sha256']==plan['lane']['compiler_sha256'],'control mixed pin')
 require(mode in ('source','native') and fixture in plan['scope_control_sha256'],'unknown independent backend control')
 copy=owned_file(directory,entry['source_copy']);expected=plan['scope_control_sha256'][fixture]
 require(sha(copy)==expected and copy.suffix=='.wang','control source bytes mismatch')
 marker=None
 for row in plan['scope_manifest']['cases']:
  rule=row.get(mode,{})
  if rule.get('control')==fixture:
   m=rule.get('control_stdout') or row.get('native',{}).get('control_stdout')
   require(m and (marker is None or marker==m),'ambiguous control marker');marker=m
 require(marker is not None,'control fixture not in exact backend scope')
 if mode=='source':
  require(entry['args']==['run',copy.name],'source control must run exact copied fixture')
 else:
  out=entry['out_dir'];require(isinstance(out,str) and P(out).name==out and out not in ('.','..'),'control output directory not local')
  require(entry['build_args']==['build',copy.name,'--target','native','--no-plugins','--out',out],'native control build selector')
  buildout,buildstderr=raw_capture(directory,entry['build'])
  require(entry['build']['exit']==0,'control native build did not succeed')
  folder=directory/out;require(folder.is_dir() and not folder.is_symlink(),'native control output invalid')
  binary=owned_file(folder,entry['binary']);require(sha(binary)==entry['binary_sha256'],'native control binary changed')
  require(entry['args']==[str(P(out)/binary.name)],'native control ran a different binary')
 stdout,_=raw_capture(directory,entry['execution'])
 require(entry['execution']['exit']==0 and stdout.read_text().splitlines()==[marker],'control actual marker/exit mismatch')
 return ((mode,fixture),{'lane_sha256':plan['lane_sha256'],'compiler_sha256':plan['lane']['compiler_sha256'],'fixture_sha256':expected,
     'exit':0,'stdout_exact':marker,'stdout_sha256':entry['execution']['stdout_sha256']})

def qualify(plan,dirname,entries,proof_entries=(),control_entries=()):
 require(sha(PLAN_HELPER)=='74096164f6fa9c62aa80ae324bd9c23c82889a26fbb2d716bfb079c98b260c75','plan helper changed')
 helper=runpy.run_path(str(PLAN_HELPER));D=helper['digest']
 require(plan['lane_sha256']==D(plan['lane']) and plan['lane']['selectors_sha256']==D(plan['jobs']) and plan['lane']['source']['dirty'] is False and re.fullmatch('[0-9a-f]{64}',plan['lane']['compiler_build_receipt_sha256']),'plan identity/clean compiler custody')
 require(plan['lane']['scope_json_sha256']==D(plan['scope_manifest']) and plan['lane']['scope_control_sha256']==plan['scope_control_sha256'],'scope identity')
 tool_root=plan['lane']['deferred_product_scope']['root'];require(tool_root=='tools/wang-fetch/tests' and plan['stock_roots']=={k:v for k,v in plan['roots'].items() if k!=tool_root} and plan['lane']['stock_roots_sha256']==D(plan['stock_roots']),'stock product boundary mismatch')
 tool_files=set(plan['roots'][tool_root]);require(all(j['root']!=tool_root and not(tool_files&set(j['files'])) for j in plan['jobs']),'standalone tool accidentally mixed in stock execution')
 scopes={(r['file'],r['case']):r for r in plan['scope_manifest']['cases']}
 jobs={j['index']:j for j in plan['jobs']};proofs={};controls={}
 for entry in control_entries:
  k,c=qualified_control(dirname,entry,plan);require(k not in controls,'duplicate independent control');controls[k]=c
 for e in proof_entries:
  k,ds=native_failure_proof(dirname,e,plan);require(k not in proofs,'duplicate singleton proof');proofs[k]=ds
 all_cases=[];union=[];raw={}
 for e in entries:
  i=e['index'];require(i in jobs,'unknown job');job=jobs[i]
  require(e['lane_sha256']==plan['lane_sha256'] and e['compiler_sha256']==plan['lane']['compiler_sha256'],'mixed job pin')
  require(e['execution_args']==job['execution_args'] and e['discovery_args']==job['discover_args'],'wrong job selector')
  raw_discover,_=raw_capture(dirname,e['discovery'])
  files=job['files']
  if job['root'] in plan['roots']:files=plan['roots'][job['root']]
  want,labels=discovery(raw_discover,job,e['discovery']['exit'],files)
  so,_=raw_capture(dirname,e['execution']);rc=e['execution']['exit']
  if job['mode']=='native':cases,counts=native(so,job,want,rc,scopes,proofs)
  else:cases,counts=stream(so,job,want,labels,rc)
  for c in cases:c.update(mode=job['mode'],lane_sha256=plan['lane_sha256'],compiler_sha256=plan['lane']['compiler_sha256'])
  all_cases.extend(cases);tot=raw.setdefault(job['mode'],collections.Counter());tot.update(counts)
  union.append({'index':i,'lane_sha256':e['lane_sha256'],'compiler_sha256':e['compiler_sha256'],
      'expected_case_sha256':job['expected_case_sha256'],'execution_args':job['execution_args'],'complete':True,'raw_exit':rc,
      'watchdog':None,'stdout_sha256':e['execution']['stdout_sha256'],'stderr_sha256':e['execution']['stderr_sha256'],
      'discovery_sha256':e['discovery']['stdout_sha256'],'cases':[[c['file'],c['name'],c['module']] for c in cases]})
 u=helper['verify_union'](plan,union);sc=helper['classify_scope'](plan,all_cases,controls)
 return {'raw_counts':{k:dict(v) for k,v in raw.items()},'exact_union':u,'scope':sc,'primary_cases_scope_complete':sc['scope_matches'],
         'deferred_tool_scope':plan['lane']['deferred_product_scope'],'deferred_tool_checked_cases':plan['tool_checked_cases'],'release_qualified':False,'qualification_boundary':'case-scope only, final immutable package+platform+formal contracts remain separately required'}
if __name__=='__main__':
 require(len(sys.argv)==3,'usage: FinalPrimaryRawVerify.py PLAN_JSON RECEIPT_DIR')
 plan=json.loads(P(sys.argv[1]).read_text());d=P(sys.argv[2]);x=json.loads((d/'receipts.json').read_text())
 print(json.dumps(qualify(plan,d,x['jobs'],x.get('native_singletons',[]),x.get('controls',[])),indent=2))
