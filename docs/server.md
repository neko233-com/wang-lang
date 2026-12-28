# server — TCP 服务 + 长度前缀二进制 RPC

`server` 是内置官方包：`import server;` 不需要 `wang.toml` 依赖。底层机器在解释器后端（`crates/wang-core/src/server.rs`），Wang 协议实现在 `crates/wang-core/stdlib/Server.wang`。本页同时覆盖服务生命周期、并发模型、超时/取消、优雅关闭与 RPC 线格式（RPC 不再单列 `docs/rpc.md`）。

已实测 Windows x64、Linux x86_64 与 macOS arm64（本机 VM + native 套件通过）；Web/Wasm 目标不可直接启动 TCP 服务端，按 [平台能力矩阵](platform-capabilities.md) 经宿主桥接或 profile 屏蔽。受限工程需要同时允许 `server`、`framing`、`binary` 和所用原语。仅在内存中处理帧时可单独导入 [framing](framing.md)，不必授权 server、Net 或 Sys。

## 帧限制与完整性

Linux x86_64 hosted native 的历史版本实测过 TCP 回环与 RPC 服务。当前[模块门禁](../scripts/verify-hosted-linux.ps1)已写待验：帧编码程序可保留编码能力，但不应带入网络收发或 RPC 服务；UDP 程序不应带入 RPC 服务；RPC 程序必须实际完成回环请求、响应和关停。按静态 ELF 的能力域与运行结果判断，不要求某个函数符号必须存在。

RPC 请求为 1 字节至 16 MiB，空请求、超限及截断响应报错。客户端循环读取直至收齐头与载荷，允许空响应；服务端遇到零长度或超限请求断开。add 按 64 位补码回绕。停止服务先等待 acceptor 退出，再排空或中断剩余连接。Windows x64 native 以毫秒粒度报告微秒，保留已关闭服务的状态以供查询。

## 架构与并发模型

源码 VM 为每个监听器运行一个事件循环，连接由 Tokio 异步任务处理。空闲连接只等待就绪事件。每个监听器同时接纳最多 65,536 条连接。请求帧为 1 字节至 16 MiB，共享 64 MiB 载荷预算，完整读写一个载荷的超时为 60 秒。echo 复用读入的缓冲区，add 在原缓冲区中写回结果。独立 AOT 运行时沿用原有线程模型。

`shutdown` 停止接入后，在 `drain_ms` 内等待在途连接排空。预算耗尽就停止剩余任务，等待计数归零并返回微秒数。传入 0 可立即请求关闭。

服务端业务逻辑由 Wang 编写，可用 `wang func`、`Task.Launch` 和有界 `Channel` 安排工作。每个 VM 持有独立的 Net 句柄表。需要跨任务处理 HTTP 请求时传请求描述和 rid。参考[服务模式](service.md)、[非阻塞与异步文件](service-io.md)。

## 超时与取消

- **读超时**：`Net.SetTimeout(handle, ms)` 只作用于该 TCP 流或 UDP 套接字，`ms <= 0` 清除超时。服务端 worker 的私有连接不向调用者暴露，客户端读超时不设置服务端请求期限。
- **任务取消**：既有 `Task.Cancel` / `token.cancel` 已具备，取消在 sleep / 通道阻塞点协作返回，清理局部句柄和任务捕获的 Arc。server 侧 worker 没有独立的可取消句柄；连接关闭即 worker 退出，不提供按请求粒度的在线取消。

## RPC 线格式（二进制，禁止 JSON 中转）

```text
frame   = u32 LE payload_len | payload
payload = 方法参数字节（按方法约定解释）
```

- 长度前缀为小端 `u32`；payload 直接走 `byte[]` / `memview` 零拷贝通路，中间层**不产生中间 `String`**，也不产生中间 `Vec<u8>` 缓冲（复用车道 A 的 `Net.TcpSendBytes` / `Net.TcpRecvInto`）。
- 内置方法（`start(handle, mode)` 的 `mode` 选择）：

| mode | 入参 | 回包 |
|---|---|---|
| `echo` | 任意 payload | 原样回包，字节与请求一致 |
| `add` | 16 字节：两个 i64 LE（`a` 低 8 字节 + `b` 高 8 字节） | 8 字节：和的 i64 LE |

公开的四个函数现在由 Wang 实现：`server.frame` 复用 `framing.frame_le`，整数参数和长度读写使用 `binary`。无需用字符串传递任意字节。宿主的 `Sys.ServerFrame` 等旧入口仍可直接调用，独立检查其符号；服务端 worker 与套接字仍由宿主实现。

| 函数 | 签名 | 返回 | 说明 |
|---|---|---|---|
| `server.frame` | `payload: byte[]` | `byte[]` | 包成长度前缀帧（u32 LE len \| payload） |
| `server.frame_len` | `header: byte[]` | `int64` | 从 4 字节头部读 u32 LE 长度；短头返回 `-1` |
| `server.pack_i64` | `a: int64, b: int64` | `byte[]` | 打包 16 字节 i64 LE 对（`add` 入参） |
| `server.unpack_i64` | `reply: byte[]` | `int64` | 读前 8 字节 i64 LE；短缓冲返回 `0` |

### RPC 客户端

```wang
import server;

const client = server.rpc_client(server.addr(srv));
const reply = client.call(payload);   // 发一帧、读一帧
client.close();
```

`RpcClient` 在一条连接上顺序执行请求。1–256 字节请求用 `server.frame` 合并后发送；257 字节至 16 MiB 的请求先发送四字节长度，再直接发送原始载荷，不创建等长的第二份请求。两条路径使用的都是 `Net.TcpSendBytes`。随后 `Net.TcpRecvInto` 循环收齐头，`frame_len` 核对上限后分配回包缓冲并读满。请勿在同一连接交错调用，也不要在发送期间改写源缓冲。

### 限制单次回复与释放连接

当协议明确知道回复应有多大时，用 `client.call_limited(payload: bytes, max_reply_bytes: int32) -> RpcReply`。例如 `add` 的正常请求为 16 字节，回复为 8 字节：

```wang
const client = server.rpc_client(server.addr(srv));
Net.SetTimeout(client.handle, 3000);
const reply = client.call_limited(server.pack_i64(40, 2), 8);
client.close();
if (reply.ok && reply.length == 8) {
    Io.Println(server.unpack_i64(reply.payload));
}
```

成功时 `ok=true`、`code=""`、`length` 为回复载荷字节数、`payload` 为完整回复。允许空回复；上限不保证业务需要的精确长度。失败时 `ok=false`、载荷为空；如果已读到完整的头，`length` 仍为头部声明的载荷长度，否则为 -1。

| code | 触发条件 | 连接状态 |
|---|---|---|
| `closed` | 客户端已关 | 不发送 |
| `invalid_limit` | 预算超出 0 至 16,777,216 字节 | 不发送，修正后可重试 |
| `invalid_request_size` | 请求为空或超过 16,777,216 字节 | 不发送，修正后可重试 |
| `reply_too_large` | 已读取的响应头声明长度超过预算 | 分配回复载荷前关闭 |
| `truncated_header` | 正常 EOF，未读满四字节头 | 关闭 |
| `truncated_reply` | 正常 EOF，回复载荷不完整 | 关闭，不返回部分数据 |

按表中前三项的顺序做发送前检查。请求已发出后的失败不代表对方没有执行，**不自动重放**。不能复用未读完整响应的连接；需要后续请求时，应新建客户端。原 `call` 仍返回字节并按原有消息报告帧错误，遇到超限和正常 EOF 的截断也会先关闭。

`client.is_closed()` 只报告此封装是否已经关闭，不探测对端。重复调用同一客户端或其别名的 `close()` 无害；不要再直接关闭它的原始句柄。底层 `Net.Close` 的语义未变。原语抛出的读写、超时或连接错误仍沿用宿主错误路径，不转换为上述状态；字节预算也不是端到端时间限制。

[本机回环与提前关闭验证](../openspec/changes/bound-rpc-replies/verification.md)

## API

| 函数 | 签名 | 返回 | 语义 |
|---|---|---|---|
| `server.bind` | `addr: string` | `int64` | 绑定监听地址，返回服务端句柄 |
| `server.start` | `handle: int64, mode: string` | `void` | 启动监听器与连接处理；`mode` ∈ `echo` / `add` |
| `server.shutdown` | `handle: int64, drain_ms: int64` | `int64` | 停止接受、排空（上限 `drain_ms`）、强关；返回关闭耗时 µs |
| `server.count` | `handle: int64` | `int64` | 当前在途 worker 连接数 |
| `server.addr` | `handle: int64` | `string` | 绑定的本地地址（`127.0.0.1:port`） |
| `server.failures` | `handle: int64` | `int64` | OS 拒绝派生 worker 线程的次数（commit / 线程上限） |
| `server.frame` | `payload: byte[]` | `byte[]` | 见 RPC 线格式 |
| `server.frame_len` | `header: byte[]` | `int64` | 见 RPC 线格式 |
| `server.pack_i64` | `a: int64, b: int64` | `byte[]` | 见 RPC 线格式 |
| `server.unpack_i64` | `reply: byte[]` | `int64` | 见 RPC 线格式 |

## 集群组网（不属于内置包范围）

`cluster.*` 节点发现、心跳、成员变更不是内置 `server` 包契约的一部分，当前不提供实现或冻结 API；需要集群能力由独立二方库或引擎宿主服务提供，不阻塞 `server` 包状态。

## 边界清单

| 项 | 状态 | 说明 |
|---|---|---|
| 解释器 echo / add RPC | [implemented] | 本机回环实测通过（`examples/server_echo.wang`、`examples/server_rpc.wang`、`server.test.wang`） |
| 线程模型 | [implemented] | VM 每个监听器一个事件循环，原生 AOT 使用平台工作线程 |
| 就绪多路复用 | [implemented] | VM TCP 连接由 Tokio 调度 |
| 语言异步调度器 | 独立能力 | 用户任务使用 Wang 调度器，TCP 就绪事件由运行时处理 |
| 集群发现 / 心跳 / 成员 | 包外范围 | 不属于内置包，若需要由独立库/宿主提供 |
| native AOT（Cranelift Windows x64 / Linux x86_64 musl / macOS arm64） | [implemented] | 实测 echo / add、连续帧、分片、262145 字节负载、非法长度、半帧与空闲连接关闭；macOS VM+native 10/10，Kiri Linux native 全量通过 |
| WebAssembly 运行时 | bridged / masked | 浏览器不能直接监听 TCP；按 `platform-capabilities.md` 通过宿主桥接或 profile 屏蔽，未桥接返回明确不可用 |
| 上限 | 按后端区分 | VM 受连接和帧预算约束，原生 AOT 仍受系统线程资源约束 |

## 旧版每连接线程模型的历史压测

以下数据仅用于对照，不能外推到当前 VM 或 Go 服务。

> 机器：Windows 本机；debug 构建 `target\debug\wang.exe`；`127.0.0.1` 回环。负载驱动为外部 .NET TcpClient runspaces（`scripts/server_load.ps1`），服务端进程为 `examples/ServerLoadTarget.wang`。数字口径：QPS、P50 / P99（µs）、RSS（MB，两位小数）。下列结果来自解释器进程，受分发与线程模型主导，不代表内核回环上限。

### 1000 并发长连接 × 64 B 回显

负载驱动：1000 条并发连接，每条 20 次 64 B ping-pong（共 20000 采样），debug 构建，本机回环。下表为多次运行的中位数代表值（3 次采样）。

```text
qps=18276 p50=651us p99=15173us rss=15.88MB samples=20000 errors=0 elapsed=1.09s
```

| 指标 | 值 |
|---|---|
| QPS | 18276 |
| P50 | 651 µs |
| P99 | 15173 µs |
| 服务端 RSS | 15.88 MB |
| 错误数 | 0 |

> 尾延迟说明：debug 构建下线程/连接 1:1，P99 尾部受系统调度与线程饥饿影响，多次实测 P99 落在 3.4–17.4 ms 区间（P50 稳定在 0.61–0.92 ms）；P99 单次波动大，上表取中位数。

### 10000 连接稳定性

| 负载 | 建立 | 连接丢失（终保活探测） | 错误数 | 峰值 RSS | 备注 |
|---|---|---|---|---|---|
| 2000 连接 / 30 s | 2000/2000 | 0 | 0 | 82.25 MB | 约 2009 线程，保活探测全通过 |
| 10000 连接 / 60 s | 10000/10000 | 0 | 0 | 350.07 MB | 线程/连接 1:1；60 s 内进程未崩、未丢连接 |

### 10000 连接实测（原始输出）

```text
connected=10000/10000 drops=0 errors=0 peak-rss=350.07MB held=60s
```

- 10000 条连接在 60 s 保持期内建立成功、终保活探测 0 丢失、0 错误，峰值 RSS 350.07 MB；服务端进程未崩溃。
- 线程模型为每连接一个 OS 线程（2000 连接时采样约 2009 线程）；10000 连接对应约万级线程，栈与调度开销随连接数线性增长，这是当前线程模型的已知边界；更大 fan-out 通过引擎宿主桥接或 profile 屏蔽。
- 早期两次 30 s 试跑在并发爆发后的串行保活探测上出现过批量探测失败（当时峰值 RSS 349.12–351.48 MB，8 次连接失败）；60 s 正式跑复现为 0 丢失。该现象与 debug 构建下万级线程的调度饥饿有关，生产级低延迟需等事件循环模型落地。

## 示例

```wang
// examples/ServerEcho.wang
import server;

fn main() {
    const srv = server.bind("127.0.0.1:0");
    server.start(srv, "echo");
    const addr = server.addr(srv);

    const client = server.rpc_client(addr);
    const payload: bytes = b"hello-wang";
    const reply = client.call(payload);
    // reply 与 payload 逐字节一致

    client.close();
    const drain_us = server.shutdown(srv, 1000);
}
```

```wang
// examples/ServerRpc.wang
const srv = server.bind("127.0.0.1:0");
server.start(srv, "add");
const client = server.rpc_client(server.addr(srv));
const params: bytes = server.pack_i64(40, 2);
const reply = client.call(params);
const sum = server.unpack_i64(reply);   // 42
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\Server.test.wang -j 4
```
