# Native static TLS transport (opt-in, bounded development lane)

Wang now has a checked nonblocking TLS **record transport** for the explicit
`x86_64-unknown-linux-musl` native AOT target. It does not create sockets or
automatically provide HTTP/HTTPS. Connect it to the existing `Net.TcpPoll`,
`Net.TryTcpRecvInto`, `Net.TryTcpSendWindow` readiness loop. Keep independent
caller-owned bounded ciphertext send/receive windows; never discard an
unconsumed tail. Do not use this lane as a production gateway yet.

## Opt-in build

Use the locked/offline `crates/wang-tls-runtime` nested Rust workspace from
the same Wang revision. Build the trusted archive and its exact musl unwind
archive on a host with Zig and the Rust x64 musl target installed:

```sh
TLS_DIR="$PWD/crates/wang-tls-runtime"
# Select an owned scratch directory that can be removed after linking.
TLS_TARGET="$(mktemp -d)/target"
CC_x86_64_unknown_linux_musl="$TLS_DIR/cc-musl" \
AR_x86_64_unknown_linux_musl="$TLS_DIR/ar-musl" \
CARGO_TARGET_DIR="$TLS_TARGET" \
cargo build --manifest-path "$TLS_DIR/Cargo.toml" --locked --offline \
  --release --target x86_64-unknown-linux-musl -j2
export WANG_TLS_STATIC_ARCHIVE="$TLS_TARGET/x86_64-unknown-linux-musl/release/libwang_tls_static_proof.a"
export WANG_TLS_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
wang build Main.wang --target x86_64-unknown-linux-musl -o build
```

Neither archive is downloaded or resolved from project files. The compiler
checks an actual undefined `wang_tls_op` object symbol before resolving the
explicit local input paths; ordinary builds omit both archives and the shim.
The inputs must be regular static archive files from the same trusted
source/target; link errors fail the build, never fall back to plaintext or a
shared library. These are trusted compiler inputs, not sandboxed project
assets. VM and WBC calls explicitly reject this capability; all other AOT
targets reject at lowering. Default Wang dependencies remain unchanged.

## Checked API

Handles are positive `int64`; use explicit close calls. Config and session
registries are bounded to 8 and 16 entries respectively in this development
lane. Invalid, stale, and exhausted handles return `-2`. Session IDs are not
reused. Sessions retain their config through Rustls ownership.

| API | Inputs | Return |
| --- | --- | --- |
| `Net.TlsClientConfig` | `ca: bytes` (one DER root) | config handle `int64` |
| `Net.TlsServerConfig` | `cert: bytes`, `key: bytes` (DER cert and PKCS#8 key) | config handle `int64` |
| `Net.TlsOpenClient` | `config: int64`, `hostname: string` (DNS or IP SAN) | session handle `int64` |
| `Net.TlsOpenServer` | `config: int64` | session handle `int64` |
| `Net.TlsStatus` | `session: int64` | flags `int32` |
| `Net.TlsFeed` | `session`, `ciphertext: bytes`, `offset: int64`, `length: int64` | consumed ciphertext `int32` |
| `Net.TlsDrain` | `session`, `ciphertext: bytes`, offset, length | produced ciphertext `int32` |
| `Net.TlsWrite` | `session`, `plaintext: bytes`, offset, length | consumed plaintext `int32` |
| `Net.TlsRead` | `session`, `plaintext: bytes`, offset, length | produced plaintext `int32` |
| `Net.TlsCloseNotify` | `session` | `1` or `-2` |
| `Net.TlsTransportEof` | `session` | `1` or `-2` |
| `Net.TlsCloseSession` | `session` | `1` or `-2` |
| `Net.TlsCloseConfig` | `config` | `1` or `-2` |

`Feed`, `Drain`, `Write`, `Read`: positive progress; `-1` means would block;
`-2` means error. `Read` returns zero only after authenticated peer EOF.
Each window must be a concrete owned byte buffer (non-view), length 1–16384,
with bounds checked before native pointer access. Output buffers cannot be
read-only borrowed parameters. Only the requested window may change.

Status flags: 1 handshake, 2 established, 4 wants ciphertext read, 8 wants
ciphertext write, 16 terminal failure, 32 authenticated peer close. A local
close-notify is idempotent, forbids subsequent writes and preserves the
reverse half. Feed after clean transport EOF rejects. TCP EOF without a
verified TLS close-notify is immediate sticky truncation failure. Drain any
remaining ciphertext before socket close. Close handles on all exits.

TLS 1.3 only, verified DNS/IP SAN and supplied private CA, ALPN `http/1.1`,
no early data or trust bypass. No system roots, public CA bundle, cert chain
rotation, mTLS, complete error alert delivery, key zeroization guarantees,
scalable session registry, deadline/scheduler, HTTP/2 or QUIC claim yet.

## Reproducer and evidence

Run `WANG_TLS_TEST_WANG=/absolute/path/to/wang ./crates/wang-tls-runtime/run-proof.sh`.
It generates disposable credentials, performs the assertion-enabled static
C proof and then a fresh CLI-built Wang fixture through real Linux x64 Kiri
(128 MiB, one CPU, no network). It checks missing/invalid archives,
unsupported target, explicit VM/WBC error, and ordinary static builds without
valid TLS settings. All owned scratch is removed.

Dec 29, 2026 09:36 China, actual Wang fixture strict check and Kiri execution
passed (`TlsStaticProbe.wang`, ELF SHA-256
`5a380f6da613a97fcc8288fab03e743ace13d552d2a6b25c1b5be8683e49eeaa`).
The fixture uses in-memory TLS peer transport (not TCP), verified localhost,
partial ciphertext transfer, exact payload and surrounding guard bytes,
negative write window, close-notify write rejection, authenticated EOF and
stale handles. The companion C proof passed seven groups including wrong CA,
wrong name, IP SAN, truncation, 32 KiB each direction, and exact 65,470-byte
backpressure drain. It used explicit enabled C assertions; earlier output with
`NDEBUG` is not valid evidence. Remaining: actual native nonblocking TCP
loopback/ingress and egress, VM/WBC implementation and platform qualification.

## Exact H2 ALPN opt-in

Existing HTTP/1.1 TLS constructors retain the same standalone archive and protocol. The explicit combined [TLS/H2 archive](native-h2-tls.md) adds exact h2 ALPN constructors and HTTPS mode, no automatic fallback or default link dependency.

## Exact raw TLS (no ALPN) client opt-in

`Net.TlsRawClientConfig(ca: bytes) -> int64` explicitly offers no ALPN
protocol and accepts an established TLS1.3 session only when no ALPN was
negotiated; this is for application protocols such as a mandatory database
SSLRequest upgrade, not HTTP. It retains the same supplied DER CA and exact
DNS/IP SAN verification as the existing TLS client. No trust bypass, plaintext
fallback, TLS1.2, system roots, early data or automatic retry. Use the same
checked window/handle APIs and a separate protocol-level transport deadline.
A user-selected DB protocol must perform its own negotiation before wrapping
the socket; the raw config does not send or receive credentials itself.

The native object imports a separate `wang_tls_raw_config` symbol. The C
shim references its new raw archive symbol only when the object imports it,
so existing HTTP/1.1 and H2-only imports/ALPN contract are unchanged. Use the
matching trusted static archive, not a random binary. VM/WBC and other AOT
targets remain explicitly unsupported.

Actual isolated Linux x64 Kiri assertion-enabled C raw proof verified
raw no-ALPN DNS/IP connection, exact binary transfer, bad CA/name rejection,
both raw/HTTP ALPN mismatch directions rejected, existing HTTP1 pair still
works, registry zero. Actual native Wang config/handle lifecycle fixture
strict owner and Linux x64 passed; missing archive rejected, VM explicitly
unavailable. Frozen CLI SHA-256
`abd2cf4a27d82b7b302a1d3ef65206443a989156a9d6f833920939f9d02309a3`,
archive `9bda5bfc1e5182466f9e6c549024d1f9ea379581528a81cf1ae3f8aca7ab0292`.
Run `WANG_TLS_TEST_WANG=/absolute/path/to/wang crates/wang-tls-runtime/run-raw-proof.sh`.
No portable TLS or production guarantee.

Frozen raw follow-up: WBC wrapper explicitly failed TLS/H2/H3 capability, unsupported aarch64 Linux musl native lowering explicitly rejected. Actual raw C static ELF SHA-256 `b087bd8a7f3929fb18e4bd6bfe3e01e22dab1b490a3b4e5604a5e79db6529428`, native config ELF `b55b892cfc3efda62c82153d7e92a98cc83393142266fc3ed784157deb6d3392`. The exact public MySQL tls child a separate protocol-level [actual TLS-only MariaDB receipt](libraries.md) uses this raw client.

## Optional shared Wang transport preflight

The 35th registered builtin `tlsraw` is a separate explicitly imported,
capability-gated package; default builds/imports do not link TLS. Pure
`ValidEndpoint`/`ValidName` remain portable. `Open` requires numeric IPv4:port,
an independently trusted name and one DER CA with absolute ≤60s deadline.
`ReadPlainPrelude`/`WritePlainPrelude` are explicit plaintext negotiation only,
at most 4 KiB cumulative in each direction, no use after any upgrade attempt.
The application protocol must authorize exact prelude bytes and never send
credentials before `Upgrade` verifies CA/name and no ALPN. `ReadExact`/
`WriteAll` accept secure bytes only after verified upgrade, max 4 MiB each
call, bounded TLS windows/deadlines; failure closes, no downgrade or replay.
Adapters retain their own caps, protocol state and credential policy.
No default TLS1.3 support outside native Linux x64 musl.

Registration preflight (partial): exact compiler
`79251bf5f36cb1ff54f16182f518d38103c456a23763c7a124bf640db4c7e2b2`,
catalog match 1/1, pure policy strict VM/native/WBC 2/2 each; Mac native
pure import built with no TLS archive. Existing unused ordinary builds
remain unaffected in this scoped import test, not a new 34-package run.
MySQL and PG native Linux x64 shared-pipe adapter consumers strict compile,
static ELF SHA-256 respectively
`a7b699d14266c5fc3192f5e96178e4438e389edc20bca5f31072360c8d208389`
and `7723a68bcbdd4fa67485a457ae9769f8f9a523f2024b06d5433324f53a499bc8`.
The earlier independent MySQL actual TLS proof used its original pipe;
**new shared-pipe live database tests are pending** while unrelated local CI
uses both Kiri CPUs. No production/platform or full regression claim.

The optional `tlsraw` pipe admission deadline is now immutable across the explicit plaintext protocol prelude and TLS upgrade: callers cannot extend the original ≤60s deadline; independently bounded post-verification secure operations use absolute monotonic deadlines of at most 60s. Exact canonical numeric IPv4 endpoint length is bounded; invalid or extended deadline, invalid endpoint and failed upgrade remain fail-closed (no plaintext downgrade). Focused strict ownership + VM/native/WBC pure policy tests 3/3 each passed using frozen compiler SHA256 `2aa7241d357f2ec864f8c900bb209034dd761345bdf282c3cfbff1259511ee73`. This is pure policy verification, not new live MariaDB/PostgreSQL secure traffic evidence. Shared extracted DB transport remains pending actual disposable TLS-required service validation; default stdlib imports/link profile stay unchanged.
