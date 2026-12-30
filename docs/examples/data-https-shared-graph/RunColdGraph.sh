#!/usr/bin/env bash
# Tiny public source graph acquisition and offline typecheck only; no execution.
set -euo pipefail
umask 077
cd "$(dirname "$0")"
compiler="${WANG_GATE_COMPILER:-wang}"
if [[ "$compiler" != /* ]]; then compiler=$(command -v "$compiler"); fi
# Historical receipt: refuse before any acquisition, cache or service activity.
if [[ "$compiler" != /* ]]; then compiler=$(command -v "$compiler"); fi
[[ -f "$compiler" ]] || { echo "exact historical Wang compiler required" >&2; exit 2; }
actual_compiler=$(shasum -a256 "$compiler" | cut -d' ' -f1)
[[ "$actual_compiler" == "b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed" ]] || { echo "historical graph receipt only; migrate external pins before current canonical execution" >&2; exit 2; }
scratch=$(mktemp -d /tmp/wang-data-graph.XXXXXX)
trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
cp -R app "$scratch/app"
cd "$scratch/app"
export WANG_HOME="$scratch/home"
flink=6756500f59b76df3aa8deb219072e679fd021da6
doris=6d315c7569e5ec9349e26e58db328db7e86d6edd
http=10438542735efc1cada32c6839fe6da36e35032d
/usr/bin/time -p "$compiler" get . --install flink --commit "$flink" --install flink_https --commit "$flink" --install doris --commit "$doris" --install doris_https --commit "$doris" --install http --commit "$http" --install https --commit "$http" --reachable
python3 -B -c 'import sys,tomllib
x=tomllib.load(open("wang.lock","rb")); rows={r["name"]:r for r in x["packages"]}; keys={"flink":("wang-flink",sys.argv[1]),"doris":("wang-doris",sys.argv[2]),"http":("wang-http",sys.argv[3])}
assert x["version"]==3 and len(rows)==6 and len(x["packages"])==6
for k,(repo,rev) in keys.items():
 a=rows[k]; b=rows["https" if k=="http" else k+"_https"]
 assert all(r["git"]=="https://github.com/neko233-com/"+repo and r["commit"]==rev for r in (a,b))
 assert not a.get("subdir") and b.get("subdir")=="https"
print("verified six exact v3 rows, three sources")' "$flink" "$doris" "$http"
before=$(shasum -a256 wang.lock|cut -d' ' -f1)
export GIT_ALLOW_PROTOCOL=none
/usr/bin/time -p "$compiler" check . --ownership
after=$(shasum -a256 wang.lock|cut -d' ' -f1)
[[ "$before" == "$after" ]]; printf 'OFFLINE_GRAPH_LOCK_SHA256 %s\n' "$after"
shasum -a256 "$compiler"
