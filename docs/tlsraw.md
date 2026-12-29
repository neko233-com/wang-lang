# `tlsraw` — optional raw TLS transport facade

`import tlsraw;` is explicit and optional. This facade shares a verified-certificate raw TLS 1.3 client transport configuration with protocols that do not negotiate ALPN (e.g. database protocols). It is not a default runtime dependency or a completed general network contract. See [native TLS](native-tls.md) and [platform capability boundaries](platform-capabilities.md).

## Caller API

- `ValidEndpoint(address)`: pure canonical IPv4 plus decimal port syntax (no DNS or IPv6).
- `ValidName(name)`: initial ASCII letters/digits/hyphen/dot policy only, not complete DNS grammar or actual certificate verification.
- `Open(address, trustedName, caDer, deadline)`: explicit IPv4:port and independent certificate identity, raw DER trust bytes 1–16384. Requires positive remaining absolute `Time.NowUs()` deadline ≤60,000,000 µs. Creates a candidate transport, not an authenticated application connection; check `IsOpen()`. Saves a fixed admission ceiling; no prelude or Upgrade can extend it.
- Optional protocol-defined prelude `ReadPlainPrelude(count, deadline)` / `WritePlainPrelude(data, deadline)` before any upgrade attempt, cumulative read and write each ≤4096 bytes. Never use these calls for application credentials/data.
- `Upgrade(deadline)`: attempt once, then require `IsVerified()` before application `ReadExact(count, deadline)` and `WriteAll(data, deadline)`. Explicit absolute deadlines; each secure operation must have positive remaining budget ≤60,000,000µs, invalid deadlines close. Each application request ≤4 MiB. Preflight rejection sends no requested application data; a partial actual transfer closes rather than returns partial read bytes or falls back to plaintext.
- `Close()`: release owned session/socket/config; best effort close-notify only when appropriate. Call explicitly on every exit; no automatic exception cleanup or peer application acknowledgment.

Read and write results provide `Ok` and `Error` fields; `RawRead.Data` is detached exact bytes on success and empty on failure (zero-length requests also produce empty bytes on success). Do not infer success from a byte count alone. Internal pump methods, state fields and numeric OS/native handles are structurally visible under the PascalCase rule; they are not supported caller APIs, not identity/security tokens and must never be directly mutated, persisted, or passed across process boundaries. Ordinary user code must use the constructor and public supported workflow, not recreate or forge a Pipe.

## Evidence and verification

The optional registration at `d9bab37d` records **partial** package status: pure endpoint/name policy strict VM and native each 2/2, direct WBC pure import gate, catalog check 1/1, strict database adapter compile. Underlying isolated optional raw TLS native configuration/handshake has separate Linux x64 evidence; the full facade with actual databases, timeout/partial transport and platform lifecycle gates remains separately pending. Do not claim actual MySQL/PostgreSQL live TLS, Windows/macOS native raw transport execution or full WBC transport from these pure checks.

Additional deadline hardening at `737d90dc`: exact current strict + pure source VM/WBC/native 3/3 each, including admission ceiling, invalid/expired/overflowing monotonic bounds, and endpoint length preflight. These remain policy tests, not full live transport.

Run the affected pure test only when modifying its policy:

```sh
wang test crates/wang-core/stdlib/tests/TlsRaw.test.wang --strict
wang test crates/wang-core/stdlib/tests/TlsRaw.test.wang --strict --native
wang api-reference --json --package tlsraw
```

## 中文说明

这是显式导入、可选的无 ALPN 原始 TLS 传输门面。必须提供独立的规范 IPv4:port、可信证书名称和 DER 信任锚；Open 仅建立候选，Upgrade 真正完成握手验证后才能收发应用数据。可选明文前置协商每个方向累计上限 4096 字节且仅升级尝试之前使用，不可传输应用凭据；应用读写单次最多 4 MiB，实际部分读写失败关闭，不交付部分读结果、不降级明文。采用 Time.NowUs 绝对截止，Open 初始剩余预算上限 60 秒，并保存不可由前置协商或 Upgrade 延长的接入截止；每次安全收发独立正预算上限 60 秒，非法截止关闭。调用者显式 Close。当前只签收策略及可编译的窄边界；底层原生配置证据不代表完整数据库 TLS 或全部平台落地。内部字段及处理循环即使因 PascalCase 可见也不是受支持的调用接口。
