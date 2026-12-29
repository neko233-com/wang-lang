#!/usr/bin/env bash
set -euo pipefail
compiler="$(realpath "${1:?absolute compiler path required}")"
cd "$(dirname "$0")/../.."
root="$PWD"
scratch=$(mktemp -d /tmp/wang-h2-native-proof.XXXXXX)
trap 'rm -rf "$scratch"' EXIT
cp "$compiler" "$scratch/wang"
host=$(rustc -vV | sed -n 's/^host: //p')
export CARGO_TARGET_DIR="$scratch/target"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clinker-flavor=ld.lld -Clink-self-contained=yes"
cargo build --manifest-path crates/wang-h2-runtime/Cargo.toml --locked --offline --release --target x86_64-unknown-linux-musl --lib -j2
export WANG_H2_STATIC_ARCHIVE="$scratch/target/x86_64-unknown-linux-musl/release/libwang_h2_static_proof.a"
export WANG_H2_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
fixture=crates/wang-aot/tests/fixtures/H2NativeProbe.wang
"$scratch/wang" check "$fixture"
"$scratch/wang" build-bin "$fixture" --backend native --no-plugins --target x86_64-unknown-linux-musl -o "$scratch/run"
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 GOTOOLCHAIN=local go build -o "$scratch/go-gate" crates/wang-h2-runtime/tests/peer_gate.go
shasum -a 256 "$scratch/wang" "$WANG_H2_STATIC_ARCHIVE" "$scratch/go-gate" "$scratch/run/H2NativeProbe" "$fixture"
docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 256m --cpus 1 --pids-limit 64 --mount type=bind,src="$scratch/go-gate",dst=/gate,readonly --mount type=bind,src="$scratch/run/H2NativeProbe",dst=/peer,readonly ubuntu:24.04 timeout -k 3s 45s /gate /peer
