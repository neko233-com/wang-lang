# Wang 测试运行器

## 只读测试清单

```powershell
wang test . --list --json
wang test tests/conformance codec_sha256_050 --group codec --list --json
wang test examples/Tests.test.wang --list
```

`--list` 逐文件加载并做正式语义检查，然后复用 VM 的反射发现规则。不会实例化 VM、执行全局初始化、入口、钩子或测试。默认输出缩进 JSON，`--json` 改为单行。不同于仅枚举文件的 `--list-groups`，本命令可检查测试函数签名、过滤函数名、读取 `--profile` 并解释预期跳过；不验证实际运行或 native 支持。

- `wang-tests/1`：`ok` 为是否成功；`host` 是当前平台。成功时 `files` 为选中文件数，`total = runnable + skipped`，允许零用例。失败时退出非零，`diagnostics` 提供错误，不返回半份结果。
- `tests[]` 按文件发现顺序、函数名和模块号排序。`file` 是相对 PATH 的入口文件路径（单文件为文件名），`group` 是叶组，`function` 是函数名，`module` 只在当前文件的检查图内有效。不同测试文件中的同名函数不会合并。`platform` 为要求的宿主或 null；`skip_reason` 取 null、`platform`、`skip` 或 `ignore`，平台不匹配优先。普通有参、无函数体用例按运行器行为单列到 `excluded[]`（含 `reason`），不计入总数。
- 不能与 `--list-groups`、`--all`、`--native`、`--strict`、`-j`、`-q`、`-v` 共用。单独 `wang test --json` 或其他参数冲突由 CLI 解析器拒绝，不输出查询文档。回归：`cargo test -p wang-cli --test test_list`。

用 [Wang 测试清单对比工具](../tools/test-plan/README.md) 检查同一选区的两次发现结果：`wang run tools/test-plan -- --baseline before.json after.json`。即使总数未变，也会列出消失、跳过、平台不符或签名被排除的原有可运行项。仅比较清单，不执行用例。

## 执行与分组

本机 `wang test` 的测试主线程和工作线程都遵守 `Time.SleepMs`。测量间隔请用 `Time.NowUs()`。根测试的 `Time.NowMs()` 保持隔离的测试时钟。输出捕获、浏览器协作式调度与嵌入方的 `BufferHost` 行为保持不变。

系统专用的 `@Test` 函数可附一个 `@Platform("windows")`、`@Platform("linux")` 或 `@Platform("macos")`。匹配的是执行测试的宿主，不是编译目标。文件仍要通过检查；不匹配时 VM 报告 skipped，native 不生成测试入口。拼写错误、重复标注和 `--strict` 下零执行均返回非零。示例见 `crates/wang-core/stdlib/tests/PtrCall.test.wang`：只有调用 kernel32 的用例限于 Windows。

每个文件是一个叶组，目录是父组，每个无参 `@Test fn` 是一条独立用例。例如在 `tests/conformance` 下，`codec` 包括 `codec/sha1` 和 `codec/sha256` 等子组；后者对应 `codec/sha256.test.wang`。不需要额外注册。父组按路径段匹配，`math` 不匹配 `math2`。

```powershell
wang test tests/conformance --list-groups
wang test tests/conformance --group codec --strict -q -j 8
wang test tests/conformance codec_sha256_050 --group codec/sha256 --strict
wang test . --group tests/conformance/math --native -v --strict -j 8
wang test . --strict -q -j 8
```

- 使用 `wang test PATH Name --exact --strict` 精确重跑（区分大小写，必须提供函数名）；不使用 `--exact` 时仍按子串筛选。同一入口的检查图中多个模块声明相同精确测试名时明确拒绝，不任选其一；不同文件可选择相同名称。`--list` 与全部执行模式统一规则，执行 JSON 通过 `exact` 字段记录匹配方式。严格模式拒绝所选无效测试签名，即使其他用例可运行；该文件不执行，其他独立文件继续。非严格仍在清单中单列无效签名。
- 组名相对 PATH，不带 `.test.wang`；组内可再按函数名**子串**过滤。列组只发现文件，不运行钩子、编译或执行用例。未知组报错。目录遍历不跟随内部符号链接、Windows 重解析点或生成目录。显式单文件另行处理。
- `--strict` 拒绝零条可执行用例或任何原生 unsupported 文件。语法、构建、断言、子进程非零退出、结果缺失或重复始终失败。默认模式仍允许空集合和原生 unsupported；不要以默认退出码作为完整覆盖证明。VM 计入显式 skip；native 不生成这些入口。
- 多文件按文件并行，单文件 VM 按用例并行。工作线程上限为 256，默认 4。VM 复用只读编译结果，每例新建 VM。含 `Sys.OsSetCwd` 的程序独占工作目录，结束后恢复；其他文件、网络端口、时间、外部服务仍需自行隔离。并行不保证完成次序，正常结果按路径稳定输出。用 `-q` 抑制正常明细；用 `-v` 查看输出。
- `--result-json`（VM）输出单份 `wang-tests-result/1`，不执行项目生命周期钩子或程序入口。与文本 VM 一致遵守 `Time.SleepMs`、每条用例独立 VM 和工作目录恢复；`--strict` 在选择为空或全部跳过时返回非零并保留结构化诊断，非严格仍允许零执行。该模式和 WBC 的 `-j` 是文件级并行（最多 8 个工作线程），文件内用例按名称与模块号稳定执行；不等同于文本 VM 的单文件多用例并行。
- 原生每个文件单独编译成一个测试程序，文件内串行，逐例重新初始化全局槽。临时目录按进程与序号排他创建，成功清理、运行失败保留并打印路径。不会按镜像名终止其他进程。单例超时、自动 fixture、标签表达式仍为 [planned]。
- 原生测试从每例全局初始化开始记录首次失败。同步调用链中的断言、Panic、除零或越界等受检失败会跳过后续操作，完成已初始化局部资源的清理，再执行同文件下一例；初始化失败时不进入用例正文。该机制不隔离系统崩溃、死循环或后台任务。

在已发现的多项目工作区中，`wang test --all` 的每个成员只发现自己的测试文件，不递归进入另一个成员。VM、native 与 `--list-groups` 共用该选集；组路径仍相对当前成员。若父成员未选中自有用例，`--all --strict` 会记录该成员失败，仍继续执行子成员。显式单文件、普通目录递归和只读 `--list --json` 不变。

WBC result JSON uses existing diagnostic fields for machine-readable failure categories:
`E_WBC_TEST_CHILD` (nonzero child exit), `E_WBC_TEST_CAPTURE` (capture/supervision failure),
`E_WBC_TEST_EXPORT` (missing exact export), `E_WBC_TEST_PREPARE` (preparation failure),
or `E_WBC_INCOMPLETE` (unsupported checked image). Failure diagnostics include a bounded
8 KiB captured child stderr note when available, explicitly untrusted context; it does not determine
success or failure. The existing combined bounded `output` field is preserved.

### Bounded streaming result receipts

Use wang test ROOT --result-jsonl --strict -j 4 (optional --wbc) for large file
sets. The opt-in wang-tests-jsonl/1 header declares completion order and the
stable portable ROOT-relative file identity. Each file receipt contains its
existing checked case results; a final summary with complete=true, ok=true
and successful process exit is required for success. A truncated stream,
failed writer or absent summary is not a passing run. Worker count is bounded
to 8 and a bounded synchronous result channel applies writer backpressure.
Memory is bounded by in-flight file reports, not all suite reports; a single
very large file still retains that file's case rows, and numeric module
handles are not cross-build case IDs. Direct VM test stdout/stderr capture each
stops at 1 MiB and marks the test failed with E_TEST_OUTPUT_LIMIT rather than
passing truncated output. Worker-side native host capture and per-case
streaming are separate planned boundaries.

### 只读增量测试计划

`wang test ROOT --list --json --affected --changed Shared.wang --changed Tests/Unit.test.wang` emits `wang-tests-affected/1`, with stable selected/unselected file rows, reasons, matching runnable and skipped counts, and explicit fallback. Changed paths must be relative to ROOT (the parent for a single test file); include every change. The checked current source graph and ordinary test-entry loader are reused; no lifecycle hook or test is executed. Missing/deleted/unrecognized source, resource/manifest/lock/policy changes, aliases or outside paths select the full catalog within the requested scope. Tests with unknown/dynamic runtime authority are conservatively included. `--group`, positional name filter and `--exact` retain their ordinary selection semantics; workspace member/all planning is not yet supported. This is not historical coverage proof: compare baseline inventory using the existing tools/test-plan workflow, and run a full suite before a release.

### Windows x64 原生测试文件的进程归属

```pwsh
wang test . --group tests/conformance/math --native --strict --native-timeout-ms 30000 -j 2
```

每个原生测试文件在独立的 Windows Job 中运行，连同它创建的子进程一起回收。需要 Windows 支持在创建进程时指定 Job，且外层宿主允许嵌套；不满足时明确报告文件错误，不会退回无监管执行。不要用原生测试启动需要在测试结束后继续运行的服务。

Windows x64 原生测试**默认每个文件生成的程序最多执行 60 秒**，从恢复主线程开始。所有用例共用这一上限，不包括排队、编译和项目钩子，输出不会续期。用正整数 `--native-timeout-ms` 覆盖；该参数不能与 `--list` 或 `--list-groups` 组合。单个原生程序的 stdout、stderr 各保留最多 1 MiB，超过任一上限立即将文件判为基础设施错误，再有界回收其 Job。VM、其它平台和运行单独生成的程序不受影响。

超时、输出超限、程序退出后仍有子进程、输出捕获不完整或退出码与结果不符时，该文件整体报错，命令退出非零。保留有界输出前缀及其中的原始诊断，不把片段计为用例成功或失败；其余文件继续执行。需要排查时查看诊断中的失败产物目录。上限针对单个原生测试文件，不是整个测试组的输出总额；进程回收也不代表程序内部异步任务均已正常收尾。

### Mac / Linux 原生测试进程监督

当前原生测试每个文件默认执行限时 60 秒（可用 `--native-timeout-ms` 指定正整数毫秒），计时不含排队、前端或 AOT 构建；stdout、stderr 各保留最多 1 MiB。Unix WBC 也用同一有界捕获器，但仍为每个用例单独执行并保留 `--wbc-timeout-ms`。运行器创建自己专属的进程组，先确认未回收的直属子进程身份，只终止该组，且不等待未关闭的子进程管道。超时、超限、未完整捕获、退出异常或状态与完整有序运行时结果不一致均视为文件/用例基础设施错误，不把部分输出当成功。该机制不是不可信代码沙箱，也不保证脱离该进程组的外部进程、系统不可中断等待或硬件故障能够被回收。Windows Job 路径仍保留。

### 当前主平台异步、Mock 与流式结果实证

测试根任务结束前必须收尾所有已启动的任务。独立根任务失败但未通过 `Join`、`await` 或实际已失败的 `IsFailed` 观察时，测试报告 `E_TEST_UNOBSERVED_TASK` 并失败；不是从 stderr 文本猜测。已处理的失败不会误判。原生测试结果行在真实 root drain 之后发布。当前 Mac stock0 精确编译器 `1975465df82c77aa5a1f0f45088ec0c3f355f11a955b85b089da4dc1e821930b` 的五种独立用例在 VM/WBC/native 均得到 3 pass / 2 fail，其中未观察失败和 await 后失败正确拒绝。WBC 协作输出经单一有界写入 owner，错误经 root/test drain 传播；不允许任意阻塞调用。

Mock 保留布尔、带符号整数和字符串的类型，拒绝错误读取、缺失键以及不受支持的 erased/引用值。主平台真实 native 65 键增长和两个已 join worker 的 70 键更新、清空隔离、旧字符串独立保留均已通过；WBC 布尔/整数错型与清空也有实际证据。结构化/JSONL 试验中有界慢写入、截断前缀不冒充成功、文件精确身份及最终失败汇总均通过；无遥测吞吐量承诺，也不是非主平台的执行资格。

## 内置包与 Rust 回归（2026-12-13，Windows x64）

`crates/wang-core/stdlib/tests` 下有 37 个文件、4,023 条用例（119 条手写，3,904 条生成）。包括十个内置包与同目录的语言原语回归，不代表 4,023 种 API。文件名和同名子目录属于同一包组，例如 `--group cron` 同时运行 `cron.test.wang` 和 `cron/*.test.wang`。生成测试标记为 `linguist-generated`，不计作独立项目采用证据。

| 生成组 | 用例 | 对照方式 |
|---|---:|---|
| cli | 768 | ANSI 去色、中文填充、进度上下界 |
| cron | 768 | 时区、日期与星期的或关系、步长与下一分钟 |
| datetime | 512 | .NET 日期和时区、负时间戳、时长取整 |
| server | 768 | 小端字节序、帧长与边界整数 |
| sync | 512 | CAS 成败、原子加减返回值与最终值 |
| stopwatch | 256 | 四种操作的全部四步序列，逐步验证运行状态 |
| fs | 256 | 路径深度、回退层数、点段消解与幂等性 |
| io | 64 | 8 个偏移与 8 个读取上限，含 EOF 和 0 |

`os` 单独使用手写断言验证参数快照、工作目录及单调时钟，不把依赖机器状态的结果写死。流式文件测试只构造一次 64 KiB 数据块，仍实际写入并按块比对 8 MiB，另查负值、零及超过 1 MiB 的读取请求。更新向量时运行下列生成命令并去掉 `-Check`；不要手改生成文件。

```powershell
pwsh -NoProfile -File scripts/generate-builtin-tests.ps1 -Check
wang task test-builtin
wang test crates/wang-core/stdlib/tests --group fs/segments --strict -j 8
wang test crates/wang-core/stdlib/tests --native --strict -q -j 8
cargo test -p wang-core --test format_matrix --test lex_contracts --test package_contracts
```

Rust 三组共 363 条测试：244 条格式化（28 组语法 × 8 种布局、4 条定向回归、16 条非法输入），69 条 UTF-8 词法范围与 JSON 诊断，50 条内置包契约（10 包 × 直接导入、别名、归档运行、禁用策略、未知成员）。格式化检查在输入与输出都解析，核对预期文本，再执行一次验证幂等。CI 对这三个测试文件和格式化器本身强制 rustfmt；全仓 Rust 格式检查仍仅提示。

## 51,968 条跨后端回归

14 个父组、83 个叶组。原有 43 × 256 条，新增 40 × 1,024 条。每个向量有独立的 `@Test fn`、失败位置和预期结果。不是 51,968 种语言特性，也不是覆盖率百分比。生成器用 .NET 和独立公式求值，拒绝同组相同测试体；验证器拒绝重名、缺例、多例、错组或过期文件。生成代码标记为 linguist-generated，不用作独立采用证据。

当前正式 VM、WBC 和支持的 stock native 后端共享此语料；不得重复累计。历史 C11 子集编译器门禁已移除，不再执行或计当前验收。CLI 入口的六组黄金用例使用 `scripts/verify-cli-goldens.ps1`，要求显式 `CWANG=0` 和现有正式编译器。

| 新增组 | 场景 | 例数 |
|---|---|---:|
| grid | 全组合符号、短路保护零除、宽整数、交换和舍入 | 8,192 |
| loops | 嵌套、break/continue、欧几里得算法及零输入 | 4,096 |
| structures | 键相等/不同、别名、队列和栈 | 5,120 |
| buffers | 二进制、UTF-8、切片复制及视图写穿 | 6,144 |
| ordered | 字面点号键、嵌套、重复键、删除、覆盖与 Unicode 代理对 | 6,144 |
| patterns | 重叠替换、搜索、空白、SHA-256 填充边界与 Base64 | 5,120 |
| calendar、schedule | 世纪闰年、负时间戳、跨日、ISO 星期、工作日和步长 | 6,144 |

用例名末尾两段是 32 × 32 输入网格的下标（部分用作长度、日期或偏移量）。例如 `wang test tests/conformance loops_euclid_00_31 --group loops/euclid --strict` 单独重跑零与 31 的最大公约数。修改生成器后运行 `pwsh -NoProfile -File scripts/generate-conformance.ps1` 更新语料，不要手改生成文件。

```powershell
pwsh -NoProfile -File ./scripts/generate-conformance.ps1 -Check
# Windows x64：源码检出后先构建运行时对象，再编译 CLI。
pwsh -NoProfile -File ./scripts/build-aot-runtime.ps1
cargo build --locked -p wang-cli --release
pwsh -NoProfile -File ./scripts/verify-conformance.ps1 -Wang ./target/release/wang.exe -Repeat 3
```

非 Windows 或只验 VM 时传 `-VmOnly` 并指定本机 CLI 路径。比较 `-j 1` 和 `-j 8`，计时包括启动、编译、运行和收集明细，不含生成及事后核对。重复次数不累计为覆盖。开发时可使用 `wang task conformance` 或 `wang task conformance-native`；`wang task test` 跑 Rust 和全仓 VM，`wang task test-native` 跑严格原生套件。

### Windows x64 本机实测

Release CLI、51,968 条、每种模式 3 遍中位数（毫秒），逐例核验身份和所属组：

| 后端 | 串行 | 8 线程 | 加速 |
|---|---:|---:|---:|
| VM | 3,133 | 802 | 3.91× |
| Cranelift（含编译链接） | 22,713 | 7,635 | 2.97× |

这不是全仓耗时或跨机器性能承诺。并行回归曾暴露进程工作目录竞争，现有 CLI 测试覆盖用例不自行恢复目录的情况。CI 在三系统运行 VM 向量，Windows 另验 native；配置已接入，远端 CI 尚待实跑。

## 目录格式检查

`wang format . --check` 同样不跟随目录内的链接。仅格式化遍历读取各目录自身的 `.wangformatignore`，逐行精确列出本级文件名或目录名，不是 glob，不影响测试发现。故意非法的解析器输入可以在此标记；直接传入该文件仍报告错误。

## 已安装 Git v3 应用测试（普通文件入口）

`wang test tests/nested --strict -j 1`、`--native`、`--wbc`、`--list --json`、`--result-json` 现在共用普通已安装 v3 应用的精确锁与声明图；选择真实包内 `.wang` 测试文件，而非将其作为任意单文件脚本入口。根-only v3 与子包/传递依赖均可在已有精确快照下离线测试。拒绝链接、越界、未声明依赖及篡改锁，不联网、不更新锁。显式 local workspace member、单文件 check/run、script/session/watch 不放宽。Mac arm64 实际本地 HTTPS 及公开 ORM 子包冷安装收据见 [packages.md](packages.md#installed-v3-application-test-entry-wang-1010)。没有宣布真实数据库或全平台验收。


## Scoped backend evidence and scalable WBC vectors (1.0.11 candidate)

A test has one fresh scheduler-owned bounded output capture. Direct writes and ordinary child/resumed worker output use the same per-test UTF-8 stream limits; terminal drain completes before publishing structured results. No process-wide stdout redirection. The old JSONL runner could deadlock when a worker printed while its parent joined; actual TaskLambda now passes in 2 ms, its four worker lines stay inside the case output, and ordinary non-test output remains unchanged. The separate concurrent two-file parent/child JSON and JSONL and per-stream cap controls passed.

WBC pure-vector batching is an internal optimization, never an admission fallback. A strict verified image with exact direct nullary proof, no global initializer/access, task, native/host effect or unproved call is eligible for bounded chunks of at most64 handles; fresh local host handles/frame per case. Exact ordered framed records, normal status and final completion must agree. Malformed/truncated/duplicate/timeout/abnormal child outcomes fail the chunk; other cases retain individual owned child execution. Actual candidate `1b3c7e09b5a3892d424752159b0ffa58dffbf90feb32ca9b77ac917a4ce326c9`: 1,024 Divmod cases eligible, 16 exact chunks, strict 1,024/1,024 in1.70s. This is a scoped throughput sample, not a whole-corpus benchmark.

The tracked `tests/BackendScope.json` identifies exact backend-specific refusal/nonapplicability cases only. Raw reports and exit codes are preserved; required lanes actually pass, missing/pending diagnostics are not qualified, and no arbitrary unsupported row is accepted. Source/native ordinary blocking behavior was independently verified against the WBC-only preflight assertion. Optional hosted external libc control is not a stock0 release requirement. The original WBC tests-root run stopped at its owned600s watchdog (321/399 files, 5,120 pass, 11 fail, 57 unsupported, 3 skip; 47,362 unexecuted). Precise execution fixes and generated-batch coverage are measured separately; this is not an all-backend or all-platform release gate.
