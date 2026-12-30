#!/usr/bin/env bash
# Run only with idle Kiri or verified resource headroom; no competing user CI/gates.
set -euo pipefail
umask 077
compiler="$1"; source_dir=$(cd "$(dirname "$0")" && pwd)
# Historical receipt: refuse before any acquisition, cache or service activity.
if [[ "$compiler" != /* ]]; then compiler=$(command -v "$compiler"); fi
[[ -f "$compiler" ]] || { echo "exact historical Wang compiler required" >&2; exit 2; }
actual_compiler=$(shasum -a256 "$compiler" | cut -d' ' -f1)
[[ "$actual_compiler" == "b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed" ]] || { echo "historical graph receipt only; migrate external pins before current canonical execution" >&2; exit 2; }
scratch=$(mktemp -d /tmp/wang-match-reconcile.XXXXXX); redis_pid=""; pg_cid=""
cleanup(){ if [[ -n "$pg_cid" ]] && [[ $(docker --context kiri inspect --format '{{index .Config.Labels "wang.fixture"}}' "$pg_cid" 2>/dev/null || true) == match-reconcile ]]; then docker --context kiri stop --time 3 "$pg_cid" >/dev/null 2>&1 || true; fi; if [[ -n "$redis_pid" ]] && jobs -pr | grep -qx "$redis_pid"; then kill -TERM "$redis_pid"; wait "$redis_pid" || true; fi; rm -rf "$scratch"; }
trap cleanup EXIT HUP INT TERM
mkdir "$scratch/app"; cp -R "$source_dir/app/." "$scratch/app/"; cd "$scratch/app"; export WANG_HOME="$scratch/home"
"$compiler" get . --install redis --commit 577a8a657def6bc3d5d4efb11ad8da601aca0b9b --install pg --commit 01ce1b73e797532e48ce15353433acaa2a960e63 --reachable
cat wang.lock; shasum -a256 wang.lock
export GIT_ALLOW_PROTOCOL=none
"$compiler" check . --ownership; "$compiler" build-bin . --no-plugins -o "$scratch/native"
secret=$(openssl rand -hex 24); redis_secret=$(openssl rand -hex 24)
redis_port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')
printf 'user default off\nuser fixture on >%s ~fixture:* +ping +info +xadd +xgroup|create +xreadgroup +xack +xautoclaim +xpending\n' "$redis_secret" > "$scratch/users.acl"
cat > "$scratch/redis.conf" <<CONF
bind 127.0.0.1
port $redis_port
protected-mode yes
save ""
appendonly no
maxmemory 16mb
maxmemory-policy noeviction
dir $scratch
aclfile $scratch/users.acl
logfile $scratch/redis.log
CONF
redis-server "$scratch/redis.conf" & redis_pid=$!
ready=false; for _ in $(seq 1 80); do kill -0 "$redis_pid" 2>/dev/null || exit 1; info=$(REDISCLI_AUTH="$redis_secret" redis-cli --no-auth-warning --user fixture -h 127.0.0.1 -p "$redis_port" INFO server 2>/dev/null || true); if printf '%s\n' "$info" | tr -d '\r' | grep -qx "process_id:$redis_pid"; then ready=true; break; fi; sleep .05; done
[[ "$ready" == true ]]
pg_cid=$(docker --context kiri run --rm --pull never -d --platform linux/arm64 --memory 256m --cpus 1 --pids-limit 128 --label wang.fixture=match-reconcile --publish 127.0.0.1::5432 -e "POSTGRES_PASSWORD=$secret" -e POSTGRES_DB=wang -e POSTGRES_HOST_AUTH_METHOD=scram-sha-256 postgres:16-alpine -c shared_buffers=16MB -c max_connections=12)
[[ $(docker --context kiri inspect --format '{{index .Config.Labels "wang.fixture"}}' "$pg_cid") == match-reconcile ]]
ready=false; for _ in $(seq 1 120); do if docker --context kiri exec -e PGPASSWORD="$secret" "$pg_cid" psql -U postgres -d wang -h127.0.0.1 -Atc 'select 1' 2>/dev/null | grep -qx 1; then ready=true; break; fi; sleep .25; done
[[ "$ready" == true ]]; endpoint=$(docker --context kiri port "$pg_cid" 5432/tcp); [[ "$endpoint" =~ ^127\.0\.0\.1:([0-9]+)$ ]]
redis-server --version | sed 's/ sha=.*//'; docker --context kiri exec "$pg_cid" postgres --version
for mode in vm native; do
  args=("127.0.0.1:$redis_port" "$redis_secret" "$endpoint" "$secret" "fixture:$mode" "$(openssl rand -hex 24)" "$(openssl rand -hex 24)")
  if [[ "$mode" == vm ]]; then "$compiler" run . -- "${args[@]}"; else "$scratch/native/streams-pg-match-receipt" "${args[@]}"; fi
done
# Independent PG server observation across both synthetic lanes.
actual=$(docker --context kiri exec -e PGPASSWORD="$secret" "$pg_cid" psql -U postgres -d wang -h127.0.0.1 -Atc 'SELECT COUNT(*),SUM(award) FROM fixture_match_effects; SELECT COUNT(*) FROM fixture_match_receipts;')
[[ "$actual" == $'2|14\n2' ]]; printf '%s\n' "$actual"
shasum -a 256 "$compiler"; shasum -a 256 wang.lock
echo 'Actual two lanes: each deliveries=2 receipt=1 effect=7 pending=0, no exactly-once claim'
