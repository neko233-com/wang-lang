## MODIFIED Requirements

### Requirement: S2-concurrency — 线程模型 [implemented]

当前服务端 MUST 由接收线程分派连接，每条连接由独立工作线程处理。

#### Scenario: 接受新连接

- **WHEN** 接受新连接
- **THEN** 由独立 worker 处理。

**S2-concurrency 约束与验证依据**

- 依据：`server.rs` acceptor 线程 + `thread::spawn` 每连接 worker。
- 约束 1：`start` 起一个 acceptor 线程 `accept`；每成功接受一条连接，登记到 `ServerInner.conns` 并为该连接起独立 worker 线程（`thread::Builder::spawn`，OS 拒绝派生时计入 `failures` 并移除该连接，不 panic）。
- 约束 2：worker 线程数随连接数线性增长；acceptor + 每连接 worker 是当前完整并发契约。epoll / IOCP / kqueue 就绪多路复用是后续性能优化，不是 API 缺口；超大 fan-out 通过引擎宿主桥接或 profile 屏蔽。
- 约束 3：解释器 worker Vm 各自持有独立 `NetRegistry`，socket 句柄不能跨 Vm 共享；并发服务循环因此落在 Rust 后端，Wang 代码层不自行 fan-out 连接。
- 实测（debug 构建，本机回环，`docs/server.md` 压测小节）：2000 连接 / 30 s 0 丢失、峰值 RSS 82.25 MB（约 2009 线程）；10000 连接 / 60 s 0 丢失、0 错误、峰值 RSS 350.07 MB。万级线程为当前模型上限边界。

### Requirement: S7-wasm-host — 平台边界 [implemented]

本项 MUST 遵守以下行为与支持边界：

- wasm32：`sys.server_*` 整组返回 `` `<name>` is not available in the WebAssembly runtime ``；Web/引擎目标按 [平台能力矩阵](../../docs/platform-capabilities.md) 通过宿主桥接或 profile 屏蔽。
- native AOT：见 S3 与 S9；禁止静默回退解释器。
- 集群发现/心跳/成员变更不属于本包；不提供 `cluster.*` 内置契约。

#### Scenario: WebAssembly 访问服务原语

- **WHEN** WebAssembly 访问服务原语
- **THEN** 返回不可用错误或由宿主桥接接管。

#### Scenario: 宿主屏蔽服务模块

- **WHEN** Web 目标 profile 禁用 `server`
- **THEN** 编译/装载期显式拒绝，不静默回退本机 TCP。
