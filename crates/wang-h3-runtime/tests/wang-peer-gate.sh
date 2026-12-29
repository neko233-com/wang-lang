#!/usr/bin/env bash
# Actual Wang native process vs separate mature Rust proof process.
set -euo pipefail
rust="${1:?Rust peer}"
wang="${2:?Wang native peer}"
cert="${3:?disposable DER directory}"
scratch=$(mktemp -d /tmp/wang-h3-native-peer.XXXXXX)
pid=""
cleanup(){ if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi; rm -rf "$scratch"; }
trap cleanup EXIT
start(){
    : > "$scratch/server.log"
    "$@" > "$scratch/server.log" 2>&1 & pid=$!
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
start "$rust" server "$cert/server.der" "$cert/server-key.der"
if ! "$wang" client "$addr" "$cert/ca.der" localhost; then cat "$scratch/server.log";exit 1;fi
finish
grep -q 'four requests' "$scratch/server.log"
start "$wang" server "$cert/server.der" "$cert/server-key.der"
if ! "$rust" client "$addr" "$cert/ca.der" localhost; then cat "$scratch/server.log";exit 1;fi
finish
grep -q 'Wang native H3 server' "$scratch/server.log"
for case in ca name alpn missing; do
    mode=h3; ca="$cert/ca.der"; name=localhost
    case "$case" in ca)ca="$cert/untrusted.der";; name)name=wrong.invalid;; alpn)mode=wrong;; missing)mode=missing;; esac
    start "$rust" reject-server "$cert/server.der" "$cert/server-key.der" "$mode"
    "$wang" reject-client "$addr" "$ca" "$name"
    finish
    grep -q 'zero app bidi streams' "$scratch/server.log"
    echo "Wang native H3 negative $case PASS"
done
echo 'Wang native separate-process H3 actual both roles PASS (same mature implementation, not independent stack)'
