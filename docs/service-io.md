# 服务端 I/O

## TCP 非阻塞模式

源码 VM 和 native AOT 默认保持已有阻塞语义。调用 `Net.TcpSetNonblocking(handle, true)` 后，该监听器的 `Net.TcpAccept`、该流的 `Net.TcpRecvInto` 和 `Net.TcpSendBytes` 遇到暂不可读写返回 -1。接收非空缓冲区时，0 表示对端结束发送。非阻塞写可以只写入前缀，调用者须从实际进度继续。新接入的连接保持阻塞模式，可单独切换。用 false 还原。阻塞 socket 的超时不会被误认为 -1；只有显式非阻塞模式的 WouldBlock 才返回 -1。空接收窗口返回 0，不能据此判断 EOF。当前句柄使用者必须串行切换模式、收发和关闭；这不是网络协程调度器。

定向验证：2026-12-28 macOS arm64 VM/native 各 3/3（空闲 accept/recv、EOF、已接入连接保持阻塞、单个 64KiB 缓冲的背压）；Linux x64 静态 ELF 的 ServiceNio 在本机 Kiri 容器通过；Windows x64 PE 仅交叉编译和结构检查，尚未运行。

优先用 `server` 的事件循环或 HTTP 监听器处理长连接。只有需要掌握每段传输时再用非阻塞端口，等待期间应让出执行时间。每个 Net 句柄属于创建它的 VM。用 `Net.Close` 关闭句柄。示例为 [ServiceNio.wang](../tests/ServiceNio.wang)。

## Recoverable TCP windows / 可恢复 TCP 字节窗口

`Net.TryTcpOpen(address: string, timeoutMs: int32) -> int64` creates an owned connected stream (positive handle), or returns -2. Only literal IPv4 with a numeric nonzero port and a timeout of 1–60000 ms is accepted; no DNS resolution is attempted. The returned socket is blocking until explicitly changed. Unlike the older `TryTcpConnect` probe, the successful socket remains open, and the caller must close it.

`Net.TryTcpRecvInto(handle: int64, owner: bytes, offset: int64, length: int64) -> int32` and `Net.TryTcpSendWindow(handle: int64, owner: bytes, offset: int64, length: int64) -> int32` synchronously operate on an existing byte owner. The window is offset plus count, not an end index. Count cannot exceed INT32_MAX; invalid handles, windows, or transport errors return -2. Explicit nonblocking would-block returns -1; receive 0 on a nonempty window means EOF. Empty valid windows return 0. Positive counts are actual progress; a nonempty send with no progress is an error. A blocking send can fail after writing a prefix, so do not retry an errored connection as if nothing were sent. No write deadline is supplied by these calls; use nonblocking streams and a monotonic caller deadline. Serialize operations and closure for each handle. No coroutine scheduling, TLS or DNS contract is implied.

这些接口用于网关等需自行管理超时的服务端。成功连接返回实际持有的正数句柄，失败为 -2，不会因为对端拒绝连接而触发 I/O trap。仅支持 IPv4 字面地址，连接限时 1–60000 毫秒。调用者复用 bytes 缓冲区，不生成中间视图；offset + length 是起点和长度。-2 表示错误，-1 仅表示明确非阻塞下暂不可读写，非空读取的 0 表示 EOF，正数表示真实进度。空窗口的 0 不代表 EOF。非空写入无进度也视为错误。阻塞写失败可能已发送部分数据，应关闭连接而不是盲目重发。调用者应显式切换非阻塞并使用单调时钟管理读写期限，按句柄串行操作、关闭。不是通用协程调度器，也不承诺 DNS/TLS。

Focused verification / 定向验证: macOS arm64 source VM and native 3/3 each, strict single-owner check clean; static Linux x64 executable runs the same fixture's three assertions in cached local Kiri. Windows x64 PE cross-link only, execution unverified. [NetRecoverableWindow.test.wang](../tests/NetRecoverableWindow.test.wang).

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
