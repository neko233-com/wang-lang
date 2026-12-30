# `TlsRaw` — optional raw TLS transport facade

`import TlsRaw;` is explicit and optional. This facade shares a verified-certificate raw TLS 1.3 client transport configuration with protocols that do not negotiate ALPN (e.g. database protocols). It is not a default runtime dependency or a completed general network contract. See [native TLS](native-tls.md) and [platform capability boundaries](platform-capabilities.md).

## Caller API

- `ValidEndpoint(address)`: pure canonical IPv4 plus decimal port syntax (no DNS or IPv6).
- `ValidName(name)`: initial ASCII letters/digits/hyphen/dot policy only, not complete DNS grammar or actual certificate verification.
- `Open(address, trustedName, caDer, deadline)`: explicit IPv4:port and independent certificate identity, raw DER trust bytes 1–16384. Requires positive remaining absolute `Time.NowUs()` deadline ≤60,000,000 µs. Creates a candidate transport, not an authenticated application connection; check `IsOpen()`. Saves a fixed admission ceiling; no prelude or Upgrade can extend it.
- Optional protocol-defined prelude `ReadPlainPrelude(count, deadline)` / `WritePlainPrelude(data, deadline)` before any upgrade attempt, cumulative read and write each ≤4096 bytes. Never use these calls for application credentials/data.
- `Upgrade(deadline)`: attempt once, then require `IsVerified()` before application `ReadExact(count, deadline)` and `WriteAll(data, deadline)`. Explicit absolute deadlines; each secure operation must have positive remaining budget ≤60,000,000µs, invalid deadlines close. Each application request ≤4 MiB. Preflight rejection sends no requested application data; a partial actual transfer closes rather than returns partial read bytes or falls back to plaintext.
- `Close()`: release owned session/socket/config; best effort close-notify only when appropriate. Call explicitly on every exit; no automatic exception cleanup or peer application acknowledgment.

Read and write results provide `Ok` and `Error` fields; `RawRead.Data` is detached exact bytes on success and empty on failure (zero-length requests also produce empty bytes on success). Do not infer success from a byte count alone. Pipe state fields, numeric handles and internal pump methods are private. External code cannot construct a Pipe or directly mutate its verification state, socket or session; `LastError()` is the supported error accessor. Use only the typed constructor and operation surface. This is a language-level ownership/visibility boundary, not isolation against arbitrary foreign native code.

## Evidence and verification

The optional registration at `d9bab37d` records **partial** package status: pure endpoint/name policy strict VM and native each 2/2, direct WBC pure import gate, catalog check 1/1, strict database adapter compile. Underlying isolated optional raw TLS native configuration/handshake has separate Linux x64 evidence; the full facade with actual databases, timeout/partial transport and platform lifecycle gates remains separately pending. These historical checks alone did not establish actual transport or platform parity. Independent subsequent stock native database receipts are tracked by their respective packages; these historical receipts preceded actual VM/WBC raw host transport; general Windows remains pending.

Additional deadline hardening at `737d90dc`: exact current strict + pure source VM/WBC/native 3/3 each, including admission ceiling, invalid/expired/overflowing monotonic bounds, and endpoint length preflight. These remain policy tests, not full live transport.

Facade privacy hardening: exact Wang compiler SHA-256 `616b2be56a96a984b0030d12a108f9f30ce8451371cd9a71d641bc66603c0e2b`; the focused `tlsraw_facade_privacy` compiler test passed (external state mutation, helper access, direct construction and reflective field set rejected). Actual Apple arm64 native, `CWANG=0` and empty tool PATH, independent local Python TLS 1.3 peer, six modes passed: verified 65,537-byte duplex with clean close-notify, wrong name/CA with zero authenticated application bytes, truncation with no partial read result, admission deadline extension closed before handshake, invalid trust preflight with zero accepted TCP connections. Exact native fixture SHA-256 `9c3171ee1a8bb6969adc0dad787ebcab38e33f6bfc39e27420d6ca772c1433b9`. The temporary synthetic DER is passed as hex argv; no filesystem policy relaxation. Reproducible maintainer-only peer: `tests/fixtures/TlsRawFacadePeer.py` against stock-native `tests/fixtures/TlsRawFacadeGate.wang`. No real credentials or remote databases; no VM/WBC raw host provider or Windows native acceptance inferred. Catalog remains partial.


Current typed raw-client host boundary: exact Mac arm64 compiler SHA-256
`b7c9c8a64b3e59d69c2d40139d49d520bb4056db38e4ac94c7d5b29cd414964b`,
explicit `CWANG=0`. Separate typed 11 operations, exact IDs894–904, shared
rustls domain with private per-root configuration/session identity and checked
byte windows (16 KiB), cap8 configurations/256 host sessions, cumulative
256 KiB pre-verification accepted ciphertext. Ordinary coordinator only;
worker/coroutine or unsupported WebAssembly host admission refuses, no
cooperative/generic erased host fallback. C provider default ABI remains
separate (native assets separately rendered/verified). Focused typed WBC
carrier/capability/foreign-root rejection test 1/1; actual canonical `TlsRaw`
facade source VM **6/6** and strict WBC **6/6**, independent synthetic loopback
TLS1.3 server (no ALPN), identical receipt per lane: good exact reciprocal
65,537 application bytes and close-notify; wrong hostname/CA accepted TCP
but zero authenticated application bytes; truncated response after 65,537
request bytes refuses partial read and closes; admission-deadline rejection
zero application bytes; invalid DER preflight zero TCP connections. WBC
unsupported=0, no AOT/VM fallback. Exact canonical facade fixture SHA-256
`a01197eace1230ab7a9e2f948b70d4b530138ca8e557f491d655b3d5f823e0a2`.
Actual proof reused the independent peer protocol in the maintained fixture,
with only local address, valid test CA and mode injected as literal source
arguments (no filesystem authority expansion). Reproduction, maintainer only:
`python3 tests/fixtures/TlsRawFacadePeer.py --host-cli /path/to/wang both`.
This does not prove native Windows, H1/H2/server host parity, application
protocol interoperability in VM/WBC, cooperative secure ADK or complete
all-platform production coverage; catalog remains partial. Native six-mode
receipt above refers to the earlier exact compiler; do not substitute it for
new native provider qualification.

Run the affected pure test only when modifying its policy:

```sh
wang test crates/wang-core/stdlib/tests/TlsRaw.test.wang --strict
wang test crates/wang-core/stdlib/tests/TlsRaw.test.wang --strict --native
wang api-reference --json --package TlsRaw
```

## 中文说明

这是显式导入、可选的无 ALPN 原始 TLS 传输门面。必须提供独立的规范 IPv4:port、可信证书名称和 DER 信任锚；Open 仅建立候选，Upgrade 真正完成握手验证后才能收发应用数据。可选明文前置协商每个方向累计上限 4096 字节且仅升级尝试之前使用，不可传输应用凭据；应用读写单次最多 4 MiB，实际部分读写失败关闭，不交付部分读结果、不降级明文。采用 Time.NowUs 绝对截止，Open 初始剩余预算上限 60 秒，并保存不可由前置协商或 Upgrade 延长的接入截止；每次安全收发独立正预算上限 60 秒，非法截止关闭。调用者显式 Close。当前只签收策略及可编译的窄边界；底层原生配置证据不代表完整数据库 TLS 或全部平台落地。内部状态字段与处理循环现在显式私有，外部不能伪造验证态、改写套接字或会话；使用 LastError() 获取错误。Apple arm64 原生 CWANG=0、无工具 PATH 实际独立 TLS 1.3 对端六项通过；当前普通协调器 VM/WBC 实际独立 TLS1.3 原始传输分别 6/6（见上方精确证据），不代表协程、H1/H2/server host 或 Windows 原生 parity；目录仍为 partial。
