# Native HTTP/3 QUIC / 原生 HTTP/3 QUIC

Explicit standalone Linux x64 musl AOT only, using [mature isolated H3 ABI](../crates/wang-h3-runtime/docs-api.md), pinned h3/Quinn/rustls/Tokio. No root Cargo/default linker dependency; ordinary builds ignore archive environment. Native H3 owns a bounded numeric IPv4 loopback UDP endpoint, one caller-driven current-thread runtime per endpoint, TLS1.3 exact h3 ALPN, explicit root/name verification, no 0-RTT/datagram/public bind/DNS/fallback. No H2/TLS co-link: independent Rust static archives cannot be safely concatenated; combined H3/H2/TLS needs separate proof. Unsupported native targets and VM/WBC reject; no silent substitution.

```wang
Net.H3Listen(cert: bytes, key: bytes, address: string) -> int64
Net.H3Connect(ca: bytes, name: string, address: string) -> int64
Net.H3Drive(endpoint: int64, milliseconds: int32) -> int32
Net.H3Status(endpoint: int64) -> int32
Net.H3LocalAddr(endpoint: int64, output: bytes, offset: int64, length: int64) -> int32
Net.H3NextEvent(endpoint: int64, output: bytes, offset: int64, length: int64) -> int32
Net.H3Request(endpoint: int64, conn: int64, headers: bytes, offset: int64, length: int64, end: bool) -> int64
Net.H3Response(endpoint: int64, stream: int64, headers: bytes, offset: int64, length: int64, end: bool) -> int32
Net.H3Data(endpoint: int64, stream: int64, data: bytes, offset: int64, length: int64, end: bool) -> int32
Net.H3Trailers(endpoint: int64, stream: int64, headers: bytes, offset: int64, length: int64) -> int32
Net.H3Consume(endpoint: int64, stream: int64, count: int32) -> int32
Net.H3Cancel(endpoint: int64, stream: int64) -> int32
Net.H3CloseConnection(endpoint: int64, conn: int64) -> int32
Net.H3BeginDrain(endpoint: int64) -> int32
Net.H3Close(endpoint: int64) -> int32
```

Concrete typed Bytes and text only; no Any, MemView or arbitrary foreign pointer. Checked signed offset/length/owner/self-owned output before pointer formation, borrowed mutation checker error. Native calls explicit 0..5ms bounded drive, no hidden OS worker. See ABI doc exact logical monotonic IDs, cap4 endpoints/4 connections per endpoint/8 retained streams, event32/128KiB, accepted queued bytes vs actual delivery, one outstanding received DATA ≤8KiB until consume (QUIC already released transport credit for returned data; no exact transport credit claim). No replay. Event header32 bytes and metadata H2-compatible secure HTTPS pseudo fields. Fixed route application policy, full reciprocal H3 shutdown/production drain, header/body accounting, independent H3 implementation interop and production pressure remain separate.

Build with trusted local:
```sh
export WANG_H3_STATIC_ARCHIVE=/trusted/path/libwang_h3_proof.a
export WANG_H3_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
bash crates/wang-h3-runtime/run-native-proof.sh /absolute/compiler
```

## Actual native receipt

Strict/ownership check, static x64 musl linked; actual Wang native separate-process Rust mature peer **both roles** in isolated cached Linux x64 Kiri, network none, 1CPU/256MiB/pids64, 50s cap. Exact 256KiB bidirectional, held upload while fast stream finishes, trailers, reset/after on same QUIC connection, Rust server GOAWAY, explicit Wang connection/endpoint close and stale/invalid owner/window checks. Wrong CA/name/ALPN/missing ALPN all rejected before app with zero origin bidi application streams. Same mature implementation both peers, not independent interoperability. No real certificate/key mounted; disposable CA/private key generated inside network-none throwaway container using cached dev-only rcgen. Initial cert mount was rejected; safer in-container generation actual passed. Missing explicit archive, unsupported Mac native, mixed H3 + H2 import, actual VM call and two borrowed outputs rejected; ordinary static compiled with invalid unused H3 env. WBC shared dispatch rejects, actual WBC execution not separately verified.

SHA256 compiler `0f590264dd981e5ed89134564013dd07202814c3530a22d99e8da4943820d84b` (shared disjoint typed collection source in build), archive `2426e78c0358208472e6cc22c31a039f88c7669b9c32ac0280a2f6d8564c4ac8`, Wang static ELF `22996f9b094ab8f2c0f768b9793253496b320d8af98e6c7a5187147f67a62aaa`, Rust peer `6f8d05a03a029b0a9a0fa78400339fd907f51cff34dd865e0bec1b9833fe9535`, ephemeral cert generator `a5a14f400d59bb3cc48b4fd4db93033b3373e805732de92ada2dd272b8852a91`, Wang fixture `98956ab7f2a9a63594ffa6151ce6f109dcbdcadf135d906899dd51882d95ea80`, shell gate `1278831cf0f43cb247ee04798f5c9e0ab3a30bccf06cc540be65e9e23b181f04`, certgen source `fd517e1e333c93ed866f5218599ec970f5bca312039e02907afe0dd0377ad7b7`, updated lock `345ab5951a5ca6e58f76c88567671eb5b52c0d4e35aabae393e9acef33d90bbb` adds only dev-only fixture dependencies, released runtime archive hash unchanged.

中文：Wang Linux x64 musl 可选原生 QUIC/H3，真实 Wang 与独立进程 Rust 同成熟库双向验证，TLS1.3 h3/证书/名称/ALPN 严格校验，256KiB 双向、多流隔离、尾部、重置和关闭。测试证书在隔离容器内生成，不传输私钥。非独立协议实现互通、非公网生产验收，未接入 H3 应用网关。

## Optional mature server GOAWAY drain

`Net.H3BeginDrain(serverEndpoint)` idempotent1, wrong endpoint role/stale/error -2. Stops new authenticated connections at UDP listener and rejects new request admission, signals existing mature h3 server actor `shutdown(0)` GOAWAY, leaves already mapped active stream tasks running. Status bit16 means draining. Existing mature engine waits for peer close on graceful end; caller must bound deadline and force explicit endpoint/connection close. Local QUIC FIN queues data, not exposed exact reciprocal acknowledgment; do not claim all bytes acknowledged merely on command acceptance. New API uses separate opt-in import symbol so pre-drain H3 standalone archive callers unchanged when unused.

Actual Mac and Linux x64 Kiri C ABI affected cap/flow/owner/trust plus native Wang probe: client role rejects BeginDrain, server repeated begin idempotent, existing active response exact32KiB/trailer completes, new stream and late connection refused, cooperative peer close observed, no timeout counted as success. Linux keys generated only in throwaway container. Frozen compiler `03887cea65437659de5353711e527cf0f9e20fe32ae8a10c558485a8681774da`, archive `49eded67075782e86be3a41e135522760b5b04d90b94415823d3a780c93aab73`, static API proof `0647735c6cfb0d35faf851ae483eed159ee0a5de828e9beeae7c7d693877d570`, native Wang ELF `c91b2bf648074b0e3cf49842541c553aefee78b7228e645054b2eab4c72a55e9`, fixture `f1cc8858f06d975148e7c99a4af1d4829b12e8b02828f650eaf6a9b3ad6e252a`, lib `398846b01307ac6a03b2ab133701d7c29becd5967d68597d4cfcd58bdd928179`, gate `9e39af6dc0edbfabeba70605d316f95b6ef8f1f86dbffd3feb4628c35024040d`. Reproduce `run-native-proof.sh /absolute/compiler --drain`. Applied marker, forced drain, pressure and independent interoperability remain separate.
