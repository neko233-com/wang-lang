#!/usr/bin/env bash
# Isolated offline TLS static-link proof. Never downloads deps/container images.
set -euo pipefail
umask 077
here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d "/tmp/wang-tls-proof.XXXXXX")
cidfile="$scratch/container.cid"
cleanup() {
    if [[ -s "$cidfile" ]]; then docker rm -f "$(cat "$cidfile")" >/dev/null 2>&1 || true; fi
    rm -rf "$scratch"
}
trap cleanup EXIT
for cmd in cargo rustc zig python3 openssl docker file; do command -v "$cmd" >/dev/null; done
docker image inspect blackengine-kiri-linux:local --format '{{.Architecture}} {{.Os}}' | grep -Fx 'amd64 linux'
mkdir -p "$scratch/src" "$scratch/run"
cp "$here"/{Cargo.toml,Cargo.lock,proof.c,cc-musl,ar-musl} "$scratch/"
cp "$here/src/lib.rs" "$scratch/src/"
cp "$here/../wang-aot/src/tls_runtime.inc" "$scratch/"
cd "$scratch"
chmod +x cc-musl ar-musl
python3 - <<'PY'
import os,subprocess,time,signal,pathlib
root=pathlib.Path.cwd()
env=dict(os.environ,CARGO_NET_OFFLINE='true',CARGO_TARGET_DIR=str(root/'target'),
         CC_x86_64_unknown_linux_musl=str(root/'cc-musl'),
         AR_x86_64_unknown_linux_musl=str(root/'ar-musl'))
cap=512*1024*1024
with open(root/'build.log','w') as log:
    p=subprocess.Popen(['cargo','build','--locked','--offline','--release','--target','x86_64-unknown-linux-musl','-j','2'],
                       env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    started=time.monotonic()
    try:
        while p.poll() is None:
            time.sleep(2)
            if (root/'target').exists():
                size=0
                for path in (root/'target').rglob('*'):
                    try:
                        if path.is_file(): size+=path.stat().st_size
                    except FileNotFoundError:
                        pass
                if size>cap: raise TimeoutError('target exceeds 512 MiB')
            if time.monotonic()-started>180: raise TimeoutError('build exceeds 180s')
    except (TimeoutError, KeyboardInterrupt):
        os.killpg(p.pid,signal.SIGTERM)
        try: p.wait(timeout=15)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid,signal.SIGKILL); p.wait()
        raise
print((root/'build.log').read_text())
raise SystemExit(p.returncode)
PY
unwind="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
test -f "$unwind"
zig cc -target x86_64-linux-musl -O2 -UNDEBUG -ffunction-sections -fdata-sections -static -Wl,--gc-sections -Wl,--strip-all \
    proof.c target/x86_64-unknown-linux-musl/release/libwang_tls_static_proof.a "$unwind" \
    -lpthread -ldl -lm -o run/tls-proof
file run/tls-proof
shasum -a 256 proof.c run/tls-proof
du -sh target
ls -lh run/tls-proof
# Fresh random throwaway keys, deterministic fixture identities and outcomes.
cat > server.ext <<'CERT_EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1
CERT_EXT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Ephemeral Wang TLS Proof CA' \
    -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout ca.key -out ca.pem >/dev/null 2>&1
openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj '/CN=localhost' -keyout server.key -out server.csr >/dev/null 2>&1
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -set_serial 1 -days 1 -sha256 -extfile server.ext -out server.pem >/dev/null 2>&1
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -sha256 -subj '/CN=Untrusted Ephemeral CA' \
    -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout untrusted.key -out untrusted.pem >/dev/null 2>&1
openssl verify -CAfile ca.pem -verify_hostname localhost server.pem
if openssl verify -CAfile untrusted.pem -verify_hostname localhost server.pem >/dev/null 2>&1; then exit 1; fi
if openssl verify -CAfile ca.pem -verify_hostname wrong.invalid server.pem >/dev/null 2>&1; then exit 1; fi
openssl x509 -in ca.pem -outform DER -out run/ca.der
openssl x509 -in untrusted.pem -outform DER -out run/untrusted.der
openssl x509 -in server.pem -outform DER -out run/server.der
openssl pkcs8 -topk8 -nocrypt -in server.key -outform DER -out run/server-key.der
rm -f ca.key server.key untrusted.key server.csr ca.pem untrusted.pem server.pem server.ext
python3 - "$scratch/run" "$cidfile" <<'PY'
import subprocess,sys
subprocess.run(["docker","run","--pull=never","--rm","--cidfile",sys.argv[2],"--platform","linux/amd64",
                "--network","none","--memory=128m","--cpus=1","-v",sys.argv[1]+":/proof:ro",
                "--entrypoint","/proof/tls-proof","blackengine-kiri-linux:local"],check=True,timeout=40)
PY
