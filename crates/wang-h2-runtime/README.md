# Isolated Wang H2 transport proof / Wang HTTP/2 传输原型

**Opt-in Wang native Linux x64 musl integration verified; not integrated into proxysss-wang.** See [Wang API and native proof](../../docs/native-h2.md). This opt-in static library proves a real mature HTTP/2 (prior-knowledge h2c) protocol engine behind a small, bounded C ABI. It uses pinned Rust h2 0.4.21, Tokio 1.55.0 IO traits (no runtime/thread creation), http 1.6.0 and bytes 1.12.2 with tracked Cargo.lock. The crate has no root workspace membership, default linker dependency, listeners, DNS, certificates or external network; the Wang opt-in linker and checked builtins live outside this crate. The socket-owning example is a proof harness, not a shipping reverse proxy. Do not advertise HTTP/2 generally merely because this proof works.

中文：仅独立静态 H2C 原型；使用成熟 h2 协议栈，不自行重写 HTTP/2。已用独立 Go 客户端与服务端真实验证多路复用、流控、尾部、重置与 GOAWAY，已接入 Wang Linux x64 musl 可选 AOT，尚未接入 proxysss-wang，非公网或生产网关。

## Boundary and limits

- Manually driven bounded in-memory `AsyncRead/AsyncWrite`, independent caller-supplied raw byte streams; no Tokio tasks, runtime thread, per-connection thread, external socket or blocking wait. One owner drives a session and its associated transport. Global registry mutex serializes callbacks; no throughput/latency claims.
- Maximum 8 simultaneous sessions, monotonic non-reused positive IDs; 8 retained streams/session, 128 accepted/opened streams/session lifetime (then no new); 64KiB input and 64KiB output wire windows. Header/event DATA frame cap16KiB; at most 128 metadata fields, header list budget including 32 byte overhead per field, local HPACK table4096, no push, max send buffer16KiB. 32 event records/128KiB total queued event-byte cap. H2 initial connection receive credit65535; local stream window16KiB after SETTINGS, a peer may spend pre-SETTINGS initial default credit.
- No unbounded message assembly. Reserve actual h2 send capacity before DATA, only acknowledge consumed bytes; unsent caller bytes retained. Received DATA consumes h2 flow credit; no capacity release until caller retrieved event and explicitly consumed exact byte count. Reset discards stream events and releases delivered/queued discarded credit; stale consumption fails. Mature h2 internally owns framing, header compression and connection/stream flow.
- Request metadata is a conservative h2c subset: exact HTTP scheme, absolute origin-form path and authority, no CONNECT/extended CONNECT or user-info. Destination selection remains caller-owned; no dynamic routing. Headers bounded and lowercase, no hop-by-hop framing, duplicate Host/Content-Length or control characters; `te` only trailers. Response initial status200..599, ordinary metadata and trailers; no informational response API. Gateway must still apply HTTP authority/path/header, authorization, framing and replay policies.
- No TLS/ALPN h2, h2c HTTP/1.1 Upgrade, HTTP/3/QUIC, full RFC/security review, server push, physical performance, Windows/macOS Wang-native integration or deployment claim. Client can observe connection failure/GOAWAY but local explicit graceful GOAWAY is server-only, no automatic retry/replay. Connection error flags override pending events; caller must discard affected stream data when failure/close makes its outcome unknown.

## ABI

Header: [include/wang_h2.h](include/wang_h2.h). C integer widths and signed return values exact. The Wang AOT wrapper validates concrete byte types, checked owner windows and numeric bounds **before** forming pointers, uses explicit opt-in archives, and rejects unsupported targets. Pointer windows accessible exclusively during call; the archive never retains caller pointers.

- `open(0 client | 1 server)` positive handle, -2 error; `close(handle)` 1 success or -2 stale. Drive handshake and established connection, explicitly signal underlying EOF. Status bits: 1 handshake, 2 locally established H2 engine, 4 input capacity advisory, 8 pending raw output, 16 failed, 32 terminal closed, 64 closing/no new, 128 events pending. Check terminal/failed before using input capacity; locally established is not peer authentication and h2c has no TLS.
- `feed/drain` bounded window ≤65536 bytes, partial positive count, -1 AGAIN, -2 invalid. Feed zero bytes is valid 0; drain requires nonempty output window. Drain pending bytes after closing only if policy permits. No pointer or network ownership transferred.
- `request` returns positive stream id, -1 AGAIN before dispatch, -2 error. `response/trailers/reset/goaway/consume` success1 or negative. `data` accepts ≤16384 bytes, returns actual accepted count; -1 means no capacity and no consumed bytes; end flag only sent when full specified final window consumed. Empty DATA valid only with end=true (0 success). Reset code0..13. Invalid/stale/error must not imply resending a possibly dispatched request.
- Metadata wire: unsigned big-endian 16-bit field count, then repeated u16 name length/u16 value length/name bytes/value bytes. ≤128 fields, ≤16384 encoded bytes and header-list names+values+32/field budget. Initial request includes exactly `:method`, `:scheme` http, `:authority`, `:path` before ordinary fields; initial response `:status` exactly 3 digits. Trailers ordinary only. Example `examples/peer.rs` encodes metadata without a dependency on Rust internals.
- Event: 16-byte header, kind u8 + reserved three zero bytes, u32 BE stream id, u32 BE reason/code, u32 BE payload length, then payload. Kinds 1 request headers, 2 response headers, 3 DATA, 4 trailers, 5 end-of-stream, 6 reset, 7 GOAWAY, 8 closed. Header/trailer payload is metadata; DATA exact bytes; terminal payload empty. `next_event` positive total encoded length; -1 none, -2 invalid output window, -3 insufficient capacity without popping. Max output window16384+16. Each DATA pop grants at most its delivered byte count to later `consume`; duplicate/excess/stale release rejected. No event pointer lifetime extended.

## Reproduce bounded proof

```sh
bash run-proof.sh --mac
bash run-proof.sh --linux
# both only on requested final freeze:
bash run-proof.sh --all
```

Pinned offline Cargo; no GitHub Actions, no new downloads. Linux cross build uses Rust bundled host ELF LLD and self-contained musl CRT (Apple cc and Zig duplicate CRT routes were rejected; actual direct LLD static-pie succeeds). Kiri cached Ubuntu x64 emulated, isolated network-none, 1CPU/128MiB/pids64, 40s hard cap with scoped temporary artifact cleanup.

Exact independent proof: Mac unit4/4 (bounded metadata, multiplex withheld credit, trailers, reset and graceful GOAWAY, six repeated delivered/queued credit resets). Independent Go standard net/http H2C client and origin against proof executable both Mac and static Linux x64 Kiri: one TCP connection, held stream while fast independent stream completes, exact 256KiB in both directions, trailers, RST_STREAM isolates the stream, server graceful GOAWAY, client adapter multiplexes two streams. The first independent fixture expected only 16KiB before peer SETTINGS and correctly aborted; revised legal initial credited bound65535, both peers passed. The network harness is not production and no high saturation benchmark performed.

Linux proof artifact SHA256: peer ELF `01f91d655eec45e0b9fc36848df6988007215ad3a62848d9861f6d3ac24469c1`, archive `e293b6c3b2c1247092297d0211c91d93ab8c8a02beca87031846139c44f12655`, independent Go gate `fac37150649ecabf0ea051dab39da867b577bd37f993fd9fe5813711dd1f012d`. Source SHA256 Cargo.lock `dcf58e7e65b2d69c8791b7cb1208e5f9605fed04dbaa8e24a50b3c2f3b3b99ee`, lib.rs `1f81409881952425e8dcf56c0df0f67508fc31deb7832a9d7db958bd3c173c0f`, example `938905c863a745edfea987fe9260734c97e4a01f9a4870ea2d90b02fc4fed0e6`, Go fixture `ff431318425ca26203863ede614bab853a95b37a2ff2bef47ad00aa2b0356622`. Owned temporary build/cross artifacts (363MiB) and child processes/container removed. No binaries checked in.

## Next actual cut

1. [x] Core owner integrates explicit `WANG_H2_STATIC_ARCHIVE` and unwind archive into opt-in native Linux x64 linking, compile checker and ABI ownership validation; VM/WBC/unsupported target explicitly fail closed. No legacy fallback or unconditional workspace dependency.
2. [x] Actual Wang-native single-session H2C fixture feeds/drains network windows and exchanges headers/stream credit/reset/trailers on independent peer, verifies exact owner-window guards and no replay. Only then expose APIs as opt-in language features.
3. [ ] Proxysss-wang owns host/path/route/security/pool policy in Wang, maps bounded downstream streams to upstream stream IDs, returns capacity only after downstream consumption/forwarding, validates cancellation/GOAWAY/unknown outcomes and backpressure. Actual fixed prior-knowledge H2C route multiplex and error gate before calling it HTTP/2 proxy.
4. [ ] Opt-in verified TLS ALPN h2 separate transport contract; H3/QUIC mature adapter separate. Final trust/security, malformed fuzz, soak, physical performance and platform coverage remain open.
