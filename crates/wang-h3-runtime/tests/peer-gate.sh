#!/usr/bin/env bash
set -euo pipefail
bin="${1:?compiled proof binary}"
cert="${2:?disposable certificate directory}"
scratch=$(mktemp -d /tmp/wang-h3-peer.XXXXXX)
pid=""
cleanup(){ if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi; rm -rf "$scratch"; }
trap cleanup EXIT
start(){
    : > "$scratch/server.log"
    "$bin" "$@" > "$scratch/server.log" 2>&1 & pid=$!
    addr=""
    for i in $(seq 1 150); do
        addr=$(sed -n 's/^ready //p' "$scratch/server.log" | head -1)
        if [[ -n "$addr" ]]; then break; fi
        if ! kill -0 "$pid" 2>/dev/null; then cat "$scratch/server.log"; return 1; fi
        sleep 0.02
    done
    [[ "$addr" == 127.0.0.1:* ]]
}
finish(){
    if ! wait "$pid"; then cat "$scratch/server.log"; return 1; fi
    pid=""
    cat "$scratch/server.log"
}
start server "$cert/server.der" "$cert/server-key.der"
if ! "$bin" client "$addr" "$cert/ca.der" localhost; then cat "$scratch/server.log"; exit 1; fi
finish
grep -q 'four requests' "$scratch/server.log"
for case in ca name alpn missing; do
    mode=h3; ca="$cert/ca.der"; name=localhost
    case "$case" in ca) ca="$cert/untrusted.der";; name) name=wrong.invalid;; alpn) mode=wrong;; missing) mode=missing;; esac
    start reject-server "$cert/server.der" "$cert/server-key.der" "$mode"
    "$bin" reject-client "$addr" "$ca" "$name"
    finish
    grep -q 'zero app bidi streams' "$scratch/server.log"
    echo "H3 negative $case PASS"
done
echo 'H3 separate process real loopback feasibility PASS (same mature implementation, not independent interop)'
