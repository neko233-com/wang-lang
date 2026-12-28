# Static TLS runtime bridge feasibility proof

This isolated source-only experiment is **not** a Wang builtin, native gateway,
workspace member, default build input, or production TLS library. It exercises
a Rustls TLS 1.3 state machine through a minimal C ABI from a separately linked
static Linux x64 executable. No external endpoint, downloaded dependency,
dynamic library, homemade cryptography, or certificate-verification bypass is
used. The crate has its own nested workspace and exact Cargo.lock.

## Reproduce locally

Run `./run-proof.sh` from this directory on the Mac/Linux development host with
the already-installed `x86_64-unknown-linux-musl` Rust target, Zig, OpenSSL,
Python 3 and cached `blackengine-kiri-linux:local` amd64 image. It uses Cargo
`--locked --offline` (the 25 registry packages match the root Wang lock),
two build jobs, an owned temporary target (512 MiB checked cap and 180s build
timeout), and disposable private CA/server credentials. Crypto keys are freshly
random; SAN fixture identities and expected results are fixed. No key, CA,
binary, build cache or container is retained by the script.

The C compiler wrapper translates cc-rs' Rust target spelling
`--target=x86_64-unknown-linux-musl` to Zig `-target x86_64-linux-musl`.
The static Rust archive needs the *matching target's* installed
`self-contained/libunwind.a` (otherwise missing `_Unwind_*` symbols); the
script links with Zig CC, `-static -Wl,--gc-sections -Wl,--strip-all`, and
`-lpthread -ldl -lm`. The exact emitted standalone ELF is executed on cached
Kiri amd64, with network disabled, memory 128 MiB and one CPU. The repo's
default Wang build is not modified; native AOT archive selection, Mac/Win
link support, supply-chain review and release packaging are separate gates.

## Proof ABI and limits

Only the fixture's trusted C caller passes pointer+length pairs. Pointers
must designate valid, non-overlapping, readable/writable memory for the
synchronous call; no borrow is retained. The future Wang boundary must expose
checked concrete byte windows, not raw public pointers. Context/session
handles are positive monotonically assigned registry IDs, validated on use
and closed explicitly; the test registry is mutex-serialized and capped at
8 configs/16 sessions. Windows are at most 16 KiB and config DER inputs at
most 16 KiB. Progress is positive, -1 means no progress/would block, -2 means
error; an authenticated close-notify permits plaintext read 0. This is a
proof ABI, not a complete production API.

Client trust is private-root-only, DNS name or IP SAN is verified by Rustls,
server key is PKCS#8, TLS 1.3 and ALPN http/1.1 are explicit, no early data.
Input ciphertext, drain ciphertext, plaintext read/write and close-notify
are separate operations. Rustls outgoing buffer limit is 64 KiB — below is
the observed backpressure assertion, not a bound on every internal handshake
or connection allocation. A prototype call with invalid input returns -2;
TLS protocol/transport failure is sticky. The bridge does not open sockets,
make blocking network calls, manage deadlines, schedule tasks, or claim
complete TLS half-close/error alert/credential lifecycle semantics.

## Actual local receipt

Dec 29, 2026: Rust 1.100.1, Zig 0.17.1, OpenSSL 4.1.1; Rustls 0.23.46,
ring 0.17.14, rustls-webpki 0.103.15 and rustls-pki-types 1.15.1,
locked/offline. Source proof target ~96 MiB; final stripped standalone ELF
~1.6 MiB, statically linked x86-64. Kiri exit 0:
- verified localhost+TLS 1.3, ALPN http/1.1; 32 KiB each direction with
  97-byte ciphertext fragments and authenticated close-notify;
- unknown private CA and wrong hostname rejected;
- verified IP SAN and premature transport EOF rejected;
- no-output-drain backpressure reached after 65,390 plaintext bytes; all
  65,390 bytes subsequently drained without loss;
- stale/invalid handles rejected, exact live config/session registry count 0.

The initial offline Zig compile needed the target-spelling wrapper; the
initial plain link needed the matching Rust sysroot unwind archive.
These are resolved build prerequisites, not hidden fallbacks. See
[THIRD_PARTY.md](THIRD_PARTY.md) for dependency/license metadata and future
distribution obligations. There is no performance, production RSS,
Windows runtime, actual Wang AOT TLS, multi-threaded scalability, multi-origin,
mTLS, HTTP/2/3, revocation, key rotation/zeroization, or general scheduler
claim. Next: design checked Wang-native session/context integration and prove
real TLS ingress/egress via nonblocking socket readiness, then protocol
negotiation using established HTTP/2 and QUIC stacks.
