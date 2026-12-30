"""Frozen source/case digest helpers, no historical evidence."""
import hashlib,json,subprocess
def sha(path):
 h=hashlib.sha256()
 with path.open('rb') as f:
  for chunk in iter(lambda:f.read(1024*1024),b''):h.update(chunk)
 return h.hexdigest()

def require(ok,msg):
 if not ok:raise ValueError(msg)

def digest_json(doc):
 return hashlib.sha256(json.dumps(doc,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()

def git(repo,*args):
 return subprocess.check_output(['git',*args],cwd=repo)

def git_stream_sha(repo,*args):
 h=hashlib.sha256()
 with subprocess.Popen(['git',*args],cwd=repo,stdout=subprocess.PIPE) as proc:
  for chunk in iter(lambda:proc.stdout.read(1024*1024),b''):h.update(chunk)
  require(proc.wait()==0,'git evidence capture failed')
 return h.hexdigest()

def frozen_source(repo,tracked):
 # Exact tracked test contents and Git tree/diff at both lane boundaries.
 # This is not a claim that an external transitive dependency was frozen.
 status=git(repo,'status','--porcelain=v1','-z','--untracked-files=normal')
 rows=[]
 for label in sorted(tracked):
  p=repo/label
  require(p.is_file() and not p.is_symlink(),'tracked test missing from frozen lane '+label)
  rows.append([label,sha(p)])
 return {'commit':git(repo,'rev-parse','--verify','HEAD').decode().strip(),
     'tree':git(repo,'rev-parse','--verify','HEAD^{tree}').decode().strip(),
     'tracked_test_files':len(rows),'tracked_test_sha256':digest_json(rows),
     'dirty_diff_sha256':git_stream_sha(repo,'diff','HEAD','--no-ext-diff','--no-textconv','--full-index','--binary'),
     'status_sha256':hashlib.sha256(status).hexdigest(),'dirty':bool(status)}
