# 服务端 I/O

## TCP 非阻塞模式

源码 VM 和 native AOT 默认保持已有阻塞语义。调用 `Net.TcpSetNonblocking(handle, true)` 后，该监听器的 `Net.TcpAccept`、该流的 `Net.TcpRecvInto` 和 `Net.TcpSendBytes` 遇到暂不可读写返回 -1。接收非空缓冲区时，0 表示对端结束发送。非阻塞写可以只写入前缀，调用者须从实际进度继续。新接入的连接保持阻塞模式，可单独切换。用 false 还原。阻塞 socket 的超时不会被误认为 -1；只有显式非阻塞模式的 WouldBlock 才返回 -1。空接收窗口返回 0，不能据此判断 EOF。当前句柄使用者必须串行切换模式、收发和关闭；这不是网络协程调度器。

定向验证：2026-12-28 macOS arm64 VM/native 各 3/3（空闲 accept/recv、EOF、已接入连接保持阻塞、单个 64KiB 缓冲的背压）；Linux x64 静态 ELF 的 ServiceNio 在本机 Kiri 容器通过；Windows x64 PE 仅交叉编译和结构检查，尚未运行。

优先用 `server` 的事件循环或 HTTP 监听器处理长连接。只有需要掌握每段传输时再用非阻塞端口，等待期间应让出执行时间。每个 Net 句柄属于创建它的 VM。用 `Net.Close` 关闭句柄。示例为 [ServiceNio.wang](../tests/ServiceNio.wang)。

## Recoverable TCP windows / 可恢复 TCP 字节窗口

`Net.TryTcpOpen(address: string, timeoutMs: int32) -> int64` creates an owned connected stream (positive handle), or returns -2. Only literal IPv4 with a numeric nonzero port and a timeout of 1–60000 ms is accepted; no DNS resolution is attempted. The returned socket is blocking until explicitly changed. Unlike the older `TryTcpConnect` probe, the successful socket remains open, and the caller must close it.

`Net.TryTcpRecvInto(handle: int64, owner: bytes, offset: int64, length: int64) -> int32` and `Net.TryTcpSendWindow(handle: int64, owner: bytes, offset: int64, length: int64) -> int32` synchronously operate on an existing byte owner. The window is offset plus count, not an end index. Count cannot exceed INT32_MAX; invalid handles, windows, or transport errors return -2. Explicit nonblocking would-block returns -1; receive 0 on a nonempty window means EOF. Empty valid windows return 0. Positive counts are actual progress; a nonempty send with no progress is an error. A blocking send can fail after writing a prefix, so do not retry an errored connection as if nothing were sent. No write deadline is supplied by these calls; use nonblocking streams and a monotonic caller deadline. Serialize operations, mode changes and closure for each handle. Native POSIX recoverable byte windows pin the original descriptor for the operation, without per-call dup/close or mode query. The cached socket mode is read from the OS at registration and updated only after a successful explicit mode change under the registry lock. A mode change racing a pinned read/write traps instead of silently reclassifying would-block. Concurrent close makes the logical ID stale, wakes blocked stream calls by shutdown and defers closing the fd until its last pin. In-flight I/O reports actual progress/error as before, not an invented rollback. No coroutine scheduling, TLS or DNS contract is implied.

这些接口用于网关等需自行管理超时的服务端。成功连接返回实际持有的正数句柄，失败为 -2，不会因为对端拒绝连接而触发 I/O trap。仅支持 IPv4 字面地址，连接限时 1–60000 毫秒。调用者复用 bytes 缓冲区，不生成中间视图；offset + length 是起点和长度。-2 表示错误，-1 仅表示明确非阻塞下暂不可读写，非空读取的 0 表示 EOF，正数表示真实进度。空窗口的 0 不代表 EOF。非空写入无进度也视为错误。阻塞写失败可能已发送部分数据，应关闭连接而不是盲目重发。调用者应显式切换非阻塞并使用单调时钟管理读写期限，按句柄串行操作、关闭。不是通用协程调度器，也不承诺 DNS/TLS。

Focused verification / 定向验证: macOS arm64 source VM and native 3/3 each, strict single-owner check clean; static Linux x64 executable runs the same fixture's three assertions in cached local Kiri. Windows x64 PE cross-link only, execution unverified. [NetRecoverableWindow.test.wang](../tests/NetRecoverableWindow.test.wang).

Focused native POSIX window optimization verification: strict Mac source VM/WBC/native and static Linux x64 Kiri grouped `NetRecoverableWindow`, `NetAsyncConnect`, `NetTcpHalfClose`, `NetTcpPoll` all passed; this covers mode transitions, blocking timeout -2 vs nonblocking -1, pending promotion, bounded backpressure, EOF, half-close and stale IDs. The exact C registry fixture additionally passed 128 close races each for poll and blocking I/O pins, mode cache/fcntl agreement, rejected active-I/O mode change, and FD non-reuse. Linux grouped ELF SHA-256 `172fc995df202e3395d8ee7fd4946d6037c48410f2cc548271e7213e68adec9b`, C proof `ae672cf67359b65bff4ba4afb0bb92c07eb70ad1ad8e07d670ee7ab484b25236`. No native Windows optimization or throughput claim.

## Bounded TCP readiness / 有界 TCP 就绪检测

`Net.TcpPoll(window: bytes, offset: int64, count: int32, timeoutMs: int32) -> int32` waits on at most 256 caller-owned records (0–1000 ms). Each 16-byte little-endian record holds handle:i64 at byte 0, interests:u32 at byte 8, and ready:u32 at byte 12. Input READ/ACCEPT = 1 and WRITE = 2; output additionally HUP = 4, ERROR = 8 and INVALID = 16. Bits may combine. Handle 0 or interest 0 disables a record. Unknown interests, non-TCP or stale handles are INVALID records; they make the remaining valid poll nonblocking. Ready fields are overwritten on valid batches; disabled records are cleared. Returns the number of records with nonzero ready bits, 0 on timeout or empty/disabled batch, -2 for invalid window/count/timeout or OS polling failure. Duplicate records are independently checked. For an input validation failure the window remains untouched; on OS failure do not consume ready bits.

Readiness is advisory: the subsequent nonblocking try operation may still report would-block. EOF is established by a receive count of 0 on a nonempty window, not a particular HUP bit. Only subscribe to WRITE when a send is pending. Serialize handle use and closure; use a dedicated event loop with a bounded deadline. Native POSIX polling uses stack tables and a 2048-bucket logical-ID registry. A bounded 512-slot table merges duplicate logical IDs and interests, pins one original descriptor per distinct valid ID with one registry lock acquire/release each side of the OS poll, and fans out readiness filtered by each record’s interests. Polling does not allocate or duplicate descriptors. Concurrent close removes the logical ID immediately, wakes streams by shutdown, and defers descriptor close/free until the last pin is released; a removed ID returns INVALID from an outstanding poll. Listener/pending wake is best-effort, bounded by the existing 1000ms timeout. Recoverable byte-window I/O also pins the original descriptor; legacy non-window I/O retains descriptor duplication. VM and WBC use the same duplicate fan-out and hold the registry borrow throughout polling. This is bounded O(n) batch poll, not a persistent epoll/kqueue/IOCP reactor or general coroutine scheduler. Native Windows later received the same duplicate fan-out in the UDP phase; only PE cross-link is verified, not Windows execution or lifetime pins. Reuse a concrete owned byte buffer rather than mutating a read-only borrowed parameter.

每条记录固定 16 字节，小端：0 处句柄 i64、8 处兴趣 u32、12 处结果 u32。READ/ACCEPT=1，WRITE=2，输出额外 HUP=4、ERROR=8、INVALID=16，可组合。最多 256 条，等待 0–1000 毫秒，句柄或兴趣为 0 则禁用。无效或非 TCP 句柄、未知兴趣输出 INVALID，其余有效记录立即轮询。返回就绪记录数、超时/空批次 0 或非法参数/系统失败 -2。结果每次覆盖，禁用项清零。相同句柄的不同记录分别检查。就绪仅为提示，实际非阻塞 I/O 仍可能暂不可用；EOF 必须由非空读返回 0 判定。仅有待写数据时订阅 WRITE。原生 POSIX 使用固定哈希桶与批次栈表，合并相同句柄的兴趣后执行一次内核 poll，再按每条记录掩码分发结果；批次只固定原文件描述符寿命，无逐记录 dup/close。关闭即时移除逻辑句柄，实际 fd 在最后一个固定引用释放后关闭，等待中的旧记录返回 INVALID；并非持久事件反应器或者 M:N 协程调度器。VM/WBC 同样合并重复记录；Windows 原生路径随后在 UDP 阶段补齐重复分发，但仅验证 PE 交叉链接，并无 Windows 实机或寿命固定实测。需按句柄串行使用并关闭，复用独立拥有的 bytes 缓冲及有界截止时间。

Focused verification / 定向验证: Mac arm64 source VM/WBC/native and static Linux x64 Kiri [NetTcpPoll.test.wang](../tests/NetTcpPoll.test.wang) all three cases passed: 256 duplicate records, mixed read/write interests, bounds/invalid records, EOF. WBC default registry now starts at positive 1 (ID zero reserved). Exact [POSIX lifetime fixture](../crates/wang-aot/tests/fixtures/PosixNetPollPins.c) passed 128 close-race iterations, pinned duplicate releases, descriptor non-reuse, hash collision/listener and UDP rejection, on Mac and Linux x64 Kiri; no NDEBUG-dependent assertions. Linux test ELF SHA-256 `e837a78b9bbd2ee4cfd5750ef99e88fc381f39baaeb60c487d0d919c8e850b24`; C proof `1b215f142cccf41d0fc98c01e91d2396a8f50e318eb65ecadb60b5b5c16d4ee6`. No Windows duplicate runtime evidence or throughput claim until matched gateway benchmark.

## Nonblocking connect lifecycle / 非阻塞连接生命周期

`Net.TryTcpOpenStart(address: string, timeoutMs: int32) -> int64` starts a connection to a numeric IPv4 address with nonzero port and monotonic timeout of 1–60000 ms. It never waits for the handshake: -2 means immediate failure (nothing to close), a positive value is an owned **pending** handle, even if the handshake completed immediately. Until promoted, a pending handle is valid only for WRITE interest (2) in `Net.TcpPoll`, `Net.TryTcpOpenFinish`, and `Net.Close`. Read/write windows return -2 on pending or failed handles.

`Net.TryTcpOpenFinish(handle: int64) -> int32` performs a zero-wait readiness check and verifies the socket error and connected peer. It returns 0 pending, 1 connected, -2 failed/invalid/expired. Success promotes the same handle to a nonblocking stream; calling finish again on a connected stream returns 1. The stored monotonic deadline is checked before and after readiness; a finish first observed after that deadline fails even if the handshake had completed. Native time resolution is OS-dependent. Failed or expired handles remain logically owned and terminal; **close them exactly once**, including cancellation of a still-pending connection. Repeated finish on a failed/closed handle returns -2. Do not retry the same failed ID. The caller must bound its `TcpPoll` wait by the nearest deadline and call finish or close: this API is not a background timer, DNS/TLS resolver or coroutine scheduler. Existing blocking `TryTcpOpen` remains unchanged.

开始接口立即返回，不阻塞等待握手；IPv4 数字地址，端口非零，期限 1–60000 毫秒。正数是待连接的自有句柄，立即失败 -2 无需关闭。待连接状态只允许 WRITE(2) 就绪订阅、Finish 或 Close；收发窗口返回 -2。Finish 零等待检查，0 待完成、1 已连接、-2 失败/无效/超时。成功保留同一 ID，转换为非阻塞流，重复 Finish 返回 1。连接完成但首次观察已过期限亦视为失败，原生时钟粒度取决于系统。失败或超时后 ID 不可恢复，仍须调用者关闭一次；取消即关闭待连接句柄。调用者应以最近期限限制 TCP poll 等待，主动 Finish 或 Close，而非依赖后台定时器。不涉及 DNS/TLS 或 M:N 协程。

Focused verification / 定向验证: macOS arm64 VM/native 2/2 each, strict ownership check clean; static Linux x64 fixture executes in cached Kiri with no external network; Windows x64 PE cross-link only. [NetAsyncConnect.test.wang](../tests/NetAsyncConnect.test.wang).

## TCP write half-close / TCP 写半关闭

`Net.TryTcpShutdownWrite(handle: int64) -> int32` sends a graceful write-direction FIN on an established TCP stream, leaving its receive direction and owning logical handle intact. `1` is success and is sticky for repeat calls on that handle; `-2` is invalid, pending/failed, non-TCP, closed, or OS failure. Nonempty writes subsequently fail (`TryTcpSendWindow` returns -2); reads can still return peer response data and finally EOF. An empty send is not evidence of liveness. Serialize operations per socket owner, then call `Net.Close` exactly once when both directions are finished. This is TCP half-close, not TLS close-notify.

Mac arm64 strict check + actual source VM/WBC/native fixture [NetTcpHalfClose.test.wang](../tests/NetTcpHalfClose.test.wang) covers pending/listener/UDP/stale IDs, repeated write FIN, post-FIN write refusal, peer EOF, reverse byte transfer and reverse EOF, bounded read waits. Windows x64 PE cross-link uses refreshed source-marked deterministic Types COFF, import `ws2_32.dll!shutdown`; no Win64 execution claim. Result-returning `TryTcpSend` after FIN is covered by the three-lane checked TCP Result fixture below. The same fixture also passed a fresh static Linux x64 musl Kiri execution (1 CPU, 128 MiB, `--network none`; static ELF SHA-256 `42154d29a679c34efd7642b8d94eb122c5ef00ddd78dbdbc5a14d70254690dd3`).

## Checked TCP Result calls / 受检 TCP Result 调用

`Net.TryTcpConnect(address)` returns `Result<bool, int32>`, `Net.TryTcpExchange(address, text)` and `Net.TryTcpRecv(handle, max)` return `Result<string, int32>`, and `Net.TryTcpSend(handle, text)` returns `Result<int32, int32>`. Errors remain 1 connect, 2 send, 3 receive. WBC uses four fixed-arity append-only builtins (641–644), with exact numeric/string argument checks and exact active Result descriptor/tag/payload checks; no caller-supplied operation string or arbitrary sum erasure. Repeated inspection of a returned Result does not run the transport again. A transport error does not authorize replay of a partially sent request. Older WBC readers refuse these new builtin IDs.

[NetTypedResult.test.wang](../tests/NetTypedResult.test.wang), run by `python3 scripts/verify-net-typed-result.py /path/to/wang`, passed strict check plus actual source VM/WBC/native Mac arm64 execution with isolated bounded loopback origin and no duplicate connection. Proves success/error for all four operations, packed/owned payload and repeated inspection, invalid/closed/FIN handles. Malformed builtin ID/arity/argument-register type, forged host string reference, wrong descriptor and inactive tag fail in the focused `checked_tcp_result_bridge_refuses_malformed_archive_and_host_args` Rust test. No general host Result ABI or cross-platform runtime claim.

## Fixed IPv4 UDP peer windows / 固定 IPv4 UDP 对端窗口

- `Net.UdpSetNonblocking(handle: int64, enabled: bool)` opts an IPv4 UDP socket into or out of nonblocking mode. New window calls require explicit `true`, otherwise -2. Existing blocking UDP APIs are unchanged.
- `Net.TryUdpBind(address: string) -> Result<int64,string>` is an explicit recoverable literal IPv4 bind, including ephemeral port0. IPv4 is exactly four decimal octets0..255 without leading octet zeros (except0), colon, one to five ASCII decimal port digits0..65535; port leading zeros accepted. Reject DNS, IPv6, whitespace, signs, embedded NUL and malformed address with `InvalidAddress`. Stable errors: `AddressInUse`, `AddressUnavailable`, `PermissionDenied`, `IoError`; Winsock can map externally exclusive binding to PermissionDenied rather than AddressInUse. No address interpolation/resolution or default address/port reuse. Failed bind does not publish a logical handle; successful handle is initially blocking and must be explicitly set nonblocking before peer windows/poll. Close exactly once. Ordinary bound failures return the checked Result rather than trap; legacy `Net.UdpBind` behavior remains unchanged. Native op84, WBC fixed-arity opcode797 requires explicit Net capability, exact argument/result layout; old readers reject unknown opcode. No WebAssembly fallback.
- [TryUdpBindProbe.wang](../tests/fixtures/TryUdpBindProbe.wang) actual Mac arm64 strict + source VM/WBC/native: 12 invalid literal forms, 32 repeated occupied failures, fresh handle and exact source descriptor, binary and empty datagrams, stale poll and rebind. Core direct grammar (including NUL), registry failure no handle publication, forged WBC capability/opcode/host arguments/layout/tag 3/3; [wrong type fixture](../tests/fixtures/udp-bind-rejections/WrongAddressType.wang) rejected. Adjacent NetUdpPeerWindow passed VM/WBC/native1/1. Observed grouped CLI SHA-256 `b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed`, Mac Mach-O `4d1f9c2d860646dbb9793c152beaeaacfd93bc5f52cfd92ca3f44062cd0faeea`, WBC executable `611fdf7686515d47f57b6258421170232ad8c081159314101992fbcc8b08d7da`. Fresh Windows Types COFF `f4f32c7ee0e2e2d7f8cada73aa71b00c416edfaec5f184b598f4a30d7a8f2559`, cross-linked PE `c8f48adb1e5cd222bae63f097aecf5a580ba3c89327f6e0c1f9d31e91af33eae`, Linux static x64 ELF `cc106defa95888eaa30f1448e66263069084a5f03990a005fb7002b1b309778d`; cross-link only pending independent execution. No general DNS/IPv6, production/performance, or public gateway claim.
- 中文：`Net.TryUdpBind` 返回受检 `Result<int64,string>`，仅接受数字 IPv4 和十进制端口（0 由系统分配）；端口占用等正常失败返回完整稳定错误名，不抛出运行时 trap、不发布失败句柄。成功后调用显式 nonblocking、完成后关闭；旧 `UdpBind` 语义保持。
- `Net.TryUdpRecvFrom(handle: int64, owner: bytes, offset: int64, length: int64, peer: bytes) -> int32` receives exactly one datagram, publishing the actual source descriptor only on full success. `Net.TryUdpSendTo` has the identical arguments and sends exactly one datagram to the supplied peer. Peer must be a separate owned 8-byte buffer: network-order IPv4 octets at 0–3, port big-endian at 4–5, reserved zero bytes at 6–7. Send rejects a zero destination port/nonzero reserved bytes. Byte windows cap at 65,507 bytes (IPv4 UDP payload maximum). No DNS lookup, implicit reply destination, broadcast permission bypass, or allocation of a temporary payload.
- Positive or zero counts mean a complete datagram (zero-length datagrams are valid, not EOF); -1 would-block, -2 invalid/wrong mode/error, -3 a consumed truncated datagram. On any error, peer stays unchanged. A truncated receive may write a payload prefix; discard it, never as success. Zero-capacity receive uses a private one-byte probe to distinguish an empty datagram from consumed truncation, including macOS behavior. Owner/peer alias and non-owned output views are rejected; strict source ownership rejects mutation of borrowed payload/peer/poll owners.
- `Net.UdpPoll(window, offset, count, timeoutMs)` uses the same 16-byte bounded readiness records/bit masks as `TcpPoll`, but accepts only IPv4 UDP handles. Duplicate records have their independent interest mask; TCP and UDP readiness are separate. POSIX pins the socket identity through nonblocking I/O and bounded poll. Windows holds the registry lock across the nonblocking datagram call; serialize the handle owner including polling/closure. No native Windows lifetime-pin or runtime performance claim.

[NetUdpPeerWindow.test.wang](../tests/NetUdpPeerWindow.test.wang) passed strict check plus actual Mac arm64 VM/WBC/native and Linux x64 static Kiri, including two exact source endpoints, duplicate UDP readiness, wrong TCP/UDP handle, guard bytes, invalid peer length/alias/mode, empty datagram and consumed truncation at positive/zero capacity (peer unchanged), stale ID. [Borrow rejection fixtures](../tests/fixtures/udp-peer-rejections/) independently returned `E_BORROW_WRITE` for payload, peer and poll owner. Original POSIX pin stress passed after registry generalization. Linux ELF SHA-256 `b5e099b77f46cf58b88ae0dbfaa0df31047095dce0eafe3b8cb9264accb917cd`. Windows x64 PE cross-linked against refreshed deterministic source-marked Types COFF `466627281a7b6445aa7849c8763909a1d70105410eef9b1b306d69a87fe7cd9e`, imports `WSAPoll`, `recvfrom`, `sendto`; no Windows execution claim. No generic IPv6, connected UDP, QUIC, UDP delivery or retransmission guarantee.

## 文件异步操作

受信任的 `wang run --service` 提供 `Sys.Aio`。传入 JSON 对象，`op` 可取 `read`、`stat` 或 `write`。立即返回含随机 job 的票据，调用方可继续处理其他请求。提交被拒绝时返回 null。

- 由程序指定 `root`，`path` 是其下用斜杠分隔的相对路径。目录应由受信任的服务账号控制，禁止其他用户并发置换路径。拒绝父级跳转、绝对路径和链接。调用方须自行验证用户权限。
- 读取可指定字节 `offset` 和 `length`，默认是整个剩余文件。每次读写最多 1 MiB，读写数据放在 `base64`，采用无填充的 URL-safe Base64。写入只新建文件，目标父目录须支持硬链接。
- `op=poll` 携带 `job`，`waitMs` 默认 0，上限 30 秒。结果包含 `done`。完成后检查 `ok`、`bytes`，只允许取走一次。完成未取的票据约 60 至 65 秒后清理。取消使用 `op=cancel`，已完成的写入不会回滚。
- 文件队列与异步发送共享 32 个票据、2 个后台工作线程。这里的 AIO 是异步提交和有界后台执行，没有使用系统专用的 io_uring 接口。

## 直接发送文件

`Sys.SendFile` 读取同样的 `root`、`path`、`offset` 和 `length`，另传本 VM 的 TCP 流 `handle`。默认同步，`mode=start` 异步提交。使用同一接口的 `mode=poll` 或 `mode=cancel` 处理票据。超时 `timeoutMs` 默认 30 秒，最长 300 秒。传输期间独占该流，完成后由调用者关闭。应用须处理取消、超时和已经发送部分数据的情况。

Linux 明文 TCP 优先使用内核 sendfile，支持情况看结果的 `path`。值为 `sendfile` 表示内核直传，`buffered` 表示复用 64 KiB 缓冲，`mixed` 表示中途切换，`none` 表示没有传输。Windows 与 macOS 使用缓冲方式。HTTP/2、HTTP/3、TLS、压缩或重编码需要处理字节，不能用明文直传来绕开这些处理。完整示例见 [ServiceAio.wang](../tests/ServiceAio.wang)。

```sh
wang run tests/ServiceNio.wang
wang run --service tests/ServiceAio.wang
```

## 原生打包的爬虫声明

```sh
wang build-bin examples/Hello.wang -o build/public --no-ai
wang build examples/Hello.wang -o build/custom --robots-txt policy/robots.txt --agent-policy policy/terms.txt
```

`--no-ai` 生成对部分 AI 爬虫的拒绝指令及 Content-Signal。也可通过 `--robots-txt` 提供自己的 robots.txt，二者互斥。`--agent-policy` 将公开条款复制为 AI-USE.txt。文件必须是非空 UTF-8 普通文本，最大 500 KiB，已有不同内容不会被覆盖。部署时仅将声明放到网站根目录，勿公开整个构建目录。离线二进制不受爬虫协议保护。不要嵌入凭据，敏感逻辑留在有鉴权的服务器中。

## Recoverable checked TCP listener

`Net.TryTcpListen(address:string) -> Result<int64,string>` accepts the same
exact numeric IPv4 grammar as `Net.TryUdpBind`: four octets (no leading
zeros except zero), colon, 1–5 ASCII decimal digits, 0..65535 including
port0. No DNS, IPv6, NUL, whitespace, signs, URI syntax or implicit address.
Errors are stable full names `InvalidAddress`, `AddressInUse`,
`AddressUnavailable`, `PermissionDenied`, `IoError`; Windows externally
exclusive binds may be PermissionDenied rather than AddressInUse. An OK
handle is a normal blocking TCP listener only after successful bind+listen
and checked registry publication. Set nonblocking explicitly when needed,
then close exactly once. No handle/ID is published on failure, and owned
socket is closed on failure. Unix enables SO_REUSEADDR (not SO_REUSEPORT);
Windows sets SO_EXCLUSIVEADDRUSE before bind and fails closed if the option
cannot be installed, never SO_REUSEADDR on this checked path. Legacy
`Net.TcpListen` is unchanged (may trap). Exact AOT operation85, WBC fixed
opcode801, checked string/Result layout and declared Net capability; no
legacy/erased operation, no WebAssembly fallback. No public listener,
DNS, IPC or cross-platform physical guarantee implied by this API.

中文：`Net.TryTcpListen` 返回 `Result<int64,string>`，严格数字 IPv4 和
端口0–65535；普通绑定失败是稳定错误，不发布逻辑句柄，也不消耗 ID。
Unix 不启用 SO_REUSEPORT，Windows 先设置独占地址，不使用 SO_REUSEADDR。
成功 socket 默认阻塞，显式设置非阻塞并关闭。旧接口不变，不保证公网或
未经验证宿主平台。

Actual 2026-12-29 focused evidence:
- Wang1.0.10 frozen compiler SHA256
  `0d4bbd461055d6e069d08915cce0cc999e1b9d97ef7961cce4e590c8cb2bbc97`,
  fixture [TryTcpListenProbe.wang](../tests/fixtures/TryTcpListenProbe.wang)
  SHA `b9394e953a8e37e2d17c282ad4de09029eb45d68d77b14a7453b055ef1809316`.
- Actual Mac source VM, strict WBC1/1 and native Mach-O
  `1a0170182276b356f32b38392ab8fd5db2b56bdf24ab193d9fe00567e09096c3`
  PASS: 13 malformed addresses including embedded NUL, occupied32 with
  next successful ID exactly +1, fresh empty-listener close/rebind, real
  accept and binary bytes, close-write/FIN/reverse receive and stale poll.
- Actual focused core2/2: no new registry handle on failure, empty after
  close, exact no phantom ID and WBC malformed capability/op/carrier/layout reject; adjacent
  UDP core3/3. Actual cached Ubuntu24.04 Linux x64 Kiri network-none,
  1CPU128MiB pids32 10s cap both native static TCP
  `3c175aef92ab4d3d2f1f1b0df430a3397cdab02e0f82901cea8bd6fee8e1d60e`
  and adjacent UDP
  `90ace68f34b6ab6c0c3df0ca6d6ba5e636a0f06135e36125f903894991a4e90f`
  actual PASS, own container removed. No performance claim.
- Win64 Types-only regenerated source marker
  `wang_types_input_v1_8744f5957bc04c23e8b99f496a88baa70fb4fbf388c074431a0179b3309c793c`,
  COFF `3386829be067ee2e2faf0efcce178454dfff9c8b825875a5358fb34ddbca4633`,
  PE `8bf951d88cc6c436bb854fca0de6455d9608dc8a665f2a2acefa8139d174582b` cross-link
  and bind/listen/setsockopt imports verified. Windows physical execution
  and exclusive against a separately reusing socket are not verified in
  this stage (Windows-only Rust test included, not executed). No Win runtime
  support claim from link-only.

## Persistent TCP readiness owner (native Linux x64 / Apple arm64 opt-in)

The existing bounded batch `Net.TcpPoll` API and duplicate-record semantics
remain unchanged. The following optional level-triggered owner requires
native AOT Linux x64 GNU/musl (epoll) or Apple arm64 (kqueue). Intel Mac/
Windows native lowering explicitly rejects it; source VM rejects it, strict WBC compilation is incomplete and
cannot execute it (a build-lib AOT-only archive is not an executable WBC
image). A generic WebAssembly bundle is not support. No silent poll fallback,
scheduler/M:N or automatic ownership transfer.

- `Net.TcpReadyCreate(capacity:int32) -> Result<int64,string>`: capacity1..256,
  at most16 owners including closing waiters (4096 slots); exact errors
  InvalidCapacity/CapacityExceeded/IoError. Monotonic separate owner ID
  namespace 2^61..2^62-1, never a socket ID or raw descriptor.
- `Net.TcpReadySet(owner:int64, slot:int32, socket:int64, interest:int32) -> int32`:
  1 success/idempotent; -2 invalid/error. Socket0+interest0 removes a slot.
  READ1/WRITE2, exact live nonblocking TCP listener/stream or pending WRITE
  only. Registration doesn't own the socket; one socket may be registered in
  only one slot/owner, mode may not be changed to blocking while registered.
  Owner mutation while waiting returns -2. A failed partial kernel update
  retires the affected owner closed instead of pretending its old interest
  set is intact. Explicit remove/replacement may discard pending OLD invalid
  record for that slot.
- `Net.TcpReadyWait(owner:int64, output:bytes, timeoutMs:int32) -> int32`:
  exact independently owned mutable output capacity*16 bytes, timeout0..1000
  monotonic; 0 timeout, -2 error/stale owner. Compact **prefix** of returned
  record count, each little-endian 16B: slot u32 at byte0, readiness mask u32
  at byte4, exact logical socket i64 at byte8. READ1/WRITE2/HUP4/ERROR8/INVALID16
  (same bit meanings as TcpPoll); bits may combine, kernel order unspecified,
  at most one record per slot. Output unchanged on invalid call/error/zero;
  tail is not valid returned data. Only one waiter per owner. Level-triggered,
  not edge-triggered or one-shot. Read EOF doesn't imply reverse write closed.
- `Net.TcpReadyClose(owner:int64) -> int32`: 1 success/-2 stale; immediately
  invalidate ID and release its registrations, wake active waiter (-2),
  do not close live sockets. Explicit Net.Close remains authoritative:
  unregister before retiring the descriptor, wake active waiter and emit
  INVALID16 with old exact logical ID. New logical IDs never retarget old
  readiness even if a descriptor number is recycled.

Owner and socket lifetime transitions use the existing shared POSIX guard;
queue/wake fds are CLOEXEC, only one owner wait lease, no socket fd duplicate
or persistent socket pin. Wait releases guard around epoll_wait or kevent, then validates
generation token, exact logical handle and backreference before emitting.
Timeout recomputes remaining after EINTR; a failed wake cannot extend the 1s
bound. A close after return may invalidate the reported handle, ordinary
checked I/O still rejects it. Caller serializes logical socket I/O and
independently owned output access. No new background worker, public bind,
TCP scheduler, or throughput claim.

中文：Linux x64 原生 epoll 或 Apple arm64 原生 kqueue 可选持久就绪集合；最多16个 owner、每个256槽。
显式注册/更新/释放，不拥有 socket；关闭 socket 唤醒并返回旧逻辑 ID 的
INVALID，绝不把已复用的描述符当成旧 socket。输出只有返回记录数前缀有效，
READ/WRITE/HUP/ERROR/INVALID 与现有 TcpPoll 一致；VM/WBC/Intel Mac/Win 不支持，
不隐式回退。此为局部原生能力，不代表网关生产性能。

### Initial Linux-only exact focused evidence

Before the Apple arm64 extension, actual 2026-12-29 Kiri Linux x64 isolated network-none, 1CPU/128MiB,
pids64, 12s cap, completed four gates in <1s:
- [Native Wang real socket fixture](../tests/fixtures/NetTcpReadyOwnerProbe.wang)
  both musl static ELF and separate GNU dynamically linked ELF executed.
  Bounded idle/cap/invalid windows, exact pending connect finish, listener,
  two ready identities, modify/remove, real FIN and reverse byte, **full
  HUP4** after both FIN, old INVALID16, stale owner, live socket after owner
  close, cap16/recreate all passed.
- [Integrated C registry lifecycle fixture](../crates/wang-aot/tests/fixtures/PosixTcpReadyOwner.c):
  socket-close wake64/64, owner-close wake64/64, exact unused owned fd100
  reuse64/64 with fresh logical IDs, FD10→10; adjacent POSIX poll and I/O
  pin128 each close races/mode/collision gate passed. Mac ARM64 actual same
  unchanged adjacent native C gate passed. Mac readiness itself unsupported.
- Source checker ownership accepted probe. Borrowed destination E_BORROW_WRITE,
  memview and any erasure denied at source; source VM explicit error,
  Mac and Win native compile explicit capability error. WBC strict execution
  rejected unresolved method, unsupported1/1 and zero executed; no fallback.
  Tiny negative fixtures: `tests/fixtures/tcp-ready-rejections`.
- Compiler SHA256 `9c37a0ce1e2886d7769869aae94ce58ac96599669b7429c9028bdc2b37442483`
  (grouped build also contained disjoint wide Task draft; no claim exact
  public-tree compiler binary), Wang fixture
  `fb5979ed95cc26267f3b51a92c28990a1a4644e21842ae7c4b73b69184c70fac`,
  musl ELF `aa8ef537b84f5d95753de24acca7e444908d11aff3fb0210729dd7c53f519c33`,
  GNU ELF `29a81be406089ce6ff94d641f26008a5d6cd414421e97fbd8e75212f7701a7a6`,
  integrated C ELF `57def9b67c85ec671d91a97cc12d68fad88cdebe3f94cfb8d8257a45a50ef8fc`,
  adjacent C ELF `56b84aedaeca4fe695931152fb2fbf4fbcb0c669e0db90c5eb81818cd59bad82`.
  No claim stock Wang release or current application throughput.


### Apple arm64 kqueue extension

The same checked opt-in native owner API now supports Apple arm64, with
bounded level-triggered kqueue READ/WRITE filters sharing a generation
token and compact merged record. One queue fd marked CLOEXEC, EVFILT_USER
wake for close, EV_RECEIPT changes under same logical socket registry guard.
Any incomplete/failed receipt may represent partial application and therefore
retires owner closed, never reports old mixed interest state as live.
Read-filter EV_EOF is not full TCP HUP: only rare terminal events consult
zero-timeout poll on the exact guarded descriptor for HUP4/ERROR8 semantics;
no readiness hot-scan or duplicate descriptor. All owner/slot caps,
single wait lease, stale logical IDs, exact output and no fallback unchanged.

Linux x64 GNU/musl epoll remains unchanged semantic backend; Apple arm64
kqueue only. Mac Intel/Windows/VM/WBC unsupported, native guard explicit.
No IOCP, scheduler/M:N, general latency/throughput or platform-wide claim.

### Exact Apple extension evidence (2026-12-29)

- One incremental CLI build 11.76s; frozen Wang1.0.10 compiler SHA256
  `dcee34b3f4430bebaf7f98d6fcbb113dc14ac52384b86045896c75bf55cc0934`. Checked
  source exact `b56cdab5af43ea7aba4a6fe877b85c59e9c65d6e48e4ac6c1595bef164554391`.
- Actual Mac arm64 native Wang real socket probe
  `fbfc39a075a3d494f7ef81898b2b97dbf7e0fe031cac013294ba5e662278f3e0` passed.
  Actual integrated native C fixture
  `ff4f6be2e520139fa43e253239a0032538aa9451cec871760758b917ef9b5998`
  verified 64/64 socket-close wakes, 64/64 owner-close wakes, forced exact
  own FD100 reuse64/64, FD4→4, merged READ+WRITE, stale WRITE removal,
  bounded EINTR, two INVALID records, both FIN and full HUP. Adjacent C
  poll/I/O pins 128+128 passed.
- Same final shared owner C fixture executed actual cached Ubuntu24.04 Linux
  x64 Kiri, network-none, 1CPU128MiB, pids64, 12s cap. Integrated C
  `9d6616ba5e1780b0ee62212f80f852bc62dc26f445e9b2ae2e185e62629ef235`
  same 64/64/64, FD12→12, adjacent C
  `cb90f97d263bdc44593aeace10487a36334f9d10102ed31bf5abd037e6584f09`
  128+128, Wang musl native
  `75c3aa5dcb6168b9e46ca35bd556b7de3f4d3e8d8ac6bc97827c6fbc1c0181a1` PASS.
  GNU was actual in the earlier Linux-only receipt; not rerun here.
- Borrowed output E_BORROW_WRITE, erased any and memview rejected; source VM
  explicit runtime capability reject, strict WBC unsupported1/1 zero cases
  executed, Win64 native explicit target reject. No fallback.
- No Intel Mac physical execution, IOCP, app throughput or stock release
  performance claim. Portable TcpPoll remains unchanged.
