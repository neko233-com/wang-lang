#!/bin/sh
# Invoked from the exact candidate archive, in a network-isolated container.
set -eu
[ "${CWANG:-}" = 0 ] || { echo 'Default Kiri gate requires explicit CWANG=0' >&2; exit 1; }
export CWANG=0 RUSTUP_AUTO_INSTALL=0
[ "$#" -eq 5 ]
jobs="$1"
scope="$2"
architecture="$3"
asset_sha="$4"
asset_bytes="$5"
case "$architecture" in
    amd64) triple=x86_64-unknown-linux-musl; guest='Linux x86_64'; host=x86_64-linux; runtime=runtime-x64-linux-musl; elf_machine='Advanced Micro Devices X86-64' ;;
    arm64) triple=aarch64-unknown-linux-musl; guest='Linux aarch64'; host=aarch64-linux; runtime=runtime-arm64-linux-musl; elf_machine=AArch64 ;;
    *) echo 'Kiri architecture argument must be amd64 or arm64' >&2; exit 1 ;;
esac
out=/evidence
mkdir -p "$out"
uname -sm >"$out/guest-arch.out"
[ "$(cat "$out/guest-arch.out")" = "$guest" ]
case "$scope" in Smoke|Stable) ;; *) exit 1 ;; esac
case "$jobs" in [1-9]|1[0-6]) ;; *) exit 1 ;; esac
# Never install a missing compiler or cross target in this offline guest.
[ "${RUSTUP_TOOLCHAIN:-}" = "1.100.1-$triple" ]
rustc --version --verbose >"$out/rustc-version.out" 2>"$out/rustc-version.err"
grep -Fx "host: $triple" "$out/rustc-version.out"
grep -E '^rustc 1\.100\.1 ' "$out/rustc-version.out"
cargo --version >"$out/cargo-version.out" 2>"$out/cargo-version.err"
grep -Eq '^cargo [0-9]+\.[0-9]+\.[0-9]+ ' "$out/cargo-version.out"
asset="crates/wang-aot/assets/$runtime.elf"
printf '%s\n' "$asset_sha" | grep -Eq '^[a-f0-9]{64}$'
sha256sum "$asset" >"$out/runtime-asset.sha256"
wc -c < "$asset" >"$out/runtime-asset.bytes"
[ "$(cut -d ' ' -f 1 < "$out/runtime-asset.sha256")" = "$asset_sha" ]
[ "$(tr -d '[:space:]' < "$out/runtime-asset.bytes")" = "$asset_bytes" ]
bin=./target/$triple/debug/wang
export CARGO_BUILD_JOBS="$jobs" CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset WANG_AOT_CC

step() {
    name="$1"
    shift
    printf '==> %s\n' "$name"
    if "$@" >"$out/$name.out" 2>"$out/$name.err"; then
        if [ "$name" != discover ]; then tail -n 5 "$out/$name.out"; fi
    else
        status=$?
        tail -n 35 "$out/$name.out"
        tail -n 70 "$out/$name.err" >&2
        return "$status"
    fi
}

static_elf() {
    file -L "$1" | tee "$2"
    grep -Eq "ELF 64-bit.*(statically|static-pie) linked" "$2"
    readelf -hW "$1" >"$2.machine"
    grep -Eq '^ *Class: *ELF64 *$' "$2.machine"
    grep -Eq "^ *Machine: *$elf_machine *$" "$2.machine"
    readelf -lW "$1" >"$2.headers"
    readelf -dW "$1" >"$2.dynamic"
    if grep -q 'INTERP' "$2.headers" || grep -q '(NEEDED)' "$2.dynamic"; then
        echo 'A static target must not request a dynamic interpreter or shared library' >&2
        return 1
    fi
}

step build cargo build --locked --offline --target "$triple" -p wang-cli --bin wang
static_elf "$bin" "$out/cli-elf.txt"
step stock-provider "$bin" targets --json
grep -Fq "\"host\":\"$host\"" "$out/stock-provider.out"
# Current wang-targets/1 emits flat Linux rows; refuse absent/duplicate or future shape.
row=$(grep -oE '\{[^{}]*\}' "$out/stock-provider.out" | grep -F "\"triple\":\"$triple\"")
[ "$(printf '%s\n' "$row" | wc -l | tr -d '[:space:]')" = 1 ]
printf '%s\n' "$row" | grep -Fq '"cwang":"0"'
printf '%s\n' "$row" | grep -Eq '"toolchain":"in-tree-elf(-experimental)?"'
if [ "$scope" = Stable ] && ! printf '%s\n' "$row" | grep -Fq '"toolchain":"in-tree-elf"'; then
    echo 'Experimental fixed-address stock ELF is not qualified for Stable; use Smoke only' >&2
    exit 1
fi

step format "$bin" format . --check
step smoke-vm "$bin" run examples/Hello.wang
step smoke-build "$bin" build-bin examples/Hello.wang --backend native --target "$triple" --no-plugins -o /tmp/wang-ci-hello
app=/tmp/wang-ci-hello/Hello
static_elf "$app" "$out/program-elf.txt"
step smoke-native "$app"
cmp "$out/smoke-vm.out" "$out/smoke-native.out"
test "$(cat "$out/smoke-native.out")" = 'hello wang, total = 10'
if [ "$scope" = Smoke ]; then exit 0; fi
test "$scope" = Stable

step rust cargo test --locked --offline --no-fail-fast --target "$triple" -p wang-core -p wang-aot -p wang-cli --all-targets
step maintainer-byte-window-build cc -std=c11 -O2 -Wall -static crates/wang-aot/tests/fixtures/read_window_runtime.c -o /tmp/wang-ci-window
static_elf /tmp/wang-ci-window "$out/byte-window-elf.txt"
step byte-window-runtime /tmp/wang-ci-window
step discover "$bin" test . --list --json
step vm-serial "$bin" test . --strict -j 1
step vm-parallel "$bin" test . --strict -j "$jobs"
step native "$bin" test . --strict --native -v -j "$jobs"
