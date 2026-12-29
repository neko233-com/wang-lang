#!/usr/bin/env bash
# Exact opt-in combined archive and independent TLS1.3/H2 peer. No downloads.
set -euo pipefail
umask 077
compiler="$(realpath "${1:?path to Wang compiler required}")"
cd "$(dirname "$0")/../.."
root="$PWD"
scratch=$(mktemp -d /tmp/wang-h2tls-proof.XXXXXX)
trap 'rm -rf "$scratch"' EXIT
cp "$compiler" "$scratch/wang"
export CARGO_TARGET_DIR="$scratch/target"
export CC_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/cc-musl"
export AR_x86_64_unknown_linux_musl="$root/crates/wang-tls-runtime/ar-musl"
host=$(rustc -vV | sed -n 's/^host: //p')
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Clinker-flavor=ld.lld -Clink-self-contained=yes"
cargo build --locked --offline --release --target x86_64-unknown-linux-musl --manifest-path crates/wang-h2-tls-runtime/Cargo.toml -j2
export WANG_H2_TLS_STATIC_ARCHIVE="$scratch/target/x86_64-unknown-linux-musl/release/libwang_h2_tls_static.a"
export WANG_H2_TLS_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
fixture=crates/wang-aot/tests/fixtures/H2TlsNativeProbe.wang
"$scratch/wang" check "$fixture"
"$scratch/wang" build-bin "$fixture" --backend native --no-plugins --target x86_64-unknown-linux-musl -o "$scratch/proof"
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 GOTOOLCHAIN=local go build -o "$scratch/gate" crates/wang-h2-tls-runtime/tests/peer_gate.go
shasum -a 256 "$scratch/wang" "$WANG_H2_TLS_STATIC_ARCHIVE" "$scratch/proof/H2TlsNativeProbe" "$scratch/gate" "$fixture" crates/wang-h2-tls-runtime/tests/peer_gate.go
mkdir -p "$scratch/cert"
cd "$scratch/cert"
cat > server.ext <<'CERT_EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1
CERT_EXT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Ephemeral Wang H2 TLS CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout ca.key -out ca.pem >/dev/null 2>&1
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj '/CN=localhost' -keyout server.key -out server.csr >/dev/null 2>&1
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 1 -sha256 -extfile server.ext -out server.pem >/dev/null 2>&1
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Untrusted Ephemeral CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout untrusted.key -out untrusted.pem >/dev/null 2>&1
openssl verify -CAfile ca.pem -verify_hostname localhost server.pem
openssl x509 -in ca.pem -outform DER -out ca.der
openssl x509 -in untrusted.pem -outform DER -out untrusted.der
openssl x509 -in server.pem -outform DER -out server.der
openssl pkcs8 -topk8 -nocrypt -in server.key -outform DER -out server-key.der
docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 256m --cpus 1 --pids-limit 64 --mount type=bind,src="$scratch/gate",dst=/gate,readonly --mount type=bind,src="$scratch/proof/H2TlsNativeProbe",dst=/peer,readonly --mount type=bind,src="$scratch/cert",dst=/cert,readonly ubuntu:24.04 timeout -k 3s 45s /gate /peer
