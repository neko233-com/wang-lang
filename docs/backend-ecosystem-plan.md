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

## 1. Verified work and publication status

The public repositories below have the specified main commits. Verification
counts are the repository's recorded local Wang 1.0.9 macOS arm64 receipts
unless expressly stated otherwise; a VM/native unit receipt does not imply
network execution in both backends or a real database server. No new release
tag, production benchmark, or cross-platform receipt is inferred from a push.
The Redis, MariaDB, PostgreSQL and MongoDB live VM receipts used exact isolated
cached containers and small local temporary fixtures; owned container/temp cleanup
was verified. No native real database run, TLS, remote service, or production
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

### Local implementations, not published in this snapshot

These local commits are complete within their stated narrow scopes and await
repository visibility/publication approval. Do not add remote URLs, fake tags,
dependency hashes, or list them as downloadable. The public catalog should
only be updated after their actual repository visibility, main SHA, manifest,
license, and verified dependency route have been checked.

| Name / local commit | Implementation and local receipt | Boundary |
|---|---|---|
| wang-nats `f9a90a8` | Binary-safe synchronous Core NATS CONNECT/INFO/PING/PONG, PUB/SUB/UNSUB, bounded MSG and dedicated request/reply. 8 VM / 8 native tests with local TCP mock. | No real NATS broker, TLS/auth/NKey, headers/HMSG, JetStream, reconnect, async dispatch, or production backpressure. |
| wang-config `fbd3f96` | Deterministic flat config layers: defaults → file → allowlisted supplied environment snapshot → explicit overrides. Typed int/bool/string and redacted fixed diagnostics. 5 VM / 5 native tests. | No actual environment I/O, nested schema, encryption or full parser replacement; raw config remains sensitive. |
| wang-jobs `d480500` | Single-owner in-memory scheduler: deterministic ordering, idempotency, leases, stale-token rejection, retry limits and explicit forgetting. 5 VM / 5 native tests. | No Redis, storage, recovery, distributed consumer coordination, cross-task safety, or host clock. |
| wang-elasticsearch `b57aed1` | Bounded plaintext HTTP/JSON Get/Index/Search; percent-encoded IDs, checked framing and object/size limits. 6 VM / 6 native tests with local TCP peer. | No real cluster, TLS/credentials, redirects, streaming bulk, pooling, compression or production timeout/retry contract. Modern defaults require TLS/auth. |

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
| Mail and analytical data | wang-mail, wang-clickhouse; wang-elasticsearch local candidate; no second HTTP transport or duplicate JSON parser |

Do not create another Redis/cache/ORM/router/logging/metrics library merely
to wrap existing APIs. Create new independent repositories only after search,
scope, dependency and adoption review. Defer RabbitMQ/MQTT/S3 until an actual
product need and secure transport contract exist.

## 3. Production acceptance checklist (ordered by dependency)

### P0-A · Host networking, ownership and security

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
- [ ] Establish CSPRNG and secure credential/secret retrieval/redaction;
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
- [ ] MySQL: actual typed prepared statement and bound parameters, SQL NULL
  distinct from empty value, safe pooling, transaction rollback/close,
  modern SHA-2 auth and TLS. Test one real disposable server using random
  local-only credentials and a tiny insert/query/update/delete fixture;
  check same client/statement against VM and native.
- [x] PostgreSQL 16 wire fixture: exact ac59db7, isolated VM 1/1; trust startup and extended-query frame exchange, injected-looking UTF-8 bound separately, NULL vs empty retained. No SCRAM/TLS or native live result.
- [ ] PostgreSQL: execute existing extended frames over a connected client;
  verify startup/SCRAM/SQLSTATE, typed parameter/nulls, command boundaries,
  transaction rollback and pool. Exercise small actual server fixture,
  including errors and malformed/disconnected paths.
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

- [ ] NATS: after publication approval, tag verified revision; real local
  Core broker handshake/publish/subscribe/request-reply, reconnect/lifecycle,
  auth/TLS, bounded consumers, backpressure and cancellation. JetStream is
  separate durable-message functionality, not a Core NATS synonym.
- [ ] Kafka: broker negotiation, typed produce/fetch results, partition
  routing, groups/heartbeat/rebalance/offset commit, TLS/SASL, retry semantics
  that never duplicate non-idempotent writes. Validate localhost broker
  fixture with explicit lifecycle and low resources.
- [ ] Jobs: after publication approval, define a durable queue adapter over
  one existing store/broker, preserve idempotency keys, lease/token ownership,
  expiry, retry limits and recovery; include concurrent claims, crash/restart
  and poison-job handling. Keep the in-memory implementation explicitly
  single-owner and separate.
- [ ] Configuration: approve publication; compose existing parsers with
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
- [ ] Elasticsearch: after publication approval, real small local authenticated
  cluster fixture with TLS, safe API key/header handling, typed result/error,
  bounded pagination and bulk. Use common HTTP once its security/framing
  contract is complete; avoid a second divergent HTTP stack.
- [ ] OpenAPI: request bodies, components/ref resolution, security metadata,
  schema binding and router adapter; independent OpenAPI validator and
  deterministic golden document. Keep generator a descriptive contract,
  not a security middleware or automatic runtime API implementation.
- [ ] Consider RabbitMQ/MQTT/S3, advanced search, stream/consumer groups,
  distributed job durability only after measurable demand and P0 security/
  transport gates. Do not implement broad protocol surfaces solely for
  catalog counts.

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
  and [127adf63](https://github.com/neko233-com/wang-mig/commit/127adf63):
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
- [ ] Reconcile central `libraries/libraries.json`, library README, current
  capability docs and sync/verify targets only with verified public repos
  and pins. Mark local-only separately; no fabricated releases or tags.
  Reconcile obsolete catalog statements against live repo docs and exact
  pinned revisions. Publish stable reviewed main commits in stages, and
  record separate feature/validation/platform progress against real checklist
  gates rather than arbitrary percentages.

**Next batch:** resolve P0-A recoverable transport/TLS/deadline/secret
contracts, then live MySQL/PostgreSQL/Redis and the minimal bound-ORM/HTTP
service composition. Work that does not depend on those contracts
(e.g. schema descriptors, protobuf golden vectors and deterministic docs)
can proceed in parallel without claiming the blockers are closed.
