#!/usr/bin/env bash
# Isolated mature HTTP3 feasibility, offline and bounded. No public sockets.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../.."
root="$PWD"
case "${1:---mac}" in --mac|--linux) mode="${1:---mac}";; *) echo 'usage: run-proof.sh --mac|--linux' >&2;exit 2;; esac
scratch=$(mktemp -d /tmp/wang-h3-proof.XXXXXX)
trap 'rm -rf "$scratch"' EXIT
export CARGO_TARGET_DIR="$scratch/target"
manifest=crates/wang-h3-runtime/Cargo.toml
if [[ "$mode" == --linux ]]; then
    host=$(rustc -vV | sed -n 's/^host: //p')
    export CC_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/cc-musl"
    export AR_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/ar-musl"
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clinker-flavor=ld.lld -Clink-self-contained=yes"
    cargo build --offline --locked --release --target x86_64-unknown-linux-musl --manifest-path "$manifest" -j2
    bin="$scratch/target/x86_64-unknown-linux-musl/release/wang_h3_proof"
else
    cargo build --offline --locked --release --manifest-path "$manifest" -j2
    bin="$scratch/target/release/wang_h3_proof"
fi
gate="$root/crates/wang-h3-runtime/tests/peer-gate.sh"
shasum -a 256 "$bin" "$gate" crates/wang-h3-runtime/src/main.rs crates/wang-h3-runtime/Cargo.lock
mkdir -p "$scratch/cert";cd "$scratch/cert"
cat > server.ext <<'CERT_EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1
CERT_EXT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Ephemeral Wang H3 CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout ca.key -out ca.pem >/dev/null 2>&1
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj '/CN=localhost' -keyout server.key -out server.csr >/dev/null 2>&1
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 1 -sha256 -extfile server.ext -out server.pem >/dev/null 2>&1
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Untrusted Ephemeral CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout untrusted.key -out untrusted.pem >/dev/null 2>&1
openssl verify -CAfile ca.pem -verify_hostname localhost server.pem
openssl x509 -in ca.pem -outform DER -out ca.der
openssl x509 -in untrusted.pem -outform DER -out untrusted.der
openssl x509 -in server.pem -outform DER -out server.der
openssl pkcs8 -topk8 -nocrypt -in server.key -outform DER -out server-key.der
if [[ "$mode" == --linux ]]; then
    docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 256m --cpus 1 --pids-limit 64 --mount type=bind,src="$gate",dst=/gate.sh,readonly --mount type=bind,src="$bin",dst=/peer,readonly --mount type=bind,src="$scratch/cert",dst=/cert,readonly ubuntu:24.04 timeout -k 3s 45s bash /gate.sh /peer /cert
else
    bash "$gate" "$bin" "$scratch/cert"
fi
