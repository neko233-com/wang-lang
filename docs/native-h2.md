# Opt-in native H2C / 原生 HTTP/2 可选能力

Actual Wang native AOT transport on x86_64 Linux musl only, using the pinned independent mature h2 engine in [wang-h2-runtime](../crates/wang-h2-runtime/README.md). Prior knowledge HTTP/2 cleartext, not HTTP/1.1 Upgrade, TLS ALPN, HTTP/3, or a production gateway. No default workspace dependency. Only programs importing H2 native dispatcher require two explicitly selected trusted local archives. Unsupported targets fail closed; simultaneous TLS+H2 requires the separate explicit [combined archive and ALPN contract](native-h2-tls.md); VM calls reject the capability (WBC uses the shared builtin boundary; actual WBC execution not separately verified). Wang owns routing/socket policy.

All windows are concrete bytes; no any, string, erased host/view pointer or caller-pointer retention. Output must be mutable self-owned bytes; borrowed output is a checker error. Signed offsets, lengths, owner and logical bounds checked before pointer formation. Wire max65536, event max16400, metadata/DATA max16384. See crate README for exact header/event formats, status bits, limits and return values.

```wang
Net.H2Open(server: bool) -> int64
Net.H2Close(handle: int64) -> int32
Net.H2TransportEof(handle: int64) -> int32
Net.H2Drive(handle: int64) -> int32
Net.H2Status(handle: int64) -> int32
Net.H2GoAway(handle: int64) -> int32
Net.H2Feed(handle: int64, data: bytes, offset: int64, length: int64) -> int32
Net.H2Drain(handle: int64, output: bytes, offset: int64, length: int64) -> int32
Net.H2NextEvent(handle: int64, output: bytes, offset: int64, length: int64) -> int32
Net.H2NextEventWithEnd(handle: int64, output: bytes, offset: int64, length: int64) -> int32
Net.H2Consume(handle: int64, stream: int32, count: int32) -> int32
Net.H2Reset(handle: int64, stream: int32, code: int32) -> int32
Net.H2Request(handle: int64, headers: bytes, offset: int64, length: int64, end: bool) -> int32
Net.H2Response(handle: int64, stream: int32, headers: bytes, offset: int64, length: int64, end: bool) -> int32
Net.H2Data(handle: int64, stream: int32, data: bytes, offset: int64, length: int64, end: bool) -> int32
Net.H2Trailers(handle: int64, stream: int32, headers: bytes, offset: int64, length: int64) -> int32
```

8 sessions, 8 streams per session, 128 lifetime streams; caller owns raw socket, no background thread. Drain wire output and events separately. A popped DATA event retains outstanding flow credit until actual forwarded/consumed bytes are acknowledged. Partial send counts are not replay permission. Reset invalidates pending delivery and stale consume. No automatic replay or host retry, H2C is not authenticated. Status failed/closed wins over input capacity.

## Reproduce native gate

From repository root, use frozen verified compiler path and scoped scratch:

```bash
bash crates/wang-h2-runtime/run-native-proof.sh /absolute/path/to/wang
```

Offline archive; cached Kiri Ubuntu x64, network none, 1CPU/256MiB/pids64, 45s timeout. Independent Go client and origin exercise actual Wang native socket transport both roles: two concurrent streams with withheld receive credit, another completes independently, exact 256KiB each direction, trailers, reset isolation, server GOAWAY. Wang fixture also validates negative bounds, output sentinel, tiny event window -3 without pop, stale handle, and excess credit. Strict source check and ownership passed. Host macOS build, missing explicit archive, combined TLS/H2 without explicit combined archive (historical pre-ALPN proof), any argument, two borrowed output mutations and actual VM execution all rejected. Ordinary static Linux build succeeded even with invalid H2 archive environment (unused).

Receipt SHA256:
- compiler 4f940aed20630df90c8b32c869541f9eb2814d22dbcdb0903e45e769111fb2fd
- static archive e293b6c3b2c1247092297d0211c91d93ab8c8a02beca87031846139c44f12655
- Wang ELF dadce94e06e3ab423d8e346d06e3138671d0b1d402bb6810fdeea2716946226d
- Go gate fac37150649ecabf0ea051dab39da867b577bd37f993fd9fe5813711dd1f012d
- Wang fixture 7b917da17ab9c3ce8596f753882bfaadbf3d247767e76cd533ee6d6e153c2a44

No gateway/H2 TLS/Windows or production/performance claim. Next: fixed route bounded stream mapping, credit only on actual forward, actual independent H2C gateway peer, see separate dual TLS+H2/ALPN proof.

## Opt-in semantic header end event

`H2NextEventWithEnd` uses the same checked owner window and 16-byte event header as `H2NextEvent`, but REQUEST/RESPONSE code bit0 indicates mature h2 receive-half end with no buffered DATA or trailers. Code0 means not known ended. This is semantic end, not a promise to expose the raw frame bit. Other kinds/codes unchanged, including separate END event (caller must avoid sending a duplicate end). Existing H2NextEvent masks initial header code to zero, reserved bytes stay zero, old archives stay compatible for old imports; new call requires updated explicit archive. This allows terminal initial HEADERS at the receiving origin, avoiding a late empty DATA FIN and an early response/RST race. No change to DATA credit/replay or TLS trust.

Actual v2 receipt: exact focused Rust unit (1/1) verified old header code0, new semantic GET/HEAD end flag1, streaming POST flag0, response end flag1, separate END code0. Native Wang strict/ownership and actual static Linux x64 Kiri fixture `crates/wang-aot/tests/fixtures/H2HeaderEndProbe.wang` passed the same old/new flag semantics and invalid/tiny output window. Borrowed output rejected `E_BORROW_WRITE`. Independent Go applied proxy targeted immediate GET/HEAD/204 40/40 each clear and TLS with one origin connection after forwarding terminal HEADERS directly. Original pressure had a NO_ERROR reset from late empty FIN; header-only target fixed, separate capacity/FD test not yet signed off.

SHA256 frozen compiler `92faf8a68973c2c1338402b30b0ddc1ccd9add0aa677f4eb79cd293243945b74` (disjoint nested-schema source active in same build), standalone archive `d9a2a3e9a8e3fe8d392370c5a27748c38bc99940cedb91de7e975269712562bd`, combined archive `97ab6995d623d961d49fe413bc311bafcd17dc52c605c487aa92078c1aed3d17`, native ELF `174d43b904d273b947f03a138bd1517b86a8901671c30e6a9d2c697a05d84c4d`, fixture `1b6673f5d9846c72007ea3a7cf63cc48b9f64fe5645d54ebb3942857567e6087`.
