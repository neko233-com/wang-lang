# Official libraries

Wang delivers official capability through two channels.

**Implementation policy:** Built-in libraries must be implemented in Wang, not as thin wrappers over a host-language library. Official second-party libraries and new tools are written in Wang as well. Rust provides the production compiler, runtime and minimal host primitives; Linux targets static musl. See the [long-term architecture decision](implementation-policy.md).

Future libraries (Postgres, ORM, MongoDB, Kafka client, message queues) and their
blocking prerequisites are planned in
[`library-roadmap.md`](./library-roadmap.md).

## 1. Built-in packages

Built-in packages are embedded in the compiler and VM with `include_str!`. They
are imported like any module but require **no `wang.toml` dependency**, and the
same Wang source is used by the interpreter, native AOT, Wasm bundles, and
`.wanglib` archives.

The built-in packages share the workspace version. The historical 34-package audit marked those 34 `implemented`; all 350 direct cases passed on each interpreter, native AOT and WBC on macOS arm64. The current [catalog](../libraries/libraries.json) has 35 registered packages (34 existing plus optional `tlsraw`, currently partial and explicit native Linux x64 TLS capability only). Pure tlsraw policy import passes VM/native/WBC without any TLS link; actual new shared-pump database gates remain pending. This is not a new full standard-library audit. See the [historical audit](builtin-package-audit.md) and [platform capabilities](platform-capabilities.md).
Wasm is experimental. External packages have separate release checks.

| Package | Import | Source | Tests |
|---|---|---|---|
| [baseenc](./baseenc.md) | `import baseenc;` | [BaseEnc.wang](../crates/wang-core/stdlib/BaseEnc.wang) | [BaseEnc.test.wang](../crates/wang-core/stdlib/tests/BaseEnc.test.wang) |
| [jsonwire](./jsonwire.md) | `import jsonwire;` | [JsonWire.wang](../crates/wang-core/stdlib/JsonWire.wang) | [JsonWire.test.wang](../crates/wang-core/stdlib/tests/JsonWire.test.wang) |
| [csvbytes](./csvbytes.md) | `import csvbytes;` | [CsvBytes.wang](../crates/wang-core/stdlib/CsvBytes.wang) | [CsvBytes.test.wang](../crates/wang-core/stdlib/tests/CsvBytes.test.wang) |
| [png_compressed](./png-compressed.md) | `import png_compressed;` | [PngCompressed.wang](../crates/wang-core/stdlib/PngCompressed.wang) | [PngCompressed.test.wang](../crates/wang-core/stdlib/tests/PngCompressed.test.wang) |
| [ticktrace](./ticktrace.md) | `import ticktrace;` | [TickTrace.wang](../crates/wang-core/stdlib/TickTrace.wang) | [TickTrace.test.wang](../crates/wang-core/stdlib/tests/TickTrace.test.wang) |
| [zlib](./zlib.md) | `import zlib;` | [Zlib.wang](../crates/wang-core/stdlib/Zlib.wang) | [Zlib.test.wang](../crates/wang-core/stdlib/tests/Zlib.test.wang) |
| [checksum](./checksum.md) | `import checksum;` | [Checksum.wang](../crates/wang-core/stdlib/Checksum.wang) | [Checksum.test.wang](../crates/wang-core/stdlib/tests/Checksum.test.wang) |
| [utf8](./utf8.md) | `import utf8;` | [Utf8.wang](../crates/wang-core/stdlib/Utf8.wang) | [Utf8.test.wang](../crates/wang-core/stdlib/tests/Utf8.test.wang) |
| [uri](./uri.md) | `import uri;` | [Uri.wang](../crates/wang-core/stdlib/Uri.wang) | [Uri.test.wang](../crates/wang-core/stdlib/tests/Uri.test.wang) |
| [csvstream](./csvstream.md) | `import csvstream;` | [CsvStream.wang](../crates/wang-core/stdlib/CsvStream.wang) | [CsvStream.test.wang](../crates/wang-core/stdlib/tests/CsvStream.test.wang) |
| [heap](./heap.md) | `import heap;` | [Heap.wang](../crates/wang-core/stdlib/Heap.wang) | [Heap.test.wang](../crates/wang-core/stdlib/tests/Heap.test.wang) |
| [timer](./timer.md) | `import timer;` | [Timer.wang](../crates/wang-core/stdlib/Timer.wang) | [Timer.test.wang](../crates/wang-core/stdlib/tests/Timer.test.wang) |
| [flags](./flags.md) | `import flags;` | [Flags.wang](../crates/wang-core/stdlib/Flags.wang) | [Flags.test.wang](../crates/wang-core/stdlib/tests/Flags.test.wang) |
| [yamlconfig](./yamlconfig.md) | `import yamlconfig;` | [YamlConfig.wang](../crates/wang-core/stdlib/YamlConfig.wang) | [YamlConfig.test.wang](../crates/wang-core/stdlib/tests/YamlConfig.test.wang) |
| [decimal](./decimal.md) | `import decimal;` | [Decimal.wang](../crates/wang-core/stdlib/Decimal.wang) | [Decimal.test.wang](../crates/wang-core/stdlib/tests/Decimal.test.wang) |
| [bigint](./bigint.md) | `import bigint;` | [BigInt.wang](../crates/wang-core/stdlib/BigInt.wang) | [BigInt.test.wang](../crates/wang-core/stdlib/tests/BigInt.test.wang) |
| [soa](./soa.md) | `import soa;` | [Soa.wang](../crates/wang-core/stdlib/Soa.wang) | [Soa.test.wang](../crates/wang-core/stdlib/tests/Soa.test.wang) |
| [soa_float](./soa-float.md) | `import soa_float;` | [SoaFloat.wang](../crates/wang-core/stdlib/SoaFloat.wang) | [SoaFloat.test.wang](../crates/wang-core/stdlib/tests/SoaFloat.test.wang) |
| [binary](./binary.md) | `import binary;` | [Binary.wang](../crates/wang-core/stdlib/Binary.wang) | [Binary.test.wang](../crates/wang-core/stdlib/tests/Binary.test.wang) |
| [binary_float](./binary-float.md) | `import binary_float;` | [BinaryFloat.wang](../crates/wang-core/stdlib/BinaryFloat.wang) | [BinaryFloat.test.wang](../crates/wang-core/stdlib/tests/BinaryFloat.test.wang) |
| [framing](./framing.md) | `import framing;` | [Framing.wang](../crates/wang-core/stdlib/Framing.wang) | [Framing.test.wang](../crates/wang-core/stdlib/tests/Framing.test.wang) |
| [datetime](./datetime.md) | `import datetime;` | [DateTime.wang](../crates/wang-core/stdlib/DateTime.wang) | [DateTime.test.wang](../crates/wang-core/stdlib/tests/DateTime.test.wang) |
| [cron](./cron.md) | `import cron;` | [Cron.wang](../crates/wang-core/stdlib/Cron.wang) | [Cron.test.wang](../crates/wang-core/stdlib/tests/Cron.test.wang) |
| [cli](./cli.md) | `import cli;` | [Cli.wang](../crates/wang-core/stdlib/Cli.wang) | [Cli.test.wang](../crates/wang-core/stdlib/tests/Cli.test.wang) |
| [stopwatch](./stopwatch.md) | `import stopwatch;` | [Stopwatch.wang](../crates/wang-core/stdlib/Stopwatch.wang) | [Stopwatch.test.wang](../crates/wang-core/stdlib/tests/Stopwatch.test.wang) |
| [fs](./fs.md) | `import fs;` | [Fs.wang](../crates/wang-core/stdlib/Fs.wang) | [Fs.test.wang](../crates/wang-core/stdlib/tests/Fs.test.wang) |
| [io](./io.md) | `import io;` | [Io.wang](../crates/wang-core/stdlib/Io.wang) | [Io.test.wang](../crates/wang-core/stdlib/tests/Io.test.wang) |
| [os](./os.md) | `import os;` | [Os.wang](../crates/wang-core/stdlib/Os.wang) | [Os.test.wang](../crates/wang-core/stdlib/tests/Os.test.wang) |
| [sync](./sync.md) | `import sync;` | [Sync.wang](../crates/wang-core/stdlib/Sync.wang) | [Sync.test.wang](../crates/wang-core/stdlib/tests/Sync.test.wang) |
| [server](./server.md) | `import server;` | [Server.wang](../crates/wang-core/stdlib/Server.wang) | [Server.test.wang](../crates/wang-core/stdlib/tests/Server.test.wang) |
| [png](./png.md) | `import png;` | [Png.wang](../crates/wang-core/stdlib/Png.wang) | [Png.test.wang](../crates/wang-core/stdlib/tests/Png.test.wang) |
| [minstd](./minstd.md) | `import minstd;` | [MinStd.wang](../crates/wang-core/stdlib/MinStd.wang) | [MinStd.test.wang](../crates/wang-core/stdlib/tests/MinStd.test.wang) |
| [hit2d](./hit2d.md) | `import hit2d;` | [Hit2D.wang](../crates/wang-core/stdlib/Hit2D.wang) | [Hit2D.test.wang](../crates/wang-core/stdlib/tests/Hit2D.test.wang) |
| [wav](./wav.md) | `import wav;` | [Wav.wang](../crates/wang-core/stdlib/Wav.wang) | [Wav.test.wang](../crates/wang-core/stdlib/tests/Wav.test.wang) |
| [tlsraw](./native-tls.md) | `import tlsraw;` (explicit optional) | [TlsRaw.wang](../crates/wang-core/stdlib/TlsRaw.wang) | [TlsRaw.test.wang](../crates/wang-core/stdlib/tests/TlsRaw.test.wang) (pure policy only) |

```wang
import datetime;
import cron;
import cli;

fn main() {
    const now = datetime.now();
    Io.Println(now.format("yyyy-MM-dd HH:mm:ss"));
    Io.Println(cron.next("*/15 * * * *", now.to_epoch_ms()));
    Io.Println(cli.bold("wang"));
}
```

The [registry](../crates/wang-core/src/builtin_packages.rs) maps package names to embedded Wang sources.
For `import name;`, the project policy checks the declared package name before
the loader selects the embedded source or a declared dependency. Use a quoted path
for a local file. WBC archives carry the compiled bytecode for their dependencies.

## 2. External libraries

Optional libraries live in **independent Git repositories**, not in `crates/`
and not as Git submodules. The parent repository tracks only the catalog
(`libraries/libraries.json`), the human index (`libraries/README.md`), and the
sync scripts.

This keeps each library free to own its issues, tags, CI, and release cadence
while consumers pin it through `wang.toml` exactly like a Go module.

### Why not submodules

A game project may pin `wang-redis@v0.1.0` while another team tracks `main`. A
submodule records one commit for every consumer and makes switching between
library versions awkward. A plain Git dependency already supports tags,
branches, and local paths, so the parent repository only needs a catalog.

### Catalog

The current machine-readable catalog has 52 rows; use [libraries.json](../libraries/libraries.json) for current publication metadata. The historical rows below retain older descriptions and labels. This table is not a test report. A `local-only` entry may be absent from a checkout. See the verification section for current working-copy evidence; tags do not include unpublished edits.

| Repository | Tag | Status | Interpreter | AOT | Purpose |
|---|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | yes | RESP2 client over TCP: strings, hashes, lists, keys, scan, pipeline, offline RESP codec |
| `wang-cache` | `v0.1.0` | implemented | yes | yes | In-process TTL cache with optional LRU capacity |
| `wang-guava` | `v0.1.0` | implemented | yes | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-orm` | local-only | partial | yes (DDL/CRUD/memory) | yes (DDL/CRUD/memory) | Metadata-driven ORM: entity metadata, DDL, add-only migrations, CRUD SQL, sessions over pg/mysql, raw SQL; no relations or lazy loading |
| `wang-pg` | local-only | partial | yes | yes | PostgreSQL wire client: startup, SCRAM-SHA-256, simple query text results; no TLS or extended protocol |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | partial | partial | Local checkout: SQL builders, MySQL text and prepared queries, transactions; no TLS or full SHA-2 authentication |
| `wang-kafka` | local-only | partial | yes (codec) | yes (codec) | Kafka wire codec: primitives, CRC32C, request frames, record batch v2, response decoding; no TCP client |
| `wang-jwt` | local-only | implemented | yes | yes | JWT HS256 signing, verification, claims helpers, base64url codec |
| `wang-id` | local-only | implemented | yes | yes | Snowflake IDs with injectable clock, rollback clamping, parse helpers, Base62 |
| `wang-csv` | local-only | implemented | yes | yes | RFC 4180 CSV parse/stringify: quoted fields, CRLF, BOM, object rows |
| `wang-mail` | local-only | implemented | yes | yes | MIME message builder (RFC 2047 header, base64 body, dot stuffing) and SMTP commands |
| `wang-prometheus` | local-only | implemented | yes | yes | Prometheus text-format registry: counters, gauges, histograms, labels |
| `wang-bytemsg233` | local-only | partial | yes | yes | bytemsg233 wire subset: varint, zigzag, field header, length-delimited strings/bytes, fixed32/64; no schema compiler or codegen |
| `wang-qcp` | local-only | partial | yes | yes | QCP packet frame codec aligned to qcp-lib-go with CRC32 IEEE; UDP transport, ARQ, session and multi-path blocked |
| `wang-url` | local-only | implemented | yes | yes | URL parse/build, percent escape/unescape and query encoding/decoding |
| `wang-base64` | local-only | implemented | yes | yes | Standard and URL-safe Base64 codec with shape validation |
| `wang-semver` | local-only | implemented | yes | yes | Semantic version parse, compare and validity check |
| `wang-retry` | local-only | implemented | yes | yes | Exponential/linear backoff planning with optional jitter; does not sleep |
| `wang-pool` | local-only | implemented | yes | yes | Generic idle/leased object pool with FIFO handout and idle/leased accounting |
| `wang-ringbuffer` | local-only | implemented | yes | yes | Fixed-capacity overwrite ring buffer, FIFO pop/peek |
| `wang-bloom` | local-only | implemented | yes | yes | Bloom filter, configurable capacity and false-positive rate |
| `wang-validation` | local-only | implemented | yes | yes | Email/URL/phone/numeric/range validators and validation result records |
| `wang-log` | local-only | implemented | yes | yes | In-memory structured logger, levels, derived fields and record formatters |
| `wang-otel` | local-only | partial | yes | yes | OTEL metrics (counter/gauge/histogram) and spans with OTLP-ish JSON serializer; OTLP network export blocked |
| `wang-timeutil` | local-only | implemented | yes | yes | Duration parse/format, leap-year and days-in-month helpers |
| `wang-uuid` | local-only | implemented | yes | yes | UUID shape validation, version/variant inspection and generator wrappers |
| `wang-http` | local-only | partial | yes | yes | Request/response builders, segment router and descriptors; offline-testable, no live socket |

"Implemented" means the listed surface has tests and both the interpreter and
AOT smoke pass. It does not mean every feature in the library's README is
present; `partial` and planned items are stated there.

`libraries/wang-datetime`, `libraries/wang-cron` and `libraries/wang-cli` are
frozen historical mirrors of built-in packages. They are excluded from the
external catalog, from `scripts/sync-libraries.*`, and from
`wang task test-libraries`. New work goes to `crates/wang-core/stdlib/`.

### Consuming a library

Remote tag:

```toml
[dependencies]
redis = { git = "https://github.com/neko233-com/wang-redis", tag = "v0.1.0" }
```

Local checkout during development:

```toml
[dependencies]
redis = { path = "../libraries/wang-redis" }
```

```wang
import cli;
import redis;

fn main() {
    Io.Println(cli.bold("wang"));
}
```

`wang get` resolves transitively and pins commits in `wang.lock`. There is no
private registry and no opaque protocol; any reachable Git server works,
including an intranet Gitea/GitLab.

### Historical first public main-only entries (2026-12-28)

The following seven entries were first verified public, default branch main, with exact
reviewed main commit evidence and no published catalog release tag. The
partial status and partial AOT flag are intentional: scoped macOS VM/native
unit and localhost receipts are not complete production, standalone AOT
smoke, actual service or cross-platform gates. See the
[backend ecosystem plan](backend-ecosystem-plan.md) for specific limits.

| Library / verified main pin | VM / native focused tests | Boundary |
|---|---:|---|
| [wang-nats f9a90a8e](https://github.com/neko233-com/wang-nats/commit/f9a90a8e392439523c86c1d9d8cd450e558d1c4e) | 8 / 8 | Bounded Core NATS localhost peer; no real broker/TLS/auth/JetStream. |
| [wang-elasticsearch b57aed15](https://github.com/neko233-com/wang-elasticsearch/commit/b57aed15c6c6616b69e44dc5a1084aca0ee33801) | 6 / 6 | Plaintext HTTP/JSON local peer; no authenticated cluster. |
| [wang-config fbd3f968](https://github.com/neko233-com/wang-config/commit/fbd3f9688461b2d218fa9f2eadda56f7678ec4c3) | 5 / 5 | Flat typed layers and supplied environment snapshot. |
| [wang-jobs d480500e](https://github.com/neko233-com/wang-jobs/commit/d480500e283bbf55a2c8a9ff81f73e8891920d55) | 5 / 5 | Single-owner in-memory lease/retry scheduler; no durable adapter. |
| [wang-ai f13d6e49](https://github.com/neko233-com/wang-ai/commit/f13d6e4960bde737a708f3a849063a9b1f013e92) | 8 / 8 | Bounded text/tool protocol and SSE; no provider transport or paid calls. |
| [wang-openapi b940b1aa](https://github.com/neko233-com/wang-openapi/commit/b940b1aae1592c752cf517cb68c93cc5f907cc97) | 9 / 9 | Flat request/response and security descriptors; six pinned dependency ownership diagnostics remain. |
| [wang-clickhouse 218f251c](https://github.com/neko233-com/wang-clickhouse/commit/218f251cf208799a64a1af0f92858c465b7f323f) | 7 / 7 | Typed HTTP parameters, TSV batches and local telemetry mock; no actual authenticated service. |

Catalog publication is exclusive: a tagged row has a nonempty tag and no
published_main field; a public main-snapshot row has tag:null, local_only:false
(or omitted) and a nonzero lowercase 40-hex published_main commit; a local-only
row has local_only:true, tag:null and no published_main. The main-only hash is
a snapshot, not a tag or release. Historical tags are not moved or deleted. Existing sync scripts intentionally clone
the floating default branch and optionally fast-forward; they do not check
out the catalog pin. For reproducibility use an explicitly commit-pinned
dependency/lock or independent reviewed checkout. The source preflight accepts
a public main-only control only when the separately approved commit exactly
matches published_main; a tagged control still matches its independently
approved exact commit, not a tag attestation. Source admission and VM/native/
AOT/real-service gates remain independent. No release tags are fabricated.

### Sync

The parent repository does not vendor library contents.

```powershell
# Clone missing repositories; leave existing worktrees untouched.
.\scripts\sync-libraries.ps1

# Fetch and fast-forward existing repositories.
.\scripts\sync-libraries.ps1 -Pull

# Fail instead of warning when a remote is missing.
.\scripts\sync-libraries.ps1 -Strict
```

```bash
./scripts/sync-libraries.sh
./scripts/sync-libraries.sh --pull
```

Each child directory is a normal Git repository with its own `origin`. The
external repositories may carry a tagged release or only a verified public
main commit. Local-only means no public publication evidence. Consumers can
pin a tag, a commit, or a local path. Sync remains a floating clone/pull, not
a reproducible pin checkout. A missing remote produces a warning and leaves
local work intact.

### Library rules

- Every repository has `wang.toml` with `entry = "src/lib.wang"`.
- Tests live in `tests/` and run with `wang test tests/<file>.wang -j 4`.
- Production code never imports a sibling library through a relative path.
  Use a declared Git or path dependency so the repository stays cloneable.
- A library that cannot work on a backend must say so in its README and in
  `libraries/libraries.json`. Silent success is forbidden.
- AOT support is part of the definition of done for pure Wang libraries.
  A library that depends on an interpreter-only builtin must be marked
  partial until the runtime gap is closed.
- A capability that every Wang project needs belongs in the built-in packages,
  not in an external repository.
- Public API changes follow semantic versioning. Tags are `vMAJOR.MINOR.PATCH`.

### Verification

From the parent repository:

```powershell
wang task test-builtin
wang task test-libraries
wang task native-libraries
wang task aot-libraries
```

All three external gates read the same current catalog (43 entries at this snapshot). Each reports every
absent checkout and continues with the rest, then fails if any entry was
missing or failed. The VM and native suites require actual passing tests.
For parallel worktrees, `scripts/verify-libraries.ps1 -LibraryRoot <checkout-directory>` can point at the existing independent library checkouts without changing the catalog.
The default Cranelift build gate builds each smoke program in a fresh directory, locates
the generated executable rather than assuming its name, and compares its
stdout byte for byte with the VM. Prefer hex for protocol frames and explicit
JSON scalar extraction when printing smoke output.

Source provenance is separate from these test gates. Before the grouped Windows
verification, run the read-only `scripts/preflight_library_inputs.py`
(Python 3.11+, `-I -B`) with an absolute trusted Git executable (`--git`),
a separately approved local checkout root (`--root`), an independently
reviewed JSON pin manifest (`--pins`), and its reviewed digest (`--sha256`).
The script header documents the manifest format. The preflight does not run
tests, sync checkouts, or verify a tag. Only exact source matches for every
current catalog row admit the full catalog (43 at this snapshot); a subset,
including the four historical public controls, does not. Public main-only
controls must match their exact catalog published_main commit and independently
reviewed source digest. No Windows source admission was run for this update.
VM/native/AOT, consumer integration, and offline dependency restoration
remain separate gates.

Historical local working-tree evidence from 2026-12-13 (not current verification or tags):

| Library | Strict tests, each of VM and native on Windows x64 and Linux x86_64 |
|---|---:|
| wang-redis | 6 |
| wang-mysql | 8 |
| wang-cache | 9 |
| wang-guava | 6 |

All three full Windows gates exit nonzero: 4 passed, 23 missing, 0 failed
among present repositories. This includes a missing wang-kafka checkout.
The 29 tests above are included in the root suite when those libraries are
present, not extra cases to be added to it. When the corresponding platform phase is authorized, recheck these four with the current VM and Cranelift:

```powershell
$only = 'wang-redis,wang-mysql,wang-cache,wang-guava'
foreach ($mode in 'vm','native','aot') {
    pwsh -NoProfile -File ./scripts/verify-libraries.ps1 -Mode $mode -Only $only
    if ($LASTEXITCODE) { throw "Library verification failed: $mode" }
}
pwsh -NoProfile -File ./libraries/wang-redis/tests/reject.ps1 -Wang ./target/debug/wang.exe
```

Redis 7.4.12 was separately exercised in a disposable Kiri Linux x86_64
container without host port mappings (`--network none`, loopback only).
The historical VM and static musl native executable both ran
`wang-redis/tests/live.wang`: a multi-read UTF-8 value with CRLF, SCAN,
null, hash, list, a five-command pipeline, connection reuse and cleanup.
Nine malformed RESP inputs were rejected by both VM and native on both
platforms. Neither this test nor SQL output proves MySQL or Kafka connectivity.

A separate isolated MySQL 8.4.13 service ran `wang-mysql/tests/live.wang`
on Linux x86_64 (VM and static native).
This exercised temporary InnoDB tables, bound parameters, text and binary
rows, NULL vs empty, transaction rollback, 300 rows with sequence rollover,
error recovery and plugin switching. A disposable account with a server-generated
nonempty credential also passed native-password authentication in the recorded VM and native paths.
The historical Windows VM and native mock suites each covered a split response and nine
rejections. These are working-tree results, **not** features verified at the tag.

### Adding a library

1. Decide whether the capability is universal. If every project needs it, add a
   built-in package under `crates/wang-core/stdlib/` and register it.
2. Otherwise create the repository with `wang.toml`, `src/lib.wang`, `tests/`,
   and a README that states scope and non-goals.
3. Add it to `libraries/libraries.json` with remote, status, and purpose.
4. Add it to the catalog table in `libraries/README.md` and this document.
5. Run `wang check`, `wang test`, and the AOT smoke for the library.
6. Verify a consumer can resolve it with both `path` and `git` dependencies.

## Current boundaries

- `wang-guava` is string/collection helpers plus a deterministic token bucket.
  It is in-process and not a distributed limiter; `camel_to_snake` is
  ASCII-oriented, not full Unicode case mapping.
- `wang-pg` speaks the v3 simple-query protocol over plain TCP with SCRAM-SHA-256
  and no channel binding. TLS, the extended protocol (binary parameters),
  `COPY`, `LISTEN` and pooling are not implemented. Every value arrives as text.
- `wang-mysql` uses synchronous plain TCP. No TLS, RSA full authentication, pooling, multi-results, LOCAL INFILE or multi-packet messages. Do not use it on untrusted networks.
- `wang-orm` is metadata-driven, not annotation-driven: Wang has no source-level
  attribute reflection, so entities are declared with a builder. It generates
  DDL/CRUD SQL and runs it through `wang-pg`/`wang-mysql`, but has no relations,
  lazy loading, dirty checking, identity map or cascades. `sync` is add-only.
- `wang-redis` covers the RESP2 commands used by the library (strings, hashes,
  lists, keys, scan, pipeline). RESP3, cluster, Sentinel, transactions, Lua,
  Pub/Sub receive loops, connection pools, and binary-safe values are planned.
  Keys are encoded as raw strings, so untrusted keys must be validated.
- `wang-cache` is in-process only: no cross-process locking, no persistence, no
  background sweeper. Expiry is lazy. Use `has` to distinguish empty strings from missing keys. Bounded caches purge expired entries before LRU eviction; `peek` does not affect recency.
- `wang-kafka` is catalogued as a codec, not a tested broker client. It is not present in this checkout. Wang has binary-safe TCP byte and hex transport; no broker test was performed.
- `wang-jwt` implements HS256 only. RS/ES/EdDSA algorithms and JWKS fetching are
  planned; verification compares signatures in constant time but does not
  enforce `nbf`, and callers must check `exp` with `is_expired`.
- `wang-id` generates Snowflake IDs in-process. Node IDs are not coordinated
  across machines; two processes with the same node ID on the same clock will
  collide by design.
- `wang-csv` targets RFC 4180 text. It reads whole files as strings; there is no
  streaming reader, and delimiter/quote characters are fixed to `,` and `"`.
- `wang-mail` builds MIME messages and speaks enough SMTP to send them. It does
  not implement STARTTLS, OAuth2, attachments, or MIME multipart parsing.
- `wang-prometheus` renders the text exposition format. It is a registry, not an
  HTTP endpoint: serve `registry.render()` from your own handler, and there is
  no pushgateway or OpenMetrics protobuf support.
- `wang-otel` is the generic telemetry entry point. It keeps the OTEL signal
  model (metrics + traces) and serializes collected data to OTLP-ish JSON. It
  does not speak the OTLP HTTP/gRPC wire protocol: `export_http` is a
  `[partial]` stub that records the intended endpoint without opening a socket.
  Division of labor with `wang-prometheus`: `wang-prometheus` renders the
  Prometheus text exposition format for pull scrapers; `wang-otel` owns the
  counter/gauge/histogram and span model that would later ship to an OTLP
  collector.
- `wang-http` builds request/response text and matches segment routes only. It
  has no connection pool, timeout, retry, middleware chain, HTTP/2, streaming or
  TLS; actual I/O goes through the builtin `http` client/serve at the caller.
- `wang-url`, `wang-base64`, `wang-semver`, `wang-retry`, `wang-pool`,
  `wang-ringbuffer`, `wang-bloom`, `wang-validation`, `wang-log`,
  `wang-timeutil` and `wang-uuid` are pure in-process helpers: no network,
  persistence, background sweeper or cross-process coordination. The builtin
  `Uuid.New()` / `Uuid.V7()` is not a CSPRNG; `wang-uuid` validates and
  inspects shapes but does not add cryptographic randomness.
- `wang-bytemsg233` is a Wang-side runtime subset of the bytemsg233 Go wire
  format, not the official toolchain. It covers varint/zigzag/field header/
  length-delimited/fixed32/64 frames; packed/delta/bitset/string-list blocks,
  schema parsing and codegen are out of scope.
- `wang-qcp` implements only the QCP packet frame (header, SeqID/PathID/
  Priority, CRC32 IEEE) aligned to `qcp-lib-go`. UDP transport, ARQ/Fast NACK,
  0-RTT resume, anti-replay, connection migration, multi-path selection and
  control/dispatch frames are blocked; see `libraries/wang-qcp/README.md`.
- `datetime` does not embed the IANA time-zone database. It supports UTC and
  fixed offsets; DST and named zones are planned.
- `cron` implements five fields. Seconds, aliases such as `@daily`, and
  DST-aware scheduling are planned.
- `wang-cli` moved into the language as `import cli;`. The external
  `libraries/wang-cli` repository is a frozen mirror. The built-in package
  provides rendering primitives, not a raw-mode event loop like Bubble Tea's
  `Program`; keyboard/mouse input and alternate-screen lifecycle are planned.



### Canonical backend main snapshots (2026-12-29)

These exact source revisions were verified on the Mac arm64 current canonical
Wang compiler, using the targeted strict VM and native library test suites.
At that earlier stage the catalog contained 45 rows. Covered older tagged repositories select the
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

### NATS transport and subscription follow-up (2026-12-29)

Three separately pushed verified main stages after the earlier canonical table:

| NATS stage | Strict VM/native cases each | Boundary |
|---|---:|---|
| [3a7eba9](https://github.com/neko233-com/wang-nats/commit/3a7eba925683a4b5eb3ffb11d91ba98dafc883a6) | 14 | Bounded IPv4 connect, monotonic nonblocking operation deadlines, fail-close with no replay. |
| [a652aed](https://github.com/neko233-com/wang-nats/commit/a652aed715918f1ff79d5d8923110b6bb96d6630) | 16 | Publisher-only PING/PONG flush barrier; fake TCP peer, not subscriber delivery. |
| [18cc6cd](https://github.com/neko233-com/wang-nats/commit/18cc6cdcf55b4fda8ac370b01bb53cef18429f9d) | 19 | Bounded subscription identity, strictly increasing IDs, absolute message count, mismatch and late-cancel fail-close. |

Latest catalog NATS source pin is 18cc6cd. The Mac arm64 local TCP fixtures
are not a real broker, TLS, authentication, graceful subscription drain,
concurrent dispatch, reconnect or Linux/Windows gate. The 4,096 active
subscription cap is a source constraint, not a measured load claim.

### Redis bounded pipeline follow-up (2026-12-29)

[wang-redis df808e4](https://github.com/neko233-com/wang-redis/commit/df808e42eb3d4cf064dd02a1d28b63099f84428d)
adds an allowlisted 1–64-command pipeline, cumulative byte/node limits, a
monotonic transport deadline, ordered Redis server errors, and explicit
unknown outcome/fail-close after partial send or response. Strict Mac arm64
VM/native test suites passed 14/14 each. A tiny standalone VM and native AOT
fixture both passed against an isolated PID-verified Redis 8.0.2 process;
ordered server error, UTF-8, null, counter increments and invalid batch with
no writes proved. Exact owned process and temporary build output removed.
No transaction, automatic retry, durable delivery, Linux/TLS or throughput
claim. Latest catalog source pin is df808e4; earlier tags are unchanged.

### PostgreSQL SCRAM follow-up (2026-12-29)

[0457149](https://github.com/neko233-com/wang-pg/commit/045714961bb25404dddf4b6fceb4e9a5b2723a44)
hardened challenge parsing, nonce extension, salt length and PBKDF2 bounds
(12/12 strict VM/native each). [94f4f3f](https://github.com/neko233-com/wang-pg/commit/94f4f3fd3fb192f2aea52ecd28d3f2d554e2915f)
adds explicit local SCRAM startup with verified server signature before
AuthenticationOk, rejecting downgrade and wrong credentials (14/14 strict
VM/native each). Standalone VM and native AOT both passed actual cached
PostgreSQL 16.16 Alpine, disposable loopback TCP (256 MiB/1CPU/128 MiB tmpfs);
trust API and wrong password rejected; correct fresh synthetic credentials and
nonce passed, with bound parameters, rollback and commit. Exact container
and owned build scratch removed. No remote production login, TLS, channel
binding, Unicode SASLprep, pooling or Linux native execution claim. Latest
catalog pin is 94f4f3f; older public tags unchanged.

### PostgreSQL and HTTP transport reliability follow-up (2026-12-29)

[wang-pg 53fd64f](https://github.com/neko233-com/wang-pg/commit/53fd64ff73b1c3cb83cfacc19e28483a32bbd377)
adds monotonic startup/query deadlines, explicit unknown outcomes after
dispatch failure, no replay, strict UTF-8, and rejects ReadyForQuery without
a completion. Strict VM/native 16/16 each. Actual disposable PostgreSQL
16.16 Alpine (256 MiB/1CPU/128 MiB tmpfs, loopback) VM/native AOT rerun
verified SCRAM and bound transactions, real known duplicate-key error,
failed-transaction recovery, and a 3-second query with 1-second client
deadline yielding unknown outcome and closed connection. No server rollback
or cancellation assumption. Exact owned container and scratch removed.

[wang-http 22054c9](https://github.com/neko233-com/wang-http/commit/22054c983331c9b403d2f08eab94dd382784ef83)
adds explicit trusted numeric IPv4 endpoint admission with byte limits and
whole transport deadline, preserves complete split UTF-8 bytes, rejects
binary/truncated/oversize responses, reports unknown outcomes after dispatch
without retry, and leaves prior DNS Fetch unchanged. Strict VM/native 30/30
each; real local TCP fixtures, 29 bilingual API entries regenerated.
No TLS, redirect in bounded API, external service or throughput guarantee.

Both pins are exact main snapshots, not new tags or releases. No Actions.

### WebSocket upgrade validation follow-up (2026-12-29)

[wang-websocket 91708e0](https://github.com/neko233-com/wang-websocket/commit/91708e02ec94472386a2840022eb0056e2c87df4)
adds bounded strict HTTP Upgrade/101 validation, trusted exact target/Host/
Origin policy, canonical key and expected subprotocol, rejecting duplicates,
body framing and extensions. Existing frame tests 7/7 and new upgrade tests
4/4 strict Mac arm64 VM/native each, separate invocations; RFC golden plus
caller-owned actual local TCP upgrade and masked Hello. Generated bilingual
API HTML documents 12 exports; no integrated socket lifecycle, TLS, remote
service or cross-platform guarantee. Latest catalog pin is 91708e0.

### Config startup and schema follow-up (2026-12-29)

[wang-config 0974634](https://github.com/neko233-com/wang-config/commit/0974634a9dc06548ca3e0d5f9e3ee475e9ad3a5d)
adds bounded raw JSON preserving exact Int64 and rejecting decoded duplicate
keys before DOM conversion, bounded unique allowlisted environment selection
from supplied snapshots (8/8 strict VM/native).
[456e5a3](https://github.com/neko233-com/wang-config/commit/456e5a3ea139d50c34deaeb7408c6f2d528ced01)
adds strict typed flat schema with each layer validated before merge,
required/unknown/duplicate checks, UTF-8 byte/range/bool rules, empty maps on
failure and explicitly sensitive redacted diagnostics (4/4 new VM/native,
startup-style example ran, 13 bilingual generated API rows). Tests used
synthetic values only; no actual OS environment, credential, deployment or
other platform acceptance. Current pin 456e5a3 is a main snapshot, not a tag.

### Redis strict ownership and multi-module jobs follow-up (2026-12-29)

[wang-redis c9b0811](https://github.com/neko233-com/wang-redis/commit/c9b0811202bae01f45d86691a7221a3214296a75)
constructs replies from local owned storage and moves reader/poll mutation
into owner methods. Strict single-owner wang check and 14/14 VM/native;
actual disposable Redis8 pipeline fixture reran VM/native, no ownership bypass.

[wang-jobs 26913af](https://github.com/neko233-com/wang-jobs/commit/26913afa6eddbb5e1948a060f8a24b32a8d60e8f)
adds independent opt-in redis/ package with its own manifest/lock (Redis
c9b0811). Fresh remote Git subpackage consumer installed that exact commit,
produced v3 lock containing subdir redis and transitive exact c9b0811, strict
check plus VM/native AOT smoke passed. Root dependency-free manifest unchanged.
[62a7dcb](https://github.com/neko233-com/wang-jobs/commit/62a7dcb2f8dec092fb6c711ae57c3af537caf548)
extends current-token nack/renew and terminal forget. Subpackage strict
ownership check, 2/2 local VM/native, two actual tiny PID-verified Redis8.0.2
fixtures VM/native each validated competing independent workers one winner,
expiry/retry and attempts, exact fence above 2^53, corruption rejection,
renewal/stale tokens and terminal capacity release/key reuse. Child bilingual
HTML seven functions generated. Root 7/7 earlier in-memory receipt remains
separate; catalog count 7 is for the root suite only. Source snapshot pin
62a7dcb contains both modules. Exact service and temporary output removed;
shared dependency cache retained. No cluster/consensus, durable delivery or
crash-restart, TLS, external service, full-platform or production claim.

### AI SSE assembler follow-up (2026-12-29)

[wang-ai d30f092](https://github.com/neko233-com/wang-ai/commit/d30f092a5e3785666696b611f7a27dcf22a19a75)
keeps decoder mutation inside its single owner; strict package check passes,
8 original Mac VM/native cases each. [acb8681](https://github.com/neko233-com/wang-ai/commit/acb86819b9d467fdf020ae98edb0f72a29f2d342)
adds bounded ordered SSE tool-call assembly over fragmented UTF-8 byte input,
stable unique IDs and complete metadata, exact arguments, explicit finish/DONE
and EOF, failure with no call publication. Strict package and consumer check,
5 new VM/native tests each; 9 bilingual API functions. All synthetic offline,
no provider credentials/calls, transport, authorization or execution; no
cross-platform or production signoff. Catalog pin acb8681, 13 total focused
cases per lane across the two stages, not a full platform run.

### HTTP ownership and bounded ClickHouse transport follow-up (2026-12-29)

[wang-http 30a8fa6](https://github.com/neko233-com/wang-http/commit/30a8fa61a2467e739e7b6a9af4cc455b0afe7732)
keeps header and poll mutation inside owners and snapshots error headers.
Strict package and HTTP consumer checks pass, 23 affected VM/native HTTP
tests each; previous 7 server tests not rerun. Catalog retains 30 total
focused cases from the prior aggregate, not a new full-suite receipt.

[wang-clickhouse 082e45a](https://github.com/neko233-com/wang-clickhouse/commit/082e45a77026ab219c68352095306b7dccb315c7)
moves TSV batch mutation inside its owner; strict package check and 7
original VM/native cases each. [e816d35](https://github.com/neko233-com/wang-clickhouse/commit/e816d3557380fb10f7b75ad7706076d9d6a3b901)
adds opt-in POST over exact numeric IPv4 plaintext endpoint, pinned HTTP
30a8fa6 in v2 dependency lock, predispatch query/credential/byte/timeout
bounds, no redirect/retry/replay, explicit unknown transport outcome.
Strict package and consumer checks, four new VM/native tests each with
ephemeral local HTTP fixtures (exact UTF-8 telemetry, escaped parameters,
302/400, timeout/truncation). Eleven cases across two stages; no real DB,
TLS, authenticated service, transactional delivery or production acceptance.
Shared package cache retained; compatibility HTTP API is not this contract.

### Strict backend package consumption follow-up (2026-12-29)

Five existing public libraries now pass strict package and actual test
consumer checks after ownership fixes, no ownership bypass. Stable source
pins, targeted macOS VM/native receipts per lane:

- [wang-pg 65cef47](https://github.com/neko233-com/wang-pg/commit/65cef4782d900145de1d14bfd802deab28a97230):
  session-owned monotonic deadline and poll buffer; 5 affected session tests
  each with local TCP; prior real PG16 proof was not rerun.
- [wang-config c920827](https://github.com/neko233-com/wang-config/commit/c9208271492d8df9824ce457b7a2fd3938e45d8e):
  map merge in new owner; policy stores unique key names, not borrowed
  rules; 12 tests each, synthetic values only.
- [wang-orm 16201d8](https://github.com/neko233-com/wang-orm/commit/16201d8abf51e2768d5dc09344f4d335e32c8e6d):
  owner AppendColumn avoids snapshots, legacy AddColumn preserves append
  but returns detached metadata snapshot; migration index lookup and owned
  parameter lists, 9 original plus one new isolation VM and 10 native, no DB.
- [wang-websocket 550b7aa](https://github.com/neko233-com/wang-websocket/commit/550b7aae34020337fbaa6eacbc49d0074ac0ca54):
  owner buffer/poison state; 7 affected frame tests each, previous 4 upgrade
  tests not rerun.
- [wang-nats 414f0c3](https://github.com/neko233-com/wang-nats/commit/414f0c33058fa53e4d9c4aab2c11d354e839b554):
  client-owned connection, poll, carry, subscription accounting, payload read
  directly into its owned buffer and no delivery copy; 19 local TCP/codec
  tests each, no actual broker/TLS/durability.

Current aggregate test inventory counts are not new full-suite receipts,
and these strict package fixes do not imply production or cross-platform
sign-off. Existing historical tags remain unchanged.

### Kafka, Prometheus and Mongo strict consumption follow-up (2026-12-29)

[wang-kafka 921ce46](https://github.com/neko233-com/wang-kafka/commit/921ce46189ea545f055c9c71405fa857415fe52c):
owned wire cursor and record collector; strict package and consumer check,
17 VM/native cases each (typed Fetch/CRC, Produce and local TCP correlation).
No actual Kafka cluster, TLS or idempotent producer.

[wang-prometheus 27e482d](https://github.com/neko233-com/wang-prometheus/commit/27e482daa4705d0eaa61a720664349b91b4e49a2):
registry/series own updates, no replacement series allocation on existing
histogram samples, render sorts integer indexes. Strict package and consumer
check, 11 VM/native each; scrape-response tests, no real scrape deployment.

[wang-mongo d67c97c](https://github.com/neko233-com/wang-mongo/commit/d67c97cea10bdad5b2ef202df384603c589d0377):
45 prior ownership violations eliminated. Explicit void Set*/Push* owner
methods and retained statement wrappers intentionally remove borrowed result
aliases/chaining. Nested insertion and owned Find/GetDoc/GetArray return
detached tree snapshots; scalar operations avoid subtree copies. Parser owns
cursor; command encodes $db inline rather than retaining borrowed nodes.
Strict package, unit consumer and existing integration consumer compile checks;
5 VM/native cases each, including nested isolation and actual local OP_MSG
ping/insert/find, signed BSON, $db and mismatch close. Integration not
executed, no actual server, hostile BSON completeness, TLS, auth or platforms.

Current exact source pins, historical tags unchanged. None are full
production or cross-platform sign-off.

### OpenAPI and gRPC strict dependency and flow-control follow-up (2026-12-29)

[wang-openapi 8818647](https://github.com/neko233-com/wang-openapi/commit/88186470c8f445ca5446c60fd7cf91328ad2b38f):
obsolete wang-json v0.1.0 and lock removed; literal built-in JSON object
writes, exact route map grouping, no caller-key path interpolation. Strict
package and both consumers, 9 original and one new VM case plus 10 native;
independent JSONWire test scans literal dotted routes, numeric status,
bracket/quote/Unicode property keys, duplicate refusal. Deterministic output
object ordering can differ from old serializer; no runtime auth/full validator.

[wang-grpc d7a92e4](https://github.com/neko233-com/wang-grpc/commit/d7a92e455911db4348bcbb7b3a0982bd6e4f8224):
179 canonical const declarations, 32 owner diagnostics fixed, obsolete
wang-json removed, exact public wang-bytes 44e15f7 pinned in tracked v2 lock.
Manifest raw JSONWire unique-key bound and exact fields; strict package and
3 consumer checks, 13 VM/native each (including local h2c mock).
[fe4e4de](https://github.com/neko233-com/wang-grpc/commit/fe4e4de05d9bdb500abe35adc7eed2e70a6ffd7a)
adds signed window/stream-ID bounds, no partial flow mutation, all-stream
atomic SETTINGS and no ACK on invalid server settings. 4 new and 3 affected
previous VM/native cases each; actual tiny local invalid/valid SETTINGS
handshake. Strict package/new consumer check. No real server, TLS, full
HTTP/2, streaming or cross-platform/production acceptance.

The existing public gRPC repository is newly represented in the catalog
(not a newly created repository). Current catalog: 46 external rows,
20 reviewed exact public main snapshots; historical 45-row receipts above
describe prior stages. Catalog test count 17 for gRPC is aggregate inventory,
not a new complete-platform run. All old tags preserved.

### Bounded HPACK decoding follow-up (2026-12-29)

[wang-grpc 6fe6117](https://github.com/neko233-com/wang-grpc/commit/6fe61174960385afdde13f99cd69a8c9d5db37ad):
single owned byte-window admission, block-local Huffman trie, explicit checked
Huffman result (EOS, invalid padding, UTF-8 and output caps), checked prefix
integer truncation/overflow and dynamic table update order/limit. 64 KiB
encoded and decoded list budgets, 256 fields, 4,096-byte block-local table;
invalid block never publishes partial headers. Strict package and consumer,
4 new VM/native cases each (VM split runs) plus 5 affected prior RFC/h2c each;
actual malformed local h2c block closes with no partial response. Current
aggregate inventory 21 cases; no real service/TLS/full HTTP2 or cross-block
dynamic compression acceptance.

### Recoverable h2c deadline follow-up

[wang-grpc dc89ad3](https://github.com/neko233-com/wang-grpc/commit/dc89ad31d2c408273b1adba014f5e2d94307d511): numeric IPv4 bounded dial/handshake, fresh unary deadline, recoverable nonblocking exact byte transport, explicit `UnknownOutcome` after attempted dispatch on transport or malformed result, no automated replay. Strict package and new consumer. Three new VM/native local TCP cases each plus 13 affected prior h2c/flow/HPACK cases each; aggregate inventory now 24. Legacy DNS blocking dial can trap. No real gRPC deployment, TLS, full HTTP/2, streaming, or cross-platform acceptance. Agent skill refreshed at exact `d4d34fb3bdbbd1dae4491f3d3a73e492d4bf3fd9`.

### Bounded binary HTTP follow-up

[wang-http c21fd64](https://github.com/neko233-com/wang-http/commit/c21fd64cfbe6cdd7110302319ff10c2a67733dfd): additive raw binary request/response API, one bounded exact numeric IPv4 endpoint, incremental fixed-length/chunk framing completes before peer EOF and closes, close-delimited waits for EOF, no retry/redirect. Strict package/new consumer; three new and 23 affected previous Mac VM/native tests each, generated bilingual HTML 31 declarations. Aggregate inventory 33, not a new full run. Existing downstream locks intentionally unchanged. No large-resource streaming/TLS/full HTTP2 or production proof. Agent skill refreshed `5672225dc9f1311b4bee23e5be5cbd7c7cd49cac`.

### Optional native HTTPS child (same repository)

[wang-http 2ed83e6](https://github.com/neko233-com/wang-http/commit/2ed83e615e8d610656d9cceb45221002a0f5397c): pure root shared HTTPS authority/framing helpers at 9ea356c (2 new VM/native plus 26 affected prior each; 35 aggregate inventory and 35 bilingual API declarations). Root stays plaintext/TLS-free. Optional `wang-http/https` carries a separate manifest and scoped skill; external `git_package` exact install binds root and child to identical v3 lock SHA (one immutable checkout), strict external check and ordinary directory native `build-bin .` verified. Actual independent Go TLS1.3 peer in Kiri Linux x64 static, network-none, 1CPU/256MiB: 12 modes + 20 same-process repeated sessions, exact binary request/response, wrong CA/name, deadline, authenticated close delimiter versus truncation, cap and redirect/no-replay. ELF SHA-256 `f0b7aaf8228fd5ac76c80a0470cdd12598872003cc84809e1fe8cfa478b927f6`; 96 MiB owned scratch removed. Child proof/skill docs `8d4014a854650e86a0be3452c6bdd2f3750ba225`, root skill `76aa1faa26665c7aea378f7d384d2caf575b30d1`. No DNS, system CA, VM/WBC, Mac/Windows TLS, large streaming, real external service or full production proof; child gate not counted as additional catalog row.

### Optional AI HTTPS child

[wang-ai 62e987c](https://github.com/neko233-com/wang-ai/commit/62e987c5c91697237c8efd83281ca649464bc96d): separate `wang-ai/https` child keeps pure root unchanged, builds bounded Chat Completions JSON and validates complete HTTP SSE tool assembly without network streaming/automatic tool execution. Explicit trusted numeric endpoint/name/DER CA, caller synthetic Bearer, fixed content policy, generic errors, no redirect/replay. Actual external application v3 lock four rows: AI root/adapter `62e987c5c91697237c8efd83281ca649464bc96d`, HTTP/HTTPS `76aa1faa26665c7aea378f7d384d2caf575b30d1`; strict package/consumer and ordinary native static build. Independent Go TLS1.3 Kiri Linux x64 network-none 1CPU/256MiB 13 synthetic modes passed (chat, split SSE, missing DONE/argument cap, wrong media/provider error redaction, 429/302, wrong CA/name, invalid token no dial, cap/deadline). ELF SHA-256 `8628bd043d0e53bc9be68274b17a57819d16b95bf194facf8ffc31f7286cfc92`; owned 96 MiB scratch removed. Child proof/skill `4523ab73798e0ccb1d8c60842ddf3cbb9410b618`; root skill `842b2a99073dd890705e0747f3bdf8322b860134`. Root inventory 13 old tests remains; child gate separate, not a catalog row. No real provider, paid call, tool execution, live token streaming, VM/WBC/other native or production claim. Cold historical named-ref acquisition remains a core resolver limitation; keep exact cache/lock.

### Historical Git cold-cache reproducibility follow-up

Wang [a1e0a916](https://github.com/neko233-com/wang-lang/commit/a1e0a91605b6e08c029f0044db3138517bb25dff) now explicitly supports `get . --install <alias> --commit <full-id> --reachable` for an authorized branch ancestor within depth 512; ordinary locked reads remain offline, no implicit repin/arbitrary SHA acquisition/tag drift. Actual new local HTTPS test and two affected prior install/range tests passed. Actual empty public consumer cache acquired historical AI 62e987c and HTTP 76aa1fa root/child four-row lock, strict offline check/pure admission passed, unchanged lock SHA-256 `c388e806894f24cc830c935edc9c2aa2cefcd43643d914e967377e0f45b456bf`, 900 KiB owned cache removed. HTTPS/AI child reproduction scripts and skills updated respectively `b1b89ca4fe805ac4a7ede1e0072dd90020861dc0` and `d2b1e6f9c3c7b08668e14f31f6e0a7de9ae27762` (docs/script only; exact runtime pins unchanged). Earlier cold historical limitation now bounded, not arbitrary whole-history support.

### Live Redis bounded ACL authentication and transactions

[wang-redis 368c258](https://github.com/neko233-com/wang-redis/commit/368c25807c661b1b6fad2db806f1ede9b69ab849): recoverable explicit localhost-only ACL AUTH with bounded connect/auth deadline and generic failure, no credential echo. `TryTransaction` validates bounded allowlist then requires MULTI OK/each QUEUED before EXEC, ordered per-item replies (runtime error does not roll back later commands), known pre-EXEC failures/no mutation and WATCH null abort, after EXEC attempted unknown on malformed/transport and closes without replay or partial result. Actual disposable Redis 8.0.2 synthetic ACL fixture passed VM and native: wrong credentials and explicit reconnect, ordered commit, WRONGTYPE with later success, zero-write prevalidation, queue rejection/no EXEC and watch conflict. One new mock case group (four scenarios) +14 affected old tests VM/native each, strict package/consumer; aggregate inventory 15. Owned process/scratch removed; preexisting localhost Redis service untouched. Refreshed skill `4c74679d423d5731577b8b7834c94635faca0f6e`; downstream exact jobs lock remains unchanged. No remote Auth/TLS, cluster/failover, exactly-once or production claim.

### Optional ClickHouse HTTPS child

[wang-clickhouse c3320a7](https://github.com/neko233-com/wang-clickhouse/commit/c3320a7e95637d08d339eada24901e4e242509f7): root HTTP lock phase 1c733c5 verified existing 11 VM/native each, strict root/both consumers. Optional same-repo `https` package uses checked root typed query/TSV insert, independent trusted IPv4 endpoint/name/DER CA and explicit Basic authorization, fixed bounded result buffering/settings, rejects known exception header/marker, redacts errors, no redirects or replay. Actual cold public four-row v3 application graph ClickHouse `c3320a7e95637d08d339eada24901e4e242509f7`, HTTP/HTTPS `b1b89ca4fe805ac4a7ede1e0072dd90020861dc0`; offline strict ordinary native build, independent Go TLS1.3 Kiri Linux x64 network-none 1CPU/256MiB 15 synthetic modes passed (typed fragmented UTF-8 query, exact TSV insert, exception header/marker, insert body, status/redirect, wrong CA/name, invalid auth/insecure/table no dial, cap/stall/truncation). ELF SHA-256 `71570b690de2e60817cf2f3bcfbf0a469e5b99c5bd1f35336dcd3331c1db9321`; owned 97 MiB build plus cold cache removed. Child proof/skill `1dd80777d8a844d5da600aa52d5b421b948debc3`; root skill `5a06fdd89cbf09b629f8891c798225647fc6ec99`. Root aggregate inventory 11 and catalog count unchanged. No actual ClickHouse service, all delayed exceptions guarantee, streaming huge assets, other platform/TLS or production proof.

### Recoverable bounded local MySQL prepared transactions

[wang-mysql cc832c6](https://github.com/neko233-com/wang-mysql/commit/cc832c6ec34205ca97277fe2047d7d3aef6ab748): additive literal localhost protocol10 mysql_native_password-only handshake, checked nonblocking byte packets/sequence/cumulative limit and per-operation deadline. Explicit Begin/Commit/Rollback verify server state, trusted prepared DML only; PREPARE/metadata/validation failures known before EXECUTE, after attempted EXECUTE/COMMIT transport or state ambiguity unknown and fail-close, numeric server error/no raw credential or SQL echo; no automatic replay. Real cached MariaDB11.8.10 ARM64 disposable Kiri 384MiB/one CPU/dynamic localhost, Mac VM/native both passed wrong auth, typed bind Unicode injection-shaped text/negative int64/bool/null, independent observed commit/rollback, pre-dispatch count mismatch, duplicate code+fail-close, explicit fresh connection, disconnect rollback. Two new mock test functions (nine scenarios including early handshake close, unsupported plugin, lost/stalled/missequenced/oversized COMMIT, pre-EXECUTE EOF/cap, post-EXECUTE EOF) plus six old VM/native each; aggregate inventory 8; strict package/consumer. Exact container and owned scratch removed. Skill `13342b7973b392ca57de330800a10ce17b34d26b`. No Oracle modern auth, TLS, prepared result sets, remote/production/other platform proof.

[wang-mysql 32f04bb](https://github.com/neko233-com/wang-mysql/commit/32f04bbc8846d7372892b7aed88f3f5254b2d3fe): added bounded one-shot prepared SELECT with trusted parameter bind, strict column metadata, signed integer widths, unsigned int64 representable range, selected UTF8 collations and distinct NULL/empty; explicit unsupported binary/decimal/date/float/unknown charset or overflow, no partial result. Caller columns 1–128/rows 1–4096 plus cumulative deadline/bytes and sequence; known pre-execution vs unknown after dispatch, fail-close/no replay. Actual fresh cached MariaDB11.8.10 ARM64 Kiri 384MiB/one CPU dynamic localhost Mac VM/native AOT both passed signed minima all widths, unsigned max, typed UTF8, null/empty, transaction status/rollback, zero rows, unsupported metadata and column cap before execute, row cap/overflow after execute, explicit reconnect. Two pure tests and one local TCP test (seven modes) passed VM/native; adjacent two bounded tests also passed (inventory 11, not a new full 11-run); strict package/consumer. Exact container/scratch removed; compiler SHA256 546a9c5a0192a0744d10e1406d94ca2b725a31470b21178aa0e72239a69e60d1. Skill a06432736a0f03ed52523d1665e1a16555bc05b6. No Oracle modern auth/TLS/general DB/production cross-platform/streaming claim.

[wang-redis 0d63e34](https://github.com/neko233-com/wang-redis/commit/0d63e34e74d922eec301cbded515dbc72ec375ed): dedicated single-owner localhost ACL RESP2 subscription, checked exact subscribe/unsubscribe ACK and one complete binary payload including NUL/non-UTF8/empty, explicit UTF8 flag, bounded frame/whole receive deadline, idle only before bytes, partial/oversize/malformed/cancellation fail-close. Cancellation token checks 20ms readiness slices; unsubscribe deadline covers send through ACK and prior queued messages are delivered in order, no unbounded client queue. Actual PID-verified disposable Redis8.0.2 ACL Mac VM/native passed wrong auth, idle, UTF8 and binary/empty, ordered queued message/ACK, overcap/explicit reconnect/no replay and token cancel; same actual adjacent AUTH/MULTI/EXEC both passed. One focused test (ten TCP scenarios) plus adjacent transaction test VM/native both and strict package/consumers; inventory16 (not new full 16-run). Owned process/ACL/scratch removed; compiler SHA256 92faf8a68973c2c1338402b30b0ddc1ccd9add0aa677f4eb79cd293243945b74. Skill 125df7ece281fe9008987626175792ef63bb1c0a. No remote/TLS, pattern/multi-channel, durability, cluster or production platform guarantee; older exact dependency pins remain unchanged.

[wang-pg b4148ed](https://github.com/neko233-com/wang-pg/commit/b4148ed40ea8b49e0afb47c7cad06c8250f1fac7): explicit binary PostgreSQL OIDs int2/4/8 bool text/char/varchar bytea typed null, exact metadata and boolean/signed/UTF8/bytea rows, NULL vs empty text/bytes. Requires observed UTF8 client encoding, rejects drift, malformed/unsupported OID/no partial. Bounded columns/rows/all reply bytes including notices/frames/whole deadline, exact Parse/Bind/Describe/Command/Ready. Known valid SQLSTATE keeps state without raw server detail; unknown post-dispatch closes, no replay. Actual fresh cached PG16.16 ARM64 Kiri 256MiB/one CPU/dynamic local SCRAM Mac VM/native both passed int minima/bool/UTF8/raw NUL/empty bytea/NULL, typed INSERT RETURNING, known SQLSTATE23505 failed tx rollback, commit+read, local invalid parameter, OID/row/column/byte caps, 1s deadline vs 3s query and explicit reconnect. Three new tests (11 TCP modes) plus five adjacent session tests VM/native both; inventory19 not fresh full run; strict package/consumers. Owned container/scratch removed; compiler SHA256 a07d69617215e8ba6902e0a78f96b1e49d2690b4ef3b164448dd558963137a06. Skill a1285dc4ca91c595af882de4b1396bd03cd08aa3. No TLS/remote/general types/COPY/cursors/production platform guarantee.

[wang-redis 81e4b33](https://github.com/neko233-com/wang-redis/commit/81e4b33e0883e40979c09769fd6a9e2cc68ac505): checked raw binary PUBLISH separate idle ordinary owner, header/payload/CRLF share one deadline, total wire ≤1MiB and configured reply cap; exact canonical nonnegative count (not delivery ack), known server error redacted/connection synchronized, local no dispatch and unknown after attempted dispatch fail-close/no replay. Actual PID-verified disposable Redis8.0.2 ACL Mac VM/native public publish→subscriber both passed NUL/nonUTF8/empty, counts 0/1, ACL denied known/redacted then success; prior subscription lifecycle and token cancellation retained. One new strict VM/native test (nine local TCP peer modes including exact bytes, malformed kind/negative/overflow/noncanonical count, partial timeout/close and no writes for invalid/overcap). Inventory17, no new full run. Owned process/scratch removed, compiler SHA256 a07d69617215e8ba6902e0a78f96b1e49d2690b4ef3b164448dd558963137a06. Skill 35a5a0cfe47012fd44ed1f5ff550696fbc5f82c9. No existing service/TLS/cluster/durability/production platform claim.

[wang-mysql fcc01ba](https://github.com/neko233-com/wang-mysql/commit/fcc01ba823f7bb498413afe1b55e785828f21a7a): exact NEWDECIMAL parameter/result (precision1–65, scale0–38, canonical decimal text no float/rounding by codec) and raw BLOB/VARBINARY/BINARY bytes with binary charset, typed QueryPreparedTyped/DecodePreparedTypedRow, NULL/empty distinct; legacy JSON rows exact decimal text and lowercase hex with column Kind. Column precision/scale/length and prior caps, known predispatch/unknown postdispatch/no replay. Actual fresh cached MariaDB11.8.10 ARM64 Kiri 384MiB/one CPU/localhost Mac VM/native both passed DECIMAL65,38/unsigned/fraction M=M/scale0, typed raw NUL/nonUTF8/BINARY padding/empty/null, independently observed commit, invalid local decimal, duplicate error fail-close/reconnect. Adjacent actual prepared SELECT again both VM/native signed/UTF8/NULL/empty/float-date rejected/caps. Two pure new plus five adjacent tests strict VM/native each; inventory13 not fresh full run, package/both consumers strict. Exact container/scratch removed; compiler SHA256 0f590264dd981e5ed89134564013dd07202814c3530a22d99e8da4943820d84b. Skill a9a4eeefa9b61045b2c0c2323e9e574d94d0a432. No general float/date/enum/set or TLS/remote Oracle/production platform claim.

[wang-redis 0093b1e](https://github.com/neko233-com/wang-redis/commit/0093b1ee7352a3cc5de4eaf288487f6a2847759c): bounded 1–64 unique UTF8 exact channel owned snapshot, ordered admission ACK/count under same deadline, partial unsubscribe exact subset ordered descending counts, messages before channel ACK and unaffected channels delivered in wire order; final all ACK closes, late removed/wrong ACK identity/count/order/partial cancel fail-close, no replay or unbounded queue. Actual PID-verified disposable Redis8.0.2 ACL Mac VM/native both passed 3-channel binary pub/receive/partial b,a unsubscribe/remaining c, count0 removed, actual 64 admission/one binary message/all 64 unsubscribe ACKs, prior single lifecycle/binary publisher/ACL deny/no replay/cancel still pass. New focused test eight TCP modes + adjacent single test strict VM/native; inventory18 not expanded full run; strict consumers. Owned process/ACL/scratch removed; compiler SHA256 0f590264dd981e5ed89134564013dd07202814c3530a22d99e8da4943820d84b. Skill edf55f3425abeb1d5cabd9931a3a8ffc7ea73e9b. No pattern/re-subscribe/RESP3/TLS/cluster/durability/production platform claim.

[wang-pg d83b7d3](https://github.com/neko233-com/wang-pg/commit/d83b7d30a66b1c326dd2eb4ba18d3d0a14044f8a): exact finite IEEE binary float32/64 bitcasts, NaN/Infinity reject; finite DATE days since 2000 exact PG16 bounds; NUMERIC base10000 validated canonical text/scale ≤1000 expanded digits, no float/rounding/truncation and special/weight/precision reject, typed result fields/raw TypeModifier. Actual fresh cached PG16.16 ARM64 Kiri 256MiB/one CPU/dynamic localhost SCRAM Mac VM/native both passed signed zero/subnormal/maxfinite bits, DATE min/max/-1/epoch, NUMERIC65,38/sparse/trailing zero, typed INSERT RETURNING/committed read, invalid local nonfinite and actual server NaN/numeric∞/date∞/1001-digit and scale cap fail-close. Adjacent actual typed binary/transactions also VM/native. New2+adjacent3 strict VM/native, inventory21 not new full run, package/both consumers strict. Owned container/scratch removed; compiler SHA256 ae49dbda4c1059c1a64f41abc2c43f89a841f27a5cda39fa698b3b376abad0a9. Skill f1701b5ffa28aae0e3d2550dee65102feb356145. No timestamp/time/UUID/general types, remote/TLS/production platform claim.

[wang-mysql af0be60](https://github.com/neko233-com/wang-mysql/commit/af0be60a5d17c67b7bbae1f50db364ef97c73a4f) optional same-repo tls child; root transport seam [524e674](https://github.com/neko233-com/wang-mysql/commit/524e6747a36e1c392fc0066e123ed58b98345938) remains TLS-free. Raw exact no-ALPN TLS1.3 native core [96b4a7a7](https://github.com/neko233-com/wang-lang/commit/96b4a7a72eac930919a0bb7f5cccf26020bec40a), supplied CA/DNS-IP SAN, conditional raw symbol; x64 C no-ALPN/HTTP mismatch/HTTP default and zero handles passed, native config/stale/close passed, VM/WBC/other target and missing archive explicitly reject. Root mandatory CLIENT_SSL 32-byte SSLRequest before adapter verified upgrade; auth generated/sent only after success, no fallback; three mock modes VM/native and adjacent actual plaintext DECIMAL/BLOB/SELECT both pass. Cold installed source af0be60 exact app v3 root+tls lock SHA256 7207e7d867e9f1d2c56a8d0a7e4b9363d5c95e60414107ea43ef6eff5f9fedcd, strict5 modules/212 functions/35 structs, ordinary project native x64 musl ELF SHA256 1105a690f4560d2dbb343e22d1c7124156a087a7e5b4874a10c9a6baba2a7ea4. Actual cached MariaDB11.8.10 ARM64 TLS-only (384 MiB/1 CPU) + x64 client (128 MiB/1 CPU) isolated internal Kiri network no host port: independent plaintext CLI rejected, 10 verified fresh connections confirmed TLSv1.3, wrong CA/name/password closed, typed DECIMAL/BLOB/UTF8 committed and independently observed. Exact container/network/cold cache and 274MiB owned raw scratch removed. Compiler abd2cf4a27d82b7b302a1d3ef65206443a989156a9d6f833920939f9d02309a3, static archive 9bda5bfc1e5182466f9e6c549024d1f9ea379581528a81cf1ae3f8aca7ab0292. Root test inventory14 (not expanded full run), root skill 464f9b69493947c60fa78052114ff968a860ad7e, scoped child skill/script receipt 11b78a1fd8c7b7333ca4be93c431636458b8c621. No remote external DB/Oracle modern auth/other native targets/production claim.

[wang-pg 01ce1b7](https://github.com/neko233-com/wang-pg/commit/01ce1b73e797532e48ce15353433acaa2a960e63): owned SessionTransport precise byte/deadline/close seam, trusted AuthenticateScram startup once; existing plaintext local API no TLS imports. Strict new synthetic preflight invalid SCRAM before writes, unsupported auth after startup, malformed transport read and no repeat; adjacent session5+binary3 tests VM/native green (new1 + adjacent8), inventory22 not full run. Compiler 79251bf5f36cb1ff54f16182f518d38103c456a23763c7a124bf640db4c7e2b2 for new/binary checks. Previous live PG16 proofs are historical; new actual root regression and optional TLS gate remain pending while unrelated Kiri CI saturates both CPUs. Skill 9f36b405c00babf18e7a37e4bbeea5362b2c2b96. No new live/remote TLS claim.

[wang-redis 47ee104](https://github.com/neko233-com/wang-redis/commit/47ee104c1d51f4fd50249f9159a7f01f062367e6) and [wang-jobs 9e85951](https://github.com/neko233-com/wang-jobs/commit/9e859514dd78da662d1b3683c13a58990ba053c9): one private canonical fixed Lua job script moved into Redis typed bounded six-operation transport, exact seven namespace keys, 64KiB request/reply and 32 nodes, local prevalidation no writes, one deadline 1–60s, attempted-dispatch uncertainty redacted and closed/no replay. Jobs child exact lock on Redis 47ee104, `NewStoreBounded` or 5s default, operation reply shape fail-closed. Actual strict consumers and focused VM/native 3/3 each package; PID-verified disposable local Redis8 ACL VM/native actual both packages, including two concurrent separately authenticated claim workers exactly one wins, >2^53 fencing, renew/Nack/Forget/expiry, wrong auth, denied unrelated namespace redacted unknown/closed. Compiler SHA256 79251bf5f36cb1ff54f16182f518d38103c456a23763c7a124bf640db4c7e2b2. Owned process and scratch removed. Redis inventory21 (not new full run), jobs root7 historical unchanged, child3 new affected tests. Redis skill949027c, Jobs root skill ef42b97, scoped child skill e6f7a6f. Fresh empty application cache exact child install fails E_GIT_PACKAGE_PATH for external Redis root dependency; tracked exact child lock/local ACL and prior warm consumer valid, no cold acquisition guarantee until resolver enables explicit exact transitive root acquisition. No external service/TLS/cluster/crash persistence/exactly-once or full platform guarantee.

[wang-redis cb736ba](https://github.com/neko233-com/wang-redis/commit/cb736ba83bb22b3e5231931abcbd6336a7200d3e): fixed opaque session Create/Read/Revoke/Rotate API, caller supplied exactly 32-byte CSPRNG token encoded lower hex, only decoded SHA256 digest in namespace Redis key, bounded 16KiB UTF8 record, TTL1ms–7days, dispatch1–60s, 32KiB wire caps/8 nodes. Create NX, read positive remaining TTL, explicit revocation; rotate invalidates old before new SET, preserves payload and cannot extend previous TTL, competing old token exactly one win, known collision/missing separate. Redacted unknown after ambiguous dispatch/corrupt/invalid response closes, no replay. Actual Mac strict package/consumer VM/native focused2/2 each (five synthetic peer modes), disposable PID-verified local Redis8 ACL VM/native actual fresh synthetic tokens two concurrent rotations, nonextension, empty/expiry/revoke, wrong auth, restricted ACL SET denied after DEL both absent, corrupt unlimited TTL rejected and namespace denial. Compiler SHA256 79251bf5f36cb1ff54f16182f518d38103c456a23763c7a124bf640db4c7e2b2, owned process/scratch removed. Skill c26bffc; inventory23 not new full run. Storage only, caller auth/cookie/CSRF/CSPRNG policy, no raw bearer logs, no remote TLS/cluster/durability.

[wang-redis 82ac63e](https://github.com/neko233-com/wang-redis/commit/82ac63e6b2a1ca1b827b17972e5b610b76a5d67e): `ConsumeFixedWindowQuota` fixed atomic server TIME weighted integer quota, 1–1e6 units/1ms–24h, scoped length-prefixed digest subject, exact Redis7+ absolute expiry, one 1–60s dispatch deadline, 8KiB/1KiB wire/8 nodes. Allowed debit/remaining, denied no debit/retry, known configuration mismatch, corruption/partial script error redacted unknown/closed and no replay. Strict owner and VM/native2/2 affected groups (eight TCP modes), disposable PID-verified Redis8 ACL VM/native actual four independent authenticated workers cost3 exactly three admit after initial cost1 with limit10, used10 remaining6/3/0, rollover, distinct scope, wrong auth, ACL expiry-denied after HSET persistent corrupt fail-close, outside scope denial. Compiler SHA256 79251bf5f36cb1ff54f16182f518d38103c456a23763c7a124bf640db4c7e2b2. Skill971bea1; inventory25 not new full run. Owned process/scratch removed; fixed window permits boundary bursts; not smooth token bucket, global concurrency cap, TLS, failover/durability or exactly-once.

Cold mixed package acquisition blocker resolved by Wang-mig [cc71171a](https://github.com/neko233-com/wang-lang/commit/cc71171adb70e51e4884b80b819492a25d040357): actual separate clean cache public Wang jobs/redis child e6f7a6f77324f8c33e2cec25bd002d240b1d9d77 and independently exact historical Redis root 47ee104c1d51f4fd50249f9159a7f01f062367e6 via two direct ordered --install/--commit --reachable pairs. v3 lock SHA256 d747927336d1cc04a387840283dd35dba451395aa6f02ce311dbb60f36ba5cc1; Git transport disabled strict ownership4modules/140functions/25structs, native AOT and actual VM/native disposable Redis8 ACL concurrent lease lifecycle passed. Compiler SHA256 0cf58e4e6eaface4b2efcdf5170d82c671f40d6db3d50ecd458b576900914248. Scoped child skill/docs e3a2192 public verified. Historical missing-root single-alias refusal remains accurate for old resolver; no implicit transitive acquisition, root-only v3, no automatic version drift or private remote claim.

[wang-redis 46d4d13](https://github.com/neko233-com/wang-redis/commit/46d4d137651ef24f1287c3c965de9097fb376fca): preferred bounded fixed named acquire/renew/release, caller CSPRNG32B lower hex owner SHA256 decoded digest only, derived scoped persistent counter+active lease, exact positive uint64 decimal fencing digit increment through 18446744073709551615 no wrap, owner AND fence match, Redis7+ server TIME and absolute expiry, nonshortening renewal, known busy/exhaustion, partial counter write can skip but never reuse, redacted unknown closes/no replay. Strict owner and VM/native focused2/2 each (seven synthetic peer modes including exact full max/overflow/digest wire/deadline); PID-verified disposable local Redis8 ACL actual VM/native two concurrent distinct owners exactly one wins, same-owner reused after expiry stale fence cannot renew/release, >2^53 and max+exhaustion, ACL SET denial after counter write then replacement fence2, corrupt counter/outside scope and wrong auth fail closed. Compiler SHA256 0cf58e4e6eaface4b2efcdf5170d82c671f40d6db3d50ecd458b576900914248. Skill363c371; inventory27 not new full run. Owned process/scratch cleaned. Legacy raw-key lease unchanged; caller enforces downstream fencing, persistence/eviction/failover safety not guaranteed, no TLS/quorum/exactly-once.

[wang-redis 8aa4e73](https://github.com/neko233-com/wang-redis/commit/8aa4e73820b9cfb1367a938899bd4b433b62c43a): fixed fingerprinted ReserveRequest/InspectRequest/CompleteRequest, owner CSPRNG32B digest only, derived scope key, exact namespace uint64 decimal fence, Pending/Completed TTL1ms–24h/7d, CAS matching fingerprint+owner+fence, binary result≤16KiB canonical hex (2x storage) and 64KiB wire/8 nodes, whole dispatch deadline1–60s incl final decode. Same-fingerprint pending/no work, completed cached result/empty distinct, mismatch and stale known, repeat completed same result no TTL extension, expired key explicitly new reservation not proof prior effects. Unknown after attempted dispatch/corrupt/partial state write redacted/closed/no replay; Inspect read-only reconciliation, not exactly-once. Actual strict and focused VM/native2/2 (eight TCP modes), disposable PID-verified Redis8 ACL VM/native actual two concurrent owners exactly one wins, mismatch, stale same-owner/fence, cached max16KiB binary and empty, repeat result conflict, >2^53, expiry and both Pending/Completed partial HSET/ACL expiry denial corrupt fail-close, wrong auth/namespace denial. Max VM test required explicit10s (1s timeout observed); no performance claim. Prior named lease Lua script exact byte-identical after helper extraction. Compiler SHA256 0cf58e4e6eaface4b2efcdf5170d82c671f40d6db3d50ecd458b576900914248; skill9527fe7, inventory29 not new full run. Owned process/scratch removed; no existing service, TLS/cluster/HA/durability or exactly-once.

[wang-redis 577a8a6](https://github.com/neko233-com/wang-redis/commit/577a8a657def6bc3d5d4efb11ad8da601aca0b9b): fixed typed Redis7+ Streams group XADD raw single payload≤16KiB, XGROUP CREATE explicit beginning/new-only, new XREADGROUP COUNT1–32 finite BLOCK (<1–60s dispatch deadline, 0 omit), exact uint64 decimal IDs, bounded aggregate reply1MiB, XACK unique1–64, XAUTOCLAIM idle/cursor bounded scan explicit deleted pending IDs. Specialized binary RESP parser, attempted-dispatch unknown closes/no partial result/replay, no implicit trim/ack. Strict and focused VM/native4/4 (raw wire and eight peer modes, malformed ID/scope/field/size/deadline, deleted overlap); disposable PID-verified Redis8 ACL Mac VM/native actual binary NUL/nonUTF8/empty and max16KiB raw, beginning/new-only/existing, two consumers compete one receives, independent XPENDING counts, ACK/duplicate0, reclaim idle and deleted external XDEL, finite block/missing group, wrong auth/namespace denial. Compiler SHA256 c9920faadccf02bb16526f75d3e7483bac4bf053b89dbb042debaea0174c9652. Skill dd32a95, inventory33 not new full run. Owned process/scratch removed. At-least-once only; group-level XACK not owner/fence CAS, caller retention/PEL/storage/deployment and downstream idempotency/fencing; no TLS/cluster/HA/durability/exactly-once claim.

[wang-websocket b4a5c41](https://github.com/neko233-com/wang-websocket/commit/b4a5c41c2f68817f6fd55813736dbf84a91a4f50): additive bounded trusted-loopback client/accepted server, exact HTTP upgrade/accept/target/host/origin/subprotocol and optional caller 32B CSPRNG bearer digest; caller fresh nonce/mask, explicit binary/control and split UTF-8 fragments, immutable first-fragment deadline, bounded carry/frame/message and cancellation/idle vs partial failure-close; no automatic replay/reconnect or TLS, outbound complete messages only. Frozen Wang1.0.9 Mac strict ownership and focused LocalSocketPolicy VM/native1/1, independent Python actual 11 modes each. Exact current Wang1.0.10 compiler SHA256 `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df`: strict package/consumer, affected VM/native1/1 and selected independent server+client happy paths VM/native2/2 each (not new full11). Receipt f164d0d, skill f32dae551, inventory12. No external socket/TLS/full platform/production claim.

[wang-http 9d76f39](https://github.com/neko233-com/wang-http/commit/9d76f3926d21ef76c64b49ae931cf3dc67b659f9): fail-closed prepared service response before consuming request handle, exact single or zero payload, 204/205/304 no load/body, fixed inert 500 for invalid metadata, bounded exact ASCII header decode without JSON path interpolation, case duplicate/hop/framing rejection, 4MiB inline body and trusted file streaming unchanged, exact quoted ETag and Vary. Strict package/consumer, affected server policy VM/native10/10 each, independent actual local service VM9/9 under frozen1.0.9 and exact current1.0.10 SHA256 above. Receipt 0db1f40, skill69d2483, root inventory38 (not full run). No native server transport, external service or general concurrent body-streaming proof; existing HTTPS child historical pin unchanged.

Supplemental [hrouter-wang 41f6ed5](https://github.com/neko233-com/hrouter-wang/commit/41f6ed50ecf96d6bf31a7ea9eb04f8741eb49d9f): exact method/literal path index, duplicate shape index and precompiled dynamic segments/ranks/names (no per-candidate Match/parameter allocation, dynamic fallback scan). Checked public operation-only Router interface with hidden concrete RC registry, no global table; existing top-level operations preserved, raw concrete fields unsupported. Bounded 16384 routes/128 methods/8KiB pattern/16KiB target/128 segments/64 middleware; sorted unique allowed methods on miss, exact specificity and detached group snapshots. Exact Wang1.0.10 Mac compiler `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df`: strict package/consumers, routing VM/native9/9 and affected resources2/2 each (existing dependency resolution), six checked external field/group/hidden type/construction/cast compile rejections + one valid consumer. Skill/AGENTS exact public 3d88b18bde7a9503ef76335ed6a76ae177939aa1; newly discovered supplemental repository, not official catalog expansion. No throughput/radix/unsafe reflection sandbox/concurrent registration/network/TLS/cold resource dependency claim.

[wang-orm aa738e9](https://github.com/neko233-com/wang-orm/commit/aa738e9b353ce5a11a1e465c450a7c202ddddf67): additive typed CRUD descriptors with explicit complete per-column binding schema and declared NULL/PK constraints, exact signed widths/bool/UTF8/raw bytes/canonical fixed decimal, detached raw bytes; legacy renderer reused with only column-name ordering sentinels, never typed data/SQL interpolation. Bounded 128 params/64KiB each raw text/bytes/512KiB aggregate, failures empty SQL/params. Exact Wang1.0.10 Mac compiler `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df`: strict package/consumer, typed VM/native4/4 and existing Bound2/2 each; independent Python actual packet verification VM/native equal using exact committed PG01ce1b73 and MySQL524e6747 roots (Parse OIDs/Binary Bind and COM_STMT_EXECUTE types/null bitmap/signed values/raw bytes). No connection or executed SQL; no ORM adapter/live transaction, schema introspection, SQLite wire, platform or performance proof. Skill583bf84, inventory14 (not full run).

[wang-orm 9d2da53](https://github.com/neko233-com/wang-orm/commit/9d2da5374b0fdc409d0eb9b0e285247a8ea58494): two opt-in executing `postgresql`/`mysql` children, root unchanged/driver-free. Public typed CRUD inputs only, private generated plan/parameter lowering, existing bounded session and exact no-replay/known vs unknown result policy, FindByPk ≤1 row, explicit caller auth/session/transaction ownership. Actual exact Wang1.0.10 Mac strict source/consumer and deterministic in-memory driver protocol VM/native3/3 each child (Insert/Update key last/Delete/Find, validation no dispatch, known failure and unknown post-attempt closes/no replay, PG wrong command tag fail-close). Actual separately isolated empty public WANG_HOME same-source root/member 9d2da537 plus PG01ce1b73 or MySQL524e6747 exact direct roots: three-package v3 locks SHA256 PG `3f2b2b81138a892d69d8c0418ccee5980aeb32bfd5cd1e5a0ce095537c23dd8f`, MySQL `89b658117103c5e7998848cfe92b53df7dae496a5790bb9a46b3563b6f3f9aea`. Git disabled, strict ordinary installed consumer and actual identical synthetic fixture bodies VM/native3/3 each, locks unchanged, owned scratch cleaned. Direct installed `wang test` refused E_GIT_PACKAGE_SCOPE (ordinary application proof not test-runner pass). Cold docs/child skills03d54f88 and root skill5fbb415 public verified; two additional scoped skills, seven total, not new repos/catalog rows. Real live DB/transaction/connection/auth/TLS/platform/performance gate pending; do not label production.

[wang-prometheus d1c8231](https://github.com/neko233-com/wang-prometheus/commit/d1c8231de3a7b60f9d5f6751db11f16bc7211369): bounded indexed opaque single-owner registry (default families256/series4096/4MiB logical retained metadata/8MiB output, explicit capped config), bounded labels/name/help/buckets, collision/metadata/cardinality refusal before insertion, existing sample updates remain at cap, deterministic merge ordering cached identities. Exact UTF-8 output cap returns empty error, legacy Render empty not success, HandleScrape503 no partial and bounded request line. Four external checked invalid field/limit/hidden type/cast rejections plus one valid consumer; exact Wang1.0.10 Mac compiler `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df` strict package/consumer and focused VM/native15/15 each, bilingual API/skill50da8bd. Logical metadata not heap/RSS, no reflection sandbox, external service/remote write/TLS, concurrent registry, throughput or full platform claim.

Wang [6d03c20e](https://github.com/neko233-com/wang-lang/commit/6d03c20e383c1526cd88e8e86680b797477b5ced) resolves the historical installed ORM child test scope blocker. Actual fresh public root/member9d2da537 and independently pinned PG/MySQL roots with identical three-package v3 locks above, Git transport disabled: real nested test list JSON3/3, strict VM/native3/3 each child. Exact Mac compiler `b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed`. External ORM proof/child skills c26a697 and root skill078d3ac public verified. This is actual installed test CLI, separate from historical ordinary consumer fixture; still synthetic in-memory driver protocols only, no actual live DB or transactions.

[wang-grpc 633e4e0](https://github.com/neko233-com/wang-grpc/commit/633e4e06690e13e099afebbba1db41763ce478a3): shared bounded unary/finite server-stream h2c collect with strict initial status/media and terminal canonical grpc-status, max128 owned messages/256KiB each/1MiB envelope, no partial result or replay. Strict Wang1.0.10 compiler b0f1664c, independent Python raw HTTP2 peer17/17 VM/native each, pure2/2 and adjacent unary5/deadline3/HPACK1 each; inventory26. Skill f0467e9. No incremental streaming/TLS/concurrent multiplexing or real server claim.

[wang-http 1043854](https://github.com/neko233-com/wang-http/commit/10438542735efc1cada32c6839fe6da36e35032d): fail-close duplicate case-insensitive Content-Range/ETag even equal, focused BinaryFetch4/4 VM/native each, inventory39; skill de3977c.

[wang-mysql f807047](https://github.com/neko233-com/wang-mysql/commit/f807047bd29d505f8fca640988b25d5b63aa1ab1) and [wang-pg ef4873e](https://github.com/neko233-com/wang-pg/commit/ef4873e77145f69e919c840cae8a10c28cedc971): optional shared bounded tlsraw transport, mandatory SSLRequest before authenticated startup, explicit verified TLS1.3 no-ALPN trusted DER/name, no downgrade. Actual local-source native Linux x64 in sequential disposable TLS-only Kiri fixtures: MariaDB11.8.10 ARM64 384MiB/1CPU and PG16.16 ARM64 256MiB/1CPU, each x64 client128MiB/1CPU. Both 10 fresh, wrong CA/name/password and committed typed rows independently observed; PG N/X SSLRequest reject before startup. MySQL exact ELF b7f42555 and PG b30ec564; frozen compiler1.0.9 2aa7241d, raw archive9bda5bfc. Owned containers/network/scratch removed. New cold exact public application gate pending; prior MySQL cold proof above remains historical. Root transports TLS-free, no platform/remote production claims. Root skills7bf3c18/1a2ea61, eight child skills total.

**New exact cold TLS child gate:** [wang-mysql source f807047](https://github.com/neko233-com/wang-mysql/commit/f807047bd29d505f8fca640988b25d5b63aa1ab1) and [wang-pg source ef4873e](https://github.com/neko233-com/wang-pg/commit/ef4873e77145f69e919c840cae8a10c28cedc971) each cold acquisition in empty isolated WANG_HOME root+child v3 same source. Wang1.0.10 SHA256 `b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed`, existing raw TLS archive `9bda5bfc1e5182466f9e6c549024d1f9ea379581528a81cf1ae3f8aca7ab0292`. MySQL strict6 modules/223 functions/38 structs, lock `09868d37ea92dd5c00a23ddba80bbc8c3ff3ed1264eb8e2e30ce31fdd97319ac`, ELF `e865f9b53841a10421a3598563cfb38886ad70b44f22b560bc7a7b0f4d5e644c`; PG strict6/205/32, lock `0aa5ae8d754fb6244cff876eea30186e09b6adc4be171f394b0597bb2653d47d`, ELF `18b5832c881cd7d666f4a002e7cba490cdeb9fb0912dc47caeb705ca5384d4ed`. Actual cached TLS-only MariaDB11.8.10 ARM64 384MiB/1 CPU and PG16.16 ARM64 256MiB/1 CPU, each x64 client128MiB/1CPU, sequential private Kiri network. Verified mandatory SSLRequest/TLS1.3 and negative trust/password, ten fresh each, independent committed typed row, PG N/X no startup, owned container/network/cache cleanup. Cold proof/skills [MySQL f394b24](https://github.com/neko233-com/wang-mysql/commit/f394b2467ae20ae82ac641be45cfda211cca4006), [PG e72a0c9](https://github.com/neko233-com/wang-pg/commit/e72a0c9d1e74105c83f55185e0ca22a3afd9b183). No other target/production proof.

**Actual game backend cross-library reconciliation:** [fixture](examples/streams-pg-match-receipt/README.md) with exact cold Redis577a8a65 + PG01ce1b73 root-only v3 lock `bf668d4857ad98ff0b16544808d2f9ff0aeb8ef10ef0752b54b451a39e4adf79`, same Wang1.0.10 compiler above; strict5 modules/327 functions/54 structs and Git disabled after lock. Actual PID-verified disposable Redis8.0.2 ACL and PG16.16 Kiri (256MiB/1CPU) in Mac VM/native lanes. Each worker A commits unique event receipt and effect7 together then closes before ACK; worker B reclaims (actual Redis delivery count2), verifies existing fingerprint, no reapply, ACK, PEL0. Independent SQL observed 2 receipts and 2 effects sum14 across lanes. Owned process/container/cache/scratch removed. At-least-once delivery and synthetic transactional deduplication, not general exactly-once, crash/HA or production deployment.

**Six new public partial packages (first-stage verified, not production):** [wang-kcp 9a9e22f](https://github.com/neko233-com/wang-kcp/commit/9a9e22fe703222a4cde8f7f72f687a760446718e) core VM/native6/6 each, UDP2/2 each, canonical C controlled/fixed 4+4 scenarios and actual local relay loss/reorder/duplicate; compiler Wang1.0.10 local candidate `7d8ee495d92a086b1e470b6ecd5a0dce64feac81827fb5529788907a0f9fc974`, exact public compiler source not established. Skill+AGENTS c5bc12d; no WAN/security/fairness/throughput. [wang-s3 39c1b37](https://github.com/neko233-com/wang-s3/commit/39c1b3730e0630d12df8014013caede293133fff) SigV4 focused4/4 and independent signed local peer7/7 VM/native, API28/8 curated. [wang-hdfs faa651f](https://github.com/neko233-com/wang-hdfs/commit/faa651f1dcecfb3412c69b78e634f8ebc6570c42) strict metadata4/4 VM/native, 15 actual two-listener modes each plus2 known-status receipt modes (17 unique), API29/9 curated. [wang-spark b0ef742](https://github.com/neko233-com/wang-spark/commit/b0ef7421bc5ddd2345e0e5cfa9c81b8868845b5f) typed read-only REST4/4 and independent local20/20 VM/native each, API51/19 curated. These three are synthetic loopback, no live S3/HDFS/Spark or TLS in first stage. [wang-doris bb0cd0d](https://github.com/neko233-com/wang-doris/commit/bb0cd0dc8b8a5efb1eb9fe6727a45a086de55858) exact raw Stream Load status/label/counts VM/native3/3 and independent local11/11 each, API9/5 curated b2129066. [wang-flink 9adf536](https://github.com/neko233-com/wang-flink/commit/9adf5367cc6933919b6557de775e883314975691) monitoring and SQL Gateway v2 session/page lifecycle strict VM/native3/3 and local10/10 each (11-request lifecycle), API30/16 curated. Doris/Flink exact Wang1.0.10 b0f1664c, isolated exact HTTP1043854 cache and offline fixtures. No real service/TLS/large streaming/production. All six public main MIT with scoped reviewed manual Agent skill and AGENTS, no overwriting handcrafted instructions. Catalog now52 external rows (19 implemented/33 partial), external skill repository receipts92=52 official+40 supplemental; no core contract count change.

[gRPC cold installed receipt 0f02cd5](https://github.com/neko233-com/wang-grpc/commit/0f02cd5d5d63fac67c1a04d9244da78daf2ba200): fresh exact public grpc633e4e0+bytes44e15f7 root-only v3 lock `d078ed1f67dbaed527ae94adb638bb348740a83a9ac87b3b732513b32bf1e17d`, Wang1.0.10 b0f1664c strict7/205/25, Git disabled after lock. Actual nested installed test list JSON/VM/native1/1; independent ordinary app TCP fragmented/empty/error VM/native3/3 each. Lock unchanged, scratch removed. No new runtime inventory or real remote service/TLS claim.

S3 successor [85b40755](https://github.com/neko233-com/wang-s3/commit/85b407550cf79dc74e37c99f8f498698cced2af9): root shared range refactor strict VM/native5/5 each and prior independent signed local7/7 each, compiler API33/11 reviewed. Optional native Linux x64 TLS1.3 child actual synthetic peer9/9: exact signed object and 1TiB logical range with four real bytes, wrong CA/name, URL mismatch predispatch,302 no replay, wrong/duplicate ETag and truncation. Child API4/2 reviewed; ninth scoped child skill; exact reviewed local source gate, new public cold graph pending. No real S3/AWS credentials/cloud or other native target. Current source pin85b40755 supersedes initial39c1b37.

[S3 cold public graph 5024e297](https://github.com/neko233-com/wang-s3/commit/5024e2979a6fc9ac15ebb3ab079c590f1385997c): exact four v3 rows locked root/https same S3 source85b40755 and HTTP root/https exact reviewed source, unchanged lock423acefd, strict ordinary consumer and installed child API provenance identical direct entries. Actual native synthetic TLS gate is prior local reviewed source, not repeated cold; no real service.

**Optional big-data HTTPS / Flink row follow-up:** [Doris 6d315c7](https://github.com/neko233-com/wang-doris/commit/6d315c7569e5ec9349e26e58db328db7e86d6edd) root TLS-free, native synthetic direct BE TLS1.3/Basic14/14 (strict12/369/54, ELF62925812, b0f1.0.10/9bda archive); exact public four-row cold strict lock `5f5df6512d1eab67d4eb8b1c827b11c055abdc1204b3dae091a7abd0c2f1cfa7`, doc [1d66928](https://github.com/neko233-com/wang-doris/commit/1d66928ede618c3c2ee1885667f0ed55a77a8022). No real Doris/FE redirect/auth service. [HDFS 762d7ec](https://github.com/neko233-com/wang-hdfs/commit/762d7ec1b97c84bd36ab85c16375e62e88956b02) native actual15/15, root5/5 and selected11 local each; exact cold strict12/394/59 + child source API identical, lock `6a3cc08eea67295744a4bdc04c3bfb80572e81df4e1a9f2ac4f9c22e254afd04`, doc [f21d777](https://github.com/neko233-com/wang-hdfs/commit/f21d77731330d6e95708331aabae9edd25d24c2f), no real HDFS/Kerberos/write. [Spark cc9e6325](https://github.com/neko233-com/wang-spark/commit/cc9e632541cde520031082d133cd394dce78a983) native synthetic TLS monitoring19/19, root strict5/5 and local20/20 each, raw fetch private reject; cold exact graph strict12/418/64 lock `f285ff13b6076c1fc2b8045728b2838080c42ac51523b7f1a3ab909255016a64`, docs a665b72 public ancestor [eaddbcdb](https://github.com/neko233-com/wang-spark/commit/eaddbcdb4a90e406b642c3ab1d7cbd89bc1a5857), latest also optional standalone synthetic explicit submission/status strict8/282/47, pure4/4 and local13/13 each, approval fingerprint match; cold standalone separate pending. No real cluster/job/Connect/TLS control.

[Flink 9dba1b8](https://github.com/neko233-com/wang-flink/commit/9dba1b8626e7e9cce554d76e16a998d189de5a55) bounded exact scalar changelog rows, raw numeric lexemes, strict signed widths/decimal38, nullable vs missing, canonical ordered schema identity, 128 cols/1024 rows/16384 cells, logical byte caps, no nested unsupported/partial. Rows3/3 + prior3/3 VM/native each, peer10/10 each with actual 12-request two-page lifecycle. Exact cold root-only source+HTTP lock `10a0a831d50bb12555bd40b962cd0cb49841e94d481fcf02606c541170ed60d8`, offline nested list/VM/native3/3 docs95700db. [Flink 6756500](https://github.com/neko233-com/wang-flink/commit/6756500f59b76df3aa8deb219072e679fd021da6) root shared operation-specific plans and receipt policy, root no TLS, pure2/2 plus adjacent3/3 and local10/10 VM/native each. Optional actual native TLS1.3 synthetic19/19 whole monitor/explicit SQL Gateway lifecycle, anonymous/Bearer, no pretrust credentials, no replay, external raw dispatcher private rejections2. ELF c202a192, Wang1.0.10 b0f1664c and archive9bda; cold exact four-row strict13/427/69 and both external raw private rejects, lock `88acfe1944c0cac158c9ed36475f092b5ec2616515efd53fd181339378a5d36f`, docs [ffed6add](https://github.com/neko233-com/wang-flink/commit/ffed6adddfba247c9c85f4b993c2a212198b7c3c). Root API42/29 reviewed and child12/9. No live Flink/SQL execution/remote production. TLS actual staged source proofs separate from cold strict proofs. Current scoped child skills14, repositories92 and catalog52 unchanged.

**Exact temporal database/ORM and modern MySQL TLS auth:** [wang-pg 1e58cdf](https://github.com/neko233-com/wang-pg/commit/1e58cdfd97db51c6b47eac2785d0862d9c297c1d) finite PostgreSQL2000 epoch int64 timestamp/timestamptz OID1114/1184, distinct naive/UTC, finite interval [-211813488000000000,9223371331200000000), exact canonical UUID/raw16 OID2950 and typed null. Root strict3/186/28 and consumer4/187/28, focused temporal2+numeric2+binary3 each VM/native. Actual cached PG16.16 ARM64 Kiri one CPU/256MiB isolated random loopback SCRAM Mac VM/native, finite endpoints/>2^53/pre-epoch -1/UUID/null, commit and timezone change, four server infinities fail close no partial/no replay, independent psql exact two rows. Skill52206e84; prior optional TLS not rerun for new types. [wang-mysql 794936c](https://github.com/neko233-com/wang-mysql/commit/794936c61e7c1a569bf3a226e9af54ad4202200d) opt-in verified mandatory TLS1.3 caching_sha2_password fast/full and at most one same-plugin switch, no credentials before trust/RSA downgrade/replay. Root strict3/203/35, new2+adjacent1+3 VM/native, independent Go synthetic native Linux x64 21/21, strict7/313/48 ELF ccbea3b1, exact cold root/child unchanged lock `077602374e87b74b75dc749deb65e1241cc41a7fde1cb8af77604509892fcc5e`, docs a11a5a3, skill60937f7. Installed Oracle8.4/9.3 could not run missing dynamic library, no live Oracle claim; actual MariaDB native-password historical separate. [wang-orm 9770acd](https://github.com/neko233-com/wang-orm/commit/9770acd031d99f6cb61f92ee32f04ca1fe56c9eb) PG-only temporal/UUID typed complete schema, predispatch rejection for MySQL/SQLite even omitted/null, exact new result metadata/name/OID/nullability mismatch fail close no partial. Root typed5/5 and PG4/4, unchanged MySQL3/3 synthetic VM/native each. Actual disposable PG16.16 Mac VM/native CRUD/rollback, independent psql two UUID-key rows naive -1/UTC 9007199254740993 micros, strict6/274/37. Current cold exact three-row installed test v3 locks PG `3a8524d597d73c0b956dbab8d410c90318729d3df410ac7c74d0c5b9ac493296`, MySQL `ca39ea0c85481462b7e54a4cb7682ff4dac6b03ccedbe050979765d3f78b8e1a`, Git disabled nested list4/3 VM/native4/3, unchanged. Docs f38534a, skill cd742b2. All using Wang1.0.10 b0f1664c, no user database or remote/production/platform claim.

**Shared data HTTPS dependency graph:** [reproducible fixture](examples/data-https-shared-graph/README.md) explicit six v3 package rows with three source snapshots Flink6756500+Doris6d315c+HTTP1043854, independent child aliases share one exact HTTP root/member. Isolated fresh WANG_HOME cold acquisition observed28.85s wall, offline Git-disabled strict-check1.95s wall, 14 modules/353 functions/62 structs, lock unchanged `bf8fdd4d8fce21597d69e6a7f491e9f0eefb282cba6974d08d42ed2a79cd59d0` on b0f1.0.10 compiler. This is a single observation, not comparative timing, and no network calls or service pipeline executed.

**Big data follow-up:** [S3 ee52473](https://github.com/neko233-com/wang-s3/commit/ee52473d8e914b2de4e7d5fad4866f4f7e8b0712) current root API69/44 and optional HTTPS9/7, signed local typed pagination and bounded multipart (root multipart wire8/8 each VM/native), HTTPS typed list page9/9 and multipart11/11 actual native synthetic TLS. Latest exact cold graph lock `46e89eb2d9070a816f66bdc21f45bd9fd3f88201b7c474f14d67ae23dc38db39` strict11/365/61 + VM preflight and child provenance exact, docs b926f543. No real cloud, unbounded streaming. [HDFS 6d976e7](https://github.com/neko233-com/wang-hdfs/commit/6d976e711d4036dccde7563807ab77635c7feff8) internal transport visibility strict8/289/49, external internal/old alias reject, VM/native5/5 and four affected wire each, API32/13; prior HTTPS actual15/15 and cold lock historical. [Spark d0cf9ea](https://github.com/neko233-com/wang-spark/commit/d0cf9ea48905cbda822f78bcbf9ab7498c4773a1) standalone source eaddbcdb, fresh exact three-row graph strict9/283/47, lock `64926eb00fe5692a37a87d2a474853dbc39edd3f675055266c24fb2643ac194d`. Prior synthetic native HTTPS and standalone local gates separate, no real data cluster job. All remain partial; 52 catalog/92 repository skills/14 child skills unchanged.

**Optional PG pool and checked CSPRNG:** [wang-pg 6d07952](https://github.com/neko233-com/wang-pg/commit/6d079526be2438a5bb7c72bd40f890bd50db1381) root runtime unchanged; opt-in same-repo private opaque generation lease single-owner 1–64 local SCRAM slots, no raw Session, explicit caller unique32B identity/fresh nonce, exact DISCARD ALL or hard-close, no automatic retry/replay. Actual PG16.16 Kiri disposable strict5/208/33 Mac VM/native two distinct backend PIDs, reuse same PID cleaned temp/settings, stale/cross distinct owner, idle expiry, active transaction hard-close rollback, unknown fail-close then new PID, independent psql one row per lane/zero residual. Pure admission+overflow1+1 each and three external privacy negative. Cold exact two-row v3 `4274f7cc79761f857a4ae9992d02f7ef8ad205e308f8a64353efaf4f5707e4a4`, strict5/206/33, nested list1/VM/native1/1 exact Git disabled; docs/child skill0bc14d1, root skill e0b7b06. Separate core [Crypto.SecureRandomBytes](secure-random.md) exact [777b493d](https://github.com/neko233-com/wang-lang/commit/777b493dca33bd14e4bc3f81f96747f24d2e8d26), bounded Result<bytes,string> desktop OS CSPRNG without weak fallback, core4, Mac VM/WBC/native2/2, native C injected failure, actual Linux x64 static Kiri; Win64 link only, disconnected before transfer/run. Use explicit CSPRNG result for protocol caller secrets when verified target, no change to legacy UUID. No production, TLS pool or concurrent sharing claim.

**Checked bilingual DB API reference:** PG [291b101](https://github.com/neko233-com/wang-pg/commit/291b101a521784736530b0794e13271048ebd9ad), MySQL [7e8934a](https://github.com/neko233-com/wang-mysql/commit/7e8934a2dcec8c1518b3e8f33667a551f01a59e9), ORM [633ff0f](https://github.com/neko233-com/wang-orm/commit/633ff0fc26908a1751a41626bed4df99bc0a485f) docs-only verified with compiler2dcb5f; root125/10,143/6,88/15 and optional pool5/5,TLS7/7,PG adapter4/4 declaration/reviewed counts; total372/47 bilingual reviewed,325 explicitly structural-only. Actual six deterministic Check and immutable offline child provenance, four-row lock eea3ec06 and three-row lock3a8524d5 unchanged. [Reproduce exact graph and HTML](examples/database-api-graphs/README.md). No runtime execution inferred from docs.

**HTTP/S3/HDFS data follow-up:** [wang-http ec19cda](https://github.com/neko233-com/wang-http/commit/ec19cda03c975cf88c085ef19447426253bcdcb7) exact 64-bit PUT head, child private verified native Linux fixed length1B–6GiB logical, windows≤65664 bytes, one deadline, explicit Finish/Abort, native synthetic14/14 with 1MiB+1 real generated stream, root strict7/265/43 and VM/native2/2; child strict10/371/54, API20/10. Child skill b6e25fe and root fcd70c1, prior joint S3+HTTP cold exact four-row ca082216 strict12/482/75, native current source local, no live service. [S3 517078f](https://github.com/neko233-com/wang-s3/commit/517078f74860ebd267782fb01b676279792a8d9a) private official SigV4 aws-chunked, exact held-stream multipart native9/9 (5MiB+4 real bytes), separate resumable bounded segment+checkpoint download native7/7 two persisted/reconciled windows/high logical offset, root API101/76 and child15/13. Cold exact same root/member and HTTP root/member lock6c355d92 strict12/522/81, docs ab1b513, installed provenance d1322337. No live cloud/whole-file assembly/power-loss transaction or giant disk test. [HDFS 4627db6](https://github.com/neko233-com/wang-hdfs/commit/4627db60c7915516ed4f5a56a22ac8466fe6237b) read-only immutable LISTSTATUS_BATCH UTF8 cursor, strict bounds no backtracking/partial/automatic next, root VM/native3/3 and local8/8 each; actual native synthetic TLS10/10 strict12/409/61, no real HDFS/Kerberos/write. Current exact cold four-row lock4783af3b strict11/324/52, VM exact suffix/no-network and child10/4 direct provenance, docs9c6e6dc. All remain partial; 52 catalog,92 repository skills,15 scoped children.

**Secure UUID and explicit protocol entropy:** [wang-uuid f691196](https://github.com/neko233-com/wang-uuid/commit/f691196a77a213eba4dd3f156390afdd4ea849c1) existing public library current source, historical tag v0.1.0 preserved unchanged. Const migration, legacy New/V7 seeded/backend-dependent wrappers retained, RFC Variant10 corrected only nibble8–B. NewSecure RFC9562 v4 122 OS random bits and Version7Secure/Version7SecureAt RFC v7 exact unsigned48-bit Unix ms +74 random bits, explicit typed Result and invalid predispatch timestamp, no same-ms/global monotonic guarantee or weak fallback. Exact compiler d96b5252, strict root1/16/0 and consumer2/22/0, VM/native6/6 + private golden1/1 each, WBC secure1/1, deterministic zero test-host clock returns ClockUnavailable, ordinary actual Mac wall/OS VM/native and Linux x64 static ELF43c717e Kiri PASS. Skill be75a85. Windows not actual; UUIDs IDs not auth keys. Docs-only explicit CSPRNG caller formatting guidance [PG a8aeefe](https://github.com/neko233-com/wang-pg/commit/a8aeefe4262daf9fb7026545df30fd1f479fd03e), [Redis7ab983b](https://github.com/neko233-com/wang-redis/commit/7ab983b95b0c715f75a6b7e2d4172db2595b44b4), [WebSocket7d74bbb](https://github.com/neko233-com/wang-websocket/commit/7d74bbb3c499a11c4dc43282a4436a5a295184de), [JWT5d9ed2f](https://github.com/neko233-com/wang-jwt/commit/5d9ed2ff51d20dff739aa6e2225aace21b6714db). [Actual explicit protocol-format example](examples/security-entropy/README.md), strict2/44/7 Mac VM/native1/1, no credentials output/service execution. Core verified desktop boundary and existing protocol auth/side-channel limitations unchanged. Catalog/repository/child skill counts unchanged.

Current exact partial updates: [HTTP 9be501bf](https://github.com/neko233-com/wang-http/commit/9be501bf0fae9df267ceb480c91050b86bba401d) explicit bounded PUT Continue local10/10 each VM/native and synthetic TLS native12/12; [HDFS 519a351](https://github.com/neko233-com/wang-hdfs/commit/519a351dc4630ae8c90790beaffeed9e8d47335f) scoped CREATE local19/19 each and native TLS synthetic15/15, no real cluster; exact shared HTTP/HDFS four-row cold graph strict11/350/56 lock `256abdd5f4f0bc29f37ca132a7ad04371fff7d04f08f01dc274c39df47b3755e` unchanged. [ORM 3ac6a9e](https://github.com/neko233-com/wang-orm/commit/3ac6a9e37fb250b45da966ccd402ac8394c30d7f) actual disposable MariaDB11.8.10 typed CRUD/rollback Mac VM/native, independent SQL exact two rows, signed widths/boolean/UTF8/raw BLOB/NULL/empty/exact DECIMAL65,38. Checked metadata/cell or multi-affected mismatch closes with observed count and explicit unknown/no replay; no rollback guarantee. Exact cold nested PG4/4 and MySQL4/4 each VM/native, lock `66d617230db1f4f6aa23b3b393298c3da1beffbcf2f1042567ad156e575c94b1` and `8e867bae2613140fbd187db66a374cb484cadab6cb3895da574a2f5a4f951dcf`, docs39b9fbc; no production/Oracle claim.

Current backend scopes: [PG ba26c5c](https://github.com/neko233-com/wang-pg/commit/ba26c5c73d012407d95d88689b22c99431dbe0b2) optional mandatory verified TLS1.3 pool reuses one private bounded engine; actual disposable PG16.16 two slots/reset/active rollback/unknown/stale/no residual native Linux x64 target, adjacent local pool Mac VM/native; cold exact four-row lock `6cfd4f1e4f63bc8bf4565fdb8707eed3b3e1b4e7e407e9b37bea78419338997c` strict8/258/41 and native link separate. [Crypto19bcc76](https://github.com/neko233-com/wang-crypto/commit/19bcc762daa36fda8e96c394311f5e5e4b82dc1f) optional pure official RFC7677 helper VM/native2/2, root remote canonical fix preserved. [Mongo5b97310](https://github.com/neko233-com/wang-mongo/commit/5b973108a05333c4e3a5d9d9cbcd09b75af23e1f) actual trusted loopback standalone bounded SCRAM-SHA256/typed CRUD cached Mongo7.0.50 ARM64 matching aarch64 Kiri host512MiB1CPU, Mac VM/native, independent exact two records; synthetic peer9/9 each, exact cold lock `291ff9d96f7154e60ed599c73138cde55a73cec505f33c756dc60e165e626320` strict6/190/23 and nested2/2 each VM/native. No Mongo TLS or external production; root legacy not production default.

[HTTP9697fb0](https://github.com/neko233-com/wang-http/commit/9697fb051a748dc016437ac3d7295254a0d5a1cb) optional held fixed-length TLS PUT explicit interim100 synthetic19/19; [HDFS82f2e51](https://github.com/neko233-com/wang-hdfs/commit/82f2e513d2583a97b26a1ff5c895c853a550765b) held-source CREATE verified synthetic15/15 (1MiB+1), exact shared four-row lock `3e34d032a9c003b7c32ac91ff99725d0af77ff58d13563b7d7ed6d555e49d86c` strict12/441/66 and VM no-network oversize; [S3 ea3e23f](https://github.com/neko233-com/wang-s3/commit/ea3e23f62935bc6345b2894054b0919e8fc38d1f) unprivileged anonymous held assembly actual Linux amd64 target on aarch64 Kiri (not physical x64 throughput),7B direct/saved + logical1TiB abort; signed HTTPS10/10, cold lock `6e366b792175ea0d43f61e6aedf9cdd75b3f00dcd29cbab6f15c4e7d90428997` strict12/540/83, VM Unsupported no-network. No real cloud/Hadoop. Current catalog52/repository skills92/optional child skill pairs18; no core completion inflation.

Current [Mongo a96a184](https://github.com/neko233-com/wang-mongo/commit/a96a184984584ff4c66c4bf2104f325b2c02ffa5) shared bounded local/TLS SCRAM engine: transitional explicit CWANG=1 static Linux amd64 guest TLS-only actual disposable Mongo7.0.50 ARM64 matching AArch64 Kiri, independent Go trust refusal2, typed CRUD and independent TLS mongosh exact one record; pure explicit CWANG=0 stock target independent peer2/2 actual no external archive/compiler guest, ELF b09141b7. Stock0 external TLS currently refuses before output; official bundled provider final pending. Exact cold four-row lock `cf4ce2ced28d88db100cb4846f3446946f6bc291bb4ea5c889a7ed7f449901c4` strict8/234/30 and transitional native link separate; source/docs f3c1182. [Spark90d13c8](https://github.com/neko233-com/wang-spark/commit/90d13c8e8a22d4e70524190bc815073610308c95) optional exact Spark Connect v4 local finite h2c and narrow Arrow scalar int32/int64/float64 raw bits; current explicit stock0 wide+old pure2/2 each VM/WBC, independent wide VM2/2 and stock Linux amd64 guest2/2 on ARM64 Kiri, identical ELF c700d662 empty PATH, no user archive/toolchain. Exact cold four-row lock `9ebffb55672fe565aa2ae043e31f6b3516e4e59dd8605f50e9c211692fde6d12` strict10/351/45, offline VM malformed refuses, child18/12 direct API provenance. No real Spark or production. Scope20 child skills,52 external catalog rows,92 external repositories.

Official libraries now carry final v2 **stock CWANG=0 policy** requiring compiler-shipped providers including optional TLS/H2/H3/QUIC/GUI; no user external archive/library/toolchain for official capabilities, external1 only explicit foreign user provider or historical transitional compatibility. All92 public repository roots and112 AGENTS files exact verified, six remote-only local unchanged,0 pending. This is policy publication, not completed stock-provider functionality. See central library-cwang-policy receipt and guidance.

**MySQL bounded stock0 pool:** [source 381609f](https://github.com/neko233-com/wang-mysql/commit/381609fec934305ae151c9325acec0daf19e6703), [cold receipt 87c8eaa](https://github.com/neko233-com/wang-mysql/commit/87c8eaa1f95dae621eb6b81d0709dc2acca56bce), [root skill 25c05db](https://github.com/neko233-com/wang-mysql/commit/25c05dbcd13fc2968448bccf597727439e5928c6). Private single-owner 1–64 leases, exact checked reset and original schema/charset, fail-close unknown without replay. Actual empty-PATH stock0 Linux amd64 target native client and cached ARM64 MariaDB11.8 on AArch64 Kiri private loopback namespace, typed CRUD independent one row and zero residual sessions. Fresh exact root/member two-row v3 lock `27dce8bce2b109832722e4d788904363cb119474a3f2acae640b4949add18348` unchanged after no-network strict5/243/42 and stock static link; no database rerun. Existing WBC auth mock Channel receiver red tracked separately, no hidden hosted fallback. No physical x64 performance, general TLS pool, user DB or production claim. Root+child AGENTS three v2 markers verified.

**MySQL official bundled stock0 TLS:** [proof 5d0b683](https://github.com/neko233-com/wang-mysql/commit/5d0b68364a73de0b42710dc9fff21bd8fcbad02d), [root skill 26167c7](https://github.com/neko233-com/wang-mysql/commit/26167c7142495df13d5249263e92d5785613f09e), exact source25c05db + compiler afc6a807. Fresh immutable root/member v3 lock `c9c02fb195484b33a6356baa21feddacc94b3679b457d88cdcd45d8f22087437` unchanged with Git-only clean PATH, blocked Git network after acquisition, CWANG=0 no external archive/toolchain. Independent SHA2 mock21/21 static amd64 guest and separate actual cached TLS-only MariaDB11.8.10 ARM64 private loopback, ten fresh sessions, trust/auth/plaintext refusals and independent typed committed row. AArch64 Kiri host, no physical x64 throughput or live Oracle/TLS pool/other platform. Current WBC auth mock1+2 corrected on5ec2fda, prior archive1 receipts historical.

**Mongo official bundled stock0 TLS:** [proof ec71d94](https://github.com/neko233-com/wang-mongo/commit/ec71d94a6124113854c2646d536e2de3993eab62), exact Mongo f3c1182 and crypto SCRAM19bcc762, compiler afc6a807, fresh four-row v3 lock `ccef685ea2c0e9b2b502ae0b7b83a3d5641db41de308da939ec4dbbcbd1eb32d` unchanged with Git-only clean PATH and Git network disabled. Stock0 static native amd64 target ELF bc4908e3, ARM64 cached Mongo7.0.50 TLS-only private loopback and independent wrong trust peer2, actual bounded SCRAM typed CRUD and independent precise one row/cleanup. AArch64 Kiri host, no user DB, remote/general production, wider targets or physical x64 performance. Historical external archive1 receipts only.

**PostgreSQL official bundled stock0 TLS pool:** [proof829f46f](https://github.com/neko233-com/wang-pg/commit/829f46f1b628a3f976b281854d820d2c60271bf7), exact root/pool/tls/pool-tls0549ad2, compiler afc6a807, four-row lock `a012b257ca7ab7fc3b3a8db7c85727bd0c3ed90872beb60a165ffe5c0babcbb3` unchanged Git-only offline PATH, strict8/258/41, Linux amd64 static ELF ff578993, no external archive/toolchain. Actual cached PostgreSQL16.16 ARM64 private loopback and amd64 guest on AArch64 Kiri, SSLRequest N/X no startup, TLS1.3, trust/auth/plaintext refusal, two-slot pool reset/rollback/unknown close and independent one row/zero residual sessions. Shared pg_tls transport actual; separate direct TLS script migrated only, policy/syntax checked, not rerun. No production/user DB, physical x64 throughput or other targets.

**PC installer official catalog partial row (six package roots):** [current exact reviewed root snapshot258cce7](https://github.com/neko233-com/wang-pc-installer/commit/258cce7c0090bc4d2c5d6cfb70e81fb4e75e7008), [verified docs head b7ffee9](https://github.com/neko233-com/wang-pc-installer/commit/b7ffee92f4619f7198e1589ea78e8ab2a07d7aaa), root pure manifest/dry-run/CLI historical VM/WBC8/8, CLI VM19/19/Linux guest20/20, no install. [MSI 91accd3](https://github.com/neko233-com/wang-pc-installer/commit/91accd32b08cba4751af494021b147d556f2fc6e) localized long-name/shortcut plan VM/WBC/Mac stock0 native4/4 each, WMSI2 pure2/2 each, 1297 independent refusals, later [fixed managed sequence17e1ff6](https://github.com/neko233-com/wang-pc-installer/commit/17e1ff68cd9b3cf89253f00e5fe4898d557e82ce) pure VM/WBC/Mac stock0 native2/2 each, 24 standard rows/preflight data, API32/32; WMSI1 native parser rejects2. [Physical Windows maintainer references f18c27d](https://github.com/neko233-com/wang-pc-installer/commit/f18c27dd856892f84f897dedd18dd9a3748a075c) real 20KiB COM database, actual codepage936/language2052 Chinese long names/summary/two HKCU shortcuts and exact CAB117 readback, separate protected NTFS owner/inherited ACE and handle-only cleanup. Not Wang-generated MSI; [stock0 compiler candidate 8b3b3140](https://github.com/neko233-com/wang-lang/commit/8b3b314023df0a2fff2bd960edaa42ee7736539c) crosslinks, Wine ACL actual red before any result, physical Wang PE generation/readback still open. [DMG manifest-bound source5530a60](https://github.com/neko233-com/wang-pc-installer/commit/5530a6052b934b536e6d51048824d67dea414f22) actual stock Mac arm64 HFSX/UDIF and read-only owned mount+detach, cold strict9/353/59 byte-identical, API17/13. [Signed DMG source8bc789c7](https://github.com/neko233-com/wang-pc-installer/commit/8bc789c7e7400430929e6e70ec7f529a6f19cfcb) publisher-verified image and six signature cases, cold strict12/376/65 byte-identical actual, API8/6; separate developer-only known marker exit0, no install or OS trust. [Trust recovery ecfc8f9](https://github.com/neko233-com/wang-pc-installer/commit/ecfc8f9c0cc8baa48588e83a70aa66721d2a564b) current bounded protected journal/immutable generation/StageOnly+recovery model, VM/WBC2/2 each affected and actual Mac stock0 pure strict7/160/37 API25/24; protected external state provider and real managed actions remain open. [Signed Agent preview258cce7](https://github.com/neko233-com/wang-pc-installer/commit/258cce7c0090bc4d2c5d6cfb70e81fb4e75e7008) actual direct and exact three-row cold stock Mac arm64 JSON38/38 with unchanged snapshots, API2/2, read-only stage/recovery preview not apply authority. Historical exact cold receipts preserved in machine-readable skill evidence. No complete install/upgrade/repair/uninstall production lifecycle claim.

**Official stock0 installed HTTPS data gates:** [s3 718e587](https://github.com/neko233-com/wang-s3/commit/718e587443970b2465a16406e2f1507cac4a1f16) exact 10/10 signed TLS ranged assembly, unprivileged UID65534, exact held publication plus wrong ETag/total/chain/CA/scope, occupied/race/early refusals, strict 12/540/83, ELF ac5c3965, four v3 rows root/child + pinned HTTP, clean HOME Git-only PATH, lock/compiler stable; [hdfs 68f34ce](https://github.com/neko233-com/wang-hdfs/commit/68f34ce286f6f61dd851256bd22c89be42216d04) exact 15/15 held-source 1MiB+1 CREATE, exact synthetic NameNode/DataNode TLS identity, wrong trust/host/scope/token, truncate/overwrite/source failure refusals and no replay, strict 12/447/66, ELF 074e1fa7, four v3 rows root/child + pinned HTTP, clean HOME Git-only PATH, lock/compiler stable; [spark f1809d7](https://github.com/neko233-com/wang-spark/commit/f1809d7e97671a6df329017f241a3cf8211e30a5) exact 19/19 read-only HTTPS monitoring endpoints, wrong identity, oversized list, duplicate JSON, wrong CA/name/scope/identifier, redirect and truncation refusals, strict 12/424/64, ELF cc588b8e, four v3 rows root/child + pinned HTTP, clean HOME Git-only PATH, lock/compiler stable. Same exact compiler f7ccb924 (public core8b3b3140); no external archives/toolchain, Linux amd64 target guests on physical AArch64 Kiri, network-none synthetic peers; no real cluster, other platforms or performance claim. Historical CWANG1 receipts remain historical only.

**Installer distribution follow-up [9d5d0a4](https://github.com/neko233-com/wang-pc-installer/commit/9d5d0a47626d7db574ceee2ef1bdc1585a994870):** physical Windows standard sequence COM maintainer-only [a2359b6](https://github.com/neko233-com/wang-pc-installer/commit/a2359b6519cf99fadcd03d5cbc478eca6e4f92fd) actual 14 tables, 24 actions, 22 actual NULL, two folders, four conditions, CP936/2052 and CAB117 exact; 24,576-byte database no install, native Wang PE still pending. WMSI3 held streaming design [70e4a22](https://github.com/neko233-com/wang-pc-installer/commit/70e4a22dc72915aff19fdef9e136002310c0d728) 32MiB/64 files, not implemented native, chosen GUI font + OFL exact, no hidden downloads/substitutions. DMG actual stock Mac reads pinned 10,559,284-byte font in 41 bounded held windows and OFL, exact independent SHA; recipe only, no large image or publication, API25/20. Signed/preview historical receipts separate. Six package roots, 93 repositories and 119 AGENTS unchanged.

**Additional official stock0 installed HTTPS:** [ai 8f39978](https://github.com/neko233-com/wang-ai/commit/8f399788638d2e9a82cd90e50114d86f3473a4e4) 13/13 JSON chat, complete SSE tools, missing DONE/argument budget/media/bad JSON, status/redirect no replay, wrong CA/name, invalid token, oversize/stall; no tool execution, provider or billing, strict 12/405/63, lock `85a9c5b8152bbd1025ed063e948505d72375dc9cce22657e884e24597e5b0ab3` unchanged, ELF 29f327eb; [clickhouse f82d1d8](https://github.com/neko233-com/wang-clickhouse/commit/f82d1d8d015b1af0c683349607dbefe2a1d8ddad) 15/15 typed query/insert, unexpected body, delayed exception header/marker, status/redirect no replay, wrong CA/name, invalid auth/insecure/bad table, size/stall/truncation; no real database, strict 11/350/48, lock `99e9abb5738400c79d5ff96bdc0269ae1742361d1cd8a2d8f2ecd41ac701fda4` unchanged, ELF 8641fc99; [flink 1e3d171](https://github.com/neko233-com/wang-flink/commit/1e3d171671845e2cb40eb21e15067ce4374289fd) 19/19 full synthetic lifecycle and typed monitor with two private dispatcher checks; no real cluster or remote SQL, strict 13/433/69, lock `85f1c6315e52c30653e8cf1f771c82b4daf90eeffae7d9016fc629f0222c3fe3` unchanged, ELF f09811ec; [doris c1b3c16](https://github.com/neko233-com/wang-doris/commit/c1b3c1684210a98d325213f4ecf74099695aca02) 14/14 typed direct BE Stream Load with trust/auth/status/framing refusal and no replay; no real Doris, strict 12/375/54, lock `a6d8368e0741b852476caf36380d728ab2fdc14c3c32f21ee4e8585935a7402b` unchanged, ELF 84b34de9. Exact four-row cold root/member graph, Git-only PATH/clean HOME, Git network disabled after acquisition; no external archive/toolchain. AI/ClickHouse compiler f7ccb924, Flink/Doris compiler13d2b4c4, Linux amd64 target guests on physical AArch64 Kiri, 1CPU/256MiB/network-none. All actual synthetic; no real AI payment/tool execution/database/Flink/Doris or physical x64 performance. No scope count change.

**Official new secure children:** [HTTP94b242b](https://github.com/neko233-com/wang-http/commit/94b242b6d8e571b53cdffc1791e47a37dfd76d4a) exact singular Content-Type/Encoding duplicate/trailer refusal, VM/native1/1 and adjacent4/4 each, older f7ccb WBC E_VIRTUAL_SIGNATURE also reproduced on exact prior418e0f6; no WBC claim. [Elasticsearch ab1b401](https://github.com/neko233-com/wang-elasticsearch/commit/ab1b4016146c20e7164b1e0445bcc6be4c2a0f20) root typed plan/legacy1+6 each, optional fixed-index verified HTTPS stock0 cold native22/22, strict12/428/61 lock fea6d5cf unchanged. [gRPC 3b782ed](https://github.com/neko233-com/wang-grpc/commit/3b782ed4c5461828757458f932e365260aa42e51) borrowed fresh trusted wire root1+10 VM/native each and optional private exact H2 TLS native20/20, strict10/352/46 lock4cb5770a unchanged. Both exact official bundled stock0 f7ccb924 compiler, Git-only PATH/clean HOME/Git network disabled after lock and empty child PATH; physical AArch64 Kiri amd64 target guest synthetic only, no real cluster/provider, bearer/mTLS gRPC, physical x64 performance or full production. 28 scoped pairs/121 AGENTS, 93 repository rows unchanged.


**Latest exact backend/installer scoped receipts (54 catalog +40 supplemental, 94 repos, 31 children, 125 direct AGENTS/skill scopes):** [ADK source ab241bf](https://github.com/neko233-com/adk-wang/commit/ab241bfba28527ad8e6024661f7d3c4d0d8e3768), public [exact policy/skill5426cb4](https://github.com/neko233-com/adk-wang/commit/5426cb4fa18bccaee138343e0116baf89c832354): explicit RunSerialBatch plus actual blocking worker waves, current6/6 VM/WBC/native, prior serial8/8 VM/native and affected retry/telemetry/sequence/serial5/5 VM. Known usage and Generate invocation counts retained under oversized/retained-content discard, incomplete/overflow explicit, exact v2 wire; prior 128 synthetic20ms jobs1/8/32/64 actual peaks1/8/27/38 and second sampled OS thread rows2/9/28/39, no real provider or coroutine-first RunParallel. ModelAttempts not wire/bill count; MaxTotalTokens post-response threshold.
[HTTP cooperative9e6b1ca](https://github.com/neko233-com/wang-http/commit/9e6b1ca11bd7eab48af78ca009eb92bd754a2e7e) + skill2cd8499: only explicit local plaintext native single-owner readiness, parser reused; actual Mac arm64 six modes, independent holds8 requests in flight and interleaved replies, sampled client one OS thread; four paced binary131073B requests/65537B replies, unknown timeout/cancel/malformed, no replay/credentials. Not Wang async/await, TLS, real provider or new Windows/Linux proof.
[Redis shared wire576630df](https://github.com/neko233-com/wang-redis/commit/576630df15364aa86f94143d0d2e4ee4221e226e) / [official stock0 TLS cold a9c7b335](https://github.com/neko233-com/wang-redis/commit/a9c7b33599b8566da6aae7c44ef34ad5edf8b4de), root skillb1e94e5: exact cold two-row lock972e85f065a355f608e631205d24ddd8897550d142161d968dd256cd52714dab strict6/330/47, disposable Redis7.4.12 ARM64 TLS1.3-only and amd64 target guest, ACL pipeline/transaction/Streams, independent counter2/UTF8/PEL0 plus synthetic7 negatives, no raw secure generic command, replay, TLS subscriber or real DB.
[Installer eight direct roots e8541427](https://github.com/neko233-com/wang-pc-installer/commit/e8541427beb895b6fdeda7d5ef4f2ec2bb3e92c0), source snapshotc7b7dcd: signed GUI Mac DMG actual16814167B with pinned10559284B font+OFL, readonly mounted/detached; no protected commit/install. Setup experimental unsigned pack/inspect, current failclosed install/uninstall and actual affected VM/WBC9/9; signed setup raw WPCI dual-signed read-only StageOnly actual VM/Mac native12 each, WBC1 same12, fresh exact three-row v3 lock2ad4cd210dc5b57818ea1b933aca7373371b1a21a78553dbb4fdbd5c772e0d52 strict10/309/53 offline VM12; no actual PE execution, MSI install or application mutation. Latest preview schema native Mac41/41. Native stock Win WMSI2 core cross-link a28be19a is link-only, physical independent COM/NTFS reference distinct. Exact current roots/source scopes and prior evidence retained in [agent receipts](library-agent-skill-receipts.json).
