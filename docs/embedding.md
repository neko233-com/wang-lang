# 在 Rust 中嵌入 Wang

> 本文分两部分：**已实现**的嵌入 API（逐行对照 `crates/wang-core/src/`）与 Wasm 嵌入现状/规划（web bundle 三件套已产出，JS 侧封装与多目标优化仍为 `[planned]`）。
> 状态标签：`[implemented]` / `[partial]` / `[planned]`，每段标注源码依据。语义细节见 [`./language-reference.md`](./language-reference.md)，热更模型见 [`./hot-reload.md`](./hot-reload.md)。

## 1. 已实现的嵌入面 [implemented]

### 1.1 公开类型与函数

`wang_core` 在 `crates/wang-core/src/lib.rs` 中重新导出以下符号，嵌入方只依赖 `wang-core` 即可：

| 符号 | 来源 | 用途 |
|---|---|---|
| `build(path: &Path) -> Result<Build, Vec<Diagnostic>>` | `driver.rs` | 发现工程、装载模块、类型检查，一步拿到可运行程序 |
| `Build` | `driver.rs` | 构建产物：`program: Arc<CheckedProject>`、`files`、`root`、`name`、`single_file` |
| `check(modules, entry) -> Result<CheckedProject, Vec<Diagnostic>>` | `checker.rs` | 低层类型检查入口；通常直接用 `build()`，不需要手动调 |
| `CheckedProject` | `checker.rs` | 检查后的工程：模块、类型表、符号解析、函数/结构体/全局表、反射元数据 |
| `Vm<H: Host>` | `interp.rs` | 解释器实例，持有全局表、函数表、结构体表 |
| `Host` trait | `host.rs` | 宿主抽象：输出、时钟、输入、环境变量、`extern fn` 绑定 |
| `StdHost` | `host.rs` | 接真实 stdout/stderr、stdin、环境变量的宿主 |
| `BufferHost` | `host.rs` | 捕获输出到内存字符串的宿主，用于测试与服务端沙箱 |
| `Value` | `value.rs` | 运行时值：`Void` / `Bool` / `Int` / `UInt` / `Float` / `Str` / `Json` / `Array` / `List` / `Map` / `Set` / `Queue` / `Obj` |
| `Type` | `types.rs` | 静态类型 |
| `Diagnostic` | `source.rs` | 诊断（严重级别、消息、文件、位置、附注） |
| `render_diagnostics(&[Diagnostic]) -> String` | `source.rs` | 把诊断渲染成带行列号与箭头的文本 |

### 1.2 最小可运行示例

下面这段落在已实现子集内，API 签名与源码一致：

```rust
use std::path::Path;
use wang_core::{build, Vm, StdHost, Diagnostic};

fn main() -> Result<(), Vec<Diagnostic>> {
    // 1. 装载并检查工程（单文件模式或包目录都可）
    const b = build(Path::new("examples/Hello.wang"))?;

    // 2. 构造 VM，宿主接标准输出；args 作为 Os.Args() 传入脚本
    let mut vm = Vm::new(StdHost::with_args(vec![]));

    // 3. 加载程序。第二个参数 preserve_hot 见 1.3
    vm.load(b.program.clone(), false)?;

    // 4. 运行 main，返回 i32 退出码
    const code = vm.run()?;
    std::process::exit(code);
}
```

错误处理说明：`build` / `load` / `run` 失败时返回 `Vec<Diagnostic>`（不是单个错误）。嵌入方拿到后可用 `render_diagnostics` 渲染，或逐条读取 `Diagnostic.severity` / `message` / `file` / `span` / `notes` 接到自己的日志或编辑器：

```rust
match build(Path::new("examples/Hello.wang")) {
    Ok(b) => { /* ... */ }
    Err(diags) => {
        eprint!("{}", wang_core::render_diagnostics(&diags));
        return Err(diags);
    }
}
```

### 1.3 `load(program, preserve_hot)` 两个参数

`Vm::load` 签名（`interp.rs`）：

```rust
pub fn load(
    &mut self,
    project: Arc<CheckedProject>,
    preserve_hot: bool,
) -> Result<(), Vec<Diagnostic>>
```

- `program`：`Build.program` 的克隆（`Arc`，廉价共享）。
- `preserve_hot`：是否在重装时保留 `hot var` 全局的旧值。
  - `false`：全部全局按类型取默认值，再执行各自的初始化表达式。CLI 首次 `wang run` 用的就是 `false`。
  - `true`：旧工程中标记为 `hot` 的全局按字段名递归迁移到新 schema（标量按类型匹配，class 实例逐字段迁移，新字段取零值或 `@Default`）；兼容则保留旧值并跳过其初始化表达式，非 hot 全局一律重置。任一槽位类型不匹配时本次 `load` 整体回滚并返回诊断，旧工程继续服务。细节与边界见 [`./hot-reload.md`](./hot-reload.md)。

### 1.4 `reload_count`、退出码与单函数调用

- **`reload_count: u64`**（`interp.rs`，pub 字段）：VM 已完成的重装次数。首次 `load` 不计数；之后每次成功 `load`（且旧工程存在）加 1。可用于嵌入方判断脚本是否发生过热更。
- **`run() -> Result<i32, Vec<Diagnostic>>`**：定位入口模块的 `main`（`fn main()` 或 `fn main(args: [string])`），调用后把 `Value::Int` / `Value::UInt` 转成 i32 退出码返回；其余值返回 0。脚本返回非零退出码时，嵌入方可按自己的进程策略处理。
- **`run_function(module: usize, name: &str, args: Vec<Value>) -> Result<Value, Vec<Diagnostic>>`**：不跑 `main`，直接调用指定模块中的单函数，返回 `Value`。适合把 Wang 脚本当作引擎侧的可调用插件：引擎先 `load` 一次，之后每帧/每次事件用 `run_function` 驱动脚本逻辑。`module` 是 `CheckedProject.modules` 的下标，`name` 是函数名。

```rust
// 假设模块 0 中有 fn score() -> i32
const args = vec![];
const value = vm.run_function(0, "score", args)?;
```

> 注意：`run_function` 调用宿主绑定的 `extern fn` 时先把所选声明的返回类型交给 `Host::call_extern_checked`。该方法默认转给 `Host::call_extern`，原有 Rust 宿主无需修改；默认宿主对未绑定的 extern 返回错误。替换已有程序时，候选初始化不能执行这类调用（`E_HOT_RELOAD_UNCOMMITTED_HOST_CALL`）。把引擎操作放到 `HotReload` 成功以后再调用；`LoadBytecode` 冷装载行为不变。

## 2. Host trait：嵌入引擎的关键扩展点 [implemented]

解释器不直接碰 stdout、文件、环境变量与线程睡眠，全部经由 `Host` trait（`host.rs`）。这是把 Wang 嵌入游戏引擎或服务端时最主要的定制位置。

### 2.1 trait 方法

| 方法 | 默认行为 | 嵌入方定制方式 |
|---|---|---|
| `print(&mut self, text: &str)` | 无默认实现，必须实现 | 接到引擎日志、控制台 UI 或内存缓冲 |
| `eprint(&mut self, text: &str)` | 无默认实现，必须实现 | 错误通道，同上 |
| `now_ms(&mut self) -> i64` | 无默认实现，必须实现 | 接引擎时钟；测试中可固定返回值 |
| `sleep_ms(&mut self, ms: u64)` | `std::thread::sleep` | 引擎内通常覆盖为帧等待或空操作，避免阻塞主线程 |
| `read_line(&mut self) -> Option<String>` | 读 stdin | 接入脚本输入通道；无输入环境返回 `None` |
| `args(&self) -> Vec<String>` | 读进程命令行参数 | 注入脚本启动参数 |
| `env(&self, key: &str) -> Option<String>` | 读进程环境变量 | 提供受控的键值表（服务端沙箱常用） |
| `call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String>` | 拒绝未绑定的 extern | 把引擎原生函数暴露给 Wang 的 `extern fn` 声明 |
| `call_extern_checked(&mut self, name: &str, args: &[Value], result: &Type) -> Result<Value, String>` | 调用 `call_extern` | 需要类型检查的宿主可在这里接收当前声明的返回类型，不按函数名缓存类型 |

### 2.2 两个内置宿主

- **`StdHost`** [implemented]：`StdHost::new()` 接进程 stdout/stderr/stdin；`StdHost::with_args(Vec<String>)` 用显式参数覆盖 `Os.Args()`。CLI `wang run` 用的就是它。
- **`BufferHost`** [implemented]：`out` / `err` / `args` / `env_vars` / `now_ms` 均为 pub 字段；`take_out()` / `take_err()` 取出并清空捕获内容。`sleep_ms` 为空操作，`read_line` 返回 `None`。适合：
  - 自动化测试：跑脚本后断言 `buffer.out` 的内容；
  - 服务端沙箱：禁止真实文件/环境访问，输出进内存；
  - Wasm 运行时：宿主行为在 JS 侧镜像（见第 3 节）。

### 2.3 引擎接入示例思路 [implemented 机制，示例为使用方式]

游戏嵌入时典型做法是实现自己的 `Host`，而不是直接用 `StdHost`：

- `print` / `eprint` 转发到引擎日志系统，带上脚本模块与函数上下文；
- `fs.*` 相关能力在宿主侧映射到资源包/归档文件（Wang 的 fs 内置走 Rust 标准库，宿主隔离粒度见 `builtins.rs` 的 `fs_call`）；
- `call_extern` 注册引擎导出的原生函数（查询实体、播放音效、改 UI 等），Wang 侧用 `extern fn` 声明；
- `sleep_ms` 不阻塞主线程，按引擎帧调度实现。

### 2.4 浏览器 Embed SDK

浏览器可以在独立的 `wasm32-unknown-unknown` 实例中使用 Embed ABI 2 加载随应用打包的完整 `WANGWBC1`。浏览器专用头文件 [wang_embed_web.h](../examples/embed/wang_embed_web.h) 声明暂存区修订 1。宿主先核对两个 ABI 版本，再申请最多 16 MiB 的 8 字节对齐暂存区。零字节或越界申请失败时保留原缓冲。申请成功后重新获取线性内存视图，完整初始化参数，再调用 Embed。清除暂存区后，已加载的 VM 和其拥有的对象句柄继续由宿主管理。

浏览器 SDK 关闭原生 `publisher-archives`。网页应用可使用随包提供的 WBC 解释数据，线上资源签名及存储由应用负责。原生受保护代码更新见 [Embed 签名频道](mobile-hot-update.md#protected-embed-channels)。

发布流程使用同一不可变源码提交构建浏览器 SDK 和 CLI 内嵌的 Web runtime。浏览器 SDK ZIP 带来源提交、ABI 版本和逐文件 SHA-256。CLI 的嵌入输入在测试及打包阶段分别复核来源、大小和哈希。发布检查编译完整 WBC 并运行 [浏览器 ABI 夹具](../crates/wang-embed/tests/web_sdk.mjs)，同时使用匹配的内嵌 runtime 执行 JsonWire 例程。

## 3. 诊断接入编辑器 [implemented]

- `build` 失败时返回 `Vec<Diagnostic>`；每条诊断含 `severity`（`Error` / `Warning`）、`message`、`file: Option<Arc<SourceFile>>`、`span: Option<Span>`、`notes: Vec<String>`。
- `render_diagnostics(&diags)` 产出带文件路径、行列号、源码行与指向箭头的纯文本（格式见 `source.rs` 的 `Diagnostic::render`）。
- 编辑器/LSP 侧不需要走文本渲染：直接读 `file` + `span` 换算行列，把 `message` 与 `notes` 映射成语言服务器的 `Diagnostic`。当前仓库尚无 LSP（见 [`./roadmap.md`](./roadmap.md)）。

## 4. Wasm 嵌入现状与规划 [implemented]（截至 2026-12-06 22:10 构建实测）

> `--target wasm` 已产出自包含 web bundle；浏览器侧 JS 封装层与多目标优化仍为 `[planned]`。

**现状核对：**

- 产物打包 `[implemented]`：探测命令 `.\target\debug\wang.exe build examples\Hello.wang --target wasm -o <dir>`，实测输出 `wang wasm: wrote <dir> (bundle: 1 module(s), runtime: 1141 KB)`，退出码 0；产物三件套 `index.html`（页面入口）、`wang_wasm.wasm`（内嵌解释器运行时）、`bundle.json`（模块集清单：`format` / `entry` / `files`）。
- C ABI `[implemented]` 骨架：`crates/wang-wasm/src/lib.rs` 导出下列函数（`crate-type = ["cdylib", "rlib"]`，依赖 `wang-core` / `serde` / `serde_json`）。内部 `WasmHost` 把 `print` / `eprint` 经 wasm import `wang_host_print` 回调宿主，时钟经 `wang_host_now_ms`；VM 为 `thread_local` 单例；无文件系统，入口走 `driver::build_sources`（内存源码表）。

| 导出函数 | 状态 | 职责 |
|---|---|---|
| `wang_alloc(len: usize) -> *mut u8` | `[implemented]` 骨架 | 在线性内存中分配字节段，供宿主写入源码/JSON |
| `wang_free(ptr, len)` | `[implemented]` 骨架 | 释放 `wang_alloc` 分配的段 |
| `wang_run(ptr: *const u8, len: usize) -> i32` | `[implemented]` 骨架 | 接收 UTF-8 源码字节段，检查并运行，返回退出码（诊断经回调输出） |
| `wang_run_bundle(ptr: *const u8, len: usize) -> i32` | `[implemented]` 骨架 | 接收 bundle JSON 字节段：`{"entry": "...", "files": [{"name": "...", "source": "..."}]}`，按多文件工程运行 |
| `wang_abi_version() -> u32` | `[implemented]` | ABI 版本号，当前为 1 |
| `wang_call(...)` 单函数调用 | `[planned]` | 调用已加载工程中的函数；参数与返回值经 JSON 交换 |
| `wang_compile(...)` 句柄复用 | `[planned]` | 编译与运行分离，返回可复用句柄 |

内存与字符串传递方案：

- 已落地路径：源码 / bundle JSON 由宿主写入 `wang_alloc` 段，以指针 + 长度传入；退出码为 i32；诊断经宿主回调输出。
- 待补 [planned]：返回字符串/JSON 写回线性内存的通道；值映射以 JSON 为边界——Wang 原始类型 ↔ JSON 标量，容器 ↔ JSON 数组/对象，`json` 值 ↔ 透传 JSON；`Obj` 序列化为字段对象。产物内 `index.html` 为基础加载页；完整 JS 封装层（实例句柄、单函数调用、输出缓冲取回）与浏览器内逐值一致验证待补。

Wasm 目标的编译路线、产物结构与不支持清单见 [`./wasm.md`](./wasm.md)。

## 5. 嵌入能力 × 状态一览

| 能力 | 状态 | 源码依据 | 备注 |
|---|---|---|---|
| `build()` 装载 + 类型检查 | `[implemented]` | `driver.rs` `build` | 返回 `Vec<Diagnostic>` |
| `Vm::load` / `run` / `run_function` | `[implemented]` | `interp.rs` | 退出码 i32；`run_function` 调单函数 |
| `reload_count` 计数 | `[implemented]` | `interp.rs` | 仅重装计数，首载不增 |
| `Host` trait 抽象 | `[implemented]` | `host.rs` | 输出/时钟/输入/环境/extern 全隔离 |
| `StdHost` | `[implemented]` | `host.rs` | 真实标准 IO |
| `BufferHost` 捕获输出 | `[implemented]` | `host.rs` | 测试/沙箱/Wasm 候选宿主 |
| 诊断结构与文本渲染 | `[implemented]` | `source.rs` | 编辑器可直接消费 `span` |
| `extern fn` 宿主绑定 | `[implemented]` | `host.rs` `call_extern` | 默认拒绝，需宿主实现 |
| 自定义 Host 接入引擎日志/资源包 | `[implemented]` 机制 | `host.rs` | 具体引擎适配由嵌入方实现 |
| AOT 原生产物（命令行） | `[partial]` | `crates/wang-aot` | `wang build <file>.wang -o dist` 通过 Cranelift 生成可执行文件，不提供源代码导出或嵌入 ABI。旧游戏宿主见[迁移说明](aot.md#consumers)。 |
| 解释器编入 wasm32 | `[implemented]`（MVP 产物） | `wasm_bundle.rs` 打包已出三件套；浏览器内逐值一致待验 | 见 [`./wasm.md`](./wasm.md) |
| wasm C ABI 导出（`wang_run` / `wang_run_bundle` / `wang_alloc` / `wang_free` / `wang_abi_version`） | `[implemented]` 骨架 | `wang-wasm/src/lib.rs`；已随产物打包，浏览器内运行验证待补 | 内存与字符串方案见第 4 节 |
| `wang_call` / `wang_compile` 导出 | `[planned]` | 单函数调用与句柄复用未实现 | 见第 4 节 |
| 引擎原生函数批量注册表 | `[planned]` | 目前仅逐个 `call_extern` 分派 | 后续随引擎运行时落地 |

## 6. 稳定 C ABI 嵌入层（`wang-embed`）

如果宿主需要在进程退出后保存浅层标量记录，使用[独立的便携记录 V1](./portable-records.md)，不要持久化本引擎句柄或将热更快照当作存档。

> 代码：`crates/wang-embed/`（`cdylib` + `staticlib` + `rlib`）。面向 Unity / 原生宿主 / 移动 App 的稳定边界；协议标识由 `wang_embed_abi_version()` 返回，当前为 **2**。1.0 前只保留这一份最终 C 布局，不提供旧版本协商或兼容入口。头文件与 C# 包装样例见 [`../examples/embed/`](../examples/embed/)。
> 状态标签：`[implemented]` / `[partial]` / `[planned]`。Rust 侧嵌入 API 仍见第 1–3 节；本节只描述跨语言 C ABI。

### 6.1 设计约束

- **引擎状态相互隔离**：全局表、函数表、宿主注册表、输出缓冲、错误回调和值表全部挂在各自的 `WangEngine*` 上；同一份已加载的库只共享不回绕的值句柄编号分配，不共享值。一份解释器实例非线程安全，宿主仍应按线程绑定，不能在回调中重入同一引擎。core 的 channel / task / logger 注册表不属于引擎实例状态。
- **domain reload**：`wang_embed_shutdown` 彻底释放实例；之后经 `wang_embed_init` 新建的实例看不到旧实例的全局、热变量与函数（测试 `domain_reload_drops_old_state`）。
- **字符串边界**：`WangValue.s_len` 是 UTF-8 字节数，零长度表示空串，其间可以含零字节。返回字符串由引擎持有，须在同一引擎下一次调用或销毁前复制。回调中的诊断与实参仅在回调期间借用。记录 API 的名称一律使用显式长度。旧源码、名称、键和 `sandbox_root` 入参在非空指针配零长度时按 C 字符串读，`allowed_modules` 的每个元素也须以 NUL 结尾。
- **错误传播**：编译 / 运行 / 绑定失败返回结构化错误码；诊断经 `WangErrorCb` 回调给出 `code / module / path / message` 字段。同输入同诊断，确定性可复现；不靠 panic 冒泡跨边界。
- **值映射**：标量与字符串直接走 `WangValue`；容器（array/list/map/set/queue）与 class 实例经不透明句柄 `wang_value_handle_t` 跨边界（引擎注册表持有克隆，宿主用完必须 `wang_embed_value_release`）。当前实现把顶层 JSON 也标为 `OBJ` 并登记不透明结果，不提供 JSON 内部布局；嵌套 JSON 不能显式 retain。函数引用不支持直接映射。
- **运行时资源不是 class。** `Task`、`CancellationToken`、`Channel<T>` 不交给 C 宿主。直接参数或返回签名在进入函数前拒绝；从 `any` 或容器取出的实际资源也不能读取、迭代交付或登记句柄（状态 6）。失败不移动迭代位置，父对象的其他普通字段仍可读。宿主回调收到这类实参或声明这类返回值时，在派发前报运行时错误。

**Private class projection / 私有字段投影。** C ABI v2 does not grant access to module-private state. Keyed get, retain and set of a private field return `WANG_ERR_INVALID` without delivery or mutation; object length and public iteration omit private fields. This uses the exact checked source declaration generation or the verified WBC nominal stamp, never a display-name match. Retained children preserve their parent generation; a historical source handle keeps its original private projection even after a successful reload. Host-created dynamic objects do not acquire a checked class identity. Ordinary lowercase/public fields keep their existing behavior. Direct source host calls whose declared signature contains a private `fn`, borrowed `closure` or `owned closure` carrier are rejected as `WANG_ERR_UNSUPPORTED_VALUE` before executing the Wang body. Internal callable carriers are not C ABI values.

C ABI v2 不授予模块私有字段读取、保留或写入权限：按键访问返回 `WANG_ERR_INVALID`，不交付或修改值；对象长度及迭代只包含公开字段。源码按原声明代次、WBC 按验证后的精确名义身份过滤，同名类型不会混淆，历史句柄与子项保留原权限。普通小写及公开字段不改变语义。直接宿主调用若签名包含内部 `fn`、借用或拥有闭包，则在 Wang 函数体执行前返回 `WANG_ERR_UNSUPPORTED_VALUE`；内部闭包载体不属于 C ABI。

The exact eight-fixture C host gate is [verify-embed-abi-candidate.py](../scripts/verify-embed-abi-candidate.py). Supply an already frozen compiler and shared library with their SHA-256 digests; on Windows also supply the matching import library and digest. It validates artifact identities and executes the actual C programs, including same-display/same-name classes and historical handles, without building Rust or downloading dependencies. The final focused macOS arm64 gate passed 6/6 with compiler SHA-256 `ceb6cbd04b3e764bc32041e6459ea4fe8f52a338f63c446ff24e36f31e618d21`, dylib SHA-256 `557cacfb89342f1e2f6e45d89d0890206c96a121e6741d467b2f181756b96082` and independent malformed stamp unit 1/1. Windows/Linux require separate actual common-candidate execution. This initial receipt is superseded by the scoped typed field gate below.

**Checked class write authority / 已检查类字段写入权限。** Public typed source fields use the original declaration snapshot even after reload: exact known mutable scalar, string or nominal class/interface references and the existing bounded homogeneous primitive List replacement. Unknown keys never append to a typed class; private/readonly/wrong scalar kind and width/wrong nominal return `WANG_ERR_INVALID`; unsupported typed carriers return `WANG_ERR_UNSUPPORTED_VALUE`. Empty-key host-created dynamic objects retain ordinary dynamic insertion. A retained List cell's element mutation is a separate contract and is not established by this field-replacement check.

New WBC ordinary concrete class fields carry layout-hash-bound access bits in the existing wire-size word (logical width/layout unchanged), with required canonical section 26. The C registry uses an immutable generation's exact nominal namespace and TypeHandle, not a display-name match. Exact mutable public scalar/string/nominal fields can be written; private, readonly, unknown and incompatible fields are rejected. Legacy zero-access-bit WBC images remain readable and iterable; typed writes return `WANG_ERR_UNSUPPORTED_VALUE` rather than falling through to dynamic field insertion. Generic/value/persisted special carriers and erased reference field replacement are not admitted by this new WBC lane. Historical valid handles keep their original typed authority. An ordinary archive replacement creates a new host argument generation; authenticated signed compatible updates may keep the reviewed exact type/export host session, as verified by the retained Session test.

源码类字段写入按原代次精确声明检查，支持已知公开可变标量、UTF-8 字符串、名义类/接口以及原有受限同质基本类型 List 替换；禁止向类型化对象追加未知字段。WBC 新普通具体类在原线格式字段宽度字中加入访问位并由布局哈希及必需 section 26 绑定（不改变逻辑对象布局）。旧零访问位归档仍可公开读取和迭代，但不再允许类型化字段写入。普通归档重载换新代，只有签名验证且类型与导出面完全一致的兼容更新保留已审核宿主会话。私有、readonly、错误类型或旧代实参不得借由动态写入绕过。

Focused macOS arm64 verification: exact compiler SHA-256 `d96b52521219155ef07e0081250776515ac77ad1e186493973f2aef539a770c6`, dylib SHA-256 `9300e5c945671db9582d7b1581c5f05b5b7b9d2e2396c4081ee72b645cd609c9`, 6/6 independent C fixtures, 28/28 core affected tests, 7/7 image tests, 9/9 embed nested/client tests and 1/1 authenticated compatible-player retained Session. Supply optional `--legacy-compiler PATH --legacy-compiler-sha256 SHA` to the C runner for a separate real pre-section26 archive and old read/iterate/no-write proof (actual old compiler 2dcb5f22773f6d4a134db167619eaa9b3b5f58f4fabc22b122f50b03136f3882, archive c5ceefdc537fc977f913cfaf82d737408ba843e7dce1c1cdbdf984a2c02316ac; new archive 6774cd834e4c463b138687389e67c966152f883efdec3bcbb822f0a184600ae8). This receipt established field authorization; the subsequent exact WBC export-call gate is described below. Windows/Linux common-candidate execution remains pending.

**Exact checked WBC export calls / WBC 导出函数宿主调用。** Before executing a Wang body, C embedding resolves the exact active exported method declaration, rejects excluded internal carriers, checks arity and scalar kind/width, and requires the actual registered pinned nominal class/interface identity for object arguments. Ordinary replacement rejects a prior generation's argument; only an authenticated compatible reviewed exact type/export session may admit its original registered authority. Signed/unsigned narrow and full-width integers, Bool, float32/64, UTF-8 strings and void results use their declared C value kind and width rather than raw WBC register kinds. Public field get/iteration converts Bool and unsigned integer register bits only from the exact pinned declared field type; it never guesses from an erased container item or changes guest storage.

Explicit mutable Array/List/Map/Set/Queue and JSON return categories have required canonical section 27 authority on the exact exported method (existing C kind ARRAY for all five containers, OBJ for JSON). An erased Ref0 argument is not admitted in this scoped direct-call lane. An erased result without the explicit authority, including older archives' unclassified results, Any, bytes and runtime resources, is rejected before the body. Older archives' exact scalar/string/nominal calls remain available, and raw CLI/VM execution has not changed. Successfully decoded WNGR1/2 record objects materialize in verified declaration slot order with the exact loaded schema TypeHandle/namespace, so qualified record arguments (including nested retained children) satisfy nominal admission without display-name fallback. Existing record wire bytes are unchanged.

WBC C 宿主按实际导出的精确签名先验证参数数量、数值宽度/符号、名义类型与代次；错误参数在执行函数体前拒绝。Bool、无符号整数、float32、void 和字符串按声明返回 C 类型；字段 get/迭代只按精确 TypeRef 转换寄存器载体，不推断擦除后的集合元素类型。明确的五类可变集合及 JSON 返回由必需 section 27 标记；旧归档无标记擦除结果及 Any、bytes、内部载体在执行前拒绝。WNGR1/2 成功解码的对象用真实 schema TypeHandle 和声明槽顺序物化，保留原字节协议。

Final scoped macOS arm64 receipt **7/7 independent C hosts**, compiler SHA-256 `ba38a37982701b72b61952c9975d4455f45720544c983a88599210064db37294`, dylib SHA-256 `36395e403c6aa674ab9f40cf89664450cc13cb5cb6adb74e61ddec632e247257`, current archive `8424056fbfdb63cd164ea767cb233c3e66bc21c7f7d4aeebd4c2440992c66648`, independent pre-section26/27 archive `5657c895b973613dddb3b30b52bc7e6cffb7b6409f7cb8eede8784adc2f85f7d` from the earlier compiler. Core exact affected 26/26, embed nested/client/initializer 11/11 and signed compatible player 1/1. The subsequent List cell authority gate below closes that scoped element mutation; other collections and exact erased element descriptors remain separate. This is not Windows/Linux signoff.

**Checked source List cells / 源码 List 单元权限。** C List mutation is governed by the actual weak backing-cell identity, not by the token that happens to reference it. An unattached host-created List is dynamic; when an exact checked source List of supported primitive or concrete class/interface reference elements is validly returned, retained, assigned to a typed field or admitted as a typed argument, every mutable alias to that cell obeys the same element and original source-generation contract. First admission validates bounded contents, exact repeated contract is reused, and conflicting contracts fail before alteration. All arguments, arity and output slot are checked and same-cell plans deduplicated before any promotion; a later invalid argument or contradictory same-cell declaration leaves a dynamic List unchanged. Once a guest body is entered, a validly admitted contract remains even if that body traps; no guest rollback is claimed.

A read-only List view or unclassified guest List result has no C write permission. Existing mutable owner aliases can still write valid elements through their exact contract; erased and WBC List results remain readable/iterable, but set/push refuse until an exact element descriptor exists. The original source generation's retained List/nominal handles keep their contract and reject fresh same-spelled class handles/new-generation calls. Host-created empty-key objects and dynamic Maps can retain unattached dynamic List aliases without inventing a Wang type. There is no per-guest-object layout addition: registry bindings hold weak cell references with amortized dead-entry sweep and immutable generation metadata, never a strong reference to cell contents. Array/Map/Set/Queue checked mutation contracts remain a separate scope.

宿主 List 按实际底层 cell 绑定元素类型和原源码代次，非单个数字句柄。首次类型化参数/结果/字段赋值/保留引用验证元素；所有原动态别名同时受到约束，单独的只读/擦除视图不得写入。所有参数和输出槽先检查，重复同 cell 的冲突类型会在任何提升之前拒绝；函数执行失败后保留已批准的类型约束，不假称 guest 状态回滚。未附着的宿主动态 List（包括通过宿主 Map 保留的别名）继续可变，WBC 擦除 List 只读。其他集合不在本次已验范围。

Actual macOS arm64 independent C8/8 with compiler `c2c478f36b688c67527d631694a0358ee41656d6d3d3e941f99ae9c191710292`, dylib `61df6d92ba610a2e8fb175bd080ed99d46c4c45a6fa59e7b70e14d35434eb531`, weak-cell lifecycle 1/1 (512 synthetic releases, no strong cell retention, bounded dead metadata), existing embed nested/client/initializer 11/11, signed compatible player 1/1. Proven red before correction: retained alias Bool set/push into List<int32> incorrectly succeeded, returned wrong Bool kind, wrong typed argument ran body, original promoted dynamic alias and wrong nominal List item wrote successfully. The corrected independent C fixture verifies exact refusals and valid aliases, no partial promotion, read-only/erased and old generation behavior.

**Checked source collection cells / 源码集合单元权限（Array/List/Set/Queue/Map）。** The subsequent generalized gate applies the same weak backing-cell contract to all five collection kinds. Exact one-level primitive or concrete nominal elements are admitted; Maps also bind an exact supported scalar key type. Host C keyed mutation carries UTF-8 strings only: a typed non-string Map rejects string-key mutation, never parses/coerces a key, and still admits checked guest operations and exact scalar-key iteration. Source typed result, argument, field replacement and retained field child share the same cell authority; valid first promotion constrains all previously dynamic aliases. Failed multi-argument or contradictory same-cell admission changes neither guest state nor alias authority. Set uniqueness and insertion order, Queue and Array ordinal behavior, and existing unattached host dynamic Maps/Lists remain unchanged. Read-only source views and all unclassified/nested or erased WBC guest collections are read-only at the C boundary; no inferred nested element contract or arbitrary erased mutation is claimed. A retained historical nominal element is checked against its original source generation, not a new same-spelled class. The registry holds weak cell identities only, not guest cell contents.

源码五种集合共享实际弱 cell 权限：首次批准精确一层元素类型并绑定原代次，所有动态别名同步约束。Map 还绑定精确标量键，C 字符串键接口不转换其他标量类型；非字符串键 Map 仍支持类型化 guest 操作及精确键迭代。Set 去重/顺序、Queue/Array 顺序不变。多参数错误或同 cell 类型冲突不发生部分提升。嵌套但未建立精确类型的集合和擦除后的 WBC 结果仅允许读取；旧代名义对象按旧代次检查，不猜测同名新类。C 嵌入库本身是 Wang 运行时边界；用户原生 C 工具链/外部链接由单独的 CWANG 选项管理。

Actual macOS arm64 **9/9 independent C hosts**: compiler `9f7bc5b792e2f4e437ae4293aa7bd66fd172349f0fe68d08e4189a79115f11c6`, dylib `b8ae0c8db62b0e9f4db43980fbd169949b4b222c770a950177b4ed8c1d844bd6`, new C source `325b59cb1ef07c79f0f48e7c780082063529c38df2de8cb774867eec53b09ea5`, current archive `8424056fbfdb63cd164ea767cb233c3e66bc21c7f7d4aeebd4c2440992c66648`, legacy archive `5657c895b973613dddb3b30b52bc7e6cffb7b6409f7cb8eede8784adc2f85f7d`. Weak lifecycle 1/1 (512 mixed cell releases), adjacent embed 11/11 and signed compatible Session 1/1. Actual prior red: Array/Set/Queue wrong Bool set/push and Map wrong value/string injection into an int-key map all returned success; invalid Map argument executed a body. Corrected exact tests refuse all, preserve effect counter, verify valid non-string key guest insertion/iteration, Set uniqueness/order, dynamic aliases, transactional conflicts, read-only views and retained old nominal values. WBC erased guest containers all refuse mutation. A subsequent independent source-call audit still found unsupported raw bytes signatures can enter a body; this is a separate preflight gap, not a domain readiness or cross-host signoff.

**Checked ordinary source call signatures / 源码直接调用签名。** Source C direct calls admit exact scalar/void, string/JSON, ordinary concrete class or exact implemented interface, and explicit checked collection categories. Unsupported internal carriers (including raw bytes/memview, SIMD, value records, enum without a nominal C channel, private callables, resources, unresolved generic signatures and explicit taking/exclusive mutable parameter signatures) refuse before executing the guest body. Both ordinary nominal and interface parameters/results use the exact current generation declaration and layout, not display-name equality; JSON requires its actual JSON carrier. A concrete result type that the C boundary cannot represent refuses before effects, and a mismatched result from a checked body cannot be published as that declared category. The historical explicit source `any` scalar/current nominal/JSON argument and dynamic result projection remain supported; an actually unrepresentable dynamic result can still fail after guest execution, not roll back its effects. Erased mutable collection arguments to `any` are deliberately refused: the prior legacy route had no element identity, and an actual source Any→wrong generic cast could corrupt the original typed backing cell. Use the exact typed collection signature instead. Read-only opaque/nested collection results and the separate no-output `eval` behavior are unchanged. No general erased collection mutation or callback ABI is promised.

源码直接 C 调用只接受能验证的标量/void、JSON、普通具体类/精确接口及显式集合；bytes、memview、SIMD、值记录、无名义通道的 enum 等不支持的签名在函数体执行前拒绝，不能靠忽略参数绕过。保留既有 Any 标量、当前名义对象、JSON 及动态结果投影；未知动态结果可能在执行后拒绝，不能回滚 guest。Any 擦除可变集合参数不再接纳：已实际复现 Any→错误元素类型转换污染同一数组。显式正确类型集合参数仍可用，读只读投影行为及 eval 丢弃返回值语义不变。C ABI 库的运行时能力和用户主动选择 CWANG=1 的任意外部 C 工具链、动态／自带第三方库属于不同边界。Wang 官方内置或官方验证打包的 TLS/H2/H3 等可选运行时模块最终属于 CWANG=0，不因实现语言或构建时链接方式而要求用户提供 C 环境。

Actual macOS arm64 **10/10 independent C hosts**, compiler SHA-256 `00463a9a0f02204f36873916923f59156105b8ca357412517121f124ed9d32a3`, dylib `09f66ab9507cda676dabea255ff1ee701ae853e7fd25e6f044c7ffbbbd633249`, source fixture `d9126e96cf0c96afebf47314b4d5599de1a3a88c6a6306a6bcdf26cc91f8f734`; same current/legacy archive hashes as above. Targeted adjacent source/callback/ABI/resource/archive/initializer/nested tests 31/31 and signed compatible player 1/1. Prior actual raw bytes argument wrong C integer returned success and unrepresentable bytes result returned Unsupported after body, effects=2; corrected independent C gate confirms bytes/POD/enum input and result refusals before effects, valid concrete/interface/JSON/Any scalar and nominal routes, and unchanged output/last result. The former Array→Any compatibility test explicitly refuses because the source language's generic cast did not prove element identity. The scoped C ABI is eligible for exact domain recheck, not signed; actual Windows x64/Linux x64 execution of the same frozen candidate and independent native FFI test are still required.

Source VM's subsequent exact primitive collection Any-erasure certificate preserves the backing cell and makes wrong generic restore fail before mutation. The C ABI continues to project certified erased results as read-only opaque cells; the existing exact typed collection admission remains the supported C argument route (no implicit certificate minted by the host or erased collection Any argument). Actual strict source/descriptor/adjacent embed and independent C10/10 recheck on CLI `f53016a392856729590194a02263f88c58ca3fbe30e0b8d2163335134beb3e18`, dylib `88ed865078dcf188b624babe2e9e4048172a69c38d7dd9196c6b1990a29b3170`. Native and WBC generic recovery remain explicit unsupported in this source-only phase; this is not a new host platform signoff. The subsequent WBC section28 creation-bound exact collection lane verifies its own five primitive carriers, forbids crossing registered native callbacks or unverified field/global/task transfers, and preserves the same C read-only opaque contract. Actual final CWANG0 independent C10/10 on CLI `e9cf30001decc687c5102a2d4497e90334f42bf60e954ee694d74c668305bc2c` / dylib `c24ab8f2c1d723bcaf8d9dd98c1b61de40e39f19aee3c0ffa6f47bf88b2f7e6b`; no host platform signoff.

**WBC typed Channel field resources / WBC 精确通道字段。** Ordinary concrete class `Channel<int64>` fields have required section29 layout and process lease authority. Guest assignment/read retains the exact typed process resource and originating image; invalid/foreign/stale/other-width raw handles cannot replace the field. The checked C boundary never returns this internal resource handle or accepts host assignment to it. Actual C ABI resource test shows `get`/`retain` refusal without changing the destination, valid scalar sibling read and guest send/receive; all existing independent C10 unchanged. This does not extend resource/direct C callback signatures. Exact compiler `5ec2fda24322fcf56de649e09d028f6e7f15494f4e92c37be44335e6d8d969b8`, dylib `9211b772156b9edcd62c8779a71e98efbd2096ce71465993cc977917b77104f7`. 普通具体类 `Channel<int64>` 字段仅在 guest 内经真实 Pin/镜像和布局验证读写；C 的 get/retain/写入不交付内部资源，可读取其他公开标量字段，guest 原收发仍正常。

**C 宿主直接创建唯一运行时。** 宿主加载与头文件配套的库，使用以下入口；如果动态查找时找不到符号，不自动降级。协议标识只用于构建/部署诊断，不是初始化协商参数；它与 `WANGWBC1` / `wanglib/1` 的 WyABI、WNGR1 记录版本彼此独立。

```c
WangConfig cfg = {0};
WangEngine *engine = NULL;
int32_t status = wang_embed_init(&cfg, &engine);
if (status == WANG_OK) {
    /* 使用 engine。 */
    wang_embed_shutdown(engine);
}
```

配置或输出指针为空返回 1；无效策略返回 2，且不调用配置中的回调、不创建实例，也不写入输出槽。须使用自然对齐的有效配置和独立可写输出槽，不用已有引擎的唯一引用接收新实例。详见[独立 C 宿主](../tests/embed-checked-abi.c)。

**`wang_embed_call` 入参。** 传入实际声明的参数个数；`args == NULL` 时 `argc` 必须为 0。已可解码的标量按以下通道传递，不做跨通道隐式转换。原先依赖错误参数个数、错误标签或超宽整数的宿主应修正调用端，无需更新 ABI 布局或版本。

| Wang 参数 | WangValue | 规则 |
|---|---|---|
| 有符号整数（含 `int`、`rune`） | `WANG_KIND_INT` / `i` | 值须落在声明宽度内；`int` 为 64 位，`rune` 为 32 位。 |
| 无符号整数（含 `uint`、`byte`） | `WANG_KIND_UINT` / `u` | 同样检查宽度；`uint` 为 64 位，`byte` 为 8 位。 |
| 浮点 | `WANG_KIND_FLOAT` / `f` | `float32` 先舍入到单精度，保留正负零和显式无穷／NaN；有限输入舍入成无穷时拒绝。`float64` 不窄化。 |
| `bool` | `WANG_KIND_BOOL` / `i` | 零为假，非零为真。 |
| `string` | `WANG_KIND_STR` / `s`、`s_len` | 长度按 UTF-8 字节计算；非零长度要求非空指针。 |

入参数量、标量标签或范围不匹配时返回 `WANG_ERR_INVALID`，不进入 Wang 函数体或目标原生回调，不写结果槽，也不替换最近的结果句柄。原有不支持的签名、不可解码的值和失效句柄仍沿用对应错误；`any` 及容器不增加类型转换。宿主仍须保证传入的所有指针和缓冲区有效。

**宿主回调入参。** `extern fn` 走宿主值接口而非具名库的原始 C 签名。传给 C 回调前须完成所有实参的转换；任一值只能映射为 `Unsupported` 时，嵌入宿主返回运行时错误，不调用该回调。原有 `ARRAY` / `OBJ` 借用分类不是 `Unsupported`，也不交付内部指针或子令牌。

**宿主回调返回值。** `WangHostFn` 的非零状态优先，VM 不解码该次返回值。返回 `WANG_OK` 时，按本次实际调用的 `extern fn` 声明使用上表的布尔、整数、浮点和字符串通道；无返回值时保持 `WANG_KIND_VOID`。例如，同一个注册名在两个模块分别声明返回 `uint8` 与 `int16`，必须分别返回 `WANG_KIND_UINT` 与 `WANG_KIND_INT` 且值不能越界。宿主可直接回显本次借入的字符串实参。其他返回的字符串存储也必须保持可读，直至 VM 按长度复制完毕，不能指向已离开的回调栈帧。

回调已执行后发现状态失败、标量标签不符或值越界时，`wang_embed_call` 返回 `WANG_ERR_RUNTIME`，通过既有诊断回调报告原因，不继续执行调用后的 Wang 语句，不写入调用方的结果槽，不替换最近的结果句柄。已执行过的 Wang 语句及宿主副作用不回滚。此规则不扩展容器或其他返回类型，也不改变外部 DLL 调用规则。

**嵌套容器与实例。** `wang_embed_value_get_index`、`wang_embed_value_get_key` 和 `wang_embed_value_next` 只读出边界值。看到 `ARRAY` 或 `OBJ` 时，不能把 `WangValue.u` 或 `wang_embed_result_handle` 当作这个子项的句柄。需要继续读取时，用下表中的 `retain` 接口显式持有。它们是可选增量导出，旧构建可能没有；请核对符号或部署配套版本。调用约定与其他 C 导出相同，不要求修改既有调用方。

| 函数 | 选择方式 |
|---|---|
| `wang_embed_value_retain_index(engine, parent, index, out)` | 从 array、list、set 或 queue 按从零开始的序号选择。 |
| `wang_embed_value_retain_key(engine, parent, key, key_len, out)` | 从 map 按字符串键或从类实例按字段名选择。与 `get_key` 一样，正长度按 UTF-8 字节计，可含零字节；非空指针加零长度表示以 NUL 结尾的字符串，`NULL, 0` 表示空键。 |

例如，Wang 返回装有角色的列表后，先取顶层结果句柄，再用 `retain_index` 取得某个角色的句柄，用 `retain_key` 取得其背包列表。每次成功都通过 `wang_value_handle_t* out` 交付一个新句柄，引用当时选中的同一个容器或实例，不复制整棵树。通过其他别名修改它可见；父槽改指别处、父句柄释放或同一子项的另一句柄释放，不会转移或撤销这份引用。每个句柄都要在原引擎上分别释放。操作不改变最近一次调用的结果句柄。

找不到目标或父类型不支持该查询时返回 `WANG_ERR_INVALID`；选中标量、JSON 等非容器或非实例子项时返回 `WANG_ERR_UNSUPPORTED_VALUE`。正长度的键要求非空指针，输出槽须有效、对齐，与键及引擎存储互不重叠。失败不写输出槽，不登记新句柄。这不是跨引擎传输或热更迁移机制。

已释放、来自另一引擎或所属引擎已销毁的值句柄，传给存活引擎时都会被拒绝（`WANG_ERR_STALE_HANDLE`，`value_kind` 例外，返回 Void）；那次拒绝不修改输出或已有值。不得将数字句柄持久化、跨进程/库实例使用，也不得将已销毁的 `WangEngine*` 指针传给任何 API。同一个引擎内已有的程序/热重载策略不因本规则变化。

Windows 独立 C/DLL 复现：`cargo build --locked --offline -p wang-embed`，随后在 MSVC 开发者 pwsh 运行 `pwsh -NoProfile -File ./tests/embed-handle-abi.ps1`。Linux 侧用系统 cc 编译并运行同一批可移植 C fixture：`./tests/embed-c-fixture-linux.sh`（`embed-handle-abi` / `embed-scalar-abi` / `embed-string-abi`）。

原生 C 引擎仍由同一个拥有者线程串行调用。回调期间，同线程再次进入已有原生帧的引擎会在解引用前拒绝：状态接口返回 `WANG_ERR_BLOCKING`，不写输出也不回调诊断；值类型/最近结果查询仍用 Void/0 表示不可用；关闭与替换诊断回调的 void 接口不做任何操作，须等外层调用返回再试。双引擎记录接口在读任一引擎前保留双方的所有者；同一引擎的只读预检仍可正常使用。这不是跨线程锁，也不验证已销毁或无效的裸指针。

热更成功不会撤销宿主已经保有的值句柄：仍可读、保留子项、局部写入标量或按原规则释放。保留子项继承原对象所属的已检查程序代；旧代句柄不能作为新代 Wang 函数的参数（包括 `any`），也不能用句柄写入另一代容器，返回 `WANG_ERR_INVALID`，没有改写对象或调用函数。这与 `WANG_ERR_STALE_HANDLE` 不同。第一次装载前创建的容器没有程序归属，须装载后创建新的参数用容器。通过 `WangValue` 按值传递标量仍可跨代；失败的候选不改变现役代，旧代对象的生存不再需要保留其已检查程序。需要迁移名义对象可用显式记录读写，而不是把旧句柄送进新代码。

### 6.2 ABI 函数表

| 函数 | 入参 | 返回 | 状态 |
|---|---|---|---|
| `wang_embed_abi_version()` | — | `uint32` 当前协议标识 | `[implemented]` |
| `wang_embed_init(cfg, out)` | `const WangConfig*`、`WangEngine**` | 状态码，成功时交付一个须关闭的独立实例 | `[implemented]` 唯一 C 初始化入口 |
| `wang_embed_shutdown(engine)` | `WangEngine*` | void；彻底释放，可再次 init | `[implemented]` |
| `wang_embed_eval(engine, src, src_len, out)` | 源码字节段；`WangValue* out`（可空） | `int32` 状态码；`out` 接 `main` 返回值 | `[implemented]` |
| `wang_embed_load_bytecode(engine, buf, len)` | `WANGWBC1`（`wanglib/1`）WBC 镜像字节段；旧 `WANGLIB` 魔数在安装前拒绝 | `int32` 状态码 | `[implemented]` |
| `wang_embed_call(engine, module, module_len, func, func_len, args, argc, out)` | 模块名（可空 = 入口模块）、函数名、参数数组；`args` 可空当 `argc == 0` | `int32` 状态码；`out` 接返回值 | `[implemented]` |
| `wang_embed_register_host_fn(engine, name, name_len, fn, user)` | `extern fn` 名、`WangHostFn` 回调、`user` 指针 | `int32` 状态码 | `[implemented]` |
| `wang_embed_hot_reload(engine, buf, len)` | 新 `WANGWBC1` 镜像（整代替换；同镜像同代重复提交为 no-op） | `int32` 状态码；失败保留旧程序、热状态与旧代 | `[implemented]` |
| `wang_embed_set_error_cb(engine, cb, user)` | 诊断回调、`user` 指针 | void | `[implemented]` |

模块选择优先匹配归档相对路径（可使用 `/` 或 `\`，支持开头的 `./`，`.wang` 可省略）。空值使用入口模块；没有精确匹配时，未限定的短名仅在全归档唯一时有效。如果多个模块同名，使用完整相对路径。歧义返回 `WANG_ERR_NO_FUNCTION`，错误回调列出候选路径，不执行任何函数、不写入结果。

### 6.3 错误码

| 码 | 名称 | 含义 |
|---|---|---|
| 0 | `WANG_OK` | 成功 |
| 1 | `WANG_ERR_NULL` | 必需指针为空 |
| 2 | `WANG_ERR_INVALID` | 配置或参数布局非法（如非 UTF-8 字符串） |
| 3 | `WANG_ERR_COMPILE` | 解析 / 类型检查失败 |
| 4 | `WANG_ERR_RUNTIME` | 执行期错误；含 WBC 装载/初始化失败与热更拒绝回滚 |
| 5 | `WANG_ERR_NO_FUNCTION` | 模块不存在、模块短名有歧义或函数不存在 |
| 6 | `WANG_ERR_UNSUPPORTED_VALUE` | 跨边界值或签名不支持（例如函数引用、内联 Option/Result 签名） |
| 7 | `WANG_ERR_BLOCKING` | 单线程模式下拒绝阻塞宿主线程的调用（预留） |
| 8 | `WANG_ERR_UNKNOWN` | 其他内部失败（包括值句柄的编号耗尽） |
| 9 | `WANG_ERR_STALE_HANDLE` | 给存活引擎传了已释放的值句柄、另一个引擎的值句柄或旧引擎遗留的值句柄 |

`wang_embed_eval` 与 `wang_embed_load_bytecode` 冷装载时，源码检查失败、归档不是 `WANGWBC1` 魔数（含旧 `WANGLIB` 魔数）的拒绝返回 `Compile` 3。已经通过魔数检查但 WBC 解码/ABI/target/摘要/镜像/初始化失败（如 `DigestMismatch`、装载预检失败）或执行期失败，入口与诊断回调报告 `Runtime` 4；已经开始求值的源码全局初始化式若失败同样报告 4。失败时不改写 `eval` 的输出槽，旧程序、全局状态和已持有的值句柄仍可用。宿主回调已发生的外部效果不会撤销。应用在 Wang 内处理 `Result.Error` 并正常返回可跨界标量，不产生运行期诊断。这不改变热更、资源签名拒绝或 `main` 执行失败的处理。WBC capability admission 拒绝（`allow_ffi` / `allow_native_pointer` 关闭，非空 `allowed_modules` 未包含 `required_capabilities` 某项，或归档 section 10 profile 策略不允许某项）在安装前返回 `Compile` 3，并保留旧镜像与旧状态。

### 6.4 `WangConfig` 字段

| 字段 | 类型 | 含义 | 状态 |
|---|---|---|---|
| `sandbox_root` / `sandbox_root_len` | 字符串段 | 沙箱根目录；空 = 未配置 | `[implemented]`：非空时 FS 内建相对该根解析；逐级 canonicalize 后拒绝根内 symlink/junction 指向根外的逃逸（`SandboxViolation`），Linux/macOS/Windows 行为一致 |
| `allowed_modules` / `allowed_count` | 字符串数组 | 非空名单启用受限内置包导入；零计数保持普通装载 | 名单最多 1024 条，逐项按精确、区分大小写的内置包注册名校验；无效名单在建立引擎前返回 `WANG_ERR_INVALID`，不修改 `out`；源码编译/装载阶段与 WBC 归档安装前均按该名单准入：WBC 通过 `admit_wbc_capabilities` 要求 `Lib2Image.required_capabilities` 的每项都在非空名单内，并同时按归档 section 10 构建 profile 策略快照校验，拒绝返回 `Compile` 3 并保留旧镜像。剩余边界：携带所选 profile 名（section 11，用于 profile 名诊断）与静态路径清单（section 12，安装前按 `allowed_paths` 预检）；`wang-host` 路径式 C ABI 的 `wang_host_run_with_modules` / `wang_host_run_watch_with_modules` 与 C 会话 ABI `wang_host_session_create_with_modules` 已提供模块 allow-list 预安装准入（拒绝返回 3，无效名单返回 1），未传名单的 `wang_host_run[_watch]` 与默认 `wang_host_session_create` 保持不限制 |
| `allowed_paths` / `allowed_path_count` | 字符串数组 | 非空名单约束 `Fs.*` 内建可访问的相对虚拟路径；空名单 = 不附加路径限制 | `[implemented]`：路径须相对根、拒绝绝对路径与 `..` 逃逸，且命中名单（目录前缀可放行其子路径）；未命中返回 `Runtime` 诊断，不打开目标文件。WBC 容器在 section 12 记录可静态判定的 `Fs` 路径清单，Embed 在安装前按 `allowed_paths` 预检并拒绝越界候选；动态路径仍按每次 `Fs.*` 调用经解析器校验（含初始化式阶段） |
| `allow_ffi` | `int32` | 精确值 `1` 才开放 `extern fn` 注册与派发；其余值（含 0）在注册和派发两处拒绝 | `[implemented]`：除注册/派发外，源码 load 准入阶段拒绝声明 `Ffi` 能力的候选；WBC `install_archive` 在安装前检查 `required_capabilities` 是否含 `Ffi`，拒绝返回 `Compile` 3 并保留旧镜像；注册/派发处仍拒绝。WBC `extern fn` 声明在 `install_archive` 安装时绑定到 `EmbedHost` 回调，`register_host_fn` 刷新绑定；未绑定的 extern 调用返回运行时错误 |
| `allow_native_pointer` | `int32` | 精确值 `1` 开放 `Ptr.*` / `Lib.*` 原生指针与动态库能力；其余值关闭 | `[implemented]`：源码 load 准入阶段按 `NativePointer` 令牌拒绝，派发处（`Ptr.*` / `Lib.*`）再按 `E_MODULE_DENIED` 拒绝；WBC `install_archive` 在安装前检查 `required_capabilities` 是否含 `NativePointer`，拒绝返回 `Compile` 3 并保留旧镜像 |
| `single_thread` | `int32` | 非 0 = WebGL / 单线程模式 | `[partial]`：host 阻塞调用（`Time.SleepMs`）降级为非阻塞并记录违规；OS 线程协程池 gating 仍在 core 侧 |
| `error_cb` / `error_user` | 回调 + 上下文 | 诊断通道 | `[implemented]` |

能力开关只在精确值 `1` 时开启；`0` 与任何其它取值都视为关闭。Rust 侧 `WangConfig` 默认开放 FFI 与原生指针，便于进程内便捷构造；跨 C 宿主构造时必须显式置位。

源码路径（`eval` / 源码 load）检查实际包边和传递依赖：受限输入中的内置包必须对应本运行时当前嵌入的原始源码，不凭目录名、临时编号或别名认定来源；外部包、歧义导入与不能核验的包内相对依赖在这一模式下拒绝。受限源码必须提供实际入口源码和主程序引用的相对文件；入口或文件找不到时，不回退到隐式内置包。未经授权的候选以编译错误拒绝，未执行其初始化或回调，不改调用者的输出槽或旧实例状态。此名单不控制内置宿主命名空间、注册的 C 回调、原生 DLL 或文件路径；不是沙箱。

宿主提供的模块名单只在构造时生效；`WANGWBC1` 归档通过 section 9 `required_capabilities` 携带所需 capability 集合（模块根与 `Ffi` / `NativePointer`，由构建期 `required ∪ referenced` 排序去重生成），并通过可选 section 10 `policy` 携带 `Lib2Image.policy: Option<ModulePolicy>` JSON 快照（`build.allowed_modules` 为 `Some` 时写出排序 allow 与排序裁剪 deny，显式空 profile 通过 `profiles.default` 保留，非法 JSON 以 `Lib2Error::InvalidPolicy` 拒绝）。`load_archive` / `hot_reload` 在解码 `Lib2Image` 后先执行 `admit_wbc_capabilities`：按 `allow_ffi` / `allow_native_pointer`、非空 `allowed_modules` 与归档内 profile 策略（`effective_allow(None)`）校验，拒绝返回 `Compile` 3 且保留旧程序、状态、名单与旧镜像（见 [wbc-full-runtime-target](wbc-full-runtime-target.md)）。现状与剩余缺口：容器携带所选 profile 名（section 11，归档策略拒绝时给出 `module <X> not allowed by profile <Y>` 诊断）与静态路径清单（section 12，Embed 安装前按 `allowed_paths` 预检）；`wang-host` 路径式 C ABI 的 `with_modules` 入口与 C 会话 ABI `wang_host_session_create_with_modules` 已按 `required_capabilities` 执行模块 allow-list 预安装准入，未传名单的默认入口保持不限制。WBC 归档中的 `extern fn` 声明在 `install_archive` 安装时绑定到 `EmbedHost` 回调，`register_host_fn` 刷新绑定，未绑定的调用返回运行时错误。热更失败时保留旧程序、状态与名单；源码求值不重置名单，需要全新名单请新建引擎。

**能力开关。** `allow_ffi` 在注册（`register_host_fn`）、派发（`call_extern_checked`）两处强制拒绝，并在源码 load 准入阶段拒绝声明 `Ffi` 能力的候选；WBC 归档则在安装前按 `required_capabilities` 是否含 `Ffi` 拒绝。`allow_native_pointer` 在源码 load 准入阶段按 `NativePointer` 令牌拒绝，WBC 归档安装前按 `required_capabilities` 是否含 `NativePointer` 拒绝，派发处（`Ptr.*` / `Lib.*`）以 `E_MODULE_DENIED` 拒绝；`allowed_paths` 在每个 `Fs.*` 内建打开/写入/列目录前解析并校验路径，逐级 canonicalize 拒绝根内 symlink/junction 逃逸。剩余边界：WBC 容器记录所需 capability 集合、section 10 profile 策略快照、section 11 所选 profile 名与 section 12 静态路径清单，Embed 安装前按 `allowed_paths` 预检静态路径；动态路径仍在每次 `Fs.*` 调用时校验；宿主 manifest 的 profile 策略可通过 `wang-host::HostPolicy` / `wang_host_run_with_policy` / `wang_host_session_create_with_policy` 作为 `host_policy` 传入并在安装前复核；`wang-host` 路径式 C ABI 的 `with_modules` 入口与 C 会话 ABI `wang_host_session_create_with_modules` 已提供模块 allow-list 准入，未传名单的默认入口保持不限制；宿主 `allowed_modules` 在 WBC 路径按 required capability 名单匹配，与归档内 profile 策略分别独立强制，不替代源码路径的完整 profile 策略。

### 6.5 单线程 / WebGL 语义

- `single_thread = 1` 时：`sleep_ms` 不再阻塞宿主线程，降级为空操作并在引擎侧记录一条违规；`read_line` 返回空；不读取进程环境变量。
- 含 channel 的小程序在宿主模拟测试中跑通，事件顺序确定（测试 `single_thread_runs_channel_program_and_degrades_sleep`）。
- **未落地** `[planned]`：wasm32 协作调度队列（`go` / `Task.Launch` 在浏览器单线程下的 FIFO 排空）；真 Unity WebGL 构建产物与 JS 宿主桥接 `[blocked]`，需要 wasm 目标链路补齐后实测。
- 低分配：1000 次重复 `call` 后存活堆槽位与工作集不线性增长（测试 `repeated_calls_do_not_leak_heap`，实测数据见发布报告）。

### 6.6 Unity 接入步骤

1. 按目标平台 `cargo build -p wang-embed --release`，原生库放入 `Assets/Plugins/<平台>/`。
2. 引入 `examples/embed/WangEmbed.cs`；启动时 `Create(singleThread: false)`，每脚本上下文一个实例，不跨线程共享。
3. 业务代码用 `wang build-lib` 打成 `WANGWBC1` `.wanglib`，经 `LoadBytecode`（冷装载）/ `HotReload`（整代替换）加载；失败自动保留旧版。归档必须完整降低 WBC（`build_lib2_format.rs` 的完整 lowering 约束），旧 `WANGLIB` 源码归档被拒绝。
4. 引擎能力（实体查询、音效、UI）经 `RegisterHostFn` 绑定到 Wang `extern fn`。
5. 场景退出 `Dispose()`；需要重置全局状态时销毁实例再新建（domain reload）。

**C# 宿主与回调。** `examples/embed/WangEmbed.cs` 的 `Create` 直接调用最终 `wang_embed_init`；`AbiVersion` 仅用于诊断。`RegisterHostFn` 按原名精确匹配，区分大小写，不做 Unicode 归一化。空名、含 NUL、含未配对代理项或空函数委托在有效实例上返回 `Invalid`。其他注册失败也不撤销原绑定。显式调用 `SetErrorCallback(null)` 可清除诊断回调。

注册成功后，包装器仅保留该名称的当前委托；诊断回调单独保留一个。场景替换后，已被替换的目标若无其他强引用即可回收。使用同一个拥有者线程串行调用，回调不得重入同一引擎；等调用和回调返回后再替换或 `Dispose`。`Handle` 仅供借用，不能经裸指针抢改回调或销毁引擎，借用期间须保持包装器存活。关闭原生实例后才清除剩余委托。这不是线程安全承诺，也不是 Unity、IL2CPP 或跨平台签收。

.NET 包装器持有原生同步帧期间，从同一实例的回调再次调用 `Eval`、`Call`、`LoadBytecode`、`HotReload` 或记录导入/导出会在进入原生前返回 `Blocking`。此时 `TryDispose()` 返回 `false`；`Dispose()` 拒绝并抛出 `InvalidOperationException`，不销毁引擎或撤销已持有的值句柄。回调返回后可正常重试。同一帧内的值句柄操作、回调注册及借用 `Handle` 也会在进入原生前抛出 `InvalidOperationException`；仍可读取回调已经传入的值并写回结果。不要将异常传播出回调，也不要通过之前取得的裸指针绕过这一规则。这不改变原生 C ABI、归档检查或线程归属。

### 6.7 嵌入能力 × 状态（wang-embed 层）

| 能力 | 状态 | 依据 | 备注 |
|---|---|---|---|
| 句柄化多实例、实例间隔离 | `[implemented]` | `engine.rs`；测试 `two_instances_are_isolated` | 句柄非线程安全 |
| domain reload（shutdown + init 重置） | `[implemented]` | 测试 `domain_reload_drops_old_state` | 旧全局 / 函数不可见 |
| 结构化错误回调、确定性诊断 | `[implemented]` | `abi.rs` `WangError`；测试 `error_callback_receives_compile_and_runtime_diagnostics` | 同输入同诊断 |
| 宿主函数注册与回调 | `[implemented]` | `host.rs` `call_extern`；测试 `host_function_registered_and_called` | 逐个名字绑定 |
| WBC 归档加载与整代替换回滚 | `[implemented]` | `WangEngine::load_archive` / `hot_reload`（C：`wang_embed_load_bytecode` / `wang_embed_hot_reload`）→ `Vm::load_hybrid_module` / `reload_hybrid_module`（`HybridRegistry` 方法槽代际改绑）；测试 `embed_test::wbc_archive_loads_calls_exports_and_hot_reloads`、`hot_reload_swaps_and_rolls_back_on_failure`、`d07_client_archive` | 仅接受 `WANGWBC1`；旧 `WANGLIB` 魔数在安装前以 `Compile` 拒绝；兼容 `hot var` 同名同类型保留；失败保留旧代与旧状态 |
| WBC 归档 capability 元数据与安装前准入 | `[implemented]` | `Lib2Image.required_capabilities`（section 9）、`Lib2Image.policy`（section 10 构建 profile 策略快照）、`Lib2Image.selected_profile`（section 11）与 `Lib2Image.static_paths`（section 12）；`WangEngine::install_archive` 的 `admit_wbc_capabilities` 与 `admit_static_paths`；测试 `embed_test::wbc_capability_metadata_enforces_host_allow_list_before_install`、`wbc_archive_profile_policy_snapshot_is_enforced_by_embed`、`wbc_memory_lifecycle::vm_hybrid_load_enforces_wbc_capability_policy`、`wbc_archive_profile_policy_snapshot_is_enforced_before_load` | 拒绝返回 `Compile` 3 并保留旧镜像；含 section 11 所选 profile 名与 profile 名诊断、section 12 静态路径清单与 `allowed_paths` 预检 |
| WBC extern 回调绑定 / 宿主策略入参 | `[implemented]` / `[partial]` | WBC `extern fn` 声明以 `MethodFlags::NATIVE` 进入镜像，`install_archive` 绑定 `EmbedHost` 回调、`register_host_fn` 刷新绑定，未绑定调用返回运行时错误（测试 `embed_test::wbc_extern_callback_binds_and_dispatches`、`wbc_memory_lifecycle::wbc_extern_call_lowers_to_call_native_and_dispatches_registered_native`）；`wang-host` 路径式 C ABI 的 `with_modules` 入口与 C 会话 ABI `wang_host_session_create_with_modules` 已按 `required_capabilities` 执行模块 allow-list 预安装准入（拒绝 3，无效名单 1），未传名单的默认入口保持不限制（测试 `wang-host/tests/wbc_modules.rs`，4 项） | 仍缺静态路径清单与宿主 profile 策略预安装（profile 名诊断已落地）；不得把源码路径的完整 profile 策略结果外推到 WBC 归档 |
| 单线程阻塞降级 | `[partial]` | `EmbedHost::sleep_ms` 降级 + `blocked` 记录 | 协程线程池 gating 待 core |
| 容器 / 实例值跨边界 | `[implemented]` | `values_abi.rs` + `wang_embed_value_*` 导出；测试 list/map/obj 往返、句柄回传 Wang、1e4 释放不泄漏 | 句柄引擎本地；宿主必须释放；陈旧句柄返 `WANG_ERR_STALE_HANDLE` |
| FS 沙箱路径 capability | `[implemented]` | `EmbedHost::resolve_path`、`fs_symlink_escape.rs`、`policy_paths_pointer.rs` | 根内符号链接/junction 逃逸在打开前拒绝 |
| WebGL wasm 宿主桥接 | `[blocked]` | 依赖 wasm 目标链路 | 需浏览器内逐值一致验证 |

## Reproducible VM random stream

Rust hosts can use `Vm::with_random_seed(host, seed)` with a recorded `NonZeroU64`. For a standalone WBC registry, use `HybridRegistry::with_random_seed(seed)`. The VM uses one xorshift64 stream (shifts 13, 7, 17) across source calls and WBC exports. Each VM or standalone registry owns its stream, so drawing in one room cannot advance another room's sequence.

`Random.Int(min, max)` returns `min` without drawing when `max <= min`. Otherwise it consumes one draw. `Random.Float` and `Math.Random` both use the high 53 bits of the next draw. `Uuid.New` and `Uuid.V7` each consume two draws. Version 7 also reads wall time. Repeating a seed can repeat IDs. Keep game replays separate from production ID generation.

A rejected source or WBC reload leaves the original stream intact. Successful loads commit initialization draws once. Ordinary calls consume draws even if they trap. Workers have independent streams and a suspended WBC worker keeps its own position on resume. The VM seed does not control timers, worker seeds, native AOT process seeding, external I/O or scheduling.

As of 1.0.5, WBC results differ from the prior process-wide counters. Record a nonzero seed and replay the same call order to reproduce a session. Wang call signatures and the WBC container stay unchanged.

### Bounded scalar frame replay

Rust hosts can pass a stream of explicit inputs to
`wang_core::interp::deterministic_replay::replay_scalar_frames`. Select a
checked, ordinary `@Deterministic` function with signature
`fn step(state: int32, time: int32, random: int32) -> int32`. Each frame
supplies the two input values and the expected next state; only the previous
matching scalar state is carried to the next frame. The caller declares a
prefix of at most 10,000 frames. The first differing result includes a
zero-based frame index, expected value and actual value. Traps carry the
source diagnostic and index. Neither a rejected function nor an oversized
prefix consumes input; divergence, trap and successful completion never pull
extra rows.

This executes verified, acyclic scalar registers directly, not an ordinary
Wang entry point. Calls, loops, project initializers, clocks, random draws
and host operations are not allowed in the replay boundary. This does not
provide general game-state replay, scheduler or I/O replay, rollback, or
native AOT support.
