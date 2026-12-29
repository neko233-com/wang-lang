#!/usr/bin/env bash
# Run only inside disposable guest, with explicit fixture binaries; no host
# permissions or files changed. All synthetic material remains guest-local.
set -euo pipefail
umask 077
main="${1:?native probe}";live="${2:?live probe}";acl="${3:?ACL helper}"
test "$(id -u)" = 0 # synthetic foreign UID check; never chown a host file
root=$(mktemp -d /tmp/wang-private-linux.XXXXXX)
pid=
cleanup(){ if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true;wait "$pid" 2>/dev/null || true;fi;rm -rf -- "$root"; }
trap cleanup EXIT HUP INT TERM
mkdir "$root/main" "$root/live"
cd "$root/main"
printf '\000\377\021\200' > good.bin
for file in readonly unsafe special acl held; do cp good.bin "$file.bin";chmod 600 "$file.bin";done
chmod 400 readonly.bin;chmod 644 unsafe.bin;chmod 4600 special.bin
"$acl" acl.bin
: > empty.bin
head -c 16385 /dev/zero > large.bin
head -c 16384 /dev/zero | tr '\000' 'G' > edge.bin
printf "unsafe" > replacement.bin;chmod 644 replacement.bin
cp good.bin foreign.bin;chmod 600 foreign.bin;chown 65534:65534 foreign.bin
ln -s good.bin link.bin
mkdir child;printf Z > child/inside.bin
"$main"
cd "$root/live"
printf fake > mode.bin;printf fake > grow.bin
"$live" > output.log 2> error.log & pid=$!
for i in {1..100};do if grep -q '^held ready$' output.log;then break;fi;sleep .02;done
grep -q '^held ready$' output.log
chmod 644 mode.bin;head -c 16385 /dev/zero > grow.bin
printf operator > changed.marker
wait "$pid";pid=
test ! -s error.log
grep -F 'private held mode/growth observed after open PASS' output.log
echo "Linux synthetic foreign UID/extended ACL/held mode+growth PASS"
