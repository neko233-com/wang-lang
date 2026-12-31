# Wang Changelog

本文件记录 Wang 语言的用户可见变更、行为改革、兼容性影响与发布审核。格式参考 Keep a Changelog，版本遵循 SemVer；仅发布补丁版本时更新本文件。更完整的内部变更、改革、审核与证据索引见 [docs/change-records.md](docs/change-records.md)。

机器读取请使用 `wang changelog --json`（`wang-changelog/1`）。破坏性变化会明确标注迁移方式；未完成的计划项不会写成已发布能力。

## [Unreleased]

- Wang 的 GitHub 仓库已更名为 [neko233-com/wang-lang](https://github.com/neko233-com/wang-lang)。命令名仍为 `wang`，本地目录无须改名。

- Windows x64 stock0 CPU windows now link with the ordinary Wang runtime.
  Programs can combine the window with collections, file I/O and CLI arguments.
  The owner pumps Win32 events and preserves partial poll cursors, cancel,
  capture and resize state. See the [native fixtures](tests/fixtures/GuiCpuWindow/README.md).
- AOT reports the compiling language version independently of the frozen
  runtime build. Linux ARM64 secure startup checks the two actual compiler
  feature initializers against the runtime's executable mapping.
- Installed v3 Git projects accept additional ordinary in-package source
  entries through the same checked graph. Test files still use `wang test`.

## [1.1.0] - 2026-12-30

### Added

- Compiler-owned typed CPU window provider for `CWANG=0` Windows x64 stock0 (`Sys.GuiCpuWindowOpen` / `GuiWindowInfo` / `GuiWindowPoll` / `GuiWindowClose` / `GuiCpuWindowBegin` / `WriteTile` / `Commit` / `Cancel` / `ReadbackTile`). The embedded Win32/GDI template uses no D3D, GPU, browser, or external runtime dependency.
- CPU window manifest/frame-transaction contract (`WGCP/1`, `WGW1/1`, `WGIE/1`) validated by build-time asset closure and source hashes.

### Fixed

- Windows stock0 PE repack keeps virtual slot sizes and chooses page-safe relocation offsets, preventing loader rejection and cross-page base relocation failures.
- `wang_panic_str` is exported by the CPU window stock template so dynamic-index and loop programs link cleanly.

## [1.0.11] - 2026-12-30

### Release

- This source version is the 1.0.11 candidate. Primary Mac arm64 is verified first, followed by the remaining four official desktop targets; all five must qualify before a complete release or any release asset is published. The previous global stable release remains unchanged during qualification.
- Canonical PascalCase builtin and local module imports, explicit `package:Name` authority, reviewed source migration tooling, and fail-closed retired source/authority identities; historical signed artifact bytes are not rewritten.
- Scoped checked class/container ownership, explicit moves, WBC lexical scalar spills, package graph syntax/archive/scalar reuse, and selected native root/collection lifetime fixes. Existing remaining architecture limits are tracked in PLAN.
- Primary Mac stock0 profiles include mixed font/secure/GUI, raw TLS, checked pair select and bounded single-owner timer service. Nonprimary binaries require their own current source/ABI/signature verification.
- Strict structured test results, exact selection, affected checked graph planning, bounded JSONL and output capture, typed Mock, observed asynchronous task failure, and bounded WBC cooperative console output. Checked DateTime constructors and arithmetic reject invalid values and signed overflow instead of silently normalizing/wrapping.
- 本源码版本为 1.0.11 候选；先完成 Mac 主平台验收，再完成其余四个正式桌面目标；五平台全部验收后统一发布，不提前更改旧的全局稳定版本。规范模块、所有权、计时器、测试和日期时间行为按当前实际证据收口；其他平台待独立回归。

## [1.0.10] - 2026-12-29

### Release

- Declare immutable bindings with `const` and mutable bindings with `var`. Use PascalCase in every annotation segment, for example `@Test`, `@Version` and `@Editor.Button`. Existing source using `let`, `val` or lowercase annotations requires migration.
- Preview a file with `wang refactor migrate-syntax File.wang`. Review the result before replacing the file. Check string-based reflection keys separately. The preview does not write files.
- 不可变绑定统一使用 `const`，可变绑定使用 `var`。注解各段采用 PascalCase。升级工具链后，请先迁移依赖和生成器，再检查工程及测试。
- Native `Runtime.Version()` and `Runtime.Info()` now use the compiler package version on Windows and POSIX. This corrects a stale native version string.
- The CLI updater now sends API credentials only to the official GitHub metadata endpoint. The installers and CLI fetch checksums directly from the release source and reject conflicting digests. Existing offline installations remain switchable.
- Fixed an assignment error in generated browser pages. The playground tests now run the generated JavaScript through loading, editing, execution and reset.
- Filesystem grants now belong to one WBC host registry. Revoking access in another independent registry no longer changes a running program. Workers and resumptions inherit grants from their parent registry.

### Added

- `fs.index_virtual_assets` provides bounded lexical stable GUID-to-path lookup, normalized 32/36 hex identifiers, duplicate diagnostics and detached binary-search ordinals without disk access or implicit GUID generation.

- `wav.new_peak_accumulator` adds bounded complete-frame streaming PCM16 extrema with one block alignment, int64 logical frame positions, recoverable batch/total limits and idempotent final partial completion.

- `wav.peak_blocks_pcm16` summarizes bounded caller-owned interleaved PCM16 windows as signed per-channel extrema, preserving real final block length and rejecting invalid or over-budget requests without partial data.

- `fs.index_virtual_files_ascii_case_consistent` optionally detects ASCII-case component collisions in bounded virtual asset manifests, including directory spellings, without changing returned keys or existing exact-case behavior.

- `cron.CronSchedule.try_next_after` and `try_next_matches` expose recoverable strict successor/batch searches with one bounded horizon, no partial results and int64 range exhaustion diagnostics.
- `datetime.try_parse_rfc3339` validates a strict explicit known-offset millisecond wire subset without silent precision truncation or panic.

- `csvstream.try_encode_rows_limited` provides recoverable whole-page scalar budget admission, rejects invalid rows and limits without partial text, and preserves previous CSV formatting.

- `bigint.try_multiply_limited` and `bigint.try_div_rem_limited` provide recoverable bounded exact arithmetic, rejecting malformed operands, zero division and configured work/input limits without partial results.

- `uri.origin` and `uri.same_origin` provide bounded canonical textual HTTP/S origin comparison, including numeric/default ports, validated IPv6 spellings, and explicit ambiguous numeric host refusal. They do not perform DNS or authorize a network destination.

- Stable bounded heap registration snapshots and data-only timer schedule snapshot/restore preserve equal-deadline order, logical clock and periodic phase. Restore validates a private candidate before changing any receiver state.

- `jsonwire.scan_log_lines_window` indexes bounded complete LF/CRLF JSON object log pages with exact byte spans, aggregate token and per-record limits, strict duplicate keys, and atomic torn/malformed-page rejection.

- `io.watch_snapshot_result` and `io.watch_poll_result` support recoverable, caller-driven file lifecycle polling without content reads or background work. Missing observations, create/delete/kind/metadata changes, sandbox-root drift and permission errors are distinct. Legacy watch polling now compares file kind as documented.

- `yamlconfig.try_parse_number_text` returns recoverable configuration syntax errors without exposing a partial JSON tree. Caller-selected document, line, container-depth and item limits admit work before parsing; exact number text and previous APIs remain unchanged.

- `decimal.try_divide_limited` provides recoverable exact decimal division with explicit admission bounds before coefficient expansion or bigint division. Legacy `divide` uses the same rounding algorithm and retains its error behavior.

- `jsonwire.scan_unique_keys_window` adds an opt-in bounded decoded duplicate-key policy without changing the original lossless ordered scanner. Object key sets are independent; escaped aliases compare exactly and invalid documents never produce a partial scan.

- `jsonwire.read_u64_window` reads exact unsigned 64-bit decimal JSON lexemes, including IDs above JavaScript number precision and the signed int64 range, with strict grammar and recoverable overflow errors.

- `Sys.FsWriteTextNewAtomic` and `fs.write_text_new_atomic_result` publish complete new text files without replacing an existing destination; conflicting writers receive ordinary recoverable errors. Verified in macOS source VM, WBC archive and native.

- `wang refactor context` returns a bounded checked symbol declaration and direct call excerpts with source byte ranges, SHA-256, snapshot-specific identity, and omitted counts. It is read-only and compatible with pinned rename previews.
- Agent 精确上下文查询：一次返回带快照、文件校验、字节区间及限额的声明与调用点，不执行或修改源码。

### Breaking

- `const` replaces `let` and `val` for immutable bindings (runtime initializers remain valid); `var` remains mutable. Module fields can be declared `public static const` / `public static var`. Annotations require PascalCase in each segment (`@Test`, `@Editor.Button`). Use `wang refactor migrate-syntax File.wang` for a read-only source migration preview; check reflection metadata strings separately.
- 不可变绑定使用 `const`，移除旧 `let` / `val` 声明；全局字段可显式 `public static const` / `public static var`；注解每段采用 PascalCase。迁移预览不写文件。引擎、外部库、编辑器语法高亮需按新编译器版本同步迁移。

## [1.0.9] - 2026-12-28

### Packaging

- macOS 发行目标只保留 Apple Silicon arm64。Intel Mac 不再提供安装、自动更新或编译目标。Windows 和 Linux 继续提供 x64 与 arm64。
- 移除编译器二进制文件的 32 MiB 发布上限，保留大小记录、校验和、静态链接检查及安装回退验证。
- 本次包含未公开发布的 1.0.8 候选版本改动。

### Added

- Wasm ABI v2 新增 `wang_load_bundle`、`wang_run_loaded` 和 `wang_unload`。逐帧宿主可一次加载后重复运行并保留全局状态。原有 `wang_run_bundle` 每次仍从初始状态运行。

### Changed

- Breaking SoA migration: retire the persistent mutable alias returned by `soa.wrap_int32`. Use directly owned `soa.int32_table` or checked scoped `int32_*` operations on an unaliased caller-owned buffer, no extra whole-buffer copy. All 34 embedded packages now pass explicit strict import ownership on the Mac receipt.

- `@ReturnsSelf` 校验同步 class 方法的接收者身份。严格检查沿调用链跟踪借用，结果转交给新变量后再访问旧变量会报 `E_MOVE_USE`。不合法的声明会报 `E_RETURNS_SELF`。
- `stopwatch` 保留原地链式调用。`baseenc` 流式解码在校验成功后写入独立结果，拒绝时保留上一次成功提交的状态。

### Release
- [服务端网络](docs/service.md) 增加异步 HTTP/1.1 和 HTTP/2、HTTP/3、QUIC 双向流、TLS 证书校验、Brotli/gzip 协商；源码 VM 的 server TCP 使用事件循环。
- [文件和网络 I/O](docs/service-io.md) 新增非阻塞 TCP、异步文件票据、Linux sendfile 和跨平台缓冲回退。可信服务支持 [tar、tar.gz、ZIP、gzip 和 Brotli](docs/service-archive.md)。
- 原生打包可选 `--no-ai`、`--robots-txt` 和 `--agent-policy` 输出公开爬虫声明。声明不能阻止本地分析。
- **升级顺序**。先更新运行时、宿主和 Embed SDK，再用新版编译 WBC。新生成的独立任务和字符串排序使用新增的指令标志与内建编号，旧校验器会拒绝。回退时同时恢复旧归档。见 [WBC 兼容范围](docs/wbc-handle-lifetime.md)。
- OpenSpec 作为可选设计和审计工具，Windows 本地验收不再依赖它。保留编译、VM、原生执行、互操作和回滚验证。
- 新增 `wang actions check --json` 离线检查 GitHub Actions 工作流，`wang actions kiri` 显式调用受信仓库的 Linux 验证脚本。详见[本地验证](docs/local-ci.md)。

### Fixed
- 原生播放器在启动和热替换前检查目标，拒绝错误平台且保留旧版本。WBC 支持 WNGR1 记录导入导出，未提交的热更新不会执行宿主回调。
- Windows hosted MSVC 后台编译隐藏命令行窗口。Windows 验收默认只开一个 Cargo 任务。
- 修复 WBC 普通任务误挂接父任务、定时等待遗漏祖先取消的问题。补齐浮点运算、复合赋值、UTF-8 字符串比较和定长记录数组访问。
- Win64 在可证明的异步任务转发中检查跨等待存活的原始视图，避免重复求值。原生算术错误、Panic 与参数解码错误指向实际源码位置。
- Git 缓存更新在读取回滚快照前校验远端来源。离线列出、切换和回滚已安装的 Wang 版本不再要求 curl 或 tar。
- 修复 Windows 原生 `os.exec` 将 `/C` 解释成路径的问题，保留空参数、引号、Unicode 与独立输出流。
- Windows hosted 构建接受使用正斜杠的相对输出目录。
- `wang changelog` 忽略开头尚未发布的变更段，继续检查已发布版本的日期与分节。
- WBC 跟踪寄存器、队列与宿主持有的资源。原生后端在可证明安全的局部作用域退出时回收通道与任务存储，保留尚在使用的别名。WANGWBC1 魔数和嵌入 ABI 保持不变。

- 源码 VM 及时回收无环 Channel 和已终止 Task 的无主注册记录，跨线程捕获与排队别名保持有效。工作池按当前阻塞与排队需要补偿线程，避免反复等待累积线程。参见 [生命周期](docs/stdlib.md#源码-vm-的通道与任务句柄生命周期)。

- 增加源码解释器可信服务模式 wang run --service，支持二进制 HTTP 流、文件监听、SQLite 参数查询和有界进程调用。接口与权限见 [service](docs/service.md)。未启用时默认拒绝。

## [1.0.7] - 2026-12-27

### Release
- [Wang 1.0.7](https://github.com/neko233-com/wang-lang/releases/tag/v1.0.7) 提供 Windows、macOS 和 Linux 的 x64、ARM64 安装包或归档，以及 Windows x64 和浏览器 Embed SDK。
- 编辑器入口检查覆盖主文件与直接导入的模块。涉及两处冲突的诊断会标明相应声明，便于从编辑器定位源码。

### Fixed
- 修复 `examples/Channels.wang` 在生产者并发关闭通道时漏读队尾的问题。先观察关闭，再确认队列为空。
- 修复本机 `wang test` 的主测试线程跳过 `Time.SleepMs` 的问题。并发测试使用原定等待时间，降低提前超时报错的风险。
- Wang 现在检查编辑器入口直接导入的模块。按钮放在缺少表单声明的类上、工厂被重复绑定为回调，都会在运行前报错。
- 修复导入别名与表单类名相同时，限定回调可能调用错误方法的问题。可改用类内短方法名，或为导入模块另取别名。
- 修复预编译 `.wanglib` 忽略 `--editor-entry` 和 `--strip-editor` 的问题。请在编译源码时选择模式。运行已编译的归档时传入这两个开关会在执行前报错。

## [1.0.6] - 2026-12-27

### Release
- Windows x64 Embed SDK 增加受保护的签名 WBC 接管。浏览器 Embed SDK 通过独立的 wasm32 暂存区传递 WBC 调用参数。两份 SDK 与 CLI 内置的 Web 运行时从同一源码提交构建。

- macOS 原生运行时按线程复用常用的动态库导出地址，减少编辑器绘制期间重复访问系统加载器的开销。

- [Wang 编辑器入口](docs/language-reference.md#原生编辑器入口)由编译器直接绑定。项目导入带 `@Editor.Host` 的 SDK 后可用 `@Editor.Inspector`、`@Editor.ProjectSettings`、`@Editor.Toolbar` 和 `@Editor.Preview`，移除手写 main 和字符串回调。按钮、条件和字段变更在编译期校验。编辑器专用声明统一改为 `@Editor.Only`。更新 IDE 的注解片段、查询高亮与定义跳转。

- Embed 可选启用[签名 WBC 更新](docs/mobile-hot-update.md#protected-embed-channels)。兼容候选在同一 VM 内接管，保留未变更布局的宿主持有对象。可信存储持久化已验签归档和版本，启动时恢复该代码版本。SDK 提供离线 Ed25519 PKCS#8 签发示例。
- [浏览器 Embed SDK](docs/embedding.md#24-浏览器-embed-sdk)新增有界 wasm32 暂存区及完整 WBC 调用验证。发布构建以同一提交提供浏览器 SDK、CLI 内嵌的 Web runtime 和支持签名接管的 Windows x64 Embed SDK。wasm32 明确拒绝原生签名接管配置。

## [1.0.5] - 2026-12-27

### Release
- [Wang v1.0.5 正式版](https://github.com/neko233-com/wang-lang/releases/tag/v1.0.5) 已发布，提供 Windows、Linux、macOS 的 x64 和 ARM64 安装包。15 个资产中，14 个文件均通过 [SHA-256 校验](https://github.com/neko233-com/wang-lang/releases/download/v1.0.5/SHA256SUMS)。
- Windows x64、Linux x64 和 macOS ARM64 已验证安装、回退到 v1.0.4、恢复和对局快照。六个目标并行打包，示例用完即释放临时文件。移动平台保留目标设计，语言发布默认跳过 iOS 和 Android 平台验证。

### Fixed
- Linux musl 本机可以运行通过检查的异步续体。修复 `Task.LaunchResumable` 和复用该路径的普通异步调用被原生构建拒绝的问题。跨架构或跨 libc 的 Linux 构建仍明确拒绝该能力。
- 修复 Windows x64 原生代码生成器在构建时未导入 Cranelift 对象模块的问题。
- 修复 Windows x64 CLI 在检查 Lambda 和显式泛型参数时无法编译的问题。这两种表达式不参与根任务快速执行证明，不改变普通程序的写法。
- 修复 `--target windows-arm64` 生成 ARM64 COFF 地址重定位时的编译器崩溃。交叉链接默认复用 Zig，支持显式指定 C 驱动。Windows x64 独立运行时去掉了 YAML 和目录枚举对缺失 CRT 函数的依赖。
- WBC 在循环退出、局部变量替换、函数返回和失败时及时释放拥有的引用。最后一个强引用消失后，弱引用升级返回空。**先升级宿主，再部署新镜像**。使用内建 636–638 的镜像会被旧宿主拒绝。
- 原生代码在作用域退出时释放变量当前持有的对象，避免重赋值后重复释放旧对象和泄漏新对象。`Rc` 与 `Arc` 的 `StrongCount()` 在调用期间计入接收者的临时强引用，现与 VM 和 WBC 一致。
- `AssertEq(a < b, c > (d))` 中的逗号会分开两个比较。多个普通名字用作显式类型实参时，请把左尖括号紧贴函数名。回调里的裸函数调用也与普通代码一致，同名标量不会挡住函数调用。
- WBC 的 `Random.Int`、`Random.Float`、`Math.Random` 改用所属实例的随机流。不同房间互不干扰，热更失败不会消耗旧代的随机数。旧版 WBC 的隐式序列会改变。需要重放时请在[宿主](docs/embedding.md)保存非零种子和调用顺序。
- 修复 WBC 的整数转换与提升、浮点 NaN 位型和 `while` 条件中的类与接口方法调用。34 个内置包的 350 个直接用例已分别通过 VM、原生和 WBC [逐包验证](docs/builtin-package-audit.md)。
- 修复显式泛型调用误读比较条件的问题。包含 `a < b && b > (limit)` 的代码和 ByteMsg233、JsonWire 等内置库恢复正常解析，无需改写条件。

### Added
- 支持[注解回调与玩家裁剪](docs/language-reference.md#注解里的函数与方法引用)。`@ShowIf(Work.CanEdit)`、`@Button(onClick = Reset)` 和 `@OnValueChanged(Work.Validate)` 可静态校验函数或方法。游戏构建显式使用 `--strip-editor`，移除编辑器专有声明及注解，保留普通数据字段与第三方短名元数据。
- 支持 [`nameof` 和 `typeof`](docs/language-reference.md#编译期名称与类型)。可以在代码和注解里直接引用声明的名称，避免在重命名后继续使用过期字符串。已知字段、方法或类型拼写错误会在检查时报告。
- 运行 `wang run examples/MatchSnapshot.wang` 可重放七种对局快照。客户端和服务端共用同一份校验与排名逻辑，同分时按玩家编号决定排名。
- 支持 `for slot, item in items`。索引从零开始，序列只求值一次。编辑器可以分别跳转和重命名索引、元素、回调形参，也能跳转到显式泛型调用的声明。
- [无捕获映射回调](docs/lambda-calls.md)可以直接读取字段，调用具体方法、普通同步函数和签名明确的内建方法。外层局部与全局同名时，捕获会报 `E_LAMBDA_CONTEXT`。依赖局部值的代码请改用显式循环。
- 支持泛型函数/具体类泛型方法的显式类型实参 `identity<int32>(...)`/`picker.Choose<int64>(...)`：解析器在 `<...>(` 前瞻生成 `ExprKind::TypeApply`（`wang ast`/`references` 支持），检查器按模板槽位校验显式类型数量/域/实参类型并复用既有私有特化实例与预算；显式类型实参不改省略时的推断，非泛型/错误个数/域/标称接口约束泛型显式报 `E_GENERIC_INFERENCE`。同时修复特化泛型方法实例名丢失 `Owner.` 前缀导致 WBC 将方法误判为非类方法的 lowering 缺口，VM/WBC/native 对拍；新增 `ExplicitTypeArguments.test.wang`/`ExplicitTypeArgumentMethods.test.wang` VM/native/WBC 1/1、`explicit_type_arguments` 2/2。
- `Task.Launch` / `Task.LaunchScoped` / `Task.LaunchFallible` / `Task.LaunchWith` 支持无捕获零参数匿名回调 `() => expr`：检查器合成私有同步 void 函数（表达式语句为 body，读写模块全局可用，外层局部捕获在检查期报未知变量，带参数 lambda 报 `E_LAMBDA_CONTEXT`），复用既有 `Res::FnRef`/任务启动 lowering；VM、WBC 与 native AOT 对拍，新增 `tests/TaskLambda.test.wang` VM/native 1/1、`wbc_task_lambdas` 2/2（四种启动、格式化与拒绝用例）。
- 支持 `for x in sequence` 迭代形态（`List<T>`/`Array<T>`/`ReadOnlyList<T>`）：解析期降糖为一次性不可变绑定与内部 `0..Len()` 索引循环，序列只求值一次、长度进入循环时固定、元素按不可变 `let` 复制；支持 `break`/`continue`/`return`、嵌套循环、外层同名遮蔽与循环体 `let` 再遮蔽；`string`/`Map`/`Queue` 等不可下标序列在检查期显式拒绝（不可标量报 ``has no method `Len` ``, 字符串报 `cannot index`）。VM、WBC、native AOT 与 `wang format` 对拍，新增 `tests/ForEachIteration.test.wang` VM/native 2/2、`wbc_for_each_iteration` 2/2（含不可下标与不可变绑定拒绝）。
- `List`/`Array`/`ReadOnlyList.Map`、`Option.Map`、`Option.AndThen`、`Result.Map`/`MapErr`/`AndThen`/`OrElse` 支持单参数无捕获匿名回调 `x => expr`：检查器对字面量、参数、整数/浮点算术、比较/逻辑、显式转换、模块全局读取以及 `Option.Some/None`、`Result.Ok/Error` 构造器保守推断返回类型并复用命名函数 lowering；捕获外层局部、方法/字段/自由函数调用或无法推断结果类型在检查期以 `E_LAMBDA_CONTEXT` 拒绝；新增 `tests/LambdaMaps.test.wang` VM/native 3/3、`wbc_lambda_maps` 2/2（VM/WBC/native 对拍、格式化检查与推断拒绝用例）。
- 列表查询、`Option.Filter` 与 `Option.OrElse` 支持无捕获匿名回调：解析器识别单参数 `x => expr` 与无参 `() => expr` 并生成 `ExprKind::Lambda`（match 模式解析禁用 lambda 识别，保持模式/arm 箭头诊断）；检查器在 `Where`/`Any`/`All`/`Count(pred)`/`First(pred)` 与 `Option.Filter` 合成单参数私有同步谓词，在 `Option.OrElse` 合成无参回调（参数/返回类型由接收者与位置确定，可读模块全局但不能捕获外层局部/参数）；非回调位置与参数个数不匹配报 `E_LAMBDA_CONTEXT`（已登记 `wang explain`），谓词返回类型错误与捕获未知局部在检查期拒绝；VM、WBC、native AOT 输出一致，`wang format`/`ast`/`references` 支持该节点。新增 `tests/PredicateLambdas.test.wang` VM/native 6/6、`wbc_predicate_lambdas` 2/2（三后端对拍、格式化检查与正反例）。
- WBC 窄整数与 `float32` 模块全局补齐 lowering：`GlobalEntry.reg_type` 扩展类型码 4=I8/5=I16/6=U8/7=U16/8=F32（物理槽仍映射 I32/F64，类型码供热更拒绝窄化/位宽切换），`GlobalStorage` 解码同步；标量寄存器 `Res::Global` 与 `coerce_kind` 开放一般整数 `CastInteger`，修复窄全局拓宽返回/赋值 `not a scalar register graph`；新增 `tests/NarrowGlobals.test.wang` VM/native/WBC 1/1（读取、复合赋值回绕、float32 循环累加、窄→int32 拓宽）、`wbc_narrow_globals` 1/1 与 `wbc_hot_schema` 10/10（窄全局热更类型改变拒绝）。
- 内置单文档 LSP 服务 `wang lsp`（stdio JSON-RPC 2.0，`Content-Length` 帧）：实现 `initialize`/`shutdown`/`exit`、`textDocument/didOpen`/`didChange`（full sync）/`didClose`、`publishDiagnostics`（词法/解析器诊断，UTF-16 范围与错误码）、`definition`、`references`（`includeDeclaration`）、`rename`（沿用单文档局部绑定重命名校验并返回 `WorkspaceEdit`）、`hover`（kind/name/类型提示）、`documentSymbol` 与 `formatting`（复用唯一 `formatter` 基准）；`editor::Symbol::detail()` 暴露类型/声明提示。未宣称跨文件解析、语义补全或检查器实时类型诊断；新增 `crates/wang-cli/tests/lsp.rs` 1/1 覆盖初始化能力、定义/悬停/引用/局部重命名、文档符号、格式化、emoji UTF-16 位置、非法文档诊断、未知方法与 shutdown/exit，`wang-cli` 单测与全量套件通过。
- 标量列表变更方法与 `float32` 复合赋值/循环累加 WBC lowering 补齐：新增 append-only 内建 624–635（类型化 `SEQ_FILL_I32/I64/F64/BOOL`、`SEQ_REMOVE_VALUE_*`、`SEQ_REMOVE_AT_*`），复用 585–594 通用变更内建覆盖 `AddRange`/`Fill`/`Truncate`/`Swap`/`Reverse`/`RemoveValue`/`Remove`/`RemoveAt`，对 `List<int32/int64/float32/float64/bool/string>` 与数组执行 VM/native/WBC 对拍；标量寄存器图接受 `float32` 算术并降低为 `BUILTIN_F32_ADD/SUB/MUL/DIV`，使局部/类字段/索引 `+=` 等复合赋值与循环累加每步按 binary32 舍入（与 VM/native 与直接表达式一致）；`tests/ListMutations.test.wang` VM/native 1/1、`wbc_list_mutations` 1/1（含越界 `remove index out of bounds` VM/WBC 拒绝）、`list_mutations_lowering` 2/2、`wbc_backend` 9/9、`hybrid` 174/174。
- WBC 窄有符号整数类字段与方法签名映射修复：`LoadedSymbols` 的 `abi_type_to_reg` 与 `type_ref_to_reg` 将 `AbiScalar::I8/I16` 与 `TypeRef::I8/I16` 映射为 `RegType::I32`，与标量寄存器 `kind_reg` 的 32 位物理槽和既有 `U8/U16/I32` 约定一致，修复含 `int8`/`int16` 字段的类在 WBC 构建期 safepoint 类型验证 `E_HYBRID_STACKMAP ... expected: I64, found: I32` 失败，以及窄有符号参数/返回方法虚调用签名不匹配；覆盖构造、读写、`int8`/`int16`/`uint8`/`uint16` 方法调用、复合赋值回绕与 VM/native/WBC 对拍（`tests/NarrowClassFields.test.wang`、`wbc_class_narrow_fields` 1/1、`hybrid` 174/174）。
- WBC 热更恢复源码 `@Default` 标量/字符串字面量默认值：`WANGWBC1` 新增可选 section 14（`Lib2Image.schema_defaults` / `LoadedLib.schema_defaults()`，按 `schema_id`+`declared_id` 排序唯一，解码校验活动字段引用、有限浮点、文本/节点上限）；构建期从 `@WangSchema` 活动字段解析 Bool/Int/UInt/Float（`float32` 规范化）/Str 字面量，非法注解编码为显式拒绝原因；热更迁移新增字段时优先使用该默认值并指出字段路径，非法默认值以 `E_HOT_SCHEMA_INCOMPATIBLE` 拒绝整代并保留旧值/句柄/代际；无 section 14 的归档仍按类型零值，`@Default(member)` 与嵌套 class 默认构造因 `@WangSchema` 字段类型限制仍仅源码热更。`wbc_hot_schema` 9/9（含布尔/整数/uint32/float32/字符串默认值与非法注解拒绝）、`hybrid::container` 11/11。
- 普通 `async fn ... -> float32` 直接调用切换为 `Task<float32>`，`await task` 交付名义 `TaskOutcome<float32>`：`TaskOutcome.Ready(v)` 绑定 `float32`（原有多参/缺失/遮蔽/类型/穷尽拒绝边界沿用）；VM 调度器将返回值以 `numeric_f32_bits` 冻结进任务结果，解释器 await 走共享 payload lane；AOT async worker 进入 fallible 任务帧（Panic → Failed）、任务 thunk 存低位 binary32 位、await 取低 32 位掩码；WBC 新增 append-only 内建 623 `BUILTIN_TASK_AWAIT_OUTCOME_FLOAT32`、直接 async 调用 lowering 与任务结果位编码，wbc_backend `task/cancel` 分类；精确覆盖 ±0、次正规、规范 NaN、取消、失败与表达式 await（`tests/AsyncFloat32Outcome.test.wang` VM/native/WBC 1/1、`wbc_async_float32_outcome` 1/1、`async_float32_outcome` 2/2）。
- 命名载荷枚举新增 `float32` 标量载荷 lane：`PayloadLane::Float32` 使用低位 32 位保留全部 binary32 位型（±0、次正规、max finite、无穷、规范 NaN），`PayloadCase` 编解码与 VM 模式绑定、WBC `PayloadPack`/`PayloadExtract`（`FLOAT32_TO_BITS`/`FROM_BITS` + 专用 I32 临时寄存器避免类型格冲突）及 Cranelift AOT 构造/绑定（fdemote/bitcast/uextend 与 ireduce/bitcast/fpromote）三后端对拍；WBC float32 位型内建改为复用 `numeric_f32_bits`/`numeric_f32_value` 与 VM/AOT 同一 NaN 规范化；`tests/PayloadEnumFloat32.test.wang` VM/native/WBC 1/1、`wbc_payload_enum_float32` 1/1、`payload_enums` 6/6、`typed_payload_lanes` 3/3；`int64`/`uint64`/`float64`/`string` 仍显式拒绝。
- 持久 `@WangSymbol` 开放公开 enum 变体成员：parser 支持枚举变体前注解（整型/载荷枚举均可）并在 `wang ast --json` variant 输出 `annotations`；`stable-symbols` 将公开顶层且带 `@WangSymbol` 的 enum 的显式标注变体登记为 `kind: "variant"`，成员身份元组为 `(包绑定 ID, 规范模块, "variant", 显式成员 ID, 所属枚举稳定 ID)`，枚举或变体改名/变体重排保持 `wsym1:`，同显式 ID 可在不同所有者或顶层复用，同枚举内重复/私有或未标记所有者/畸形或重复注解/私有变体在 `wang check` 或查询期 `E_STABLE_SYMBOL` 拒绝；`stable_symbols` 7/7、`wang_symbol_check` 1/1、`ast_query` 3/3。
- WBC 热更按持久字段 ID 迁移 `@WangSchema` 类实例：归档 section 13 身份保留在 `LoadedLib.schema_identities()`；热更候选安装前校验 schema 演化（缺失/标记切换/类或模块改名/降级/同版本改字段/字段类型变化/删除活动编号未保留墓碑/复用作废编号或改退役 wire 以 `E_HOT_SCHEMA_INCOMPATIBLE` 拒绝），`hot var` 持有带 schema 类对象时按保留编号从旧字段名迁移值到新字段名（改名/重排稳定、多个全局引用同一旧对象迁移后仍共享同一新对象、新增编号取类型零值/空串/空 bytes/null、退役字段丢弃）；候选失败恢复句柄表与旧代，无标记类与 `@Default` 注解边界保持显式说明（V1 归档不携带源码 `@Default`）。`wbc_hot_schema` 7/7。
- WBC 通用非阻塞续体帧与 async 状态机落地：新增 append-only opcode `TaskLaunchAsync`（111，直接 async 调用与 `Task.LaunchResumable`），WBC `await` 在可挂起目标上保存 PC 与活跃寄存器、**移动并去重**宿主句柄所有权（Arc/string/CancellationToken 不额外增减引用计数）、释放 worker 线程，目标终态/计时器到期后由单 resumer 调度恢复；`Task.Cancel` 对休眠帧同步丢弃并释放捕获，活跃可恢复任务上限 256（超额任务直接失败且不保留捕获），CLI 正常退出前排空全部根任务；`Task.Join` 对祖先返回 false、`await ancestor` 以 `wang: task panic: awaiting an ancestor Task is not allowed` 失败当前任务，panics/除零等任务失败按 VM/native 输出 `wang: task panic:` 且取消不误报；`resumable_task_parity` 27/27 现同时对拍 VM、WBC 与 hosted native（含 stdout/stderr、分支/循环/作用域/计时器/容量/取消），新增 `wbc_resumable_frames` 4/4（多 await、16 并发休眠帧、取消/失败、string/bool/Arc 别名跨挂起）、`hybrid` 173/173、`wbc_backend` 9/9。无 ABI/容器版本变更。
- F04 HTTPS 包管理闭环与跨平台精确 Git 首装：`ExactSource` HTTPS 准入支持显式十进制端口（保留主机字符与路径规范校验）；Unix 实现 `OwnedStage` 目录身份托管（dev/ino + 打开句柄/路径校验、符号链接拒绝、清理）与无替换发布（Linux/Android `renameat2(RENAME_NOREPLACE)`、macOS/iOS `renamex_np(RENAME_EXCL)`），使 `wang get . --install <alias> --commit` 在 Windows/macOS/Linux 生效（其他目标显式 `E_GIT_INSTALL_SCOPE`）；`git_https_fixture` 4/4 新增传递依赖 `require` 选版/更新/离线锁定复用与 HTTPS 子包空缓存首装/离线 `get`·`run`·`check`/不可信 CA 拒绝，子包锁仍写 v3；`docs/packages.md`、`PLAN.md` F04 项与 `openspec/changes/git-install-unix-and-https-closure/` 同步；`fast-check -Batch` 6/6（build/fast-check/20261227-093217.log）。
- 34 个内置标准库逐项审计证据收口：新增 [`docs/builtin-package-audit.md`](docs/builtin-package-audit.md)（34/34 `implemented`，逐项源码/测试/文档/VM 计数），补齐 `docs/stdlib.md` 全 34 包对照表及 `jsonwire.md`、`zlib.md`、`png-compressed.md`、`soa-float.md`；当前 `wang test crates/wang-core/stdlib/tests --strict -q -j 4` 为 4326 passed/1 skipped/0 failed，`--native --strict -q -j 4` 为 4326 passed/0 failed/0 unsupported（67 files）；同步 `docs/platform-capabilities.md`、`docs/change-records.md` §5 与 `PLAN.md`；`fast-check -Batch` 6/6（build/fast-check/20261227-093217.log）。
- WBC 无符号/窄整数通道传输补齐：新增内建 619–622（`CHANNEL_SEND_U32/TRY_SEND_U32/SEND_U64/TRY_SEND_U64`）与 `WbcChannelValue::UInt`，通道 `Send/TrySend/Receive/ReceiveOr/TryReceive/TryReceiveOption` 保留无符号标记，IR 验证对通道整数内建允许同宽度类整数寄存器，修复 `Channel<uint8/uint16/uint32/uint64/int8>` 在 WBC 的 lowering 失败与高位值错误有符号化；`wbc_dynamic_channel` 3/3（含 uint8 200、uint32 4000000000、uint64 最大值、int8 -5 正例与 uint→int 拒绝 VM/WBC 对拍）、`wbc_backend::tests` 9/9、`fast-check -Batch` 6/6（build/fast-check/20261227-091721.log）。
- WBC 宿主内置补齐 Net/HTTP/WebSocket/Sys.Sync 缺口：`net_call_registry` 新增 `Net.TcpSendWindow`（复用同一 `tcp_send_window_range`/同步发送边界与错误文案）与 `Net.HttpFetch`；`Http.Get/Post`、`Net.HttpFetch` 提取共享实现供 VM 与 WBC 调用；WBC `Http.Serve` 通过 `HybridHost` 携带的已加载程序上下文解析命名 handler 并复用单连接串行响应循环（缺少程序上下文或未知 handler 显式失败）；`Websocket*` 与 `Sys.Sync*` 新增 VM/WBC 对拍与拒绝边界覆盖。`wbc_net` 5/5（TCP 发送窗口回环、HTTP 客户端/抓取本地服务、`Http.Serve` 真实回环响应、WebSocket 监听与非法句柄拒绝）、`wbc_sys_dominance` 2/2（互斥/读写锁/信号量/条件变量/once/WaitGroup/Barrier/原子全族）、`wbc_backend::tests` 9/9、`fast-check -Batch` 6/6（build/fast-check/20261227-090534.log）。
- WBC 动态 `Channel.TryReceive()`/`any` 标量下转精确恢复：新增内建 615–618（`ANY_CAST_INT`/`ANY_CAST_BOOL`/`ANY_CAST_F64`/`ANY_CAST_STR`）与目标标签，按 VM `checked_any_cast` 规则校验整数目标宽度/符号性精确匹配、`bool` 严格类型、`float32` 可精确往返与 `string` 类型，错误文案统一为 `cannot cast `any` holding ...`；lowering 覆盖 `int8/int16/int32/int64/uint8/uint16/uint32/uint64`、`bool`、`float32/float64`、`string`（含 `Channel<int>` 到全部整数宽度）；`wbc_dynamic_channel` 3/3（正向值与 8 类越界/错型拒绝 VM/WBC 输出及 stderr 对拍）、`fast-check -Batch` 6/6（build/fast-check/20261227-090534.log）。原生 AOT 的 `any` 来源证明限制保持不变，无 ABI/归档格式变更。
- 持久 `@WangSymbol` 开放公开字段与方法：`wang stable-symbols --json` 的 `symbols` 为公开顶层 class/struct/interface 上显式标注的公开字段/方法（含 interface 方法）生成 `wsym1:` 身份；成员身份元组为包绑定 ID、规范模块、成员种类（`field`/`method`）、显式成员 ID 与所属类型稳定 ID，改名/字段重排不变，同显式 ID 在不同所有者/顶层身份不同，同所有者重复、所有者未标记、非公开所有者、私有方法和畸形/重复注解在普通 `wang check` 或查询期以 `E_STABLE_SYMBOL` 拒绝；成员标记不进入 trusted-session 导出绑定。`crates/wang-core/tests/wang_symbol_check.rs` 1/1、`crates/wang-cli/tests/stable_symbols.rs` 6/6（含精确身份常量与跨所有者/改名/重排验证）、`fast-check -Batch` 6/6（build/fast-check/20261227-083345.log）；现有顶层身份与 `wang-stable-symbols/1` 协议不变。
- 受检续体 `await task` 祖先环拒绝收口与最后 1 处夹具等待迁移：VM `Cycle` 路径通过 `capture_task_panic` 打印 `wang: task panic: awaiting an ancestor Task is not allowed` 并以 `E_TASK_PANIC` 失败当前任务（不终止整个进程），AOT `Cycle` 路径在 fallible 任务帧先调用 `emit_checked_task_failure` 记录同样的 panic 后再 fail/trap，VM 与 native stderr/任务终态完全对拍；`ResumableTaskScope.wang` 将最后 `let b = await ancestor.Await()` 迁移为 `let wait_outcome_6 = await ancestor;` + 三态匹配，并保留独立同步 `own.Join()` 对已识别祖先立即返回 false 的对照，新增 `ancestor await refused` 观测；30 个 support 夹具文件 111 处等待全部迁移为 `await task`/`TaskOutcome`，`resumable_task_parity` 27/27（VM 与 hosted native 输出/stderr 一致），`async_direct_continuation` 3/3。旧 `await task.Join()`/`Task.LaunchResumable` 显式 API 仍保留给显式回归，WBC 非阻塞续体与通用状态机仍待完成。
- WBC 加载期 program/异常/栈图验证收口：`WbcProgram::validate` 新增类型接口句柄必须存在于类型表、`param_regs` 索引必须在 `num_regs` 帧内且不重复、`num_regs <= 256`、import index 唯一与 target 必须指向已知函数、`ProgramConst` Type/Func handle 边界、resume live slot 不重复、`debug_index` 与 `DebugSection` 行表一致性拒绝；`LoadedLib::from_image` 的 `validate_program_tables` 追加函数 `num_regs` 必须等于真实 code frame、`param_regs` 在 code frame 内、function `exception_table` 必须归属于该函数、resume live slot 不重复、import target 必须存在于镜像方法表。新增 `hybrid::program` 4 项拒绝测试与 VM 加载期 program/resume/import 拒绝回归，既有归档与全部测试保持通过。
- 受检非阻塞续体等待支持普通 `await task` 三态交付并迁移夹具等待体：`ContinuationPlan::checked_task` 接受 unit `Task` 的 `Inputs::AwaitOutcome`（仍保留旧布尔 Join/Await 形状）；VM `run_resume_step` 在 Armed 交付时把 `Completed/Cancelled/Failed` 映射为名义 `TaskOutcome<void>` 的 `Ready()/Cancelled()/Failed()` 编码，`Cycle` 返回显式 `awaiting an ancestor Task is not allowed` 错误而非伪造结果；AOT `runtime.c` 将 resume 交付改为终态码（0 Completed / 1 Cancelled / 3 Failed / 4 Cycle，2 仍为 release sentinel），`resume_thunk` 校验与 `ready_await` 语义同步更新并生成 `TaskOutcome<void>` word；`scoped_failure` 跳过名义模式常量。30 个 support 夹具文件中 110 处旧 `await ...Join()/Await()/Task.Join()` 等待迁移为 `let outcome = await task;` + `TaskOutcome` 三态匹配（保留 `ResumableTaskScope.wang` 1 处祖先旧布尔对照），`resumable_task_parity` 27/27 通过；新增 `async_direct_continuation` 祖先环拒绝用例（3/3，VM/native/WBC 就绪对拍保持）。WBC 非阻塞帧、旧 `await task.Join()` 全量删除与通用任意控制流状态机仍待完成。
- 普通 `void async fn` 直接调用自动复用受检非阻塞续体调度：检查器对直接调用收集纯捕获候选，函数体通过既有 `ContinuationPlan` 有界续体证明且所有直接调用实参均为受检局部/标量字面量时自动登记计划，VM `launch_resumable` 与 native AOT `emit_resume_launch_key` 走同一 `WResume` 非阻塞帧/容量/作用域/取消/排空路径，不再要求显式 `Task.LaunchResumable`；含非纯捕获或未通过续体证明的调用保持普通 async 任务路径。30 个 `crates/wang-cli/tests/support/` 夹具文件的 59 处 `Task.LaunchResumable` 启动语法迁移为普通 async 直接调用，原输出、stderr、取消、失败、容量排空与嵌套续体观测保持（`tests/DirectAsyncContinuation.test.wang` VM/native 1/1、`async_direct_continuation` 2/2、`wbc_direct_async_continuation` 1/1、`resumable_task_parity` 27/27）。夹具体内旧 `await task.Join()`/`.Await()` 布尔等待尚未改写为 `await task` 三态 `TaskOutcome`，完整默认切换与通用非阻塞状态机仍待完成。
- 顶层窄整数 `int8`/`int16`/`uint8`/`uint16`/`uint32` 普通 `async fn` 切换为 `Task<T>`：直接调用求值一次实参、挂当前作用域排队并返回推断 `Task<T>`，`await task` 交付名义 `TaskOutcome<T>`；`TaskOutcome.Ready(v)` / `Ready(_)` 绑定精确宽度与符号性（有符号窄整数符号扩展、`uint32` 全范围），`Cancelled()`/`Failed()` 与穷尽性/遮蔽/多参/非标识符/错误绑定类型拒绝边界不变。VM 调度捕获 `TaskValue::Bits` 并按 lane 掩码投影，WBC 新增 `BUILTIN_TASK_AWAIT_OUTCOME_INT8/INT16/UINT8/UINT16/UINT32`（610–614）及结果编码，AOT 任务结果存取与 await 掩码覆盖 8/16/32 位 lane 并让窄整数 async worker 使用 fallible 帧（`AsyncNarrowIntOutcome.test.wang` VM/native 1/1、`wbc_async_narrow_int_outcome` 1/1、`async_narrow_int_outcome` 2/2）。旧同步窄整数直调语义移除；其余 `Task<T>` 返回值、通用非阻塞状态机与 29 个续体夹具迁移仍待完成。
- 顶层返回 `bool` 的普通 `async fn` 切换为 `Task<bool>`：直接调用从左到右求值一次实参、挂到当前作用域排队并返回推断 `Task<bool>`；`await task` 交付名义 `TaskOutcome<bool>`，`TaskOutcome.Ready(v)` / `Ready(_)` 绑定 `bool` 载荷（绑定 lane 类型为 `bool`），`Cancelled()` / `Failed()` 不变；载荷缺失/多参/非标识符/遮蔽可见局部、unit 带载荷、未知 case 与非穷尽匹配在检查期拒绝。VM 调度捕获 `TaskValue::Bool`，WBC 新增 `BUILTIN_TASK_AWAIT_OUTCOME_BOOL`（609）及低位 bool 载荷编码，AOT 任务结果存取对 bool 返回值做 i8→i64 无符号扩展并让 async bool worker 使用 fallible 任务帧；`TaskOutcome<bool>` 与 `Task<int32>`/unit 共享三态聚合与作用域规则（`AsyncBoolOutcome.test.wang` VM/native 1/1、`wbc_async_bool_outcome` 1/1、`async_bool_outcome` 2/2）。旧同步 `bool` 直调语义移除；其余返回值类型 `Task<T>`、通用非阻塞状态机与 29 个续体夹具迁移仍待完成。
- 顶层返回 `int32` 的普通 `async fn` 切换为 `Task<int32>`：直接调用从左到右求值一次实参、挂到当前作用域排队并返回推断 `Task<int32>`；`await task` 交付名义 `TaskOutcome<int32>`，`TaskOutcome.Ready(v)` / `Ready(_)` 绑定 `int32` 载荷，`Cancelled()` / `Failed()` 不变；载荷缺失/多参/非标识符/遮蔽可见局部、unit 带载荷、未知 case 与非穷尽匹配在检查期拒绝（`E_TASK_OUTCOME_PATTERN` / `E_MATCH_MISSING`）。VM 调度捕获 int32 返回并冻结 `TaskValue::I32`，WBC 新增 `BUILTIN_TASK_AWAIT_OUTCOME_I32`（608）与终态结果载荷编码，AOT 任务运行时新增结果存取并让 async int32 worker 使用 fallible 任务帧；WBC hosted 任务补齐父作用域子任务计数、`Failed>Cancel>Completed` 聚合与等待子任务后发布终态，与 VM/native 一致。旧同步直接调用语义移除，受影响的 async view/result 夹具与 Rust 测试迁移到显式 `await` + 三态匹配（`AsyncI32Outcome.test.wang` VM/native 1/1、`wbc_async_i32_outcome` 1/1、`async_i32_outcome` 2/2；`AsyncViewBoundary.test.wang` VM/native 1/1；`RcOptionAsyncFrame.test.wang` VM/native 1/1）。其余返回值类型 `Task<T>`、通用非阻塞状态机与 29 个续体夹具迁移仍待完成。
- 普通 `List<float32>` / `[float32]` 字面量基础列表 lowering 修复：`ElemOps` 区分 `F32`/`F64`，WBC 标量寄存器 IR 对 `SEQ_PUSH/POP/GET/SET/INSERT/CONTAINS/LAST/INDEX_OF/COUNT_OF_F64` 放宽 float32/float64 私有 f64 载体类型格，使 `List<float32>` 字面量、`Get`/`Set`/`Insert`/`Pop`/`Contains`/`IsEmpty`/`Last`/`IndexOf`/`CountOf` 与 `ReadOnlyList<float32>` 查询在 VM/WBC/native AOT 对拍（`Float32ListContainers.test.wang` VM/native 1/1、`wbc_float32_list` 1/1、`float32_list_lowering` 2/2）。后续补齐标量列表变异方法与循环浮点累加（见下方新增条目）。
- `Map`/`ReadOnlyMap`、`Set`/`ReadOnlySet` 与 `Queue` 补齐 `IsEmpty()`：检查期类型检查、VM 容器方法、WBC lowering 复用 `BUILTIN_SEQ_IS_EMPTY`（hosted Map/Set/Queue handle），AOT 调用既有 `map_len`/`set_len`/`queue_len` 判零；空与非空、owned 元素、类字段与只读视图在 VM/WBC/native 对拍，错误实参检查期拒绝（`CollectionIsEmpty.test.wang` VM/native 1/1、`wbc_collection_is_empty` 1/1、`collection_is_empty` 2/2）。
- 普通 unit `async fn` 默认语义首切片：返回 `void` 的顶层 `async fn` 直接调用改为计算实参一次、挂到当前作用域并排队，返回 `Task`；VM/WBC/AOT 统一启动任务并将异步体 Panic 记录为任务失败（`fallible` 任务）。`await task`（unit `Task`）交付名义 `TaskOutcome<void>`：`TaskOutcome.Ready()`/`Cancelled()`/`Failed()` 三态模式穷尽检查与三后端编码，等待目标终态后按成功/取消/失败投影；新增 `BUILTIN_TASK_AWAIT_OUTCOME`（607）及 VM/WBC/AOT lowering，模式错误与非穷尽匹配显式拒绝（`AsyncUnitOutcome.test.wang` VM/native 1/1、`wbc_async_unit_outcome` 1/1、`async_unit_outcome` 2/2）。有返回值 `Task<T>` 载荷、非阻塞通用状态机与 29 个续体夹具迁移仍待完成。
- `ReadOnlyList` 补齐只读查询：`IsEmpty`、`Last`、`IndexOf`、`CountOf` 对 int32/int64/float64/bool/string 与 owned `Option/Result` 元素在 VM/WBC/native 对拍（空序列 `Last` trap、`IndexOf` 缺失 `-1`、`CountOf` 结构相等计数）；WBC 新增序列查询 builtin（`BUILTIN_SEQ_LAST_*` 595–598、`INDEX_OF_*` 599–602、`COUNT_OF_*` 603–606）并修正 `BUILTIN_SEQ_CONTAINS_I32` 参数寄存器签名（`List<int32>.Contains` 此前 WBC lowering 失败）；写入方法/索引赋值继续检查期拒绝（`ReadOnlyListQueries.test.wang` VM/native 1/1、`wbc_readonly_list_queries` 1/1、`readonly_list_queries` 2/2）。
- owned 只读容器视图：修复 `Array<Option/Result<...>>` 到 `ReadOnlyList` 的转换检查（此前误报 `E_OPTION_CONTEXT`），覆盖 `List`/`Array`/`ReadOnlyList` 与 `ReadOnlyList`、`Map<..., owned>` 与 `ReadOnlyMap`、`Set<owned>` 与 `ReadOnlySet` 的共享存储视图及参数/返回传递；对只读视图的 `Push`/`Set`/`Add`/索引赋值等写入继续拒绝（`OwnedReadOnlyViews.test.wang` VM/native 1/1、`wbc_owned_readonly_views` 1/1、`owned_readonly_views` 2/2）。
- 显式 `Array<T>` / `[T]` 类型拼写：两种拼写共享动态数组语义，支持 `Array<int32>` 等标量数组与 `Array<Option<string>>`/`Array<Result<string, int32>>` 等 owned 容器元素（含局部、函数参数/返回、类字段与非热全局），与既有推断数组共用读写/所有权规则；`Array<T>` 拒绝标量内联 sum、owned `Option<Rc<...>>`、值结构、SIMD、`void` 与错误参数个数（`ExplicitArrayTypes.test.wang` VM/native 1/1、`wbc_explicit_array` 1/1、`explicit_array_types` 2/2）。
- 新增 `Result.ToOption(result)`：标量 `Ok(payload)` → `Option.Some(payload)`，`Error(_)` → `Option.None()`；VM/WBC/native AOT 一致，owned string/bytes 与非 Result 操作数显式拒绝。
- `Option<string>` / `Option<bytes>` owned 载荷支持局部、普通同步函数参数/返回、构造、匹配、`IsSome`/`IsNone`/`UnwrapOr`（含空敏感值）与具名同步回调组合子 `Map`/`AndThen`/`OrElse`/`Filter`（覆盖 owned↔标量、owned↔owned、空串/零长 bytes 与惰性 `OrElse`）；`Result.ToOption` 同时支持 owned Ok/Err 载荷且 `Option.OkOr` 支持单 owned 臂 Result 输出，VM/WBC/AOT 对拍；owned Option/Result 支持同布局整值 `==`/`!=` 结构比较（VM/WBC/AOT 对拍）。字段/全局/容器/异步/任务/FFI 与匿名闭包回调仍拒绝。
- `Result<string/bytes, ...>` 与 `Result<..., string/bytes>` 的 `Map`/`MapErr`/`AndThen`/`OrElse` 支持具名同步回调：Ok/Error 分支各自短路、保留臂载荷类型校验、双 owned 臂与不支持输出在检查期拒绝；VM/WBC/native AOT 对拍（含空串 Error、bytes 臂、owned 输入转标量与标量输入转 owned 输出）。
- owned `Option<string/bytes>` / 单 owned 臂 `Result` 的推断数组与快照支持：数组字面量（如 `[Option.Some("a"), Option.None()]`）及 `Map.Values()`/`Set.Values()` 返回的推断 `Array<owned>` 支持 `Push`/`Add`/`Insert`/`Get`/`Set`/`Pop`/`Remove`/`RemoveAt`/`Clear`/`AddRange`/`Fill`/`Truncate`/`Swap`/`Reverse`/`Last`/`Len` 与索引读写，元素复制保留独立所有权并在覆写/清空时释放；Map/Set 快照按插入顺序逐项保留 owned 值；VM/WBC/native AOT 对拍（`OwnedOptionArray.test.wang` VM/native 2/2、`wbc_owned_array` 1/1）。要求元素相等/回调的方法仍拒绝。
- owned `Option<string/bytes>` / 单 owned 臂 `Result` 的 `Set` 元素支持：`Set<Option/Result<...>>` 与 `ReadOnlySet` 直接元素支持按标签与载荷内容结构相等的 `Add`/`Has`/`Remove`、`Clear`（逐槽释放）、`Len`、类字段与非热全局引用；VM/WBC/native AOT 对拍（`OwnedOptionSet.test.wang` VM/native 2/2、`wbc_owned_set` 1/1）。`Set.Values` 快照、嵌套容器与 `Array` 继续显式拒绝。
- owned `Option<string/bytes>` / 单 owned 臂 `Result` 的 `Map` 值支持：`Map<K, Option/Result<...>>`（K 为标量/字符串/字节键）支持 `Set`、`Get`（保留副本）、`GetOr`（存在时保留副本并释放回退值，缺失转移回退值）、`Has`、`Remove`（转移所有权）、`Clear`（逐槽释放）、`Len`、`Keys`、`ReadOnlyMap`、类字段与非热全局引用；VM/WBC/native AOT 对拍（`OwnedOptionMap.test.wang` VM/native 2/2、`wbc_owned_map` 1/1）。owned sum 键、`Map.Values` 快照、嵌套容器与 `Set`/`Array` 继续显式拒绝。
- owned `Option<string/bytes>` / 单 owned 臂 `Result` 的 `Queue` 元素支持：`Push`/`Enqueue`、`Peek`（保留副本）、`Pop`/`Dequeue`（所有权转移）、`Clear`（逐槽释放）、`Len`、类字段与非热全局引用；FIFO 顺序与空队列 trap 不变，VM/WBC/native AOT 对拍（`OwnedOptionQueue.test.wang` VM/native 2/2、`wbc_owned_queue` 1/1）。`Set`/`Map`/`Array` 与嵌套容器继续显式拒绝。
- owned `Option<string/bytes>` / 单 owned 臂 `Result` 的 `List`/`ReadOnlyList` 元素支持：`Push`/`Add`、`Insert`、`Get`、`Set`、`Pop`、`Remove`/`RemoveAt`、`Clear`、`AddRange`、`Fill`、`Truncate`、`Swap`、`Reverse`、`Last`、`Len` 与索引读写，以及类字段/非热全局引用；元素复制保留独立所有权，覆写/清空/截断释放旧槽，VM/WBC/native AOT 对拍（`OwnedOptionList.test.wang` VM/native 5/5、`wbc_owned_option_list` 1/1、`owned_storage` 2/2）。`Set`/`Queue`/`Map`/`Array`、嵌套 List 及需要元素相等或回调的方法显式拒绝（`E_OPTION_CONTEXT`/`E_RESULT_CONTEXT`）；新增 WBC hosted `SEQ_SUM_*` 内建与 AOT owned 列表 retain/release/loop lowering。
- 通用泛型约束扩展：普通同步自由函数支持多接口联合约束 `fn f<T: IAdd + IMul>(x: T, ...)`，解析器记录有序界面列表，模板以私有合成接口检查方法调用，实例化核对具体类实现全部接口并逐调用点绑定真实接口；重复方法名/重复约束/带类型实参/缺失接口显式拒绝，VM/WBC/native AOT 对拍（`NominalMultiBound.test.wang` 1/1、`wbc_nominal_multi_bound` 1/1、`nominal_multi_bound` 2/2、既有单约束 `nominal_bounded_generics` 2/2）。
- 宿主原生续体状态机：本地 hosted macOS / Linux-glibc 的 AOT 现在与 VM、Win64 MSVC 共享 `runtime.c` 的 `WResume` 休眠/恢复调度池，`Task.LaunchResumable` 的状态机续体、取消、失败、作用域、条件、循环、容量排空与竞态夹具原生输出与 VM 逐字节一致；跨目标与 Linux musl 仍显式拒绝，`Task.AfterMs` 仍仅 Win64 默认自链接。`resumable_task_parity` 27/27（含 unix verify_case 原生对拍）。
- owned `Option<string>/<bytes>` 与 owned `Result` 类字段和非热模块全局支持：普通非泛型类字段构造/读取/赋值保留载荷与引用计数（覆写释放旧值、自赋值先取得右侧所有权）；非热全局显式初始化并按赋值保留/释放；`Reflect.New`/`Reflect.FieldSet` 与 `hot` owned 全局显式拒绝；VM/WBC/native AOT 对拍（`OwnedStorageFieldsGlobals.test.wang` VM/native 2/2、`wbc_owned_storage` 1/1、`owned_storage` 2/2、`explicit_class_option_fields` 3/3）。
- F04 `require = "^1.2.0"` Git 稳定选版：从受准 HTTPS/本地来源隔离 `ls-remote --tags --refs`，选择区间内最高规范 `X.Y.Z`/`vX.Y.Z` 标签并写入标准 tag 锁行；离线复用已锁标签，`--update` 仅在区间内前进；传递重叠区间收敛、冲突区间沿用锁冲突拒绝；非法区间/无匹配/同版本歧义显式报错（本地夹具 3/3、loopback TLS HTTPS 夹具 1/1）。
- `wang get --update` 失败事务回滚：多依赖更新在任一清单/锁/图校验或根锁发布失败时，恢复本轮已更新缓存的旧 `HEAD` 与 `wang.selector-tip`、移除本轮新建缓存目录，并保持原 `wang.lock` 字节不变；成功更新才提交（`git_update_rollback` 2/2）。
- 新增 `Option.OkOr(value, error)`：`Some(payload)` → `Result.Ok(payload)`，`None` → `Result.Error(error)`；两实参 eager 求值，支持标量/string/bytes 至多一个 owned 臂，VM/WBC/native AOT 对拍。
- 命名载荷枚举新增 `int8` / `int16` / `uint8` / `uint16` 标量载荷（与既有 `bool`/`int32`/`uint32` 并列）：构造按精确类型与位宽检查，匹配绑定恢复有符号/无符号值；VM、WBC 与 native AOT 结果一致，`int64`/`uint64`/浮点/字符串仍检查期拒绝。

### Changed
- 推断泛型值 `struct`：支持 `struct ScalarPair<T> { x:T; y:T; }` 等 1–2 参数、1–4 字段的泛型值结构，字段可为裸类型参数、`int32`/`int64`/`uint32`/`uint64`/`float32` 固定值标量、同模块非泛型值结构及由标量或值结构元素组成的固定数组（遵守 4 标量叶子上限）；构造支持字段推断（参数可具体化为值标量或非泛型值结构）与 `ScalarPair<int64>`/`MixedShape<uint64, int32>` 显式元组，按声明顺序计算具体 POD 偏移/对齐/尺寸并保持复制语义，VM/WBC/native 对拍（`GenericValueStruct.test.wang` VM/native 1/1、`wbc_generic_value_struct` 1/1、`generic_value_struct` 2/2）。拒绝共享参数类型不一致、bool/string/float64/类/泛型子结构/裸参数固定数组字段、错误显式元组、未使用参数与方法/注解；WBC value type 元数据纳入泛型值结构实例，非标量参数实例键使用类型编码，AOT/layout 跳过泛型模板本身。
- 推断泛型类字段支持 `readonly` 与可写字段混排：构造仍须初始化每个字段一次，实例推断出具体类型后，可写字段允许同具体类型的赋值与复合赋值（VM/WBC/native 对拍），`readonly` 字段继续拒绝写入，类型不匹配/数组等写入检查期拒绝；同时支持参数字段、重复参数字段与内置标量字段布局（`GenericMutableFields.test.wang` VM/native 1/1、`wbc_generic_mutable` 1/1、`generic_class_mutable` 1/1）。
- 推断泛型类支持同一类型参数重复出现在多个只读字段（如 `class Pair<T> { readonly left:T; readonly right:T; }`）、内置标量字段（`bool`/整数/浮点/`string`）与多字段布局：构造按字段顺序求值，共享参数槽的所有字段须推断出相同具体类型，固定标量字段按精确类型检查，显式元组检查覆盖参数个数而非字段数；getter 按同名字段绑定并核对返回槽，重复参数共用同一实例键；VM/WBC/native 对拍（`GenericRepeatedFields.test.wang` VM/native 1/1、`wbc_generic_repeated` 1/1、`generic_class_repeated` 3/3），既有单字段/双字段用例 8/8 通过。
- owned `Option/Result` 序列（`List`/`ReadOnlyList`/推断 `Array`）的 `Contains`、`IndexOf`、`CountOf`、`RemoveValue` 按结构相等开放：WBC 新增 hosted `SEQ_SUM_INDEX_OF`/`COUNT_OF`/`REMOVE_VALUE` 内建（592–594），AOT 生成结构相等扫描并在 `RemoveValue` 移除时释放匹配槽；VM/WBC/native 对拍（`OwnedOptionList.test.wang` VM/native 5/5、`wbc_owned_option_list` 1/1、`owned_storage` 2/2）。Linq 回调方法仍显式拒绝。
- 普通 async 切换前置迁移：`examples/Async.wang` 改为真实受检挂起/恢复续体示例（门控 worker + `Task.LaunchResumable` + `await target.Join()`，输出 `player = Neko, score = 427` / `async continuation ok`）；旧同步调用示例迁至 `examples/SyncCalls.wang`（输出 `sync calls ok`）；`tests/TypedTaskAwait.test.wang` 改为普通 `fn` 同步调用，`foundation.rs` 与 `language.rs` 的旧 `await.sync` 断言改为普通调用无 await 指令并用新异步样例断言 `await.task.join.sync`。默认 `async fn` 直接调用返回 `Task<T>` / `await` 交付 `TaskOutcome<T>` 的切换尚未执行。

### Fixed
- 原生播放器在启动和热替换前检查目标，拒绝错误平台且保留旧版本。WBC 支持 WNGR1 记录导入导出，未提交的热更新不会执行宿主回调。
- Windows hosted MSVC 后台编译隐藏命令行窗口。Windows 验收默认只开一个 Cargo 任务。
- 修复 WBC HTTP 测试夹具 `HttpOrigin` 把 `EINTR` 当连接结束导致的 Kiri `wbc_net::http_client_and_fetch_builtins_match_vm_and_wbc` 偶发 `fetch=MISSING`：accept/header/body 读取循环重试 `ErrorKind::Interrupted`，并保留请求行诊断；Kiri 隔离容器连续 40/40 轮 `wbc_net` 全绿（`build/local-ci/kiri/wbc_net_eintr_40x.log`）。
- Linux musl 静态链接修复：`manifest/install/stage.rs` 的 `rename_no_replace` 不再直接声明链接 libc `renameat2` 符号（Alpine musl 无该导出，Kiri Stable 构建链接失败），改为按架构 syscall 号（x86_64 316 / aarch64 276 / x86 353 / arm 382）调用 `syscall(SYS_renameat2, AT_FDCWD, ..., RENAME_NOREPLACE)`；未知 Linux 架构显式返回 false。保留不覆盖已有目标的原子发布语义与 macOS/iOS `renamex_np` 路径；新增 stage 单测 `rename_no_replace_moves_new_target_and_keeps_existing_target`。同时将 `scripts/server_load.ps1` 路径与临时日志跨平台化，可在 macOS/Linux 运行服务长稳/吞吐探针。
- WBC `await task.Join()` / `await Task.Join(task)` 的布尔交付改为目标是否完成（失败/取消返回 `false`），不再把目标 worker 的返回槽强制转换为布尔；修复 `examples/Async.wang` 及续体条件分支在 WBC bundle 中因 false 跳过发送而挂起的问题，VM/WBC/native 对拍输出一致（`wbc_examples_corpus::async_continuation_example_matches_vm_and_wbc` 1/1）。
- 修复 WBC `PayloadExtract` 对窄有符号/无符号载荷未做归一化的问题，窄 lane 在 WBC 与 VM/AOT 现在得到相同的符号/零扩展结果。
- 修复 `wbc_ownership` 对 OwnershipArc 并发读 `main_count` 的过窄上限（1..=16）：调度较慢时未退出 worker 仍持有最多 8016 个在途 clone，现按确定字段与 1..=8009 范围校验，保留非确定性边界的原意。
- WBC `WangImage::validate` 拒绝重复导出名、重复类型字段名与指向缺失类型的接口引用，避免后写导出覆盖或悬空元数据。

### Changed
- 版本号同步为 `1.0.5`（Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo` 测试、README/安装文档/i18n/OpenIDEA 指引与语言参考），重建 Win64 `runtime-types-x64-windows.obj`。
- 新增 `tests/PayloadEnumWidths.test.wang`、`crates/wang-cli/tests/wbc_payload_enum_widths.rs`、payload enum 窄宽度正反例测试与 OpenSpec `payload-enum-widths-and-wbc-image-validation`。

### Audits
- 跨平台候选验证（`793b725c`）：iOS Simulator（`verify-ios-simulator.ps1`，`iOS_SIMULATOR_WBC_OK`）与 Android Emulator/APK/JNI（`verify-android-emulator.ps1`、`verify-android-apk.ps1`、`verify-android-jni.ps1`，`ANDROID_EMULATOR_WBC_OK`/`ANDROID_APK_JNI_OK`/`ANDROID_EMULATOR_JNI_OK`）全部通过；覆盖 WBC bundle/archive、退出码 7、无 main/legacy 归档拒绝、debug 签名 APK Activity 运行与 JNI `wangHostRun` ABI=1；日志见 `build/local-ci/{ios-simulator,android}/`，详情 `docs/stability-performance-gate.md` §5。
- `wang test tests/PayloadEnumWidths.test.wang`: VM 1/1；`--strict --native`: 1/1；`wbc_payload_enum_widths`: 1/1；`build-bin --vm` 与 native 可执行文件均输出 `payload enum widths passed`。
- `tests/OptionOwnedPayloads.test.wang`：VM 2/2、native 2/2；`wbc_option_owned` 1/1；`OptionCombinators` 8/8；`ResultOwnedCombinators` VM 1/1/native 1/1；`wbc_result_owned` 1/1；`result_owned_combinators` 2/2；`git_update_rollback` 2/2；`git_package_unix` 2/2；`git_version_selection` 3/3；`git_https_fixture` 2/2（含 HTTPS `require` 选版）；`OwnedStorageFieldsGlobals` VM/native 2/2；`wbc_owned_storage` 1/1；`owned_storage` 2/2；`explicit_class_option_fields` 3/3；`resumable_task_parity` 27/27；`NominalMultiBound` VM/native 1/1；`wbc_nominal_multi_bound` 1/1；`nominal_multi_bound` 2/2；`GenericRepeatedFields.test.wang` VM/native 1/1、`wbc_generic_repeated` 1/1、`generic_class_repeated` 3/3、`GenericMutableFields.test.wang` VM/native 1/1、`wbc_generic_mutable` 1/1、`generic_class_mutable` 1/1、`GenericValueStruct.test.wang` VM/native 1/1、`wbc_generic_value_struct` 1/1、`generic_value_struct` 2/2；`OwnedOptionList.test.wang` VM/native 5/5、`wbc_owned_option_list` 1/1、`OwnedOptionQueue.test.wang` VM/native 2/2、`wbc_owned_queue` 1/1、`OwnedOptionMap.test.wang` VM/native 2/2、`wbc_owned_map` 1/1、`OwnedOptionSet.test.wang` VM/native 2/2、`wbc_owned_set` 1/1、`OwnedOptionArray.test.wang` VM/native 2/2、`wbc_owned_array` 1/1、`owned_storage` 2/2；`fast-check -Batch` 6/6（`build/fast-check/20261227-054814.log`，stdlib 4326/1 skipped、tests 52461/3 skipped、examples 49/1 skipped）；`examples/Async.wang`/`SyncCalls.wang` VM/native 输出对拍通过、`foundation` 11/11、`language` 55/55；`cargo test -p wang-core --test payload_enums`: 5/5；`cargo test -p wang-core --lib hybrid::image::tests`: 7/7；`cargo test -p wang-core --lib`: 486 passed, 0 failed, 3 ignored。

## [1.0.4] - 2026-12-26

### Release
- 已发布 `v1.0.4`（提交 `91b3d877`）：Release 工作流 `51953233589` 全部成功（version、Release gates、editors/packages、6 平台构建、Draft Release）；15 个资产，`SHA256SUMS` 14/14 校验通过；macOS arm64 与 Kiri Linux x64 资产实跑 `wang 1.0.4`/`Hello.wang` 通过；`site/releases.json` 已同步。
- Kiri Stable 在 `77c0adf8` 通过：VM 串行/并行 `56877 passed, 2 skipped, 0 failed`；native `56877 passed, 0 failed, 0 unsupported`；`matched: true`（证据 `build/local-ci/kiri/77c0adf8f45150ec37d1a0c09a5b5c84a46dc3c8/.../result.json`）。

### Added
- 新增标量 `Option.Filter(value, predicate)`：仅 `Some` 调用具名同步 `bool` 谓词，真保留原 `Some`、假返回 `None`，`None` 不调用回调；VM/WBC/native AOT 结果一致，错误操作数/回调返回类型在检查期拒绝。

### Fixed
- 原生播放器在启动和热替换前检查目标，拒绝错误平台且保留旧版本。WBC 支持 WNGR1 记录导入导出，未提交的热更新不会执行宿主回调。
- Windows hosted MSVC 后台编译隐藏命令行窗口。Windows 验收默认只开一个 Cargo 任务。
- 修复 WBC 与 VM/AOT 的求值顺序差异：`Result.UnwrapOr`/`Result.ErrorOr`/`Option.UnwrapOr` 的回退参数在 WBC 寄存器 lowering 中先于分支 eager 求值（先 receiver 后 fallback），与 AST VM/native AOT 一致；`Option.OrElse` 仍只对 `None` 惰性调用回调。
- WBC 加载期验证收紧：`LoadedLib::from_image` 现要求实际 safepoint 集合（跨边界调用/抛出/任务启动/异常处理器入口与清理 PC）与栈图完全一致，缺失、多余、重复与非 safepoint 条目均在安装前拒绝；并校验异常处理器 catch 类型存在于镜像类型表。
- WBC program 异常表/resume 表现在按真实方法代码校验 try/handler/cleanup/await PC 边界、resume 寄存器槽位与 exception_table 下标，越界/悬空引用在安装前返回 `BadImage`。

### Changed
- 版本号同步为 `1.0.4`（Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo` 测试、README/安装文档/i18n/OpenIDEA 指引），重建 Win64 `runtime-types-x64-windows.obj`。
- 更新 `docs/language-reference.md`（`Option.Filter`）、`docs/wbc-full-runtime-target.md`（加载期校验）、`docs/foundation.md`/capability 摘要与 `openspec/changes/wbc-load-verification-and-option-filter/`。

### Audits
- `cargo test -p wang-core --lib hybrid::` 170/170；WBC CLI 套件（dynamic_channel/examples_corpus/mock/net/ownership/sys_dominance/sys_server/view_generation/option_combinators）全绿。
- `tests/OptionCombinators.test.wang` VM 8/8、`--strict --native` 8/8；`option_combinators` 2/2；`wbc_option_combinators` 1/1；native 可执行文件运行通过。

## [1.0.3] - 2026-12-26

### Release
- 已发布 `v1.0.3`（提交 `f203d059`）：Release 工作流 `51944729907` 全部成功（version、Release gates、editors/packages、6 平台构建、Draft Release）；15 个资产，`SHA256SUMS` 14/14 校验通过；macOS arm64 与 Kiri Linux x64 资产实跑 `wang 1.0.3`/`Hello.wang` 通过；`site/releases.json` 已同步。
- Kiri Stable 在 `1bed9f49` 通过：VM 串行/并行 `56875 passed, 2 skipped, 0 failed`；native `56875 passed, 0 failed, 0 unsupported`；`matched: true`（证据 `build/local-ci/kiri/1bed9f4918f39b9119c87e495dc7c1679ebcc4b8/.../result.json`）。

### Added
- `Option.IsSome` / `Option.IsNone` / `Option.UnwrapOr` 与命名同步函数回调组合子 `Option.Map` / `Option.AndThen` / `Option.OrElse`：仅支持既有内联标量载荷，`None`/`Some` 路径按语义短路回调，不引入堆包装；VM、WBC 与 native AOT 共享同一受检 IR，非法操作数或回调布局在检查期拒绝。
- `wang stable-symbols --json` 新增 `schemas` 数组：把 `@WangSchema` / `@WangRecord` 显式声明统一为包限定持久身份（`wsch1:` SchemaId + `wfld1:` FieldId），跨包版本/类改名/字段重排稳定并保留墓碑字段编号；原 `symbols` 协议不变。
- `WANGWBC1` 可选 section 13 携带上述 schema/字段身份（仅在包声明 `[package].stable_id` 时写入），`Lib2Image::decode` 校验后暴露 `schema_identities`；无 `stable_id` 不合成身份。

### Changed
- 版本号同步为 `1.0.3`（Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo` 测试、README/安装文档/i18n 版本标记与 OpenIDEA 市场指引），重建 Win64 `runtime-types-x64-windows.obj` 以匹配运行时版本字符串。
- 更新语言参考 §7.8、`docs/stable-symbols.md`、`docs/wbc-full-runtime-target.md`、`docs/foundation.md`、`docs/agent-cli.md` 与 capability 摘要，登记 Option 组合子、SchemaId/FieldId 与 WBC section 13 边界。

### Audits
- `cargo test -p wang-core --test option_combinators` 2/2；`cargo test -p wang-cli --test wbc_option_combinators` 1/1；`tests/OptionCombinators.test.wang` VM 4/4 与 `--strict --native` 4/4；生成的 native 可执行文件运行通过。
- `cargo test -p wang-cli --test stable_symbols` 5/5；`cargo test -p wang-core --test wbc_schema_identity` 2/2；container section 13 roundtrip/invalid 1/1；`f4_stable_field_ids` 4/4；`build_lib2_format` 11/11。

## [1.0.2] - 2026-12-26

### Release
- 补丁发布，取代 `v1.0.1`（其 Release 工作流因 wasm32 与 MSVC `#pragma` 失败且无资产）：已发布 `v1.0.2`（提交 `8a05566f`），Release 工作流 `51935460200` 全部成功并产出 15 个资产；SHA256SUMS 14/14 校验通过，macOS arm64 与 Kiri Linux x64 资产实跑通过。
- 发布前按 2026-12-26 新硬门禁完成 34/34 内置标准库 `partial` 清零与跨平台屏蔽/宿主桥接矩阵。
- 标准库收口：`fs` POSIX `flock` 跨进程锁 + `Host::sys_fs_bridge` 宿主 VFS；`io` `r/w/a` 契约、有序 gather/scatter、watch 轮询、同步 async_*；`os` locale 宿主/环境注入契约；`server` 线程化全契约；Web/引擎按 [docs/platform-capabilities.md](docs/platform-capabilities.md) 桥接或屏蔽。证据见 [docs/change-records.md](docs/change-records.md) 与 `libraries/libraries.json`（34/34 implemented；本地 VM 4326/1 skip、native 4326/0 unsupported）。

### Added
- 原生 `wang changelog [--version VERSION] [--all] [--json]`：默认输出当前版本可读发布说明，`--json` 输出 `wang-changelog/1` 结构化文档，供 Agent 和人类共用同一份受版本控制的日志。
- 新增 `CHANGELOG.md`、[docs/change-records.md](docs/change-records.md) 变更/改革/审核台账与 [docs/agent-cli.md](docs/agent-cli.md) Agent 查询索引；`AGENTS.md` 与 `docs/developer-gates.md` 要求行为改动同步更新日志、台账、规格、文档与测试。
- 新增 [docs/openidea-marketplace.md](docs/openidea-marketplace.md)：记录 OpenIDEA 插件发布/收录流程、需要的账号登录与发布者签名步骤，以及 OpenIDEA 插件 WebAssembly 由 Rust 胶水层向 Wang 编写迁移的能力缺口。
- 新增 [docs/agent-cli.md](docs/agent-cli.md)：索引面向 Agent/CI 的只读 JSON 查询、退出码/协议约定与人类可读默认入口。
- OpenIDEA 独立仓库 [neko233-com/wang-openidea](https://github.com/neko233-com/wang-openidea) 新增 Wang 解析器实时语法诊断（稳定诊断码 + UTF-16 范围，支持 `.script.wang`），主仓子模块指针更新到新提交。
- 标准库全量收口：34 个内置包全部 `implemented`；`fs` 增加 POSIX 跨进程 `flock` 锁与 `Host::sys_fs_bridge` 宿主 VFS 注入；`io` 明确 `r/w/a`（`rw` 显式拒绝）、有序 gather/scatter、同步 `async_*` 与轮询 watch 契约；`os` 明确 locale 宿主/环境注入契约；`server` 完成线程化与跨平台契约。
- 普通 `wang check` 增加 `@WangSymbol` 形态校验，与持久符号身份规格对齐。

### Changed
- 版本号同步为 `1.0.2`（Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo` 测试、README、安装文档与 Win64 运行时资产）。
- 更新 `editors/README.md` 与 `docs/editor-plugins.md` 的 OpenIDEA 能力描述；`fast-check.ps1 -Paths` 支持逗号分隔路径；全部 `docs/i18n/README-*.md` 版本标记同步到 `1.0.2`。

### Fixed
- 修复 Windows MSVC 构建失败：`crates/wang-aot/src/runtime_types.c` 的 `#pragma intrinsic` 从函数体移到文件作用域（MSVC `C2156`），并重建 Win64 runtime-types 对象。
- 修复 `wasm32-unknown-unknown` 下 `wang-core` 编译失败：按目标平台隔离 `NetRegistry` 字段、宿主字段与 `Net.*`/`Websocket*` 分发（`Net.*` 在 wasm 仍显式不可用），使 `editors / packages` 可继续构建。
- 修复 Git 隔离单测并行修改 `WANG_HOME` 的竞态（串行化环境变量测试，保持常规并行单测）。
- 文档同步：`@WangSymbol` 校验状态与持久身份说明。

### Audits
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`：6/6 通过（format、cargo check/test all-targets、stdlib/tests/examples）；记录见 `docs/change-records.md`。
- OpenIDEA 插件独立仓库：`cargo test` 3/3 通过（含新诊断用例），`cargo build --release --target wasm32-wasip2` 成功产出 `wang_openidea.wasm`（约 1.4 MB，本地验证，未上架）。
- `v1.0.1` 发布失败原因与修复已归档；本版本的 Kiri Stable 与 Release 验收结果记录在 `docs/change-records.md`。

## [1.0.1] - 2026-12-26

### Release
- 已创建并推送标签 `v1.0.1`，但 Release 工作流的 `editors / packages` 在 `wasm32-unknown-unknown` 编译 `wang-core` 时失败（`crate::net::NetRegistry` 字段未按目标隔离），因此没有发布任何 release 资产；本版本被 `1.0.2` 取代。标签保留作历史追溯，不覆盖已发布资产（本版本未发布）。

### Added
- WBC 全语言 lowering 扩展：泛型类单态化、float32 值结构字段打印、动态 `Channel.TryReceive` 与 `any` 转换、`Rc`/`Arc`/`Weak`/`Arena` 所有权、窄整数文本插值、类型化全局、`Mock.*`/`Net.*`/`Websocket*`/`Http.*`/`Sys.*` 宿主调用与标量返回、可变未注解整数局部变量；寄存器帧扩到 256 并支持作用域寄存器回收。
- WBC 加载期生成并验证精确 safepoint 栈图；安装/激活库前先验证字节码；注解标量图缓存与普通分发隔离。
- 命名函数不可变别名可调用/传递；`@Specialize` 同类型整数特化支持 `+ - * / %`。
- 持久符号与 schema 身份文档对齐；`@WangSymbol` 校验需求记录（普通 check 校验在 1.0.2 完成）。
- 包管理与热更：`wang update` 受管安装/回滚；安装脚本支持回滚别名与 pwsh 回退；根 `wang.lock` 带冲突保护原子发布。
- F04 Git 获取加固与准入边界（排除源拒绝、传输策略），并新增本地回环 TLS smart-HTTP HTTPS 夹具测试。
- 视图与内存：`MemView` 后备 generation 失效检查贯穿 VM/WBC/AOT，陈旧视图 trap 与 VM 对齐。
- 原生 AOT：宿主 native SIMD 归约与 packed list、`Crypto.Sha512`、`Time.NowUs`、共享 xorshift `Random` 内建、`Io.ReadAllStdin`、`Io.ReadChunk(max)`、`FsSetRoot` 拓宽/迁移、glibc `dlopen` 动态链接修复、可移植 trap 源行、musl `Runtime.Platform` 修复、零工具链 Linux 交叉链接与 Zig 0.14.1 固定。
- 新增 `scripts/fast-check.ps1` 与批量扫描/增量快验证工作规则；新增 `scripts/verify-kiri` 相关固定工具链改进。
- 标准库审计与覆盖补齐（34 个内置包核对；用例增量见测试套件）。

### Changed
- 版本号同步为 `1.0.1`；`wang build-bin --backend vm` 等文档口径统一为 WBC 包。
- 分阶段 push 与仅补丁版本发布规则写入贡献协议；中版本/大版本仍需用户确认。

### Fixed
- 原生播放器在启动和热替换前检查目标，拒绝错误平台且保留旧版本。WBC 支持 WNGR1 记录导入导出，未提交的热更新不会执行宿主回调。
- Windows hosted MSVC 后台编译隐藏命令行窗口。Windows 验收默认只开一个 Cargo 任务。
- 修复 WBC 注解图缓存污染、WBC 分支下 `Sys.*` 操作名支配、WBC 可变局部整数 lowering 等问题。
- 修复 `RuntimeInfo` 版本断言、Win64 runtime-types 资产标记、Kiri 交叉构建 BSS/工具链、Windows MSVC cfg 与 git NUL 配置、Arc 计数竞态测试等。

### Audits
- 内置标准库逐项审计与缺口补齐；`PLAN.md` 重新审核；`docs/foundation.md` 能力范围同步。
- 本地 fast-check、`verify-kiri`（`adba18a3` 上 VM 串行/并行 56871 passed, 2 skipped；native 56871 passed, 0 unsupported）通过；GitHub Release 失败留证。

## [1.0.0] - 2026-12-22

### Release
- 首个正式 `1.0.0` 发布线；线上发布与本地 macOS 打包证据见 [EVIDENCE.md](EVIDENCE.md) 与 `build/local-ci/kiri`。

### Added
- 语言与运行时基座：解释器语义基准、Cranelift 原生 AOT、`WANGWBC1` / `wanglib/1` / `wbc/1` 混合 AOT/WBC 热更容器、无 tracing GC 的显式所有权模型（`rc`/`arc`/`weak`/`arena`）、统一 `Result`/`Panic` 错误模型。
- 类型与布局：Go 风格全称类型（`int`/`int64`/`float64`/`byte`/`string`/`bool`）、`;` 字段、值结构/POD 布局、固定数组、float32x4/int32x4、泛型容器、注解/反射、接口与模块裁剪。
- 工具链：`wang check`/`run`/`test`（VM/native）/`build`/`build-bin`/`build-lib`、WBC 包、Git 包管理与锁、工作区、任务运行器、嵌入 C ABI v2、profiler/analysis、`wang editor` 单文档语义服务、编辑器插件与 TypeScript Wasm API。
- 标准库：34 个内置包（含 fs/os/io/sync/network/server/json/yaml/binary/decimal/bigint/utf8/uri/baseenc/checksum/zlib/logging 等）与官方外部库目录。
- 发行：Windows MSI（x64/ARM64）、Linux 静态 musl（x64/ARM64）、macOS（x64/ARM64）打包与安装脚本。

### Changed
- 废弃并物理删除旧 `WANGLIB\x01/\x02` 源码归档与 `--format` 参数；`WANGWBC1` 成为唯一生产与热更格式。
- 类型名只接受 Go 风格全称，字段分隔符只接受 `;`；不保留历史兼容层。

### Audits
- 1.0.0 发布门禁证据与全量验证记录：见 [EVIDENCE.md](EVIDENCE.md)、[docs/foundation.md](docs/foundation.md)、`openspec/changes/*/verification.md`。

## [0.1.0] - 2026-12-06

### Added
- 首个公开初始发布：语言运行时、工具链与分发站点基座；后续 1.0.0 稳定线在其上重构，详细历史提交见 Git 历史与 [EVIDENCE.md](EVIDENCE.md)。
