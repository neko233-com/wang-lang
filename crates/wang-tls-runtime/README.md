# Static TLS runtime bridge feasibility proof

This separate source-only workspace supplies a bounded **opt-in** native
Wang Linux x64 musl transport. It is not a native gateway, default workspace
member, default build input, or production TLS library. See
[the checked native API](../../docs/native-tls.md). It exercises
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
The C fixture requires assertions; Zig `-O2` defines `NDEBUG`, so the link
explicitly passes `-UNDEBUG` and the fixture rejects a disabled-assertion build.
Source and ELF SHA-256 are printed before execution.

The C compiler wrapper translates cc-rs' Rust target spelling
`--target=x86_64-unknown-linux-musl` to Zig `-target x86_64-linux-musl`.
The static Rust archive needs the *matching target's* installed
`self-contained/libunwind.a` (otherwise missing `_Unwind_*` symbols); the
script links with Zig CC, `-static -Wl,--gc-sections -Wl,--strip-all`, and
`-lpthread -ldl -lm`. The exact emitted standalone ELF is executed on cached
Kiri amd64, with network disabled, memory 128 MiB and one CPU. The default Wang build does not link this archive. Native x64 musl opt-in
linking is separately verified by the optional Wang fixture below; Mac/Win
link support, supply-chain review and release packaging remain separate.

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
TLS protocol/transport failure is sticky. Local close-notify is idempotent and prevents subsequent
plaintext writes while preserving the reverse half of the connection. An
authenticated peer close-notify is required before accepting transport EOF;
truncation fails immediately and subsequent calls reject. After clean EOF
additional ciphertext is rejected, while plaintext EOF remains readable.
The bridge does not open sockets,
make blocking network calls, manage deadlines, schedule tasks, or claim
complete TLS error alert/credential lifecycle semantics.

## Actual local receipt

Dec 29, 2026 (09:28 China, assertion-enabled lifecycle gate): Rust 1.100.1, Zig 0.17.1, OpenSSL 4.1.1; Rustls 0.23.46,
ring 0.17.14, rustls-webpki 0.103.15 and rustls-pki-types 1.15.1,
locked/offline. Source proof target ~96 MiB; final stripped standalone ELF
~1.6 MiB, statically linked x86-64. Kiri exit 0:
- verified localhost+TLS 1.3, ALPN http/1.1; 32 KiB each direction with
  97-byte ciphertext fragments and authenticated close-notify; reverse-direction byte after local close,
  duplicate local close-notify, and post-close write rejection;
- unknown private CA and wrong hostname rejected;
- verified IP SAN and immediate premature transport EOF rejection;
  clean EOF stable and additional ciphertext after EOF rejected;
- no-output-drain backpressure reached after 65,470 plaintext bytes; all
  65,470 bytes subsequently drained without loss;
- stale/invalid handles rejected, exact live config/session registry count 0.

The earlier proof output was produced with Zig `-O2` disabling
C assertions; it is superseded, not independent test evidence. With assertions
enabled, the pre-fix fixture failed at the post-close plaintext write assertion.
After lifecycle correction, the same source fixture SHA-256
`ea0ad133e60ac62fd46ae2cec1b07f228b1be12b277f24b973d5451499cbf5a4`
passed in Kiri with stripped ELF SHA-256
`cf4ac04ced40ebd5fd82503a17e9dbcd3127e6fe1fa17d9ad0de34c81a1111e2`.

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

## Checked hosted boundary (private dispatch; opt-in Wang Linux x64 AOT)

The new `crates/wang-aot/src/tls_runtime.inc` defines a single private
`wang_tls_op(op,a,b,c,d)` C dispatch against the exact `TWangStr` hosted
runtime layout. It accepts only concrete owned byte buffers for DER
credentials and ciphertext/plaintext windows; rejects views, negative/zero
lengths, arithmetic overflow/out-of-range windows and invalid capacity;
client hostname is an immutable string limited to 253 bytes. No raw
addresses are exposed as public Wang APIs. The checked source lowering must
prove the operand types and exclusive mutable output borrow; arbitrary
forged pointers are outside this trusted internal ABI.

Private operation IDs: 0 client config, 1 server config, 2 session open
(client config + immutable hostname, server config + null), 3 config drop,
4 status, 5 ciphertext feed, 6 ciphertext drain, 7 plaintext write,
8 plaintext read, 9 close-notify, 10 transport EOF, 11 session drop.
All synchronous calls retain no input/output pointer. The fixture checks
config/open/drop, actual encrypted transfer through the window dispatcher,
view/overflow/capacity/zero/unknown-op rejection, and exact unchanged
outside-window guard bytes; all previous assertion-enabled gates remain.

Dec 29 09:30 China: actual isolated Linux x64 Kiri static ELF, exit 0,
seven PASS groups; 65,470 accepted and drained; 96 MiB owned temp removed.
Fixture SHA-256 `33744f77a38467e863368a7eb489b99b87602123c6e4def8c0dc4f48032771cb`;
ELF SHA-256 `5678ad9e3300ea839afe30695d50049261e5a466d6b98dd71e500dd028955b47`.
This C-boundary receipt alone does not establish Wang behavior. The subsequent
optional real Wang CLI fixture passed checked native lowering, explicit x64
musl archive resolution, unavailable build/VM/WBC rejection and ordinary
non-TLS static build. See the exact [native receipt](../../docs/native-tls.md).
Native TCP/socket readiness and full production API remain next. Default
runtime/libraries do not link the TLS archive.

### Explicit raw/no-ALPN client

The separate native `Net.TlsRawClientConfig` uses `proof_raw_client` with
no advertised ALPN and requires no negotiated ALPN after authenticated TLS1.3.
Existing HTTP1/H2 exact ALPN modes are unchanged. The native shim references
the raw symbol only for a raw-importing object. Run the cached/offline
`run-raw-proof.sh` with `WANG_TLS_TEST_WANG` to check raw/HTTP mismatch,
bad trust/name, DNS/IP, binary transfer and zero registry handles plus actual
native config admission. See [native TLS contract](../../docs/native-tls.md).
