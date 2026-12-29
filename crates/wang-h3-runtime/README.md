# Isolated mature HTTP/3 QUIC feasibility / 原生 HTTP/3 QUIC 可行性

**Standalone mature Rust proof executable, isolated caller-driven static C ABI, and explicit Wang native Linux x64 musl AOT now verified; not proxysss-wang.** See [Wang native API](../../docs/native-h3.md). See [C ABI](docs-api.md). Actual UDP loopback between separate client/server processes using the same pinned mature h3 0.0.9, h3-quinn 0.0.12, Quinn 0.11.12 (quinn-proto 0.11.19), rustls 0.23.46, Tokio 1.55.0. Independent implementation interoperability is unverified: local system curl has no HTTP3, no cached quic-go module or aioquic. No downloads or default workspace dependency.

## Exact proof scope

- One current-thread Tokio runtime per process, QUIC connection only fixed numeric IPv4 loopback, HTTPS request authority exact localhost port; at most 8 bidirectional/8 unidirectional transport streams, fixture one connection and exactly four accepted application streams. 16KiB per-stream receive window, 64KiB connection receive/send windows, 8KiB generated DATA chunk, 16KiB field section, ≤128 request ordinary fields; 5s idle/10s process test timeout; no datagrams or 0-RTT. Mature library owns QUIC loss recovery/congestion/framing, not a bespoke cryptographic implementation.
- TLS1.3 exact h3 ALPN, explicit trusted CA and SAN/name validation, no HTTP1/H2/plaintext fallback. Wait for authenticated handshake before H3. No dynamic destinations, retries or replay.
- Actual held upload with strict proof that total upload did not complete before independent fast stream; exact 256KiB in both directions, request/response trailers followed by explicit FIN, reset/STOP_SENDING and another stream on same connection, server GOAWAY. No large files/bodies, streamed 8KiB pattern.
- Four separate negative origins for wrong CA, wrong name, wrong ALPN, omitted ALPN; no accepted application bidi stream, no timeout counted as success. Disposable ephemeral certificates only. Not production rate/capacity, independent client support, public deployment, H3 datagram/WebTransport, migration/0-RTT, or complete security review.

## Reproduce

```sh
bash crates/wang-h3-runtime/run-proof.sh --mac
bash crates/wang-h3-runtime/run-proof.sh --linux
```

Offline pinned Cargo, 2 build workers; use cached Rust toolchain and local Kiri Ubuntu x64 emulated, network-none, 1CPU/256MiB/pids64, 45s cap. Separate processes, one pair at a time, exact child cleanup. No public network, paid CI or downloads. Linux static-pie ELF actual local Kiri passed, Mac arm64 actual separate process loopback passed. Initial fixture timed out at receive window/large DATA boundary and missing explicit FIN after trailers; corrected 8KiB application chunk and explicit finish in both directions; final actual proof validated. All transient build artifacts and keys removed.

SHA256:
- Mac proof `90cb3bb4e177548f5c5489366d013daee62638962b75a3395f95fe8cc830a22f`
- Linux x64 static-pie ELF `b9f0cbfa651c9a7cfec25b6bc07d7a30b5e1e37ed7d6b69a569675223aa5d508`
- Source `d4b525d8644a0a94c124554b54d1d3a1334b9e59a1034e4de12a56af184a9457`
- Cargo.lock `24e33928d14f95b0246d17f3742f7a80bc00225e42d98819149df02859b1f4eb`
- Gate `4855e12eeb763899444a044103790b5d97d5322e9eb3d32b5c6e54ec98c80aec`.

Next: fixed origin route and applied Wang gateway, independent HTTP/3 peer, then security/fuzz and pressure. Avoid blocking foreign runtime or hidden unbounded worker/task pool. Do not claim shipping HTTP3 support from this feasibility.

中文：本仓库仅独立原型，成熟 QUIC/H3 栈、独立进程真实回环 UDP、TLS1.3 h3 严格认证、多流压力隔离、双向 256KiB、尾部 FIN、重置、GOAWAY，及 CA/名称/ALPN 负例实测。Mac 与 Linux x64 Kiri 通过；两侧同一协议库，不是独立实现互通，也未接入 Wang AOT/代理，不等于生产签核。

## Caller-driven H3 API cut

Actual Mac and Linux x64 static-pie Kiri C ABI same-stack UDP endpoints: one current-thread runtime per endpoint, explicit bounded drive, no hidden OS worker, 256KiB duplex and withheld current DATA event while independent fast completes, request/response trailers, cancel and same-connection recovery, exact 8 retained streams and ninth AGAIN then eight cancellations, direct mature peer four active QUIC connections and fifth refused, process endpoint cap4, monotonic IDs, wrong owner/stale/close/CA/name invalid. This stage uses the same mature implementation, not independent interoperability. Actual cap test direct peers use a separate explicitly driven Tokio runtime. Initial cap fixture created timer outside runtime and trapped, corrected fixture; actual gates passed.

See [ABI and bounds](docs-api.md); `run-proof.sh --api-mac` and `--api-linux`.

Exact SHA256: Mac debug API proof `1f4a3f82c1d413a7919fa10fd43edfbdad5e6c965b500edb929b2cbd03654570`, Linux static API proof `97a0f73e78244f28de1b5e733316b32b8990a460b1df383e5dbee3e5a9e2ca08`, static archive `2426e78c0358208472e6cc22c31a039f88c7669b9c32ac0280a2f6d8564c4ac8`, lib `eff70a240dc21ef62804357e4b0ff3f74dfd45b5c6ffede6ac7b25e71f054ffc`, metadata `17e8de68fc87327cb5d90743b546dfef86a7434261f344dc3cbb1713eda1859a`, shared transport `d0d67cfbde32a0f23198a23129e1b25d048dc15102b29690ea445cdef3c6492e`, gate `4c2931fa16bad11d02becde0c53290f8bf07e1f46cf9aee77a4ae722dba7f754`, unchanged lock `24e33928d14f95b0246d17f3742f7a80bc00225e42d98819149df02859b1f4eb`. Prior separate-process proof receipt refers to its original commit; TLS transport helpers now shared by both binary and library. Separate native Wang AOT proof now available in docs/native-h3.md; no applied H3 gateway, public or performance signoff.

Optional explicit server BeginDrain (native and C ABI) now actual Mac/Linux verified with mature GOAWAY, no-new admission, active32KiB response/trailer, cooperative peer close, role/idempotence guards. No claim of reciprocal transport acknowledgment; applied operator deadline/force is separate. See native-h3.md and `run-native-proof.sh /absolute/compiler --drain`.
