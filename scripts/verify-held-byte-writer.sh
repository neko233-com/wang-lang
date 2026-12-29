#!/usr/bin/env bash
# Exact source + frozen compiler, no full regression or downloads. Linux
# runtime evidence uses bounded own guest tmpfs, ordinary UID/cap-drop.
set -euo pipefail
umask 077
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${WANG_GATE_COMPILER:?set exact reviewed compiler absolute path}"
scratch=$(mktemp -d /tmp/wang-held-writer-gate.XXXXXX)
trap 'rm -rf -- "$scratch"' EXIT HUP INT TERM
mkdir "$scratch/project" "$scratch/run" "$scratch/rust"
chmod 755 "$scratch/run"
cp "$root/tests/fixtures/HeldByteWriterProbe.wang" "$scratch/project/Main.wang"
cat > "$scratch/project/wang.toml" <<'MANIFEST'
[package]
name="held-writer-probe"
version="0.1.0"
entry="Main.wang"
MANIFEST
"$WANG_GATE_COMPILER" check "$scratch/project"
"$WANG_GATE_COMPILER" build-bin "$scratch/project" --backend native --no-plugins --target x86_64-unknown-linux-musl -o "$scratch/run/linux"
chmod 755 "$scratch/run/linux" "$scratch/run/linux/held-writer-probe"
cp "$root/crates/wang-core/src/builtins/held_byte_writer.rs" "$scratch/rust/held_byte_writer.rs"
cp "$root/tests/fixtures/HeldByteWriterRustProbe.rs" "$scratch/rust/main.rs"
version=$(python3 -B - "$root/Cargo.lock" <<'PY'
import sys,tomllib
with open(sys.argv[1],"rb") as f:lock=tomllib.load(f)
rows=[p["version"] for p in lock["package"] if p["name"]=="libc"]
assert len(rows)==1
print(rows[0])
PY
)
cat > "$scratch/rust/Cargo.toml" <<MANIFEST
[package]
name="anonymous-writer-probe"
version="0.1.0"
edition="2021"
[dependencies]
libc="=$version"
[[bin]]
name="anonymous-writer-probe"
path="main.rs"
MANIFEST
host=$(rustc -vV | awk '/^host:/{print $2}')
lld="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
(
 cd "$scratch/rust"
 CARGO_TARGET_DIR="$scratch/rust-target" CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$lld" RUSTFLAGS='-C linker-flavor=ld.lld -C debuginfo=0' cargo build --offline --target x86_64-unknown-linux-musl -j1
)
cp "$scratch/rust-target/x86_64-unknown-linux-musl/debug/anonymous-writer-probe" "$scratch/run/rust-probe"
chmod 755 "$scratch/run/rust-probe"
shasum -a256 "$WANG_GATE_COMPILER" "$scratch/run/linux/held-writer-probe" "$scratch/run/rust-probe"
[[ -z "$(docker --context kiri ps -q)" ]]; sleep 2; [[ -z "$(docker --context kiri ps -q)" ]]
docker --context kiri run --rm --pull=never --platform linux/amd64 --network none --memory 128m --cpus 1 --pids-limit 64 --user 65534:65534 --cap-drop ALL --security-opt no-new-privileges --tmpfs /fixture:rw,size=8m,mode=0700,uid=65534,gid=65534 --mount type=bind,src="$scratch/run",dst=/bench,readonly --workdir /fixture ubuntu:24.04 timeout -k 2s 8s sh -c 'set -e;umask 077;id;grep CapEff /proc/self/status;mkdir private moving child public;chmod 755 public;/bench/linux/held-writer-probe linux; /bench/rust-probe'
