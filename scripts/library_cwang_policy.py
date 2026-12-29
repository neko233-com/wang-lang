#!/usr/bin/env python3
"""Audit or explicitly publish managed CWANG policy to reviewed public libraries.

Default read-only. Publication requires --publish and explicit selection.
Only AGENTS.md root/scoped package files are changed; no source, checkout
reset/rebase, tags, force or visibility changes. Dirty/diverged checkouts are
never modified; an exact public remote-only optimistic commit is permitted
only if local AGENTS content is not in conflict. Verify final remote heads.
"""
from __future__ import annotations
import argparse
import base64
from concurrent.futures import ThreadPoolExecutor, as_completed
import datetime
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from library_agent_skills import CORE, SHA, append_cwang_policy

REMOTE_NAME = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+")
NATIVE_CHILD = {"tls", "https", "pool-tls", "scram-tls", "h2", "h3", "quic"}
HEADLINE = "docs: require stock CWANG0 for all official Wang features"


def call(args, *, stdin=None, timeout=45, text=True):
    p = subprocess.run(args, input=stdin, capture_output=True, text=text, timeout=timeout)
    if p.returncode:
        err = p.stderr if text else p.stderr.decode(errors="replace")
        # Tool errors never include a private request body or credentials.
        raise ValueError(f"{args[0]} {args[1]} failed ({p.returncode}): {err.strip()[:300]}")
    return p.stdout


def git(repo, *args, text=True):
    return call(["git", "-C", str(repo), *args], text=text).strip() if text else call(["git", "-C", str(repo), *args], text=False)


def gh_json(args, stdin=None):
    raw = call(["gh", "api", *args], stdin=stdin, timeout=60)
    data = json.loads(raw)
    if isinstance(data, dict) and data.get("errors"):
        raise ValueError("GitHub API returned an error")
    return data


def public_heads(names):
    out = {}
    for offset in range(0, len(names), 24):
        batch = names[offset:offset + 24]
        fields=[]
        for i,name in enumerate(batch):
            if not REMOTE_NAME.fullmatch(name):
                raise ValueError(f"invalid repository name {name}")
            owner,repo=name.split("/")
            fields.append(f'r{i}: repository(owner:{json.dumps(owner)},name:{json.dumps(repo)}) {{ nameWithOwner visibility defaultBranchRef {{ name target {{ ... on Commit {{ oid }} }} }} }}')
        query="query {"+" ".join(fields)+"}"
        # GraphQL can return partial data for unavailable repositories; preserve
        # the verified rows, don't treat inaccessible as public.
        proc=subprocess.run(["gh","api","graphql","--input","-"],input=json.dumps({"query":query}),capture_output=True,text=True,timeout=60)
        try:raw=json.loads(proc.stdout)
        except json.JSONDecodeError:raw={}
        data=raw.get("data") or {}
        for i,name in enumerate(batch):
            item=data.get(f"r{i}") or {}; branch=item.get("defaultBranchRef") or {}; target=branch.get("target") or {}
            oid=target.get("oid","")
            out[name]={"public":item.get("visibility")=="PUBLIC" and item.get("nameWithOwner","").lower()==name.lower(), "branch":branch.get("name"),"head":oid if SHA.fullmatch(oid) else None}
    return out


def normalized_origin(value):
    if value.startswith("https://github.com/"):
        return value.removeprefix("https://github.com/").removesuffix(".git")
    if value.startswith("git@github.com:"):
        return value.removeprefix("git@github.com:").removesuffix(".git")
    return None


def locate(workspace,row,name):
    for candidate in [workspace/row["name"],workspace/"wang"/row["path"]]:
        if (candidate/".git").exists():
            origin=normalized_origin(git(candidate,"remote","get-url","origin"))
            if origin and origin.lower()==name.lower():return candidate
    return None


def safe_path(path):
    p=Path(path)
    return not p.is_absolute() and ".." not in p.parts and p.name=="AGENTS.md" and all(re.fullmatch(r"[A-Za-z0-9_.-]+",part) for part in p.parts)


def check_local_file(repo,path):
    if not safe_path(path):raise ValueError("invalid AGENTS path")
    p=repo/path
    for component in [p,*p.parents]:
        if component==repo.parent:break
        if component.is_symlink():raise ValueError(f"symlink policy path {path}")
    if not p.is_file():raise ValueError(f"missing local {path}")
    raw=p.read_bytes()
    if len(raw)>131072:raise ValueError(f"oversized AGENTS {path}")
    raw.decode("utf-8")
    return raw


def package_paths(paths,known):
    paths=set(paths); result={"AGENTS.md",*known}
    for path in paths:
        if path=="AGENTS.md" or not path.endswith("/AGENTS.md") or not safe_path(path):continue
        prefix=path.removesuffix("AGENTS.md")
        # Discover only actual member package AGENTS directories with a
        # manifest and agent skill, excluding unrelated tests/examples.
        if prefix+"wang.toml" in paths and any(x.startswith(prefix+".agents/skills/") and x.endswith("/SKILL.md") for x in paths):result.add(path)
    if not result<=paths:raise ValueError(f"missing committed AGENTS: {sorted(result-paths)}")
    return sorted(result)


def remote_paths(name,head,known):
    commit=gh_json([f"repos/{name}/git/commits/{head}"])
    tree=commit.get("tree",{}).get("sha","")
    if not SHA.fullmatch(tree):raise ValueError("remote tree unavailable")
    data=gh_json([f"repos/{name}/git/trees/{tree}?recursive=1"])
    if data.get("truncated"):raise ValueError("remote tree listing truncated")
    entries={x["path"]:x for x in data.get("tree",[])}
    result=package_paths(entries,known)
    for path in result:
        if entries[path].get("mode") not in ("100644","100755") or entries[path].get("type")!="blob":raise ValueError(f"not an ordinary remote AGENTS file: {path}")
    return result


def remote_blob(name,head,path):
    if not safe_path(path):raise ValueError("invalid remote AGENTS path")
    data=gh_json(["--method","GET",f"repos/{name}/contents/{path}","-f",f"ref={head}"])
    if data.get("type")!="file" or data.get("encoding")!="base64" or data.get("size",131073)>131072:raise ValueError(f"unsupported remote AGENTS: {path}")
    blob=base64.b64decode(data["content"],validate=False);blob.decode("utf-8")
    if len(blob)!=data.get("size"):raise ValueError("remote AGENTS size mismatch")
    return blob


def update_bytes(raw,path,historical):
    return append_cwang_policy(raw,external_native=Path(path).parent.name in NATIVE_CHILD,historical=historical and path=="AGENTS.md")


def local_publish(repo, paths, changes, initial):
    if git(repo,"rev-parse","HEAD")!=initial or git(repo,"status","--porcelain","--untracked-files=all"):
        raise ValueError("local checkout changed during review")
    for path,(before,after) in changes.items():
        if check_local_file(repo,path)!=before:raise ValueError(f"local AGENTS changed: {path}")
        (repo/path).write_bytes(after)
    git(repo,"add","--",*changes)
    staged=set(git(repo,"diff","--cached","--name-only").splitlines())
    if staged!=set(changes):raise ValueError("staged scope mismatch; left untouched for review")
    git(repo,"diff","--cached","--check")
    git(repo,"commit","-m",HEADLINE)
    new=git(repo,"rev-parse","HEAD")
    if git(repo,"rev-parse","HEAD^")!=initial or set(git(repo,"diff","--name-only",initial,new).splitlines())!=set(changes):raise ValueError("commit scope mismatch")
    for path in paths:
        before,after=changes.get(path,(None,check_local_file(repo,path)))
        if git(repo,"show",f"{new}:{path}",text=False)!=after:raise ValueError(f"committed policy mismatch {path}")
    git(repo,"push","origin","main")
    return new


def remote_commit(name,head,changes):
    query="mutation($input:CreateCommitOnBranchInput!){createCommitOnBranch(input:$input){commit{oid}}}"
    value={"branch":{"repositoryNameWithOwner":name,"branchName":"main"},"expectedHeadOid":head,"message":{"headline":HEADLINE},"fileChanges":{"additions":[{"path":p,"contents":base64.b64encode(after).decode()} for p,(_,after) in changes.items()]}}
    data=gh_json(["graphql","--input","-"],stdin=json.dumps({"query":query,"variables":{"input":value}}))
    new=data.get("data",{}).get("createCommitOnBranch",{}).get("commit",{}).get("oid","")
    if not SHA.fullmatch(new):raise ValueError("remote commit result unavailable")
    proof=gh_json([f"repos/{name}/commits/{new}"])
    if [x.get("sha") for x in proof.get("parents",[])]!=[head] or set(x.get("filename") for x in proof.get("files",[]))!=set(changes):raise ValueError("remote commit exact path/parent mismatch")
    for path,(_,after) in changes.items():
        if remote_blob(name,new,path)!=after:raise ValueError(f"remote exact policy mismatch {path}")
    return new


def process(workspace,row,record,profile,remote,publish):
    name=record["repository"];result={"repository":name,"scope":record["scope"],"before":remote.get("head"),"status":"pending"}
    if not remote.get("public") or remote.get("branch")!="main" or not remote.get("head"):
        result["reason"]="not verified public main";return result
    head=remote["head"];known=[c["agent_path"] for c in record.get("subpackage_skills",[])]
    if name=="neko233-com/wang-mongo" and "scram-tls/AGENTS.md" not in known:known.append("scram-tls/AGENTS.md")
    historical=bool(profile.get("historical"));repo=None
    try:
        repo=locate(workspace,row,name)
        local_head=git(repo,"rev-parse","HEAD") if repo else None
        branch=git(repo,"branch","--show-current") if repo else None
        dirty=bool(git(repo,"status","--porcelain","--untracked-files=all")) if repo else False
        local_ok=repo is not None and local_head==head and branch=="main" and not dirty
        result["mode"]="local" if local_ok else "remote-only"
        if repo and not local_ok:result["local_untouched"]=True
        changes={}
        if local_ok:
            paths=package_paths(git(repo,"ls-tree","-r","--name-only",head).splitlines(),known)
            for path in paths:
                before=check_local_file(repo,path)
                if git(repo,"show",f"{head}:{path}",text=False)!=before:raise ValueError(f"local AGENTS mismatch {path}")
                after=update_bytes(before,path,historical)
                if after!=before:changes[path]=(before,after)
        else:
            paths=remote_paths(name,head,known)
            for path in paths:
                before=remote_blob(name,head,path)
                after=update_bytes(before,path,historical)
                if after==before:continue # remote already has exact rule; no local write
                if repo:
                    if git(repo,"status","--porcelain","--untracked-files=all","--",path):raise ValueError(f"local AGENTS conflict {path}")
                    tracked=git(repo,"ls-tree","--name-only",local_head,"--",path)
                    if tracked:
                        local_blob=git(repo,"show",f"{local_head}:{path}",text=False)
                        if local_blob!=before and update_bytes(local_blob,path,historical)!=after:raise ValueError(f"diverged AGENTS content {path}")
                    elif (repo/path).exists():raise ValueError(f"untracked local AGENTS conflict {path}")
                    elif record.get("status")!="published-remote-only":raise ValueError(f"local AGENTS absence conflicts with remote {path}")
                changes[path]=(before,after)
        result["paths"]=paths;result["changed_paths"]=sorted(changes)
        if not changes:
            result.update(status="already-policy",expected=head);return result
        if not publish:
            result.update(status="ready");return result
        new=local_publish(repo,paths,changes,head) if local_ok else remote_commit(name,head,changes)
        result.update(status="commit-created",expected=new)
        return result
    except (OSError,ValueError,KeyError,subprocess.TimeoutExpired,json.JSONDecodeError) as exc:
        result["reason"]=str(exc)[:400]
        return result


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace",type=Path,default=CORE.parent)
    parser.add_argument("--name",action="append",help="exact catalog library name")
    parser.add_argument("--all-reviewed-public",action="store_true")
    parser.add_argument("--exclude",action="append",default=[])
    parser.add_argument("--offset",type=int,default=0);parser.add_argument("--limit",type=int)
    parser.add_argument("--publish",action="store_true")
    parser.add_argument("--jobs",type=int,default=4)
    parser.add_argument("--report",type=Path)
    args=parser.parse_args()
    if args.publish and not (args.name or args.all_reviewed_public):parser.error("publication requires exact names or --all-reviewed-public")
    if not 1<=args.jobs<=6 or args.offset<0 or (args.limit is not None and args.limit<1):parser.error("invalid bounded selection/jobs")
    rows=json.loads((CORE/"libraries/libraries.json").read_text())["libraries"]+json.loads((CORE/"scripts/library_agent_skill_extras.json").read_text())
    by_repo={normalized_origin(r["remote"]).lower():r for r in rows};profiles=json.loads((CORE/"scripts/library_agent_skill_profiles.json").read_text());receipts=json.loads((CORE/"docs/library-agent-skill-receipts.json").read_text())["repositories"]
    selected=[]
    for rec in receipts:
        row=by_repo.get(rec["repository"].lower())
        if not row:raise ValueError(f"catalog mismatch {rec['repository']}")
        if row["name"] in args.exclude or (args.name and row["name"] not in args.name):continue
        selected.append((row,rec,profiles.get(row["name"],{})))
    if args.name and set(args.name)!={r[0]["name"] for r in selected}:parser.error("unknown/excluded explicit selection")
    selected=selected[args.offset:None if args.limit is None else args.offset+args.limit]
    remote=public_heads([rec["repository"] for _,rec,_ in selected]);results=[]
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures={pool.submit(process,args.workspace,row,rec,p,remote[rec["repository"]],args.publish):rec["repository"] for row,rec,p in selected}
        for f in as_completed(futures):
            item=f.result();results.append(item);print(item["repository"],item["status"],item.get("mode",""),item.get("reason",""),flush=True)
    final=public_heads([x["repository"] for x in results if x["status"] in ("commit-created","already-policy")])
    for x in results:
        if x["status"] not in ("commit-created","already-policy"):continue
        seen=final[x["repository"]];x["verified_remote_head"]=seen.get("head")
        if seen.get("public") and seen.get("branch")=="main" and seen.get("head")==x.get("expected"):x["status"]="verified-public"
        else:x.update(status="pending",reason="remote head changed during verification")
    results.sort(key=lambda x:x["repository"].lower());verified=[x for x in results if x["status"]=="verified-public"]
    result={"schema":"wang-library-cwang-policy/2","updated_at_utc":datetime.datetime.now(datetime.timezone.utc).isoformat(),"publication_requested":args.publish,"selected":len(results),"verified_public_repositories":len(verified),"verified_policy_files":sum(len(x.get("paths",[])) for x in verified),"pending":sum(x["status"]=="pending" for x in results),"repositories":results}
    if args.report:args.report.write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps({k:v for k,v in result.items() if k!="repositories"},sort_keys=True),flush=True)
    return 0 if not result["pending"] else 1

if __name__=="__main__":sys.exit(main())
