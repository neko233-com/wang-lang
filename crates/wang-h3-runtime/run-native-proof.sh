#!/usr/bin/env bash
# Actual native Wang vs separate mature Rust H3 peer. No keys mounted.
set -euo pipefail
compiler="$(realpath "${1:?exact Wang binary required}")"
cd "$(dirname "$0")/../.."
root="$PWD";scratch=$(mktemp -d /tmp/wang-h3-native.XXXXXX)
trap 'rm -rf "$scratch"' EXIT
cp "$compiler" "$scratch/wang"
host=$(rustc -vV | sed -n 's/^host: //p')
export CARGO_TARGET_DIR="$scratch/target"
export CC_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/cc-musl"
export AR_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/ar-musl"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clinker-flavor=ld.lld -Clink-self-contained=yes"
cargo build --offline --locked --release --target x86_64-unknown-linux-musl --manifest-path crates/wang-h3-runtime/Cargo.toml --lib --bin wang_h3_proof --example ephemeral_cert -j2
export WANG_H3_STATIC_ARCHIVE="$scratch/target/x86_64-unknown-linux-musl/release/libwang_h3_proof.a"
export WANG_H3_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
fixture=crates/wang-aot/tests/fixtures/H3NativeProbe.wang
"$scratch/wang" check "$fixture"
"$scratch/wang" build-bin "$fixture" --backend native --no-plugins --target x86_64-unknown-linux-musl -o "$scratch/native"
rust_peer="$scratch/target/x86_64-unknown-linux-musl/release/wang_h3_proof"
certgen="$scratch/target/x86_64-unknown-linux-musl/release/examples/ephemeral_cert"
gate="$root/crates/wang-h3-runtime/tests/wang-peer-gate.sh"
shasum -a 256 "$scratch/wang" "$WANG_H3_STATIC_ARCHIVE" "$scratch/native/H3NativeProbe" "$rust_peer" "$certgen" "$fixture" "$gate"
# Every key is generated and destroyed inside the isolated disposable Kiri
# container. Only executable and harness mounts are used.
docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 256m --cpus 1 --pids-limit 64 --mount type=bind,src="$gate",dst=/gate.sh,readonly --mount type=bind,src="$rust_peer",dst=/rust,readonly --mount type=bind,src="$scratch/native/H3NativeProbe",dst=/wang,readonly --mount type=bind,src="$certgen",dst=/fixture-certgen,readonly ubuntu:24.04 timeout -k 3s 50s sh -c 'umask 077; mkdir /tmp/h3-test-certs; /fixture-certgen /tmp/h3-test-certs; bash /gate.sh /rust /wang /tmp/h3-test-certs'
