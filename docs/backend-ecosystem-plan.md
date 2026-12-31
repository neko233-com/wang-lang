# Backend ecosystem production plan / 后端生态生产计划

**Snapshot: 2026-12-28.** This is a scoped backend delivery ledger, not a claim
that the language, native AOT, network stack, or all listed libraries are
production-complete. It supersedes stale scope descriptions for the exact
revisions below; it does not change the compiler's separate formal contract
ledger or platform acceptance rules. Library manifests, tags, and local working
copies must not be treated as interchangeable.

**目标：** 复用已有生态，先建立能可靠连接实际服务、处理错误和实施安全边界的
生产级后端，再扩展消息中间件、检索、可观测性与开发效率。编解码测试、实际
localhost 协议模拟、真实中间件测试和生产部署验收必须分开记账。

**Current owner priority:** Web and game servers first. Extend existing
[server-game-any](https://github.com/neko233-com/server-game-any) as the
integration anchor rather than creating another generic game server.
AI-native language tooling is a separate core priority; an optional AI
provider SDK must not block the Web/game server path.

## 1. Verified work and publication status (waves 1–4)

The historical wave 1 public repositories below had the specified main commits. Verification
counts are the repository's recorded local Wang 1.0.9 macOS arm64 receipts
unless expressly stated otherwise; a VM/native unit receipt does not imply
network execution in both backends or a real database server. No new release
tag, production benchmark, or cross-platform receipt is inferred from a push.
The Redis, MariaDB, PostgreSQL and MongoDB live VM receipts used exact isolated
cached containers and small local temporary fixtures; owned container/temp cleanup
was verified. For these wave 1 receipts, no native real database run, TLS, remote service, or production
load is implied. MongoDB's initial health gate failed before any query; a later
real service receipt passed. The initial health-gate root cause is unknown.

| Repository / exact commit | Delivered increment and verified boundary | Still open |
|---|---|---|
| [wang-openapi 21bb549](https://github.com/neko233-com/wang-openapi/commit/21bb549) | New public repository. Deterministic OpenAPI 3.1 JSON from explicit operation descriptors; pinned wang-json; operation, route and parameter validation. 5 VM / 5 native tests. | Request bodies, components, security schemes, schema inference, router adaptation, independent complete validator. |
| [wang-clickhouse f515c72](https://github.com/neko233-com/wang-clickhouse/commit/f515c72) | New public repository. Bounded HTTP requests with typed ClickHouse URL parameters and unchanged trusted SQL; 4 VM / 4 native tests plus actual VM localhost mock. | Real authenticated server, transport TLS/CA and redirect safety, late-error interpretation, streaming and pooling; native network path unverified. |
| [wang-mysql f3417e0](https://github.com/neko233-com/wang-mysql/commit/f3417e0) | Checked OK packet lengths and full-width affected rows; reject invalid replies and subsequent commands. 5 VM / 5 native offline tests; ephemeral protocol fixture verified handshake, exact query and malformed-close. Actual cached MariaDB 11 isolated VM 1/1: native-password handshake with synthetic credentials, SELECT/create/Unicode insert/find/drop and exact 300 affected rows. | Oracle MySQL compatibility and native real DB unverified; TLS, SHA-2 full auth, prepared statements/binding, typed NULL/rows, pooling, multi-results, transport recovery. |
| [wang-pg ac59db7](https://github.com/neko233-com/wang-pg/commit/ac59db7) | Extended-query Parse/Bind/Describe/Execute/Sync text-frame codec with parameters separate from SQL; bounded single-result decoder distinguishes NULL and empty strings. 9 VM / 9 native offline tests. Actual cached PostgreSQL 16 isolated VM 1/1: trusted startup plus Parse/Bind/Describe/Execute/Sync, malicious-looking UTF-8 remained a parameter; NULL distinct from empty string. | Library remains a frame codec, not a general connection executor; native real DB, SCRAM/TLS integration, typed binary results, statement lifecycle and pooling. |
| [wang-mongo 9e68287](https://github.com/neko233-com/wang-mongo/commit/9e68287) | BSON signed integer, date and double fidelity; OP_MSG correlation/flags/body validation and close-on-malformed. 4 VM / 4 native tests including ephemeral peer. Initial cached mongo:7 health failure was superseded by real cached MongoDB 7 ARM64 Kiri VM 1/1 Ping/Insert/Find, Unicode and negative numeric extrema roundtrip. | Native actual server, authenticated SCRAM/SASL/TLS, nested hostile BSON bounds, sequence sections, update/aggregate/cursors, multi-results. |
| [wang-kafka ef88a35](https://github.com/neko233-com/wang-kafka/commit/ef88a35) | Bounded synchronous plaintext TCP client, full byte writes/reads, correlation checks and close-on-invalid frame. 12 VM / 12 native tests with localhost peers. | Real Kafka broker, total/connect deadlines, typed record decoding and error model, metadata/broker routing, groups/offsets, TLS/SASL, no automatic retries. |
| [wang-redis 47dd823](https://github.com/neko233-com/wang-redis/commit/47dd823) | RESP2 bounded checked streaming/offline parser, null/empty distinction, structured error, idempotent close. 9 VM / 9 native tests with local TCP mock. Real disposable cached redis:7-alpine Kiri VM smoke 1/1 also passed (SET/GET/EXISTS/DEL/INCR/hash, dynamic port, no host volume). | Broader actual Redis server coverage, recoverable Net failures, absolute deadlines, binary value API, TLS, optional transactions/pipeline/PubSub/pooling/Cluster/RESP3. |
| [wang-http 447ef0f](https://github.com/neko233-com/wang-http/commit/447ef0f) | Bounded HTTP/1.0/1.1 response framing: lengths, chunk/trailer handling, smuggling rejection, HEAD/bodyless statuses; generated EN/ZH HTML for 28 public functions/methods. Existing Service server is explicitly VM-only. | Byte-safe text fragments across reads, binary streaming, keep-alive and request lifecycle, TLS, native service parity, real reverse-proxy integration. |
| [wang-grpc 2f2b838](https://github.com/neko233-com/wang-grpc/commit/2f2b838) | Sequential prior-knowledge h2c unary requires HTTP 200, terminal grpc-status 0, END_STREAM and exactly one complete message. Frame/window caps. 13 VM / 13 native tests including loopback status. | TLS/ALPN, full HPACK continuity and HTTP/2 framing, cancellation/deadlines, compression, streaming, metadata validation, production interoperability. |
| [wang-orm 12890bb](https://github.com/neko233-com/wang-orm/commit/12890bb) | Bound insert/update/find/delete descriptors with deterministic placeholders/order for MySQL, PostgreSQL and SQLite; checked identifiers, 9 VM / 9 native offline tests. | No actual DB execution or typed binding; SQLite integration, migrations/transactions, typed result hydration and pool lifecycle. Never substitute parameter literals into SQL. |
| [wang-protobuf 2680130](https://github.com/neko233-com/wang-protobuf/commit/2680130) | Checked reader with latched error and no partial packed values, full unsigned varint and signed ZigZag boundaries; 9 VM / 9 native offline tests. | Strict UTF-8, writer field validation, float/double bits, schema/descriptor/codegen and cross-language interoperability. |
| [wang-bytemsg233 e8300337](https://github.com/neko233-com/wang-bytemsg233/commit/e8300337384b2084eeb543f256b2cc095458d317) | Checked full-width unsigned varint/fixed64, signed ZigZag extrema, sticky read/write failures and supported scalar tag/skip boundaries. 9 VM / 9 native tests. Pinned Go reference encode 1/1 and decode 1/1 matched exact scalar golden bytes (uint64 max, int64 min/max). | Strict UTF-8, packed/block layouts, schema/compiler/generator and full cross-language protocol/runtime conformance remain separate. |
| [wang-otel 9a29438](https://github.com/neko233-com/wang-otel/commit/9a29438) | Correct OTLP JSON attributes, exact 64-bit decimal strings, enum encoding, timestamps, scope envelopes and W3C traceparent. 11 VM / 11 native tests including real loopback HTTP export; generated bilingual HTML of 22 functions. | Real collector, full schema validation, TLS, robust HTTP framing/partial-success handling and actual SDK sampling/export lifecycle. |
| [wang-prometheus 3b1a0fc5](https://github.com/neko233-com/wang-prometheus/commit/3b1a0fc546330613f52bc163f3f0ff6508d0a8dc) | Prometheus text exposition registry with snapshotted/escaped labels, collision-safe label identity, validated family names/HELP/kind, histogram bucket consistency and finite updates. 11 VM / 11 native tests; deterministic bilingual HTML of 7 functions. | Registry remains single-owner; cardinality/output memory bounds, actual scrape server, remote write, TLS and newer exposition formats are separate. |
| [wang-websocket ddf1fe0](https://github.com/neko233-com/wang-websocket/commit/ddf1fe0) | Bounded RFC6455 handshake-key/frame/message codec, mask role, canonical lengths, validated UTF-8/control/fragmentation, poison on error. 7 VM / 7 native tests; golden and invalid vectors. | No live endpoint, HTTP upgrade, fresh cryptographic mask/nonce generation, socket layer, TLS/extensions or automatic control replies. |

### Wave 1 implementations subsequently published (main-only)

The owner approved public visibility and main publication for six new
repositories. The following four earlier local-only implementations are now
verified public GitHub repositories, default branch main, at these exact
commit pins. Publication does not add a release tag, broader test result, or
production approval. Catalog/schema integration remains a separate gate.

| Repository / exact public main commit | Implementation and local receipt | Boundary |
|---|---|---|
| [wang-nats f9a90a8e392439523c86c1d9d8cd450e558d1c4e](https://github.com/neko233-com/wang-nats/commit/f9a90a8e392439523c86c1d9d8cd450e558d1c4e) | Binary-safe synchronous Core NATS CONNECT/INFO/PING/PONG, PUB/SUB/UNSUB, bounded MSG and dedicated request/reply. 8 VM / 8 native tests with local TCP mock. | No real NATS broker, TLS/auth/NKey, headers/HMSG, JetStream, reconnect, async dispatch, or production backpressure. |
| [wang-config fbd3f9688461b2d218fa9f2eadda56f7678ec4c3](https://github.com/neko233-com/wang-config/commit/fbd3f9688461b2d218fa9f2eadda56f7678ec4c3) | Deterministic flat config layers: defaults → file → allowlisted supplied environment snapshot → explicit overrides. Typed int/bool/string and redacted fixed diagnostics. 5 VM / 5 native tests. | No actual environment I/O, nested schema, encryption or full parser replacement; raw config remains sensitive. |
| [wang-jobs d480500e283bbf55a2c8a9ff81f73e8891920d55](https://github.com/neko233-com/wang-jobs/commit/d480500e283bbf55a2c8a9ff81f73e8891920d55) | Single-owner in-memory scheduler: deterministic ordering, idempotency, leases, stale-token rejection, retry limits and explicit forgetting. 5 VM / 5 native tests. | No Redis, storage, recovery, distributed consumer coordination, cross-task safety, or host clock. |
| [wang-elasticsearch b57aed15c6c6616b69e44dc5a1084aca0ee33801](https://github.com/neko233-com/wang-elasticsearch/commit/b57aed15c6c6616b69e44dc5a1084aca0ee33801) | Bounded plaintext HTTP/JSON Get/Index/Search; percent-encoded IDs, checked framing and object/size limits. 6 VM / 6 native tests with local TCP peer. | No real cluster, TLS/credentials, redirects, streaming bulk, pooling, compression or production timeout/retry contract. Modern defaults require TLS/auth. |

### Wave 2 · Verified increments and current integration anchor

These stage receipts extend the historical rows above, which remain valid
for their exact revisions. Verification is Wang 1.0.9 on macOS arm64,
unless otherwise specified. Unit/localhost mock and real isolated service
counts are separate. No full ecosystem, production, Windows/Linux, WBC,
authenticated TLS, release or deployment acceptance is inferred. No new CI.

| Repository / exact stage commit | Delivered and verified | Remaining gate |
|---|---|---|
| [wang-http d259eceed9c815f174cc575f38d0fa8bc788cc7d](https://github.com/neko233-com/wang-http/commit/d259eceed9c815f174cc575f38d0fa8bc788cc7d) | 26 VM / 26 native: outbound injection rejection, Host validation, same-origin redirect and cross-origin 307 refused before second connection. | TLS, SSRF policy/allowlist, total deadlines and transport lifecycle. |
| [wang-clickhouse 218f251cf208799a64a1af0f92858c465b7f323f](https://github.com/neko233-com/wang-clickhouse/commit/218f251cf208799a64a1af0f92858c465b7f323f) | 7 VM / 7 native: bounded byte-window TSV reader, column batches/NULL, two-event telemetry batch against localhost mock. | Real authenticated/TLS service; byte-window parsing is not transport streaming. |
| [wang-redis 4f270a15c0556c617fb14e3f5c9d88229478483e](https://github.com/neko233-com/wang-redis/commit/4f270a15c0556c617fb14e3f5c9d88229478483e) | 10 VM / 10 native plus actual isolated Redis 8.0.2 live 3 VM / 3 native: atomic lease, persistent fencing counter including 2^53+1, stale-token renewal/release rejection, claim-once idempotency. | Single-primary only; downstream fencing/business transaction dedup, auth/TLS, failover/deadline. |
| [wang-pg 64556c672ae264b763304ee7257bc68037376693](https://github.com/neko233-com/wang-pg/commit/64556c672ae264b763304ee7257bc68037376693) | 11 VM / 11 native plus actual PG16 live 2 VM / 2 native: connected bound queries, rollback/error handling, transaction state, UTF-8 and SQL-looking bound literal/NULL. Local trust startup. | SCRAM/TLS, remote auth, typed binary results, safe pooling. |
| [wang-retry f6b172143b6b68025df6ab823f88ab5d449bf387](https://github.com/neko233-com/wang-retry/commit/f6b172143b6b68025df6ab823f88ab5d449bf387) | 7 VM / 7 native, bounded schedules up to 65,536, logarithmic growth and integer boundaries; 7 bilingual API entries. | Deadline/cancellation integration; mutation retries require explicit idempotency. |
| [wang-csv 36bb8e9c83ca8330c0ac0ac21632c4643c2de1f7](https://github.com/neko233-com/wang-csv/commit/36bb8e9c83ca8330c0ac0ac21632c4643c2de1f7) | 10 VM / 10 native: strict bounded CSV objects/projection on built-in stream, invalid headers/ragged rows rejected. | Typed telemetry/bulk-import schema and real input transport. |
| [wang-kafka 1f66da2f6a2e65320d120631f9c6011887ba59d8](https://github.com/neko233-com/wang-kafka/commit/1f66da2f6a2e65320d120631f9c6011887ba59d8) | 17 VM / 17 native exact localhost peers: ProduceDurable acks=-1, FetchRecords v4 CRC32C and nullable bytes/offsets, uncompressed nontransactional magic-v2. | Actual cluster, TLS/auth, broker routing/groups and idempotent delivery/recovery. |
| [hrouter-wang cddea17d2a439535b9033c5db2bcf61828284914](https://github.com/neko233-com/hrouter-wang/commit/cddea17d2a439535b9033c5db2bcf61828284914) | 8 VM / 8 native (6 router/2 resources), examples smoke and 17 bilingual API entries; static > parameter > wildcard, registration-time inherited middleware IDs/validated detached chain, sorted method-miss and encoded-delimiter checks. | Runtime middleware execution and HTTP service integration. |
| [wang-openapi b940b1aae1592c752cf517cb68c93cc5f907cc97](https://github.com/neko233-com/wang-openapi/commit/b940b1aae1592c752cf517cb68c93cc5f907cc97) | 9 VM / 9 native, HTML: request/response flat schema, bearer/API key schemes, OR-of-AND and roles metadata. Own borrow diagnostic fixed; 6 historical ownership diagnostics remain in pinned wang-json v0.1.0 dependency (baseline 7). | Strict dependency gate, schema/component/reference composition, independent validator, runtime auth. |
| [server-game-any e09e30c7f18f3a606b0749344457702675698c4f](https://github.com/neko233-com/server-game-any/commit/e09e30c7f18f3a606b0749344457702675698c4f) | 17 tracked Wang files migrated to canonical syntax, strict 13 VM / 13 native, 0 unsupported. Actual native localhost smoke passes room lockstep/snapshot/rejoin, KV restart/CAS/history, gateway JSON/ByteMsg233/Protobuf/upstream failure/CORS. No wire, persistence or auth semantic changes. | Packaging deliberately waits for verified Wang 1.0.9 release; real DB/fenced distributed state, auth and delivery contracts. |
| [wang-mysql 614aefe5813fba8d54c67e9d552e3623bbc5e488](https://github.com/neko233-com/wang-mysql/commit/614aefe5813fba8d54c67e9d552e3623bbc5e488) | 6 VM / 6 native, strict ownership: one-shot bounded COM_STMT_PREPARE/EXECUTE/CLOSE with text/int64/bool/NULL, exact count and explicit Begin/Commit/Rollback; no interpolation or escaping handles. Actual cached MariaDB11 ARM64 live VM PreparedDml 1/1: injection-shaped UTF-8, negative/BOOL/NULL, error recovery, commit/rollback/disconnect rollback observed by new connection. Owned container/temp cleaned. | Binary result sets, cached handles, TLS/modern auth, native real MySQL. |
| [wang-jwt 2f02447a99796069405d276add74696b95b559fe](https://github.com/neko233-com/wang-jwt/commit/2f02447a99796069405d276add74696b95b559fe) | 11 VM / 11 native strict, 0 unsupported: RFC7515 A.1 and malformed cases; exact HS256, canonical base64url, bounded JSON with duplicate decoded-key rejection, binary signature hex, keys at least 32 bytes, exact exp/iss/aud plus nbf/iat and bounded leeway. Established HMAC with fixed 32-byte full-work comparison, not a constant-time timing guarantee. No network or real credentials. | Runtime gateway authorization, secure key lifecycle, TLS and implementation timing audit. |
| [wang-lang 898c10931b61b710e3668eca9a880b3e67fc7837](https://github.com/neko233-com/wang-lang/commit/898c10931b61b710e3668eca9a880b3e67fc7837) | Core agent CLI: checked local free-function context with UTF-8 ranges, source hash, snapshot-specific symbol ID, bounded usages/source bytes and omission counts; stale snapshot fails closed. 2 context + 6 reference tests, all-target workspace check. | Persistent incremental index, cross-package/method/generic resolution, affected verification and runtime/debug evidence. |

Wave 2 also completed the optional MIT-licensed
[wang-ai SDK](https://github.com/neko233-com/wang-ai/commit/f13d6e4960bde737a708f3a849063a9b1f013e92),
now verified public main f13d6e4960bde737a708f3a849063a9b1f013e92 after owner
approval: 8 VM / 8 native, six bilingual API entries. Bounded text/tool
requests, response usage, caller authorization check, SSE bytes,
finish/DONE and duplicate-key validation; no provider transport or paid
service call. Main-only; no release tag.

### Wave 3 · Go-like runtime foundations and reverse-proxy performance

The following public stages are targeted runtime/pool increments, not a
general scheduler, HTTP server, production deployment or all-platform gate.
Mac receipts are macOS arm64. Linux receipts are actual static ELF execution
in the local Kiri linux/amd64 container; Win64 was cross-linked only, not run.

| Repository / exact stage commit | Delivered and verified | Remaining gate |
|---|---|---|
| [wang-lang 705abe71e318fd6227afb549c7adcd4dd5fb2554](https://github.com/neko233-com/wang-lang/commit/705abe71e318fd6227afb549c7adcd4dd5fb2554) | Native nonblocking TCP progress semantics aligned with VM; Mac 3 VM / 3 native focused checks, existing Net 5/5, actual static Kiri ServiceNio, Win64 cross-link. | General deadlines, cancellation, scheduler integration and secure transports. |
| [wang-lang 3ff4e5472750c2dcc750813c295a71847f12da1c](https://github.com/neko233-com/wang-lang/commit/3ff4e5472750c2dcc750813c295a71847f12da1c) | Recoverable IPv4 TCP open and checked zero-copy receive/send windows; Mac 3 VM / 3 native, actual static Kiri, Win64 cross-link. | Asynchronous connect/DNS, full deadline and ownership/scheduler contracts. |
| [wang-lang 8883c00fedb324165b72d5e99a14532ac1344843](https://github.com/neko233-com/wang-lang/commit/8883c00fedb324165b72d5e99a14532ac1344843) | Net.TcpPoll with caller-owned preallocated readiness records, up to 256 per call; no native per-call heap allocation, POSIX O(n) descriptor dup/close. Mac 2 VM / 2 native plus strict ownership negative case, actual static Kiri x64, Win64 cross-link. | Native event backend scalability and scheduler integration; no measured general epoll/kqueue/IOCP parity. |
| [wang-pool 7ad1f46fd27ef7fd152f519816d525a331050f46](https://github.com/neko233-com/wang-pool/commit/7ad1f46fd27ef7fd152f519816d525a331050f46) | Duplicate release defect fixed; bounded single-owner generation-token leases, 8 VM / 8 native focused tests. | Raw IDs do not protect against ABA; concurrent pool lifecycle and synchronization remain separate. |

#### proxysss-wang benchmark receipt (now public main)

Source commit 5ca0d17e7addc3110875b3649dbbed3b8f8408b0 uses core
8883c00fedb324165b72d5e99a14532ac1344843. Exact compiler SHA-256:
aaad051724189c61a20a7616f1b6b698f2d3014e2a0221e47723fec3805f1723.
Exact static ELF SHA-256:
e6f9f2d61dcb0be25c8c7aaf8acf8beecb91cc0a2889b572a160780d65808f88.

This is a bounded 32-slot readiness-driven reverse-proxy experiment, not
a Go-equivalent general M:N scheduler. Both implementations were run in an
emulated linux/amd64 Kiri container with 2 vCPU, 384 MiB, using 1 KiB
close-only workload, 2-second measurement at each concurrency. All reported
runs had zero errors. Latency is ms, RSS KiB.

| Concurrency | Wang QPS | Go QPS | Wang P95 / P99 | Go P95 / P99 | Wang RSS | Go RSS |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 6,917 | 6,279 | 0.180 / 0.273 | 0.214 / 0.451 | 15,356 | 56,364 |
| 8 | 15,443 | 13,361 | 0.830 / 1.087 | 1.163 / 2.345 | 15,356 | 56,676 |
| 32 | 16,540 | 13,684 | 3.100 / 4.643 | 4.242 / 6.275 | 15,356 | 56,480 |

Additional scoped checks: 5,000 exact sequential requests, RSS 15,360 KiB
unchanged; cgroup zero events; with slow peer, normal request 0.694 ms and
timeout recovery. The initial static FFI attempt could not use dlopen; dynamic
attempt failed high concurrency; serial static implementation passed its
limited workload; earlier fixed-sleep event loop failed low concurrency.
The current readiness-driven implementation passed the listed bounded tests.
Do not hide earlier failed designs, extrapolate to high concurrency, long
soaks, real x64 hardware, HTTP keep-alive/streaming, TLS, HTTP/2 or HTTP/3,
or claim Wang outperforms Go or Rust generally.

The explicit benchmark above is preserved at source 5ca0d17e with its
benchmark receipt recorded in f95ffd3f8844495cc8b75228d39b4da30bbf0a06.
Final public proxy main is [510852283255c4702ab52804bac97158988f36bd](https://github.com/neko233-com/proxysss-wang/commit/510852283255c4702ab52804bac97158988f36bd): default
entry now uses event mode/32 slots, with only configuration constants
changed after that explicit benchmark. The final defaults passed tiny Mac
no-flags and slow-peer smoke, strict ownership and 4 VM / 4 native tests;
serial mode remains opt-in. The numerical benchmark is not rerun evidence
for this final default-entry revision.
[proxysss-wang](https://github.com/neko233-com/proxysss-wang) is now public
with verified default main at the exact final revision above, following
owner approval. Its separate application repository has no LICENSE at this
revision; public visibility does not establish an open-source license. It is
not a library catalog entry or a release/deployed binary. The separate local
gateway project remains outside this publication. The proxy is a real
workload for exercising runtime improvements, not justification to copy all
Go internals without measurement.

### Wave 4 · Structured cancellation and focused gateway feature gates

Wang runtime main advanced through these three exact public commits. The
latest compiler SHA-256 is
dd31316fba78d8c990db11098b589ba6147e3691e6b8e23ffc1c981db18e0a22
at c8ab41365dc622de86dd8581aeb306325f79c7df. Targeted Mac and static Kiri
Linux x64 results do not constitute a general scheduler, TLS or all-platform
acceptance. Windows is cross-link evidence only, never a Windows run.

| Runtime exact public commit | Scoped receipts | Remaining boundary |
|---|---|---|
| [a21cc04641009e881f164575363ba2290de44c34](https://github.com/neko233-com/wang-lang/commit/a21cc04641009e881f164575363ba2290de44c34) | Recoverable asynchronous nonblocking TCP connect start/finish; owned pending handle, readiness completion. Mac 2 VM / 2 native and actual static Kiri x64. | DNS, TLS, cancellation across generic blocked/parked tasks. |
| [571cfdb1cae73e757cec8c8e3631542111f64a0e](https://github.com/neko233-com/wang-lang/commit/571cfdb1cae73e757cec8c8e3631542111f64a0e) | Task.LaunchScopedWith structured scope/shared cancellation token; Mac 3 VM / 3 native and actual WBC execution of same focused functions, old scoped VM 5/5, static Kiri. | No M:N or parked readiness suspension claim. |
| [c8ab41365dc622de86dd8581aeb306325f79c7df](https://github.com/neko233-com/wang-lang/commit/c8ab41365dc622de86dd8581aeb306325f79c7df) | Bounded monotonic deadline token 0..60,000 ms; 3 Mac VM / 3 native including invalid input, actual WBC test/custody and static Kiri; combined assertions for 3 s sleep with 300 ms deadline finished in 664 ms. No per-token thread. Win PE cross-link after exact required FS object SHA-256 e12fd8ee9b5f41b27d05595e58b1a7cd6d533d4024c14f3711741ca12ea8ddc3; Win run unverified. | Actual parked task suspension on readiness/deadline, M:N scheduling, scalable native readiness, DNS/TLS/H2+. |

The proxy remains a bounded fixed-slot one-origin HTTP/1.1 reference, not a
general production reverse proxy. These are exact public source/receipt
stages; later runtime work does not retroactively validate earlier emitted
artifacts. All gateway gates below used tiny controlled loopback fixtures
inside isolated emulated Kiri linux/amd64 using cached images, 2 vCPU / 384
MiB. See independent [benchmark receipts](https://github.com/neko233-com/proxysss-wang/blob/d3b17c2859910ef95344f9e9d7c2766e049eefa4/bench/README.md)
for artifact pins, fixture commands and cleanup. No release, deploy, paid
service or broad production acceptance.

| Verified public proxy main | Source and feature gate | Remaining boundary |
|---|---|---|
| [646427e281b0d24c97f7f96746037b105daaa7dc](https://github.com/neko233-com/proxysss-wang/commit/646427e281b0d24c97f7f96746037b105daaa7dc) | Source cf7ff1ab: downstream keep-alive, three sequential responses on same socket, four mixed FIFO pipelined GET/binary POST/HEAD/GET, exact 64-request cap (65th not forwarded), slow reused partial-header isolation 1.350 ms, 400 close and recovery. | This stage does not prove upstream pooling or keep-alive throughput. |
| [8936dffaf7fc3058d439c4561af0745cee3b861f](https://github.com/neko233-com/proxysss-wang/commit/8936dffaf7fc3058d439c4561af0745cee3b861f) | Source 03b290a247039d00b195e791514cbb822eb7719f: async origin connect, real synthetic loopback RST/refusal 502, four simultaneous pending socket deadlines all 502 in 106.685 ms total, abandoned-client cleanup by deadline, idle FD 11→11. | Not instant cancellation on downstream disconnect, remote blackhole, async DNS or external real origin. |
| [bdbd3e3a89281947ad021a95269d14d1e1dda618](https://github.com/neko233-com/proxysss-wang/commit/bdbd3e3a89281947ad021a95269d14d1e1dda618) | Source c72959ee53411c92622271f519dbc7dcaac65055: Content-Length streams above 256 KiB with reusable 64 KiB windows, declared 64 MiB limit; 300 KiB exact upload/download each transferred early 4 KiB before producer completion, unrelated peer .298/.343 ms, paused reader isolated, ordered pipeline tail. Late truncation closed without second status; small truncation 502; oversized declared header-only 400 without large allocation or forwarding. FD 11→11. | Not chunked relay, unlimited body, measured kernel high-watermark or streaming throughput. |
| [aa521b57bcb0b2bb6af2c0dd9982328a76ec7f59](https://github.com/neko233-com/proxysss-wang/commit/aa521b57bcb0b2bb6af2c0dd9982328a76ec7f59) | Source 19935fbe: opt-in origin pool default off, 83 origin requests/11 accepts, bounded idle capacity and expiry/use caps, stale/close/malformed eviction, reset POST not replayed, idle FD 11→13→11; four-slot RSS 6,708→6,732 KiB. | Not origin pool throughput, remote/TLS origins, multi-origin routing or generic automatic retry. |
| [d3b17c2859910ef95344f9e9d7c2766e049eefa4](https://github.com/neko233-com/proxysss-wang/commit/d3b17c2859910ef95344f9e9d7c2766e049eefa4) | Source 4ddc3548ba6ce299c0e3c0c678efb2c621e508fb: optional fixed-route integer rate/burst policy, disabled by default, aggregate scalar counters; helper strict ownership/9 VM and 9 native. Actual gate 5 attempts, 3 admitted, 1 limited, 1 explicit reject, 2 completed origin responses, 1 failure, request body bytes 5 / completed response body bytes 4; exactly 3 origin exchanges, HEAD 429 bodyless/no origin, no Retry-After header, reset POST once/no replay. FD 11→11, two-slot RSS 6,072→6,104 KiB, cgroup events zero. | Not a load test, distributed/per-client limiter or complete ingress policy. Completion status counters describe completed origin responses; gateway 502 is a failure, not completed 5xx. |

The rate gate compiler was SHA-256
9a29ea06c3687eaf88905c79f62195a5504a54e484c7c1507248a4c8641eb81f,
at earlier core 571cfdb1 with deadline/runtime source diff SHA-256
f59fd010355c5567e8a01262f8081a22445a64e0439f352b4b21bbeb6fcae0a2.
Do not attribute it to the final c8ab413 binary.

The following separate short regressions are identical 1 KiB fixed-close
requests at explicit 32 event slots and concurrency 1/8/32; each stage had
zero errors. They are not keep-alive, streaming or pool throughput:

| Stage | Wang QPS (C1 / C8 / C32) | Go QPS (C1 / C8 / C32) |
|---|---:|---:|
| Downstream keep-alive feature stage | 7,217 / 15,310 / 16,474 | 5,933 / 13,359 / 13,567 |
| Content-Length streaming feature stage | 6,710 / 15,373 / 16,613 | 6,292 / 12,192 / 12,627 |

The streaming stage's C1 result was approximately 7% lower than the prior
separate short keep-alive-stage close sample; C8/C32 similar. Both beat the
minimal same-run Go reference on this narrow workload. Do not extrapolate to
sustained mixed load, TLS, HTTP/2, HTTP/3, real hardware, nginx or general
Go/Rust performance parity.

**Strict bare chunked HTTP/1.1 relay:** exact verified public main
[18e594409e93f0350b9da40e3d7f58655976ff30](https://github.com/neko233-com/proxysss-wang/commit/18e594409e93f0350b9da40e3d7f58655976ff30); source
056c304fd375e8852f98e2586c4582a99a588b49, receipt
02a030bb37ef30d54fba00dbebbf5513bd0a5618; core c8ab413 and final compiler
dd31316fba78d8c990db11098b589ba6147e3691e6b8e23ffc1c981db18e0a22,
static x64 ELF SHA-256
46a172ba8fa7971f005cdb2cbcfdb4312f65f2ac744aa6d416c6292a73b54a57.
Combined Mac strict VM/native each 18/18 and actual native event/serial smoke.
Actual Kiri isolated relay: exactly 307,200 decoded binary bytes in each
direction, early 4,096-byte prefixes before producer completion, independent
peers .964/.240 ms, split raw TE chunk size/data/CRLF/terminal and exact
keep-alive/FIFO pipeline tails. Five conflicting/malformed headers returned
400 before origin; five malformed bodies returned 400 **after origin headers
were forwarded** with incomplete decoded bodies 0/0/1/1/0 bytes (not a
no-origin guarantee). Response framing conflict returned 502; late truncated
200+4,096 bytes and late unsupported trailer 200+4 bytes closed without a
second HTTP status; recovery succeeded. Fifteen origin accepts and headers,
ten complete origin requests; FD 11→11, four-slot RSS 7,000→7,032 KiB,
cgroup events zero.
Serial TE rejected 400 and subsequent Content-Length recovered. This is
limited bare chunked relay, not chunk extensions/trailers, HEAD TE support,
HTTP/2, TLS or full throughput regression.

Final subsequent proxy main
[ea059466b09b1fcc24e382f1897141109ea381a2](https://github.com/neko233-com/proxysss-wang/commit/ea059466b09b1fcc24e382f1897141109ea381a2)
adds deterministic Wang-native bilingual generated API HTML, 21 rows and 23
anchors, SHA-256 20209b9102f95cc6c33b201a4094abb66e35ceeb1a9c095b12341d4a48ea4c92.
Only generated HTML is marked Linguist-generated. Docs-only follow-up,
not a new runtime or performance receipt.

### Wave 4 follow-up · Static TLS bridge feasibility (isolated proof)

Exact Wang main
[693fcbb9c7cde5e1feebdb4ca2c8907b037f038b](https://github.com/neko233-com/wang-lang/commit/693fcbb9c7cde5e1feebdb4ca2c8907b037f038b)
adds [crates/wang-tls-runtime](https://github.com/neko233-com/wang-lang/tree/693fcbb9c7cde5e1feebdb4ca2c8907b037f038b/crates/wang-tls-runtime),
a source-only separate nested Rust workspace, not a default manifest/lock
member, Wang builtin/native AOT entrypoint or production TLS stack. All 25
registry dependencies are exact-pinned and locked/offline from cache, not
new root dependencies; Rustls 0.23.46, ring 0.17.14 and rustls-webpki 0.103.15.
The standalone trusted C proof drives a static Rust TLS state machine with
checked 16 KiB windows, 8 configs/16 session registry cap, no socket calls,
and explicit ciphertext/plaintext transfer. Raw pointer caller contract
does not establish safety of a future general Wang FFI boundary.

Corrected assertion-enabled receipt: [1eaa1550](https://github.com/neko233-com/wang-lang/commit/1eaa1550f093935d32cd29dbc4118a28b0647dff).
Zig 0.17.1 `-O2` defined `NDEBUG` in the original C fixture, so the
original 65,390-byte observation and purported six checks are superseded,
not valid independent acceptance. With explicit `-UNDEBUG`, the new fixture
failed first at the post-close write assertion; the lifecycle fix passed.
Actual Linux amd64 Kiri static ELF, network disabled, 128 MiB/1 CPU:
TLS 1.3 DNS and IP SAN verification, ALPN HTTP/1.1, wrong hostname/private
unknown CA and premature EOF rejected; authenticated close-notify and
reverse half-close; 32 KiB each direction over 97-byte ciphertext fragments;
stale IDs rejected and registry live count returned to zero. With 64 KiB
outgoing buffer limit, 65,470 plaintext bytes accepted then -1/no progress,
exact bytes drained. This is not a bound on every TLS internal allocation.
Source fixture SHA-256 `ea0ad133e60ac62fd46ae2cec1b07f228b1be12b277f24b973d5451499cbf5a4`;
stripped static ELF (~1.6 MiB) SHA-256
`cf4ac04ced40ebd5fd82503a17e9dbcd3127e6fe1fa17d9ad0de34c81a1111e2`.
Offline build 10.70 s; ~96 MiB temporary target cleaned, no private fixture
keys, binaries or cache tracked.
Dependency/license inventory is recorded; final distribution/SBOM review
is still a separate gate.

Subsequent [ab80d74c](https://github.com/neko233-com/wang-lang/commit/ab80d74c1d5a927de72b31fea4d2f4af1062f222)
adds checked `Net.Tls*` transport calls and explicit opt-in archive resolution
for Linux x86_64 musl native AOT only. Strict checker and actual Wang CLI-built
static Kiri ELF SHA-256 `5a380f6da613a97fcc8288fab03e743ace13d552d2a6b25c1b5be8683e49eeaa`
validated localhost TLS, in-memory record transfer, bounded windows, guard bytes,
authenticated close-notify/EOF and stale handles; C companion seven groups
still pass. Missing/invalid archives and unsupported targets reject; VM/WBC
return explicit unsupported, ordinary programs ignore TLS archive settings.
See [native TLS API and reproducible evidence](native-tls.md). This still is
not real TCP ingress/egress, a production gateway, H2/H3, Mac/Win bridge,
production-scale sessions or performance evidence.

OpenSpine is a distinct local project with its own plan. It is not a backend
library catalog entry and is not published pending owner visibility approval.
Original rigid 2D animation/mesh/IK work does not establish external Spine
file-format, asset, runtime or editor equivalence.
## 2. Reuse first; avoid duplicate libraries

The current owner repository-name audit returned roughly 95 Wang-named
repositories, including toolchain, client/game and backend work. That count
is an inventory clue, **not** an adoption statistic or a production readiness
metric; check each public repository and current revision separately.

| Backend need | Existing building blocks to reuse |
|---|---|
| HTTP/API server and routes | wang-http, hrouter-wang, wang-service; built-in Net/Http/server/Io/framing; wang-openapi as descriptor generator, not a separate router |
| Data access | wang-mysql, wang-pg, wang-mongo, wang-sqlite, wang-orm, wang-dborm, wang-redis; wang-pool and wang-cache |
| Networking and wire | wang-websocket, wang-grpc, wang-qcp, wang-kafka, wang-bytes, built-in binary/framing/checksum; wang-protobuf, wang-msgpack, wang-bytemsg233 |
| Data/validation/configuration | wang-json, wang-jsonc, wang-jsonpath, wang-json-schema, wang-toml, wang-yaml, wang-ini, wang-validation; built-in Json, jsonwire, yamlconfig, Uri, Flags |
| Security and identifiers | wang-jwt, wang-crypto, wang-kdf, wang-uuid, wang-id; built-in Crypto only where its security contract is verified. Non-CSPRNG UUID randomness is not key or salt material. |
| Reliability and operations | wang-retry, wang-pool, wang-ringbuffer, wang-bloom, wang-guava; built-in sync, timer, heap, datetime, cron; wang-log, wang-otel and wang-prometheus |
| Mail and analytical data | wang-mail, wang-clickhouse; wang-elasticsearch (public main-only); no second HTTP transport or duplicate JSON parser |

Do not create another Redis/cache/ORM/router/logging/metrics library merely
to wrap existing APIs. Create new independent repositories only after search,
scope, dependency and adoption review. Defer RabbitMQ/MQTT/S3 until an actual
product need and secure transport contract exist.

## 3. Production acceptance checklist (ordered by dependency)

### P0 · Integrated Web/game service acceptance (primary owner path)

- [x] Existing server-game-any syntax and native localhost integration:
  exact e09e30c7 (13 VM / 13 native strict; gateway, room lockstep,
  snapshot/rejoin and KV restart/CAS/history). Migration/smoke subset only.
- [ ] One runnable gateway/service composition with actual middleware:
  route/method validation, auth/authorization, bounded request body and
  backpressure, health, graceful shutdown, typed upstream failures and
  redacted diagnostics. Reject missing/expired/forged tokens and wrong
  audience/issuer; keep auth behind verified TLS.
- [x] proxysss-wang initial 32-slot readiness-driven local benchmark at
  exact 5ca0d17/core 8883c00; see wave 3 performance evidence and failure
  history. Public main-only, narrowly measured, no Go-wide parity claim.
- [x] Focused downstream keep-alive/FIFO, async origin connect, Content-Length
  streaming, optional pool and fixed-route admission/counters: exact wave 4
  public stages/isolated Kiri receipts above. No production parity.
- [x] Strict bare chunked event-mode request/response relay: exact source
  056c304, Mac 18/18 VM/native and native smoke, actual isolated Kiri 300 KiB
  directional/negative receipts above; unsupported chunk extensions/trailers
  fail closed, serial TE rejects, no full throughput regression.
- [ ] Broader reverse-proxy runtime and performance acceptance: expanded
  explicitly bounded trailer/extension policy where justified, sustained
  mixed keep-alive/streaming/pool workloads
  with cancellation and slow-peer recovery, comprehensive ingress routing,
  auth and observability, TLS, HTTP/2 and HTTP/3 when justified; real remote
  origins, graceful drain/reload and reproducible resource boundaries.
- [ ] Extend room/lockstep with bounded queues, tick ordering, replay/rejoin/
  snapshot, disconnect/restart, explicit room ownership and stale-owner
  rejection. Use a tiny deterministic multi-client run. No competing generic
  game server; current in-memory room ownership is not horizontally durable.
- [ ] Connect actual typed bound DB transactions (no SQL interpolation)
  with real Redis lease/fence and persistent state. Expire and reacquire
  lease, enforce greater fencing token at the downstream store, reject
  stale writer, recover on restart, verify transaction rollback.
- [ ] Connect one broker adapter with stable event IDs and deduplicated
  delivery. Lost/repeated acknowledgment and restart must not repeat
  state mutations. Broker delivery or a Redis claim alone does not guarantee
  exactly-once business effects; document durable transaction boundaries.
- [ ] Each module owns manifest, dependency constraints/lock, exact
  compiler/library versions, API/ABI compatibility and reproducible
  build/test command. Exercise Git root/subdirectory modules, local/private
  dependencies, configurable shared cache, offline install and dependency
  conflict reporting. Packaging requires an actual verified release.
- [ ] High-value Java/Go-style backend gaps: finish existing typed validation,
  dependency/config lifecycle, transaction/pool ownership, cache, clocks/
  cancellation, retry and structured logging first. Keep pool/thread ownership,
  cancellation and resource cleanup explicit.
- [x] IdPool duplicate release and bounded single-owner generation-token
  leases: exact wang-pool 7ad1f46, 8 VM / 8 native. Supersedes the earlier
  source-audit candidate at 8dc7afb. Raw IDs remain ABA-unsafe, so do not
  infer safe concurrent pool ownership from this result.
- [ ] Integrate game telemetry with bounded event-count/byte batches, stable
  event schema/IDs, redaction, queue/drop policy, replay deduplication and
  small ClickHouse insert/query receipt; validate CSV projections and batch
  limits using tiny fixtures, not giant files.

### P0-A · Host networking, ownership and security

- [x] Initial native TCP progress, recoverable IPv4 and caller-owned
  readiness/window foundations: exact 705abe71, 3ff4e547 and 8883c00,
  focused Mac VM/native and static Kiri x64 receipts. Win64 cross-link only.
- [x] Initial asynchronous TCP lifecycle, scoped shared cancellation and
  bounded monotonic deadline tokens: a21cc046, 571cfdb1, c8ab413.
  Focused Mac/actual WBC and static Kiri receipts in wave 4; Win cross-link
  only. This is not parked I/O readiness or a general task scheduler.
- [ ] Go-like general runtime scheduler: actual parked task suspension on
  socket readiness/timer, cancellation with stale completion rejection,
  M:N scheduling/bounded concurrent queues, DNS and deadline integration.
  Measure fairness, task allocation, wake-up latency, scheduler/descriptor
  lifecycle and long-lived resource recovery with tiny workloads. Adopt
  native epoll/kqueue/IOCP only when actual scalability workloads show
  portable O(n) readiness is limiting; no general scheduler parity claim.
- [ ] Unify VM/native/WBC error handling for bounded binary TCP/UDP, maximum
  wire length before allocation, full writes, fragmented reads, EOF and
  explicit idempotent close. Transport failures must return a documented
  typed result at the public boundary, not panic or silently return an empty
  default. Audit owner transfer, cancellation and cleanup paths.
- [ ] Add a monotonic absolute deadline contract for DNS, initial connect,
  read/write and total operation; reject timeouts without leaking sockets or
  reusing desynchronized streams. Test fragmented frames, partial writes,
  close race and timeout using small deterministic local peers.
- [ ] Provide audited TLS through the host boundary (certificate trust,
  hostname verification, TLS minimum policy, CA injection and ALPN where
  needed). Verify valid/expired/untrusted/wrong-host cases using disposable
  local certificate fixtures. No insecure fallback or disabled verification.
  Current source audit: VM/--service uses reqwest/rustls HTTP/1 and HTTP/2,
  quinn/HTTP/3 host path; Sys.Http2Listen TLS 1.3 ALPN and HTTP/3 fixture are
  host/service evidence, not native AOT, and stdlib docs reject AOT HTTPS.
- [x] Isolated opt-in static Rustls C-ABI feasibility probe: 693fcbb9,
  actual assertion-enabled Kiri proof corrected by 1eaa1550. Not integrated into
  Wang native AOT or the default build.
- [x] Initial checked Wang-native context/session interface, concrete byte
  windows and opt-in x64 musl C-ABI/archive link, in-memory TLS gate: ab80d74c.
  VM/WBC explicitly unsupported; all other targets reject.
- [ ] Implement real TLS ingress/egress over nonblocking socket readiness with
  cancellation/deadlines and bounded backpressure. Verify certificate
  trust/SNI/ALPN, credential lifecycle, checked ownership and teardown,
  license/SBOM review; Windows COFF and Mac native link/run separate.
  HTTP/2 and HTTP/3 interoperability use established protocol stacks only.
  No homemade cryptography or production claim from the feasibility probe.
- [ ] Establish CSPRNG and secure credential/secret retrieval/redaction; current bounded OS entropy API [Crypto.SecureRandomBytes](secure-random.md) actual Mac VM/WBC/native and Linux x64 native, Win64 linked only; credential retrieval/redaction and other target gates remain separate.
  never derive salts, session tokens or keys from replay/UUID helpers unless
  explicitly audited cryptographic randomness is guaranteed. Use established
  crypto primitives; do not invent encryption/authentication. Verify no
  credentials in traces, URLs, errors, fixtures or checked-in files.
- [ ] Establish per-backend capability flags and exact resource lifetime
  receipts: host service VM mode vs stock published CLI vs native/WBC/Web.
  Exporters must reject unsupported capabilities rather than silently degrade.

### P0-B · Production service and data plane

- [ ] HTTP: share one byte-safe framing layer, streaming bounds, absolute
  deadlines, redirects with origin-sensitive authorization, connection
  lifecycle, gzip/range interaction and invalid request/response rejection.
  Connect hrouter-wang group/middleware to the HTTP service with an explicit
  dispatch contract; use OpenAPI descriptors for request/response schema.
- [x] MySQL wire subset on actual MariaDB 11: exact f3417e0, isolated VM 1/1; native-password synthetic credentials, SELECT/create/Unicode insert/find/drop and exact 300 affected rows. No Oracle MySQL/TLS or native live result.
- [x] MySQL one-shot prepared DML and transaction subset: 614aefe, 6 VM /
  6 native strict ownership, actual MariaDB11 VM 1/1; text/int64/bool/NULL,
  exact parameter count, commit/rollback/disconnect rollback and error recovery.
- [ ] MySQL: binary result sets and typed row decoding (including NULL/empty),
  safe pooling/cached handles, modern SHA-2 auth and TLS; real service test
  on native and Oracle MySQL as separate wire compatibility evidence.
- [x] PostgreSQL 16 wire fixture: exact ac59db7, isolated VM 1/1; trust startup and extended-query frame exchange, injected-looking UTF-8 bound separately, NULL vs empty retained. No SCRAM/TLS or native live result.
- [x] PostgreSQL connected bound-query and transaction subset: 64556c6,
  11 VM / 11 native; actual PG16 live 2 VM / 2 native, trust startup only.
  Bound UTF-8/NULL, rollback/error recovery.
- [ ] PostgreSQL: authenticated startup/SCRAM/TLS, complete SQLSTATE and
  typed binary result semantics, statement/pool lifecycle, malformed and
  remote/disconnected paths.
- [ ] SQLite: preserve exact bound arguments, transaction and rollback
  semantics; validate Service-only host boundary, migration/backup and
  explicit non-native limitations. Do not label the current wrapper a
  general native database FFI driver.
- [ ] ORM: use actual driver binding with typed values; never manual
  interpolation. Provide common typed query result and explicit driver
  adapter, checked identifier metadata, rollback/transaction ownership,
  migrations with explicit version/checksum and no implicit destructive
  DDL. Keep wang-dborm's pool boundary if useful; do not duplicate an ORM.
- [x] Redis: exact 47dd823 disposable cached redis:7-alpine Kiri VM smoke 1/1 (SET/GET/EXISTS/DEL/INCR/hash; dynamic port, no host volume).
- [x] Redis lease/fencing and claim-once subset: 4f270a1, 10 VM / 10 native,
  actual Redis 8.0.2 live 3 VM / 3 native; single-primary, stale token and
  full-width fence. Downstream enforcement remains open.
- [ ] Redis: extend real local RESP2 server tests for binary data, nil/empty,
  authentication over verified private transport, correct pipelines and
  transaction semantics only when enabled. Retain checked framing, avoid
  claiming cluster support until tested.
- [x] MongoDB: exact 9e68287 cached MongoDB 7 ARM64 Kiri live VM 1/1; Ping/Insert/Find, Unicode and negative extrema. Initial health-gate blocker superseded (root cause unknown); auth/TLS/native not tested, owned container/temp cleaned.
- [ ] MongoDB: authenticated OP_MSG, bounded typed BSON and cursor lifecycle,
  server errors and recovery. Run tiny live local CRUD/cursor fixture.
- [x] ByteMsg233 scalar golden parity at e8300337, exact pinned Go encoder and decoder each 1/1, Wang VM/native each 9/9. Not whole-schema parity.
- [ ] Protobuf and ByteMsg233: maintain canonical wire representations,
  typed errors, UTF-8, unknown fields and independent cross-language golden
  vectors (Go/Rust/TypeScript where appropriate). Protobuf schema/codegen
  and gRPC descriptor integration are separate from codec success.
- [ ] Compose one real bounded game backend sample: HTTP route, validation,
  actual bound SQL persistence, optional cache, structured error, health,
  metrics, clean shutdown. Test with small local data; no large production
  database or cloud infrastructure required.

### P1 · Messaging, observability and distributed operation

- [ ] NATS: public main verified; release qualification and real local
  Core broker handshake/publish/subscribe/request-reply, reconnect/lifecycle,
  auth/TLS, bounded consumers, backpressure and cancellation. JetStream is
  separate durable-message functionality, not a Core NATS synonym.
- [ ] Kafka: broker negotiation, typed produce/fetch results, partition
  routing, groups/heartbeat/rebalance/offset commit, TLS/SASL, retry semantics
  that never duplicate non-idempotent writes. Validate localhost broker
  fixture with explicit lifecycle and low resources.
- [ ] Jobs: public main verified; define a durable queue adapter over
  one existing store/broker, preserve idempotency keys, lease/token ownership,
  expiry, retry limits and recovery; include concurrent claims, crash/restart
  and poison-job handling. Keep the in-memory implementation explicitly
  single-owner and separate.
- [ ] Configuration: public main verified; compose existing parsers with
  schema/typed conversion, allowlisted host env injection, immutable layered
  snapshots, validation and redacted diagnostic paths. Do not duplicate
  JSON/TOML/YAML parsers or add automatic full-environment collection.
- [ ] gRPC/WebSocket/QCP: use bounded common transport. Actual third-party
  gRPC interoperability with TLS/ALPN, statuses/deadlines/streaming; verified
  WebSocket upgrade, fragmentation, ping/pong and close; QCP production
  congestion/fragmentation/session semantics only when contract and tests
  exist. Distinguish existing codec/h2c/stop-and-wait receipts.
- [ ] Observability: connect wang-log structured sinks, wang-prometheus pull
  endpoint and wang-otel metrics/spans/trace context to real service
  middleware, bounded queues, batch exporter, redacted errors, TLS collector,
  deterministic local fixture. No high-cardinality/secret tags, unbounded
  metric names, or unverified performance claims.
- [ ] Deployment: reproducible pinned manifests and lockfiles, readiness and
  health endpoints, graceful stop, bounded memory/resources, versioned
  compatibility and migrations. Use local compose/Kiri as appropriate; no
  dependency on paid CI or external service for default smoke.

### P2 · Analytical APIs and optional infrastructure

- [ ] ClickHouse: real authenticated tiny table fixture; verify HTTP/typed
  binding result types, late errors and TLS/redirect boundaries. Add bounded
  streaming and pooling only if real workload requires it.
- [ ] Elasticsearch: public main verified; real small local authenticated
  cluster fixture with TLS, safe API key/header handling, typed result/error,
  bounded pagination and bulk. Use common HTTP once its security/framing
  contract is complete; avoid a second divergent HTTP stack.
- [x] OpenAPI flat request/response schema and security descriptor subset:
  b940b1a, 9 VM / 9 native; six pinned dependency ownership diagnostics
  remain, not strict closure or runtime authorization.
- [ ] OpenAPI: components/ref resolution, expanded schema binding and router
  adapter; strict dependency ownership, independent OpenAPI validator and
  deterministic golden document. Keep generator a descriptive contract,
  not a security middleware or automatic runtime API implementation.
- [ ] Consider RabbitMQ/MQTT/S3, advanced search, stream/consumer groups,
  distributed job durability only after measurable demand and P0 security/
  transport gates. Do not implement broad protocol surfaces solely for
  catalog counts.

### Separate AI-native developer tooling / optional service protocol

- [x] Initial checked agent context query exact core 898c109:
  wang refactor context . --file Main.wang --at-byte 42 --max-usages 16
  --max-source-bytes 4096 [--expect-snapshot SHA].
  JSON format wang-refactor-context/1 exposes exact UTF-8 ranges, excerpts,
  source hashes, snapshot-specific symbol ID, total and omitted usages;
  stale/unsupported query rejects without executing or writing code.
  Same snapshot/symbol guards pin rename preview. Limits: 64 local source
  files/4 MiB, single file 1 MiB, 2,047 proven direct calls, default/max
  16/64 call excerpts, 4,096/32,768 decoded source bytes, 512 per caller.
  JSON metadata/escaping not included in source byte budget.
- [ ] Extend persistent checked indexing with measured incremental cache
  invalidation/hits, cross-package/method/generic contexts, bounded batched
  diagnostics and verified edit previews, affected verification and debug/
  coverage evidence pinned to source snapshots. Reuse CLI/LSP contracts.
- [ ] Keep optional AI provider SDK independent of compiler/game server:
  actual transport streaming, explicit caller-authorized tools, deadline/
  cancellation, bounded input/output and credentials redaction with local
  fixtures. No paid external API or automatic tool execution requirement.

## 4. Local evidence, release and documentation gates

- [ ] For every active independent library, pin its actual public commit (or
  record local-only), dependency lock and compiler revision. Maintain its
  own source, tests, README, license and versioning; no nested copies inside
  the language repository, no forced upstream visibility changes.
- [ ] Migrate all first-party examples, tests, generators and dependencies to
  current Wang syntax (`const` immutable binding, `var` mutable,
  PascalCase annotations such as `@Test`, English-first identifiers and
  comments, explicit condition parentheses). Publish migratable changes on
  independent main branches only through their verified scope. Keep intentional
  localized data and Unicode tests. Early fixtures using `var` for source
  compatibility are not proof of immutable semantics.
- [ ] Add deterministic bilingual HTML API generation for every module using
  compiler-derived declaration signatures/stable IDs and curated bilingual
  metadata. Structural labels may provide a usable preview but missing
  semantic prose remains explicit. Core example: [API generator guide](api/README.md)
  and [127adf63](https://github.com/neko233-com/wang-lang/commit/127adf63):
  34 standard-library packages, 1,035 source declarations, 18 curated
  bilingual descriptions, 1,017 structural-only. Host primitive and external
  package inventories remain separate. Generated pages/tests are not evidence
  of GitHub Linguist adoption; upstream grammar/usage/sample/license approval
  is tracked separately. The current [Wang VS Code grammar](https://github.com/neko233-com/wang-vscode/commit/9a30c98be4e89a527dc03d5120cbcf9c3b451cdb) is pinned in `editors/vscode`, with 21 TextMate/Oniguruma tests and the official grammar compiler passing. The existing [Linguist PR #8446](https://github.com/github-linguist/linguist/pull/8446) now points to the updated [contribution head](https://github.com/neko233-com/linguist/commit/4be403d6fd58061fd14ab6b8c14935aeb3e5dcf5); the full Ruby suite was not rerun for this head. PR-body editing was unavailable to the current non-author account; author edit and upstream review/deployment remain pending. No claim of language acceptance. Mark only generated API HTML/search output as Linguist-generated; do not exclude real Wang source or curated metadata.
- [ ] Keep module coverage independent: compile, offline/golden vectors,
  loopback transport, real broker/database, VM/native/WBC, and target
  platform receipts. Track the exact mode, counts, skips, revision,
  compiler, service version, bounded resource usage and exposed limitations.
  A mocked socket, public tag or platform cross-build does not substitute for
  real service proof. No production-ready claim from offline tests.
- [ ] Prefer incremental compile and focused affected tests in each batch;
  run combined full regression only after features land. Use local Windows
  and Kiri Linux x64 gates according to the main plan, plus existing Mac
  development receipts; do not trigger GitHub Actions to replace local CI.
  Mobile/console acceptance is a separate decision. Use tiny fixture data
  and streaming-bound tests rather than generating hundreds of GB.
- [ ] Preserve shared compiler and dependency caches. Each test invocation
  owns unique bounded scratch directories and processes; stop only its own
  processes, keep necessary receipts and clean attributable temporary files
  after exit. Avoid full-disk scans, deleting shared caches or altering other
  engine/compiler instances.
- [x] Owner-approved six public main-only sources verified: wang-nats,
  wang-elasticsearch, wang-config, wang-jobs, wang-ai and proxysss-wang;
  exact pins and test boundaries above. No tags, release, CI run or deploy
  created through publication. Previously public OpenAPI and ClickHouse
  receipts remain recorded.
- [x] Catalog main-only schema migration: the old preflight hardcoded 27 rows
  and required a nonempty public tag. The current catalog has 43 external rows
  (seven verified main-only libraries added); source admission distinguishes
  tagged, exact published_main and local-only rows, with independent reviewed
  commit pins. Public main-only controls must match the catalog commit.
  7/7 exact remote default main SHAs verified and existing small preflight
  fixture suite passed (8 tests, including 5 catalog tests). Sync clones/pulls
  floating branches rather than pin checkout; no full Windows source gate,
  library test rerun or tag. Proxy app excluded from the library catalog.
- [ ] Reconcile central `libraries/libraries.json`, library README, current
  capability docs and sync/verify targets only with verified public repos
  and pins. Mark local-only separately; no fabricated releases or tags.
  Reconcile obsolete catalog statements against live repo docs and exact
  pinned revisions. Publish stable reviewed main commits in stages, and
  record separate feature/validation/platform progress against real checklist
  gates rather than arbitrary percentages.

**Next batch:** grow the shared Go-like runtime contract beyond current
async connect, structured cancellation and deadline tokens: actual parked
readiness/timer suspension, bounded M:N scheduling, DNS, cancellation
lifecycle and transport scalability. Extend strict bare chunked acceptance
only where justified; qualify sustained mixed keep-alive/streaming/pool/rate
workloads; build real nonblocking TLS ingress/egress on the checked x64 musl
native AOT bridge before newer protocols, then qualify VM/WBC and platforms. Extend
server-game-any Web/game P0 with authenticated routing,
observability, connected typed DB transactions, Redis-fenced state and
message dedup. Complete high-value validation/pool/telemetry gaps in parallel;
prefer small reproducible end-to-end receipts over standalone wrappers.
Independent AI CLI/index and schema/golden-vector work can proceed without
claiming P0 closed. Track feature, validation and platform evidence separately;
stage verified source pins, not imaginary release tags.


### Canonical backend main snapshots (2026-12-29)

These exact source revisions were verified on the Mac arm64 current canonical
Wang compiler, using the targeted strict VM and native library test suites.
The catalog now contains 45 rows. Covered older tagged repositories select the
new exact main snapshot for source admission; historic tags are unchanged.
This is a reviewed source pin and scoped test record, not a release tag,
folded cross-platform gate, performance claim or full production sign-off.
There were 139 cases per lane across the 14 changed libraries, plus read-only
Config 5/5 and AI 8/8 per lane. The separate current MySQL fixture passed both
VM and standalone native AOT against fresh disposable MariaDB 11.8.10 instances
(384 MiB/one CPU, dynamic loopback port). Earlier live-service receipts remain
separate. gRPC is not a current canonical acceptance: its pinned JSON tag still
uses legacy declarations; an existing local JSON ownership/parser rewrite
was left untouched.

| Library / verified main pin | Strict VM / native | Boundary |
|---|---:|---|
| [wang-nats ce43f5a](https://github.com/neko233-com/wang-nats/commit/ce43f5a6b7bfdc7a03e8a52c6a1bd1d00489abb8) | 10 / 10 | Bounded synchronous Core NATS client with 8 KiB carry and binary-safe frames; local TCP peer only, no real broker, TLS/auth or JetStream. |
| [wang-mysql 7efb614](https://github.com/neko233-com/wang-mysql/commit/7efb614a481863119a04931adbb7521dcbaf968b) | 6 / 6 | MySQL text queries, SQL builders, one-shot prepared DML and transactions; real MariaDB VM/native fixture, no binary result sets, Oracle MySQL or TLS. |
| [wang-pg b77bfee](https://github.com/neko233-com/wang-pg/commit/b77bfee9be3ae77c27917940c68325a1e2414f1c) | 11 / 11 | PostgreSQL simple and bound extended queries, local trust sessions and transactions; SCRAM vectors only, no authenticated remote or TLS. |
| [wang-redis 11440a7](https://github.com/neko233-com/wang-redis/commit/11440a708226c9d07c1aa769a7b1ea3dab8c37c8) | 10 / 10 | RESP2 client and single-primary lease/fencing/idempotency; no TLS, cluster or automatic failover. |
| [wang-mongo b111274](https://github.com/neko233-com/wang-mongo/commit/b111274d1e382d21f7f2a6a6bb8c712b62cf6b84) | 4 / 4 | Signed BSON values and plaintext MongoDB OP_MSG client, correlation checks; no TLS/SCRAM/cursor management. |
| [wang-kafka 9cfdb55](https://github.com/neko233-com/wang-kafka/commit/9cfdb5533378f61930b651218ca58e29d3bc54b0) | 17 / 17 | Bounded TCP Kafka v2 record batches, durable produce and typed fetch; loopback wire proof, no real cluster/TLS/idempotent producer. |
| [wang-http b416691](https://github.com/neko233-com/wang-http/commit/b416691093e26ec7a33461a2564acf5c4e35e32e) | 26 / 26 | HTTP client loopback transport, server response/router helpers, strict framing and same-origin redirects; no TLS or complete production server. |
| [wang-websocket 2528507](https://github.com/neko233-com/wang-websocket/commit/2528507e7c446e77e8528594f1727f3070dac65a) | 7 / 7 | RFC 6455 handshake key, role-aware frame codec, fragmentation and UTF-8 validation; no production transport/session. |
| [wang-orm a6919c7](https://github.com/neko233-com/wang-orm/commit/a6919c7ea70678f3691739544f9c15e9ba4ba086) | 9 / 9 | Metadata SQL builders, add-only migrations and bound statement descriptors; no live DB transaction adapter or relational mapping. |
| [wang-otel 4cc0d61](https://github.com/neko233-com/wang-otel/commit/4cc0d61ee8d0d4ed36aa3526a57a5bcda2480e8c) | 11 / 11 | OpenTelemetry metrics/spans, exact Int64 OTLP JSON and loopback HTTP export; no real collector/TLS. |
| [wang-prometheus fce62f9](https://github.com/neko233-com/wang-prometheus/commit/fce62f96c9803e8abb5b0cbee929ee320b492c31) | 11 / 11 | Prometheus registry, deterministic families/histograms and scrape response; offline scrape-response test, no distributed collection. |
| [wang-bytes 44e15f7](https://github.com/neko233-com/wang-bytes/commit/44e15f7b388dbb69010033fe22d0ef0464b548de) | 1 / 1 | Pure Wang hex byte readers/writers with signed and unsigned endian helpers. |
| [wang-protobuf 804bfc3](https://github.com/neko233-com/wang-protobuf/commit/804bfc3f65f86f2b2292c3a4b2f49edf7e25feae) | 9 / 9 | Proto3 wire codec, full unsigned/signed bit preservation, malformed wire rejection; dependency locked at canonical wang-bytes commit, no schema compiler. |
| [wang-jobs dffe464](https://github.com/neko233-com/wang-jobs/commit/dffe464d843431ff461396d123cc2dc33677598a) | 7 / 7 | Single-owner memory queue with lease heartbeat, fencing tokens, idempotency and retry limits; no durable/distributed scheduler. |

Outstanding: canonical gRPC and JSON dependency reconciliation, real NATS/Kafka
service testing, authenticated and encrypted transport, distributed/durable jobs,
full cross-platform and production gates. No new release tags or GitHub Actions.

## New six-library first-stage expansion (2026-12-29)

All six user-requested new packages are publicly published with exact first-stage evidence, not production-complete: `wang-kcp` controlled reliable UDP/C interop, `wang-s3` signed object/range policy, `wang-hdfs` bounded WebHDFS metadata/allowlisted reads, `wang-spark` typed monitoring, `wang-doris` strict Stream Load receipt, `wang-flink` monitoring and explicit SQL Gateway v2 paging. Current catalog 52 external rows: 19 historically implemented, 33 partial. Exact source pins, test evidence, independent peer scope and manual Agent skill receipts in [libraries.md](libraries.md), [catalog](../libraries/libraries.json) and [skill receipts](library-agent-skill-receipts.json).

- [x] Public first-stage source, reviewed manual skill/AGENTS, tiny VM/native and independent peer proof for all six.
- [ ] Real middleware/cloud cluster acceptance where appropriate, explicit TLS/auth and production backpressure/fault/operational acceptance. No large downloads or real external credentials by default.
- [x] Actual exact cold MySQL/PG verified TLS1.3 native children and independent committed typed rows; separately actual synthetic game event Redis Streams at-least-once + PG transactional receipt/effect reconciliation (two deliveries, one effect per lane), [reproducible fixture](examples/streams-pg-match-receipt/README.md).
- [ ] General process-crash/HA, broader SQL dialect/driver support, remote production deployment and other platform proof remain separate.
