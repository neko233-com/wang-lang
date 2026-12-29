#!/usr/bin/env bash
# Private exact C provider failure test; no exported failure hook, no entropy in output.
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."; root="$PWD"; src="$root/crates/wang-aot/src"; cc="${CC:-cc}"
scratch=$(mktemp -d /tmp/wang-csprng-c-provider.XXXXXX);trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
if [[ "$(uname -s)" != Darwin && "$(uname -s)" != Linux ]];then echo 'desktop POSIX harness only' >&2;exit 2;fi
"$cc" -O2 -DNDEBUG -I"$src" -c "$root/tests/fixtures/SecureRandomProvider.c" -o "$scratch/types.o"
cat "$src/runtime.c" "$src/log_runtime.c" > "$scratch/runtime-hosted.c"
"$cc" -O2 -DNDEBUG -I"$src" -c "$scratch/runtime-hosted.c" -o "$scratch/runtime.o"
if [[ "$(uname -s)" == Linux ]];then "$cc" "$scratch/types.o" "$scratch/runtime.o" -o "$scratch/probe" -lm -ldl -lpthread;else "$cc" "$scratch/types.o" "$scratch/runtime.o" -o "$scratch/probe";fi
"$scratch/probe"
