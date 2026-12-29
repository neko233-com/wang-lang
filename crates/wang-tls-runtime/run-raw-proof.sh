#!/usr/bin/env bash
# Isolated native no-ALPN proof, already cached dependencies/images only.
set -euo pipefail
umask 077
here="$(cd "$(dirname "$0")" && pwd)"
wang="${WANG_TLS_TEST_WANG:?set exact reviewed native-capable Wang CLI path}"
scratch=$(mktemp -d /tmp/wang-raw-tls-proof.XXXXXX)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
mkdir "$scratch/run"
CC_x86_64_unknown_linux_musl="$here/cc-musl" AR_x86_64_unknown_linux_musl="$here/ar-musl" \
 CARGO_TARGET_DIR="$scratch/target" cargo build --manifest-path "$here/Cargo.toml" --locked --offline --release --target x86_64-unknown-linux-musl -j2
archive="$scratch/target/x86_64-unknown-linux-musl/release/libwang_tls_static_proof.a"
unwind="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
zig cc -target x86_64-linux-musl -O2 -UNDEBUG -static -I "$here/../wang-aot/src" "$here/raw-proof.c" "$archive" "$unwind" -lpthread -ldl -lm -o "$scratch/run/raw-proof"
cd "$scratch"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Ephemeral Raw TLS CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout ca.key -out ca.pem >/dev/null 2>&1
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj '/CN=localhost' -keyout server.key -out server.csr >/dev/null 2>&1
printf 'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n' > server.ext
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 1 -sha256 -extfile server.ext -out server.pem >/dev/null 2>&1
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Untrusted Raw CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout bad.key -out bad.pem >/dev/null 2>&1
openssl x509 -in ca.pem -outform DER -out run/ca.der
openssl x509 -in bad.pem -outform DER -out run/untrusted.der
openssl x509 -in server.pem -outform DER -out run/server.der
openssl pkcs8 -topk8 -nocrypt -in server.key -outform DER -out run/server-key.der
rm ca.key ca.pem bad.key bad.pem server.key server.pem server.csr server.ext
cp run/ca.der ca.der
cp "$here/../wang-aot/tests/fixtures/TlsRawConfigProbe.wang" .
"$wang" check TlsRawConfigProbe.wang --ownership
if env -u WANG_TLS_STATIC_ARCHIVE -u WANG_TLS_UNWIND_ARCHIVE "$wang" build-bin TlsRawConfigProbe.wang --target x86_64-unknown-linux-musl -o missing > missing.log 2>&1; then exit 1; fi
grep -F WANG_TLS_STATIC_ARCHIVE missing.log
if "$wang" run TlsRawConfigProbe.wang > vm.log 2>&1; then exit 1; fi
grep -F 'VM is unavailable' vm.log
printf 'fn main() { Io.Println(Net.TlsRawClientConfig(Bytes.New(1))); }\n' > RawUnavailable.wang
if "$wang" build-bin RawUnavailable.wang --backend vm -o wbc > wbc.log 2>&1; then
 if wbc/RawUnavailable > wbc.log 2>&1; then exit 1; fi
 grep -F 'VM/WBC is unavailable' wbc.log
else
 grep -F Net.TlsRawClientConfig wbc.log
fi
if "$wang" build-bin RawUnavailable.wang --backend native --target aarch64-unknown-linux-musl -o unsupported > unsupported.log 2>&1; then exit 1; fi
grep -F 'native raw TLS currently requires x86_64-unknown-linux-musl' unsupported.log
WANG_TLS_STATIC_ARCHIVE="$archive" WANG_TLS_UNWIND_ARCHIVE="$unwind" "$wang" build-bin TlsRawConfigProbe.wang --backend native --no-plugins --target x86_64-unknown-linux-musl -o run/native
docker --context kiri run --rm --pull never --platform linux/amd64 --network none --memory 128m --cpus 1 \
 -v "$scratch/run:/proof:ro" --workdir /proof --entrypoint /proof/raw-proof blackengine-kiri-linux:local
docker --context kiri run --rm --pull never --platform linux/amd64 --network none --memory 128m --cpus 1 \
 -v "$scratch/run:/proof:ro" --workdir /proof --entrypoint /proof/native/TlsRawConfigProbe blackengine-kiri-linux:local
shasum -a 256 "$wang" "$archive" run/raw-proof run/native/TlsRawConfigProbe
