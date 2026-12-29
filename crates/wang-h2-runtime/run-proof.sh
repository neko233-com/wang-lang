#!/usr/bin/env bash
# Isolated cached proof only; no external network or GitHub Actions.
set -euo pipefail
cd "$(dirname "$0")"
mode="${1:---mac}"
case "$mode" in --mac|--linux|--all) ;; *) echo 'usage: run-proof.sh --mac|--linux|--all' >&2; exit 2 ;; esac
scratch=$(mktemp -d /tmp/wang-h2-proof.XXXXXX)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
export CARGO_TARGET_DIR="$scratch/target"
if [[ "$mode" == '--mac' || "$mode" == '--all' ]]; then
 cargo test --locked --offline -j2 -- --test-threads=1
 cargo build --locked --offline --example peer -j2
 GOTOOLCHAIN=local go build -o "$scratch/go-gate" tests/peer_gate.go
 "$scratch/go-gate" "$scratch/target/debug/examples/peer"
fi
if [[ "$mode" == '--linux' || "$mode" == '--all' ]]; then
 host=$(rustc -vV | sed -n 's/^host: //p')
 export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
 export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clinker-flavor=ld.lld -Clink-self-contained=yes"
 cargo build --locked --offline --release --target x86_64-unknown-linux-musl --example peer --lib -j2
 GOOS=linux GOARCH=amd64 CGO_ENABLED=0 GOTOOLCHAIN=local go build -o "$scratch/go-gate-linux" tests/peer_gate.go
 peer="$scratch/target/x86_64-unknown-linux-musl/release/examples/peer"
 shasum -a 256 "$peer" "$scratch/target/x86_64-unknown-linux-musl/release/libwang_h2_static_proof.a" "$scratch/go-gate-linux" Cargo.lock src/lib.rs examples/peer.rs tests/peer_gate.go
 docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 128m --cpus 1 --pids-limit 64 --mount type=bind,src="$scratch/go-gate-linux",dst=/gate,readonly --mount type=bind,src="$peer",dst=/peer,readonly ubuntu:24.04 timeout -k 3s 40s /gate /peer
fi
