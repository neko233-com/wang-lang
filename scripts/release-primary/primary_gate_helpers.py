from pathlib import Path
from collections import Counter
import hashlib, json, os, re, subprocess, sys, time

REPO = None  # bound to the exact owned checkout by the planner
ROOTS = ('tests','crates/wang-core/stdlib/tests','docs/examples/security-entropy/EntropyExamples.test.wang',
         'examples/Mock.test.wang','examples/Replace.test.wang','examples/Tests.test.wang',
         'examples/order_report/tests','examples/room_timers/tests','tools/progress/tests',
         'tools/retention/tests','tools/test-plan/tests','tools/wang-fetch/tests')
SKIP = {'.wang-tmp','target','build','dist','node_modules','.git','.worktrees'}
FIELDS = ('passed','failed','skipped','unsupported','total')
LIMIT = 64*1024*1024

def require(ok, msg):
    if not ok: raise ValueError(msg)
def sha(p):
    h=hashlib.sha256()
    with p.open('rb') as f:
        for chunk in iter(lambda:f.read(1024*1024),b''): h.update(chunk)
    return h.hexdigest()
def actual(root):
    p=REPO/root
    if p.is_file(): return {root}
    got=set()
    for d,ds,fs in os.walk(p,followlinks=False):
        ds[:]=[n for n in ds if n not in SKIP and not n.startswith('build-') and not (Path(d)/n).is_symlink()]
        for f in fs:
            q=Path(d)/f
            if f.endswith('.test.wang') and q.is_file() and not q.is_symlink(): got.add(q.relative_to(REPO).as_posix())
    return got
def expected_labels(root, files):
    return {Path(x).name if x==root else Path(x).relative_to(root).as_posix() for x in files}
def execute(pin, args, out, label, deadline):
    stdout=out/(label+'.out'); stderr=out/(label+'.err')
    started=time.monotonic(); reason=None
    env={**os.environ,'CWANG':'0'}
    with stdout.open('xb') as so, stderr.open('xb') as se:
        child=subprocess.Popen([str(pin),*args],cwd=REPO,env=env,stdout=so,stderr=se)
        while child.poll() is None:
            if time.monotonic()-started>=deadline: reason='root-deadline'
            elif stdout.stat().st_size>LIMIT or stderr.stat().st_size>LIMIT: reason='root-output-budget'
            if reason:
                # Only the exact direct child created here. No process-name scans or
                # arbitrary process/group signals. Child runners have their own limits;
                # if a root watchdog fires, no further execution or release is allowed.
                try:
                    child.kill()
                    child.wait(timeout=5)
                except (OSError,subprocess.TimeoutExpired):
                    reason+='-direct-child-reap-unconfirmed'
                break
            time.sleep(0.2)
        rc=child.returncode
    if stdout.stat().st_size>LIMIT or stderr.stat().st_size>LIMIT: reason=reason or 'root-output-budget'
    if rc is None:
        return stdout, {'exit':None,'watchdog':reason or 'direct-child-reap-unconfirmed','seconds':round(time.monotonic()-started,3),'stdout_bytes':stdout.stat().st_size,'stderr_bytes':stderr.stat().st_size}
    return stdout, {'exit':rc,'watchdog':reason,'seconds':round(time.monotonic()-started,3),
        'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr),'stdout_bytes':stdout.stat().st_size,'stderr_bytes':stderr.stat().st_size}
def load_inventory(path, labels, rc):
    doc=json.loads(path.read_text())
    require(rc==0 and doc.get('format')=='wang-tests/1' and doc.get('ok') is True,'discovery failed: '+str(doc.get('diagnostics',[])[:2]))
    require(doc.get('files')==len(labels) and not doc.get('excluded') and not doc.get('diagnostics'),'discovery file count/exclusion/diagnostic')
    expected={}
    for r in doc['tests']:
        k=(r['file'],r['function'],r['module'])
        require(k[0] in labels and k not in expected,'discovery unknown/duplicate case '+repr(k))
        require(r['skip_reason'] in (None,'skip','ignore','platform'),'unknown skip reason')
        expected[k]=(r['skip_reason'],r['platform'])
    sk=sum(x[0] is not None for x in expected.values())
    require(doc['total']==len(expected) and doc['skipped']==sk and doc['runnable']==len(expected)-sk and doc['runnable']>0,'discovery count/zero runnable')
    return expected
def stream_validate(path,labels,expected,mode,rc):
    seen_files=set(); seen_cases={}; counts=Counter(); total=Counter(); summary=None; header=None
    statuses={'pass':'passed','fail':'failed','skip':'skipped','unsupported':'unsupported'}
    for i,line in enumerate(path.open(encoding='utf-8')):
        r=json.loads(line)
        require(summary is None,'record after final summary')
        if i==0:
            header=r
            require(r.get('kind')=='header' and r.get('format')=='wang-tests-jsonl/1' and
                r.get('scope')==('executed-wbc-tests' if mode=='wbc' else 'executed-vm-tests') and
                r.get('selected_files')==len(labels) and r.get('order')=='file-completion' and
                r.get('file_identity')=='portable-root-relative-test-file' and r.get('filter') is None and r.get('exact') is False and
                r.get('group') is None and r.get('profile') is None,'invalid stream header')
            continue
        if r.get('kind')=='summary':
            summary=r; continue
        require(r.get('kind')=='file','unexpected record')
        f=r['file_id']; report=r['report']
        require(f in labels and f not in seen_files and f==report['file'],'unknown/duplicate/mismatched file '+repr(f))
        seen_files.add(f); counts=Counter()
        for case in report['cases']:
            k=(f,case['name'],case['module'])
            require(k in expected and k not in seen_cases,'unknown/duplicate case '+repr(k))
            reason,platform=expected[k]; status=case['status']
            require(status in statuses and case['platform']==platform and case['skip_reason']==reason and (status=='skip')==(reason is not None),'case metadata/skip mismatch '+repr(k))
            seen_cases[k]=status; counts[statuses[status]]+=1; counts['total']+=1
        require(all(report['counts'].get(k)==counts[k] for k in FIELDS),'incorrect file counts '+f)
        total.update(counts)
        require(not report['excluded'] and not report['diagnostics'] and report['status']!='build-error','file build/exclusion error '+f)
    require(header is not None and summary is not None,'missing header or summary')
    require(seen_files==labels and seen_cases.keys()==expected.keys(),'missing file/case identity')
    require(summary.get('complete') is True and summary['counts']['files']==len(labels) and
        all(summary['counts'].get(k)==total[k] for k in FIELDS),'incomplete/inconsistent summary')
    strict_ok=not(total['failed'] or total['unsupported']) and total['passed']>0
    require(summary.get('ok') is strict_ok and (rc==0)==strict_ok,'exit/summary/strict counts disagree')
    require(not summary.get('diagnostics'),'summary diagnostics')
    return {k:total[k] for k in FIELDS},strict_ok
def native_validate(path,root,expected,rc):
    # Native runner consumes framed ordered runtime receipts before rendering.
    # Native text carries no module numbers; compare exact names/multiplicity and
    # independent checked discovery, with authoritative exit + final counts.
    want=Counter((f,n) for (f,n,m),(reason,_) in expected.items() if reason is None)
    actual=Counter(); current=None; summary=None
    for line in path.open(encoding='utf-8'):
        line=line.rstrip('\n')
        if line.startswith('== ') and line.endswith(' =='):
            p=Path(line[3:-3])
            if p.is_absolute(): p=p.relative_to(REPO)
            name=p.as_posix()
            current=Path(name).name if name==root else p.relative_to(root).as_posix()
        elif (m:=re.fullmatch(r'test ([^:\s]+) \.\.\. ok',line)):
            require(current is not None,'native test missing file')
            actual[(current,m.group(1))]+=1
        elif (m:=re.fullmatch(r'native: (\d+) passed, (\d+) failed, (\d+) unsupported, (\d+) file\(s\)(?:, (\d+) file error\(s\))?',line)):
            require(summary is None,'duplicate native summary')
            summary=tuple(int(x or 0) for x in m.groups())
    require(summary is not None,'native final summary missing')
    passed,failed,unsupported,attempted,errors=summary
    strict_ok=rc==0
    if strict_ok:
        require(not(failed or unsupported or errors) and passed==sum(want.values()) and
                attempted==len({f for f,n in want}) and actual==want,'native count/identity mismatch')
    return {'passed':passed,'failed':failed,'unsupported_files':unsupported,'attempted_files':attempted,'file_errors':errors},strict_ok
