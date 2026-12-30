#!/usr/bin/env bash
# Exact public dependency acquisition, then Git-disabled API symbol generation.
# Expected sibling checkouts are existing reviewed library repositories.
set -euo pipefail
umask 077
cd "$(dirname "$0")"; example="$PWD"; tool="$(cd ../../.. && pwd)"; workspace="${WANG_LIBRARY_WORKSPACE:-$(dirname "$tool")}"; compiler="${WANG_GATE_COMPILER:-wang}"; if [[ "$compiler" != /* ]]; then compiler=$(command -v "$compiler"); fi
# Historical receipt: refuse before any acquisition, cache or service activity.
if [[ "$compiler" != /* ]]; then compiler=$(command -v "$compiler"); fi
[[ -f "$compiler" ]] || { echo "exact historical Wang compiler required" >&2; exit 2; }
actual_compiler=$(shasum -a256 "$compiler" | cut -d' ' -f1)
[[ "$actual_compiler" == "2dcb5f22773f6d4a134db167619eaa9b3b5f58f4fabc22b122f50b03136f3882" ]] || { echo "historical graph receipt only; migrate external pins before current canonical execution" >&2; exit 2; }
mode="${1:---check}"; [[ "$mode" == --check || "$mode" == --write ]] || exit 2
scratch=$(mktemp -d /tmp/wang-db-api-graphs.XXXXXX);trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
cp -R "$example/direct" "$example/orm" "$scratch/"
export WANG_HOME="$scratch/home"
cd "$scratch/direct"
"$compiler" get . --install pg --commit 6d079526be2438a5bb7c72bd40f890bd50db1381 --install pool --commit 6d079526be2438a5bb7c72bd40f890bd50db1381 --install mysql --commit 794936c61e7c1a569bf3a226e9af54ad4202200d --install mysql_tls --commit 794936c61e7c1a569bf3a226e9af54ad4202200d --reachable
cd "$scratch/orm"
"$compiler" get . --install orm --commit 9770acd031d99f6cb61f92ee32f04ca1fe56c9eb --install adapter --commit 9770acd031d99f6cb61f92ee32f04ca1fe56c9eb --install pg --commit 1e58cdfd97db51c6b47eac2785d0862d9c297c1d --reachable
d=$(shasum -a256 "$scratch/direct/wang.lock"|cut -d' ' -f1);o=$(shasum -a256 "$scratch/orm/wang.lock"|cut -d' ' -f1)
[[ "$d" == eea3ec06c24f89ee6eec5cb86b8ab0ecbf417a9a66943c9dcc37334634729a57 && "$o" == 3a8524d597d73c0b956dbab8d410c90318729d3df410ac7c74d0c5b9ac493296 ]]
export GIT_ALLOW_PROTOCOL=none
for spec in 'wang-pg root' 'wang-pg pool direct pool' 'wang-mysql root' 'wang-mysql tls direct mysql_tls' 'wang-orm root' 'wang-orm postgresql orm adapter'; do
 read -r repo component owner alias <<< "$spec"
 args=(--wang-root "$tool" --wang "$compiler" --component "$component")
 if [[ -n "$owner" ]];then args+=(--lock-owner "$scratch/$owner" --cache-root "$WANG_HOME" --locked-alias "$alias");fi
 if [[ "$mode" == --check ]];then python3 -B "$workspace/$repo/tools/GenerateApi.py" "${args[@]}" --check;else python3 -B "$workspace/$repo/tools/GenerateApi.py" "${args[@]}";fi
done
[[ "$d" == "$(shasum -a256 "$scratch/direct/wang.lock"|cut -d' ' -f1)" && "$o" == "$(shasum -a256 "$scratch/orm/wang.lock"|cut -d' ' -f1)" ]]
echo "Exact database API graphs unchanged"
