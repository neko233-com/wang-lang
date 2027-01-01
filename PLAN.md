# Wang 语言计划（2027-01-01 当前路线与历史证据）

## 当前发布基线与 1.1.1 目标（2027-01-01）

**Wang 1.1.0 已完成五个桌面目标的独立包装、范围明确的实际验收和分目标公开发行，分别绑定四个不可变产品源码，不是同源的全局完整发布。** 当前各目标从以下正式发行直接下载，精确资产、校验清单和验收收据均见对应 release：

| 已发目标 | 精确产品源码 | 公开发行及实际范围 |
|---|---|---|
| Linux x64、ARM64（静态 musl） | `76c103d5d01efbaba60bd3506e4306779b919fa8` | [v1.1.0](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0)，分别真实 Kiri guest 定向验收 |
| macOS ARM64 | `bebbe160bc9efd292821e17ca1ce5c0285b776d4` | [v1.1.0-macos-arm64](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0-macos-arm64)，本机定向验收 |
| Windows x64 MSVC | `c87ea09ebd03df72ff6949ee6a7720bfe43f50bb` | [v1.1.0-windows-x64](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0-windows-x64)，MSI 只读提取、原生关键功能，必需 Embed SDK 归档独立验明；未宣称 SDK 实跑或正常安装 |
| Windows ARM64 MSVC | `9b379f4ba28e459a861e47c5724d4df404680a78` | [v1.1.0-windows-arm64](https://github.com/neko233-com/wang-lang/releases/tag/v1.1.0-windows-arm64)，[实际原生资格 run 53111384365](https://github.com/neko233-com/wang-lang/actions/runs/53111384365)，MSI 选定载荷只读提取、AA64 真实生成物、任务/Channel、checked fallible 及九个安全语义夹具范围；33 个记录命令，32 个退出 0、1 个预期负例退出 1，不是正常安装、完整测试或直接逐符号插桩 |

**下一目标：完成可交付的 Wang 1.1.1，并将全局 GitHub Latest 推进到新版本。** 当前全局 Latest 仍为 [v1.0.10](https://github.com/neko233-com/wang-lang/releases/tag/v1.0.10)。不能将四个不同 1.1.0 源码的现有资产合并伪装成同源完整发布，也不改写历史标签。1.1.1 使用一个新的同源冻结候选，五目标独立包装、各自完成最终包短小真实验收；独立合格目标可先按规则发行，待五目标全数同源合格、必需 SDK/共享 Wasm 及完整受检资产/校验清单齐备，才公布新完整版本的全局 managed checksums、推进 Latest，并独立验证涉及变更的安装/更新路径。README 或分目标发行不意味着站点已部署。保持 CWANG=0；包装不执行功能、安装或回归测试。详见 [AGENTS.md](AGENTS.md)。

**语言核心保持纯粹。** Wang 核心只提供通用语言、运行时、所有权、并发、I/O 与计算能力；Agent/AI 应用及 ADK、模型客户端/推理、RAG/embedding/vector、游戏 TTS/语音/媒体归独立版本化的第三方或可选库。不得为特定领域新增语言内置或强制模型/推理运行时依赖；可选库仍遵守通用安全、所有权和平台边界。

分目标发行覆盖是 **5/5**，只表示 1.1.0 这些不同冻结版本已分别交付。1.1.1 尚未冻结/签收同源发行候选；正式语言必要契约仍按 [foundation](docs/foundation.md) 21 个 P0 领域逐项验收，当前同源签收分子未重核，不能从 5/5 发行或小样通过推算语言整体完成率、更不能标为 100%。下方历史版本、计划和实验证据保留用于回溯，若有旧发布日期/版本顺序口径与本节不同，以本节和当前 AGENTS 为准。

### 历史 1.0.11 发布记录（原始口径，保留）

**[1.0.11](https://github.com/neko233-com/wang-mig/releases/tag/v1.0.11) 已按用户授权分阶段公开：已公开 macOS arm64 与 Linux x64 musl 的各自实际验证包，以及同源码实际验证的 [Web Embed SDK ABI 2](https://github.com/neko233-com/wang-mig/releases/download/v1.0.11/wang-web-embed-sdk-1.0.11-wasm32-unknown-unknown.zip)（产品源码 `4491d07a`），不移动此标签，不覆盖已验证资产；全局 Latest 与默认更新仍为 [1.0.10](https://github.com/neko233-com/wang-mig/releases/tag/v1.0.10)，历史 [1.0.9](https://github.com/neko233-com/wang-mig/releases/tag/v1.0.9) 保留。后续 1.0.12 修复需独立冻结，不能把修改后源码生成的二进制混入 1.0.11。** 本次语法迁移统一使用 `const`、`var` 和逐段 PascalCase 注解。发布状态以 [GitHub Releases](https://github.com/neko233-com/wang-mig/releases) 为准。本页只把**语言本体必要缺口**列为 P0/P1；产品化、外部库、引擎和应用单列，不再混入语言阻塞项。证据入口：[EVIDENCE.md](EVIDENCE.md)、[基础契约](docs/foundation.md)、[语言参考](docs/language-reference.md)、[WBC 目标](docs/wbc-full-runtime-target.md)、`openspec/changes/*`。

## Language contract change review / 语言契约与自主扩展规则（2027-01-01）

**Compatible additive work / 非破坏性扩展自主推进。** 按用户最新规则，Wang 1.1+ 已稳定公开契约优先稳定；非破坏性功能扩展、标准库与工程生态完善，可参考 C#、Go、Rust 的成熟设计，自主规划、实现、定向验收和分阶段推送，无须逐项询问。语法变更、破坏已稳定公开语义/ABI/格式/权限或安全契约的改动，仍须先写明必要性、风险、兼容或拒绝、迁移、受影响后端和实际验收范围，经用户确认后再实施；不以本规则放宽安全门禁、扩大外部发布授权或复活废弃旧语言双语义。既有专项批准仅按原精确范围生效。

**Version gate / 版本顺序（2027-01-01）：** 既定五个桌面目标的 1.1.0 独立发行已完成，进入 1.1.1 的兼容改进、现有契约内修复和实证。保持已发 1.1.0 的源码、资产和标签原样；1.1.1 同源完整发行及全局 Latest 目标遵照上节，不因先发独立目标而降低统一发布门禁。

### 1.1.1 优先执行台账（当前，非仅网络）

以下按实际依赖阻塞和用户影响排序，允许独立工作并行。状态区分已知红项、局部已证、待重审和未实现；只在当前候选定向实证后更新完成状态，不自动把旧小样升级为全部签收。

**AOT local bytes / 局部字节所有权（2027-01-01，局部已证）**。macOS ARM64、`CWANG=0` 验证同步 SIMD 和已解析标准库 `Binary.copy` 的源与目标借用，以及 match 成功载荷的直接字节相等比较。512 次 200 KiB 复制和同缓冲重叠复制，旧开发编译器的进程峰值 RSS 为 111.28 MB，本轮为 2.23 MB。定向复核命令为 `cargo test -p wang-aot --lib -- local_bytes bytes_payload_borrow`。别名、视图、任务、返回、容器和未证调用仍走保守路径。无语法、ABI 或发行物变更。
Synchronous SIMD and checked standard-library copies can borrow fresh local bytes until scope exit. A matched result can lend its bytes to direct equality. The nine focused tests cover generated ownership operations and refusal cases. Escaping allocations and general object lifetimes remain open.

| 优先项 | 现状与下一退出条件 |
|---|---|
| P0 · Git 包解析、锁与缓存闭环 | 已知清洁缓存的递归历史依赖、锁拥有者混合本地/Git 关系及 typed cache 传播出现拒绝。先按同一精确 commit、历史 ref 可达性与锁拥有者图重现，禁止悄悄前移 branch/repin、伪造 installed slot 或扩大 hook 权限；确定性递归图、冲突/环/路径拒绝、单一 lock authority、精确历史依赖与外部本地 alias 消费的小样验收，失败不留下部分锁/缓存授权。已完成的局部源/本地路径消费证据不等于全新 Git 安装。 |
| P0 · 网络原生能力和选项一致性 | 独立现有 TLS/H2/H3 实跑不等于完整 H1 或所有 provider 配置。当前复核原生 H1（真实本地对端、请求/响应/关闭、错误、取消）、Source/WBC/native 已公开选项的同义及明确未支持拒绝，保持 stock0、信任根/name/权限与无明文/hosted 静默回退；只增加已证明的范围。 |
| P0 · Windows ARM64 原生测试监督 | 已发布 ARM64 的原生生成物、任务/Channel/fallible、安全语义夹具已定向实跑，但不宣称通用 `wang test --native` 监督器。复现并修复测试进程启动、退出码/超时/取消/输出/架构记录，真实一正一负及子进程清理；不放宽安全 PE/提供者字段、任务所有权或以 Source 模拟替代 native。 |
| P0 · AOT/所有权与资源寿命重审 | 重新核对精确当前源码与旧证据：普通逃逸对象、别名/嵌套 Rc/class 生命周期、借用 payload、失败/取消/早退和跨模块释放仍需按类型与后端证明，不能泛化私有直线/单局部已证范围。优先实际红项，保留正例、独立别名、回滚/清理，上限和拒绝；不引入 GC STW 或不安全扫描。版本化接收者 List 所有权 ABI2 已取得限定 host C/checker、私有 AOT object 与宿主 Linux x64 sanitizer 链接/生命周期实证；正常 source 仍保持 dormant/Disabled，旧签名 provider 的 `ownership_runtime.inc` 保持原始确切字节，已验证 V2 只保存于独立未引用的 `ownership_runtime_v2.inc`，旧资产与 WBC 不变，真实 stock0 目标 provider 能力、普通 class-payload/Canvas 和五目标验收仍待独立证明，见 [精确契约与证据](docs/native-collection-field-ownership-v2.md)。 |
| P0 · WBC/真异步与可扩展执行重审 | 不以局部寄存器复用、有限续体或 ADK mock WBC 调度冒充任意 WBC/async。核对当前标量/对象、闭包/泛型/虚调用、活跃寄存器上限与真实挂起/恢复、worker 有界等待、TaskGroup/Channel 背压、取消和回收；先关闭可复现缺陷，WBC2/wide spill、持久图和一般逃逸等若需改稳定格式/ABI另行审批。 |
| P1 · 工程化与标准库的可用性 | 按实际调用方推进 canonical 项目/依赖/模块名、语义 CLI、monorepo 受影响增量、确定性缓存、常用容器/IO/错误边界，并与独立 BlackEngine/Agent 生态分层。每个功能以真实消费者、最小受影响用例、版本/锁和支持边界验收，不把外部库发布量计作核心完成率。 |
| 发布门禁 · Mac 优先交叉包装与独立 handoff | 按最新用户规则，Mac ARM64 优先准备受证 Rust host/target、linker/sysroot/SDK、共享 Wasm、provider 与许可，先做有界维护者小型 preflight；未证明目标使用真正免费的标准 native runner，不伪造 MSI、GNU 替代 MSVC或缺 x64 SDK。1.1.1 版本化每目标 handoff 当前以独立设计/局部证据推进，未接入实际冻结包装前不得自动 dispatch/冒充验收。单一冻结、最多五个目标按可用资源并行、包就绪立即另行实际验收；只有同源五目标和完整真实证据/managed checksums 才推进 Latest。 |

其余语言 P0/P1 领域仍按下方规格与实际复审执行，不承诺所有候选特性都随 1.1.1 交付。既有专项 Apple 音频、typed FFI 和可见窗口+TLS 的具体审批边界保留，不从本台账自动扩张其权限。

### Owner decisions / 专项用户审批原始记录（不属于 Wang 1.1.0）

- [ ] **Apple typed audio output availability / Apple 默认音频路由：用户 22:21 明确拒绝公开 Sys builtin，改为独立库架构。** 不新增 `Sys.AudioOutputDefaultAvailability(1)` 等音频专用语言内置；高层音频编解码、设备选择、路由和播放 API 归独立 `wang-audio`、设备库及 BlackEngine 音频模块，逐层独立版本和验收。参考官方文档：[Java Sound](https://docs.oracle.com/en/java/javase/26/docs/api/java.desktop/javax/sound/sampled/AudioSystem.html) 是 JDK Java Desktop 标准库 API，不是 Java 语法/语言内置；[Go 标准库](https://pkg.go.dev/std) 与 [Rust std](https://doc.rust-lang.org/std/) 不提供同类通用音频设备库，通常交由生态库。Wang 优先类似 Go/Rust 的库边界，并参考 C#/.NET 10+ 的[基础运行时库与独立扩展包](https://learn.microsoft.com/en-us/dotnet/standard/runtime-libraries-overview)、[NuGet 版本化库](https://learn.microsoft.com/en-us/dotnet/articles/standard/library-guidance/nuget)及 Unity 的[可选包与依赖管理](https://docs.unity.com/en-us/engine/6000.0/manual/packages-list/packages/upm-concepts)。这些是模块化参考，不引入 .NET/Unity/NuGet 运行时依赖。现有冻结 Apple ARM64 候选的已取得 provider/asset/构建证据可作为内部研究材料，已运行纯构建见证可结束，不代表音频 I/O/设备或公开接口通过；不得新增 ID、改变现有 ABI/权限或提升产品。若已验证的独立库无法在现有契约合理获得系统能力，只单列新的通用、审计过的原生能力原语和权限/拒绝/跨目标边界 PLAN，待用户明确批准后才进入 1.1.1 或后续版本；不借库名绕开语言门禁。
- [ ] **Typed runtime FFI grant / 类型化运行时外部函数授权 — APPROVED IN PRINCIPLE FOR 1.1.1 / 用户原则同意，尚未合入。** 目的为确需调用用户自带外部 ABI 的生态提供显式、受限且可审计的能力，不把任意动态库加载加入默认 stock0。拟采用精确 manifest/library SHA、规范绝对路径、显式 CLI 授权和精确标量签名：仅 macOS ARM64 的一次性 Source VM 调用，0/1 个 int32/int64/uint32/uint64 参数，同类型标量或 void 返回，精确已列入的调用约定；float、指针、借用、回调、WBC、AOT、其他平台及更广泛调用形状均未获批准，须独立 PLAN，缺授权、导出数据、权限、签名/宽度不符、借用/指针、未支持加载路径在副作用前拒绝。风险是外部进程内代码执行、路径 TOCTOU、ABI/数据符号误调、授权逃逸及默认安全回归；不承诺库本身安全。保留既有 stock0 默认拒绝、旧公开 ABI/WBC/权限边界及旧程序；新增能力必须明确 opt-in/versioned、无自动 hosted 回退，不扩大官方 stock0 依赖。验收计划：精确旧基线与新增9路径候选的独立纯构建（core libtest/CLI、无动态加载）、小型本机纯测试与已知自有标量 dylib 真实调用、签名/路径/哈希/数据导出/缺授权等负例及无残留清理；其他平台、AOT/任意指针/普通归档仍不冒充支持。用户 22:18 对确有必要的该精确受限授权方案原则同意，适用 Wang 1.1.1；但必须等五目标 1.1.0 全部已发再启动新见证、合入候选与独立版本验证，任何实质契约/权限/风险范围变化需另行用户确认。不进入 1.1.0 已冻结目标发行，目前无实跑/产品通过声明。

**BlackEngine / Surrounding ecosystem:** 不默认将相机、陀螺仪、媒体、游戏业务等领域 API 提升为语言内置；按独立模块与版本化平台适配器推进。UGC 可复用数据层（身份、schema、版本/迁移、序列化和校验契约）与本地数据服务、网络服务、商业化服务分别可选，依赖方向从适配器指向基础数据契约，离线可用、按需启用、不耦合引擎核心；真实具体能力由独立生态 PLAN/实际验收确定，不计语言完成率。

上述两项都不计正式完成率，既有独立发行资产和标签不可改写。五目标 1.1.0 已完成分目标发行；后续按原专项审批边界进入 1.1.1 独立评审、实际验收，BlackEngine 与周边库仍独立推进。

### 1.1.1 候选：可见 CPU 窗口与 TLS 同进程（Windows x64、macOS arm64）

- [ ] **[planned] Window + TLS，2027-01-01：仅授权将方案写入主线。** 未实现、未验收，不承诺随 1.1.1 发布。遵守上述版本顺序；不改 1.1.0 的源码、安装包或标签。五目标 1.1.0 发行完成后再安排实现与新功能见证，涉及安全或契约边界的变更须另行审阅。
- **需求与复现。** VPN233 等桌面应用需要主线程处理可见窗口、后台任务校验证书并接收 HTTPS 数据。1.1.0 下显式 `CWANG=0`，分别使用 `Sys.GuiCpuWindowOpen` 和 `Net.TlsClientConfig` 的最小入口可独立构建；在同一可达入口使用两者，Windows x64 与 macOS arm64 均在组合检查处被拒绝。已有离屏 GUI + Secure 不能替代可见窗口。应用不应为此拆成两个进程、降级为明文或依赖外部工具。
- **选择和打包。** [现有窗口识别](crates/wang-aot/src/win_cpu_window_stock.rs)由两平台共用。拟先分类可达导入，再按目标选择编译器自带的专用组合；只允许受检 [CPU 窗口 ABI](crates/wang-aot/src/gui_cpu_window_abi.txt) 和现有 `Net.Tls*` 的 [`wang_tls_op`](crates/wang-aot/src/secure_stock_abi.txt)，保留普通运行时的 Task、Channel、容器、文件、TCP/UDP 轮询能力。Windows 在 [PE 链接路径](crates/wang-aot/src/linker/mod.rs)核验 Win32/GDI 窗口与 TLS 的联合依赖；Apple 在 [Mach-O 路径](crates/wang-aot/src/macho_stock.rs)区分 AppKit 窗口组合与 Metal 离屏组合。分别固化来源、摘要、签名要求、导入导出、ABI 指纹和许可清单，避免重复运行时状态、符号冲突、初始化顺序或销毁竞态。
- **兼容和拒绝。** 只扩展上述两个目标的原生 AOT 组合。单窗口、单 TLS、既有离屏组合和其他目标保持原契约；未引用组合时不增加依赖。不增语法、公开 API、权限、FFI 授权或 WBC/锁格式，不把 VPN、订阅或 HTTP 业务写入运行时。错目标、缺失或损坏资产、签名或 ABI 不符、额外裸符号或混入字体、MSI、离屏 GUI、H2/H3 等未批准组合均须明确拒绝，禁止静默选择 hosted、插件或外部链接回退。
- **验收和迁移。** 两个目标分别在干净原生主机用候选安装包、`CWANG=0` 构建并实跑同一份 Wang 示例。主线程打开可见窗口并轮询、提交和回读帧，后台任务以临时信任根连接本地 TLS 服务，验证双向二进制往返及正常关闭；同时覆盖握手中刷新、调整尺寸后拒绝旧帧、错误根、主机名不符、截断、超时、取消和退出回收。回归单能力入口和以上拒绝项，保留架构、运行时清单、产物摘要、构建及实跑记录。交叉编译或离屏通过不能替代原生验收。各平台通过并正式发布后，消费方再更新精确版本锁、重编译并验证真实工作负载；旧工具链继续明确报告不支持。

## 历史发行与维护记录（2026-12-30 当时口径）

- 1.0.11 macOS arm64 已实际验证：源码/WBC/native 各 57,025 精确用例身份，870/870 原始任务完备，所有明确限定拒绝、跳过与控制匹配，无未分类项。TLS1.3、独立 H2、同栈 H3、安装/回滚/恢复、实际 Web ABI 均有独立证据。Linux x64 亦已实际编译、原生运行、独立 TLS/H2、同栈 H3、安装/回滚/恢复及指定平台 Rust 夹具（54 步均通过，独立静态 musl CLI；无 host sidecar，符合已有目标契约）。原生 provider 仍标明 experimental；五平台完整验收、默认 Latest、完整 Rust 平台矩阵、21 条 P0 正式签收均不能由此替代。独立 WangFetch 不在该 stock0 包内。同源码 Web Embed SDK 已以单独受限范围公开：[SDK 独立证据](https://github.com/neko233-com/wang-mig/releases/download/v1.0.11/wang-release-web-embed-sdk.json)，实际 Node 执行三类浏览器 bundle 和 ABI 2 WBC/UTF-8/scratch 界限/实例隔离；这不是物理浏览器、原生移动端或其他 SDK 全量验收，仍只有两个桌面目标实际公开。
- 1.0.11 Windows 最终历史验收（不可变产品源码 `4491d07a`，独立门禁 `ff8f0248`）：两架构真实 MSVC release 编译与 Cargo HardLink 复制成功，原签收文本的 LF 字节归属及 SDK 链接参数已纠正；ARM64 [run 52750544289](https://github.com/neko233-com/wang-mig/actions/runs/52750544289) 实际在 checked fallible 夹具中拒绝 `m0::assignment_worker` 的 Windows ARM64 COFF `Abs8` relocation（同旧编译器交叉生成可精确复现，下一补丁需合法目标/字面量/重定位边界证明）。x64 [run 52750554451](https://github.com/neko233-com/wang-mig/actions/runs/52750554451) 的独立 Embed SDK 签名 Rust/C ABI、31 exports 和包验证8步实际成功，但未保留可发布 SDK 字节；后续可选 foreign DLL 默认夹具在 CWANG=0 正确先拒绝外部C，预期的 CWANG=1 ABI 专用诊断不匹配，三项显式忽略未执行。两个完整桌面门禁仍均失败，无 MSI/原生 SDK 发布，不再重复1.0.11历史门禁。下一补丁 stock0 和可选 foreign-C 专用门禁要明确分离；独立已验 SDK 子产物应单独保留，不因其他桌面流程失败误标为整目标成功。
- 1.0.12 优先真实缺陷：Linux ARM64 stock ELF 空字面量零长符号（旧版空/非空实际 A/B 已复现；新修补定向 AOT 单元实际通过，真实生成 extent1/零背衬且伪造 extent0/越界仍拒绝，逻辑长度不变；新编译器对旧空/非空源实际交叉生成均为AA64静态PIE，非空产物与旧版成功对照字节一致；新 Linux ARM64 真实运行仍需验收）；普通受检不逃逸 Rc 容器/类嵌套生命周期（VM5/5、WBC1/5 的确切退役矩阵，保持合法独立 Rc.Get/Weak 别名、覆盖、嵌套及拒绝外来引用，不做无类型扫描释放）。按实际平台验证，不把未完成项标为通过。
- 下一补丁的 WBC 私有直线局部 `List<Rc<标量叶类>>` 退役阶段：新编译器 Rust 定向2/2 与 CLI target fixture 1/1；同一受检源码严格所有权、Source VM及WBC各1/1，保持独立 Get 别名并拒绝伪造/缺失归属标记、原始入口、跨映像引用、过期句柄及逃逸；异常退出清理已定向验证。精确旧1.0.11对照 WBC0/1（计数1 vs 0），新 WBC1/1。**原生同用例在旧1.0.11及前一WBC修补阶段实际0/1，现独立受检原生修补后，原始断言全部保留并加自赋值控制：严格所有权0诊断，Source/WBC/Native各1/1；旧漏掉Get独立Rc所有权及Clear退役，现按确切局部构造/操作及退出清理修复。原生Get/Set越界实际拒绝且后续输出未发生，逃逸/公开/不明来源构建及外来名义类型均拒绝，无外部工具/运行时C资产修改。** PascalCase公开函数、本地普通类Rc字段及嵌套容器尚未纳入此证明，不能把本阶段当作Config完整修复或1.0.12发行通过。
- 下一维护版字体局部实证：新增 typed `Sys.FontFaceOutline` ID930，WFO1 无缩放设计坐标轮廓，保留二次/三次曲线、复合字形、空轮廓及轮廓闭合，CBox 是控制点包围盒而非墨迹包围盒。四种 Apple arm64 stock0 含字体 profile 独立 v2 重链接/签名/导出/来源已验；实际 CLI 定向3/3（四 profile 的旧8 API、TTF/CFF、轮廓边界及外来 owner 拒绝），VM/WBC typed Unsupported、伪造能力/类型及非支持目标拒绝。4096 点/128 contour/4608 命令/129104B 上限，不扩大已有 hinted raster ppem，不含新 vector renderer、高缩放裁片、Win/Linux 字体或物理 GUI 签收。[精确契约与实证](docs/font-stock-provider.md)。1.0.11 资产不变，下一发行候选单独冻结。
- 下一维护版高缩放文字局部实证：WFR1 typed `Sys.FontFaceRasterRegion` ID931，8..512 物理像素、1..128² 目标裁片、签名 face/glyph/ppem/phase/advance，保留旧 WFM/WFS 8..64 范围。实际独立同版本 FT 整字参考比对317裁片/1,124,425逐字节alpha，真实 OFL Noto Sans/Serif 汉字中与英文字母A（96/128/256/512），synthetic TTF/CFF、奇数裁片接缝及边界/owner/旧mask/shape；实际 FT overlap 4×有界子像素与终端零长裁片修正后全精确，不做容差或位图拉伸。四 Apple stock0 含字体 profile v3 exact10 font export、重复链接签名来源和不变 notices 已验；typed CLI3/3（四 profile 实际高512 synthetic tile SHA/旧mask原样、WBC/Source Unsupported、错误类型与伪造拒绝）。 AOT stock8/8、WBC append-only ID1/1 同样实际通过；旧 WFO1 对应同一独立 selector8/8+ID1/1 也已补验。大尺寸 shaping、真实 GUI 与 Win/Linux provider 仍独立，未发布新版本。[精确证据](docs/font-stock-provider.md)。
- 下一维护版高物理尺寸 shaping：独立 typed `Sys.FontFaceShapeAtSize` ID932，以旧 WFS1 精确类型/字节/owner/UTF8/feature/排版边界和 quarter32..2048 执行；旧 `FontFaceShape` 与 WFM1 仍32..256。实际独立同版本 FT/HB 两种已持有 OFL Noto 汉/英/组合符/kerning、显式混合 script/RTL 8/64/96/128/256/512 物理42 cases/136 glyph records，全 glyph/cluster/flags/四Q6位置字段精确、WFR1 interleave/旧 cap/owner/边界。四 Apple v4 stock profile font11 来源/签名/导出/重复链接已验，typed CLI3/3四 profile 高512 synthetic WFS完整SHA/旧API与安全控制，AOT8/8及WBC append-only ID1/1实际通过。未宣称自动 bidi/fallback、物理GUI、Win/Linux字体或1.0.12已发。[精确证据](docs/font-stock-provider.md)。
- 后续独立工具链里程碑：普通项目/工作区成员/依赖声明唯一严格的 `[toolchain] wang = "<精确语言版本>"`，规范解析、版本一致性先于源码、钩子或 fetch，缓存/锁身份纳入版本；迁移现已使用的精确 `wang-toolchain.toml` sidecar 后不保留重复或浮动权威。单文件合成项目显式豁免。先完成受检边界再推广生态，不静默忽略字段。
- 后续独立 GUI provider 里程碑：当前 typed Sys.Gui API 仅受检 offscreen Apple arm64 Metal 与 Windows x64 D3D12；可见窗口、主线程事件泵、resize/DPI、输入/IME 需新增明确类型化窗口/事件句柄与生命周期、受限事件数据及 stock provider 精确 ABI/导出。保持 offscreen、实际可见物理输入、IME、字体/GPU 与平台分别验证，未支持目标在效果前拒绝，禁止把 VM 或截图测试冒充实际设备。

### AOT 临时缓冲回收 / Temporary buffer lifetimes

macOS ARM64，`CWANG=0`，同一进程内测量。独立空目录运行三个原生探针，文件探针在本目录写入专用文件，运行后移除测试目录。

- [文件回执](tests/AotFileReceiptProbe.wang) 连续加锁和解锁 32,768 次。在第 1,024 和 31,744 次循环索引处，系统堆均为 240 项、27,264 字节。只对已知同步操作的固定字段回收内部表。保留失败转换的原有顺序。动态键、外传对象和独立装箱的大整数仍有各自的生命周期。探针也记录既有差异，同一锁的第二次解锁在原生端返回失败，在解释器返回成功，两端随后均可重新获得锁。
- [字节接收者](tests/AotByteReceiverProbe.wang) 在 512 轮中反复转换 32 KiB 文本。旧版和优化版最大 RSS 为 128.27 MB 和 2.00 MB。局部文本仅在所有使用点都不会保留引用时随作用域释放。返回、保存和创建视图仍要保留所有者。
- [同步切片](tests/AotReadSliceProbe.wang) 覆盖内嵌零、非 ASCII、后续参数修改原缓冲、切片返回、摘要和文件回读。只给直接局部变量的末尾同步只读实参或字节比较右值借用临时描述符。Windows ARM64 沿用复制以遵守栈帧上限。Apple 原生路径只内联已检查的长度和字节下标操作，越界和带父级视图的访问仍由运行库处理。

上述探针不保证应用长期运行时没有残留分配。多工程热更新仍需分进程检查堆存活字节、对象数及 RSS。

本轮新增 [AotResultObserverProbe.wang](tests/AotResultObserverProbe.wang)。AOT 在读取直接调用或匹配产生的 Option、Result 后释放临时所有权。提前求值的备用表达式即使清空源列表，也必须保留先前读取的格子直到取出结果。局部变量继续持有其值，仅复制实际选中的载荷。对已证明新建且不会逃逸的文本，映射键、打印和文件属性查询可在读取后释放。文件属性的 kind 和 path 与常量比较仍在原来的控制流执行。

在 macOS ARM64 原生进程中用 `CWANG=0` 执行 1,024 次 64 KiB 范围读取，同时检查失败句柄、已保存的结果和映射键。在加入清空列表的独立反例前，对照 `f7f08aaa` 与开发版峰值 RSS 分别为 87.08 和 2.29 MB。新增反例在修复前返回错误结果，修复后整组通过。该探针只覆盖上述临时对象，应用仍需分开记录每轮存活分配和 RSS。

仅在编译器能证明不逃逸时回收本地新建字节缓冲，借用只读匹配载荷，并将只读取固定标量字段的文件查询缩短到本次调用。保留别名、未知调用、动态路径等既有通用路径。未更改语言或运行时 ABI，已有二进制需重新构建才能受益。

在 macOS arm64 以 `CWANG=0` 构建并执行 [AotBufferLifetimeProbe.wang](tests/AotBufferLifetimeProbe.wang)。每个模式独立运行一次，循环期间不换进程。使用隔离的 HOME 和临时目录，空工具搜索路径，按 `/usr/bin/time -l` 的最大 RSS 计十进制 MB。探针格式及严格所有权通过，`wang-aot` 本地缓冲、匹配载荷和文件标量的定向单元测试 12/12。对应编译器 SHA-256 为已发布对照 `dc88d44c4058109838ec7199960cabbd9400c867af90cddc46ca29cb2a273070` 与基于 `6c8aa1e7` 的开发构建 `db460830b4b1e27a4a639a8e7743a3de8992baf98afb8b8ca7aab94ac9e5dbe2`。

| Mode | Work within one process | Baseline MB | Candidate MB |
|---|---|---:|---:|
| `read` | 512 × 256 KiB range reads into a reused destination | 146.57 | 2.97 |
| `stat` | 20,000 pairs of existing and missing file queries | 64.37 | 2.20 |
| `bytes` | 512 × 256 KiB local allocations | 144.90 | 2.00 |
| `write` | 128 exclusive publications of 262,143-byte slices | 36.45 | 2.70 |

Rebuild consumers to use this internal AOT fix. These finite Mac samples cover the named operations only. General leak freedom, long-running applications, VM, WBC, other targets and release qualification remain separate checks.

### 下一发行与跨应用架构门禁（持续维护，不新增签收百分比）

- 下一版先冻结唯一源码树/版本/工具链，修复并真实验证 Linux ARM64 空字面量、Windows ARM64 checked fallible 的确切 runtime 归属（旧编译器实际 Abs8 指向 `wang_task_failure_pending`，不是通用 relocation 放行），新 ARM 受检有限 Channel loan、Arc 获取/回滚、Join/取消/失败以及安全清理的实现和真实运行校验仍为独立门禁。Windows x64 stock0 正确拒绝可选外部 C，专用 foreign-C 检查不混为默认路径；SDK 子产物独立证据保存。Mac/Linux/Win各自真实运行、安装/回滚、secure、Web SDK 与全局 Latest 单独判定，使用免费的标准 public runner，源码编译成功或私有结构镜像不能算目标已验。
- 所有应用通用生命周期：已修复的私有直线 `List<Rc<标量叶类>>` 不等于公共返回/普通类字段/嵌套容器/任意逃逸的 Rc/Weak。必须以同一名义类型、可追溯别名/独立 Get claim、覆盖/清理、拒绝伪造与外来 worker 权限为先，cooperative 本地集合读取须跨 suspend 保持同一 owner；Actor/Tween 实际仍有未支持路径。不得通过扫堆、任意释放或取消断言假装修复。
- WBC 大项目的独立架构门禁：同时活跃寄存器超256仍待受检 spill/typed slots、分块验证和稳定缓存身份；流式大对象与不可变受检句柄保持64位长度/边界、固定工作内存，禁止靠真实超大数据或粗暴上限扩大证明。并发以可挂起 owner/resource 与 bounded ready/timer/reactor、取消/失败清理、独立真实重叠和吞吐评测为准，线程数与逻辑并发数不混淆。
- 图形/媒体/工具链：原生 provider 的输入/输出、设备/会话、资源、fence/所有权和实际像素或计算读回必须统一受检；Apple WFO/WFR/WFS 与未来特定 GI Metal 只凭各自实际能力、无外部用户 C 工具，不凭 CPU 回退冒充 GPU。引擎专用算法、图像音视频/编码和网络协议优先独立纯 Wang 库，编译器只提供已验证的通用 typed GPU/buffer/流式资源/并发能力；Win/Linux 可见窗口、IME、字体/GPU 和 Android/iOS/其他平台分开验证。普通项目精确工具链版本和可重用内容地址缓存要求适用于所有应用，不能静默忽略。

## 协程优先（2026-12-29 用户硬规范）

ADK-wang 需要高逻辑并发，默认长期语义必须真正可挂起而非同步阻塞工作线程伪装协程。逻辑 pending/inflight、ready/timer/cancel、非阻塞 socket reactor、可复用 OS worker cap、阻塞适配器 cap、背压与拒绝分开。现有 WBC resumable start/resume 仍创建 OS 线程，source 普通阻塞 wait 会增 worker，native WResume 只有受检有界子集；都不是完整 M:N。先修 WBC 受检 Task-list process pin 生命周期，再实现可复用有界 coroutine ready pool 与索引化 wake/timer/cancel，再接入非阻塞真实 peer readiness 和可挂起 ADK Model/Tool/Provider。阶段门禁：实际 128 逻辑 parked/inflight、1/8/32（可行64）真实重叠、峰值 OS worker/线程数、队列/超时/取消/关闭/背压/释放、明确未支持平台；不启动真实 LLM 付费请求，不测百万线程，不宣称普通 Task.Launch 是协程。阻塞模式仅显式过渡。

## 0. 审核结论

1. **契约“已签收”是限定范围，不等于全语言完成。** 基础契约已完成的是受证子集；`wang capabilities` 中的 signed 不能外推到通用泛型、完整借用、通用异步、全部 AOT 内建或任意反射/动态入口。
2. **原计划范围过宽。** 原生代码保护（D07）、大型工程打包（D08）、54 个外部库、BlackEngine/编辑器、OTel/网站/编辑器插件等不是语言语义必要项，移到独立产品/生态轨道，不阻塞语言核心。
3. **Linux 链接口径已变更，必须更正。** `bd2822e5` 后：musl 目标与纯 glibc 程序保持 `-static`；glibc 目标在链接插件宿主（appended host）或程序引用 `wang_ptr_resolve` / `wang_ffi_resolve`（`dlopen` 路径）时改为动态链接，避免静态 glibc 再加载第二份 libc 导致 SIGSEGV。不能再写“Linux 永远 `-static`”。
4. **目录与验证分开记录。** 2026-12-27 历史内置包 34 项均为 implemented，该次逐包 VM / native / WBC 各 350 项通过，见[审计表](docs/builtin-package-audit.md)。当前 `b1baa38d` 36 个 canonical 项注册（增量 TimerWheel 单独实际，另有可选 partial TlsRaw）；此前 34 项全量历史证据不外推。外部库作为独立仓库验收。
5. **最近已落地的新能力不在旧计划中：** 原生 trap 位置可移植（`7d7f4a07`）、有界桌面文件操作/深路径/并行 HTTP 包导入/`wang-fetch`/Zlib 与 JsonWire 数字处理（`2dc64018`）、Linux glibc dlopen 链接修正（`bd2822e5`）。锁的原子发布及冲突守卫已在 `afd2521e` 落地；私有 Git 鉴权、manifest/锁校验的完整拒绝与回滚仍单独验收。

6. **最新独立阶段与证据索引：** `f3247b22` 固化[最终候选 21 P0 矩阵](docs/final-candidate-matrix.md)及只读脚本（历史 7 项复审候选；曾查明 hosted AOT SIMD 缺口为 6/15，本轮已实现同步 hosted 并 Mac 实跑，当前 9 项可复审、12 项实施缺口，非 9/21 完成（C ABI 实际 C10/10 修复源签名前置检查后列入复审，Win/Linux 同候选实跑未签收））。`6b260480` 解除最后 SoA 持久借用逃逸，34 个内置包显式 strict import 全通过；`57455f8c` 受限对齐混合宽度值记录；`c7d6ba01` 受限宽标量多 await 真挂起；`a1e0a916` 显式可达历史分支快照；`ff66de5f` / `31984c20` 原生 Linux x64 musl 独立可选 H2C / TLS1.3 ALPN H2 实跑；`719fa20b` 真实 WBC 测试入口、`75b8338f` 局部标量捕获闭包、`ec92720d` 受限热 schema DAG、`3fd4e214` 显式大资产读取，`79351c35` 原始窗口与 `1a4ce97f` 实际 Win64 COFF 防陈旧；`77ad0c48` / `0af1d295` 受限热集合与跨模块身份，`bb76d1d6` 严格签名热更新，`48d8ade9` WNGR2 有界递归快照；`04dbe12a` 完成感知 Once，`6bcff4ed` / `1bdac1c8` 普通集合方法，`45c41543` Agent 上下文复用受检图。范围、失败拒绝及剩余条件见下方对应行；外部生态和网关独立接受，不将源解释器 `--service`、可选 native 传输或单机样例当作通用生产网络/运行时签收。

### 0.1 历史进度与验收口径（1.0.11 阶段；当前口径见页首）

| 量表 | 分母 / 计算方式 | 当前证据状态 |
|---|---|---|
| 语言必要契约 | [基础契约](docs/foundation.md) 21 个 P0 领域；只计完成全部退出条件且有当前证据的领域，N/21 × 100%。 | [只读矩阵](docs/final-candidate-matrix.md)：21 项中 9 项可优先进入逐领域复审、12 项仍有明确实施缺口（C ABI 定向修复后进入复审，SIMD 原 hosted 缺口已实现且 Mac 实跑，Linux x64 同候选仍待）。当前同一冻结候选的签收数为未核实（null），百分比不可据此计算。 |
| 加分契约 | 3 个 P1 领域独立统计，不阻塞 P0。 | 保留已有局部证据；不增加语言必要契约分子。 |
| 主验与跨平台阶段 | 2026-12-30 用户最终明确：先在 Mac arm64 完成全部功能与有意义边界覆盖，最终完整主平台门禁一次；再集中完成 Win x64/ARM64、Linux x64/ARM64 musl 四个正式桌面目标真实验收，五目标全部通过才统一发布完整 1.0.11。以同一冻结候选实际桌面发布签收 P/5 计，历史 Win x64 / Linux x64 的 P/2 单独保留，不混作发布量表。 | 1.0.11 候选正式桌面完整门禁目前 0/5；Mac arm64 主平台完整门禁未签收。历史 Windows/Linux/Kiri/Mac/NEKO233 定向证据分别绑定原提交，不替代完整门禁；阶段稳定 main 可推，不是正式发布。所有未验目标不得冒充稳定二进制，不绕过五目标发布条件。 |
| 定向功能验证 | 对每个阶段公布精确提交、测试选择、实跑平台/后端、通过/失败/unsupported 与未覆盖边界。 | 详见各阶段及证据链接；不同范围的通过数不相加计算语言完成率。 |

完整签收必须能从精确提交复现正例、边界、拒绝与恢复；开发阶段只对受影响的 VM、WBC、native 后端定向验证，保留既有精确收据，不重复每批全后端/全平台门禁。每个稳定阶段按影响范围增量编译/定向验证再正常推 main，保留可复用缓存，清理该阶段临时文件与本次测试进程；全部功能齐备后才冻结候选，对 Mac 主平台完整验收一次，再统一其余四个正式桌面目标真实回归，五目标全部通过才完整发布 1.0.11，不把 Rust/musl 工具链证据替代 Wang 生成物真实运行，不依赖 GitHub Actions 预算。历史 Foshan 13/25、历史加权百分比、旧 Linux 计数仅属当时的现场，不混入当前主线分母。下方复选框含跨领域工作项，彼此重叠，不能以勾选比例作为形式契约完成率。

### 0.2 v1.0.11 补丁候选 · 历史已识别问题台账（2026-12-30，当时未冻结）

这是用户要求先修当前可复现/可预见问题、完成基础系统与验证再发正式补丁的工作清单。状态以精确后端/候选为准，不以已推源码、link-only 或旧收据冒充本候选通过；不改变 §0.1 的正式 21 P0 分母。

| 问题 | 当前状态 / 下一项退出条件 |
|---|---|
| WBC 停驻图 128 限制、隐式 range 临时、scratch 寄存器与 ABI 边界 | 定向修复公开 `f305f310`（parked graph 按 owned memory）、`932c21da`（相离 range register reuse）、`f5cff3f3`（typed scratch window packing）、`3008ef7a`（builtin-only exemption 与窗口末端校验）；`09316ec9` scoped completion owner。真实局部证据不外推通用 WBC2 或所有协程；冻结候选复验 hit/limit/overflow、拒绝和清理。 |
| WBC scalar InlineSum 词法 owner 旧归档 | 定向修复已公开 `683798a7`，该组 compiler616b2be5 实际 main VM/WBC/native2/2、旧归档1/1；冻结候选相邻旧格式拒绝及资源回收，不增加 legacy 双语义。 |
| AOT/WBC class 子对象及 Rc destructor | `207e584a` 精确有界单 owned 字段4/4；`78906c75` compiler bf10f793 stock0 Mac source4/4/native4/4，通用语料的受检 confined borrow/relay、提前 return、嵌套顶层 fresh tree、多 owned field 已获本范围 native 证明，core2/2；既有 Rc.Get 别名越过 wrapper 生存语料 source/WBC/native各1/1。其后 `be4ccfaf` 受证明 confined class tree WBC 私有 marker/owner 验证实现，CLI79a01a70 source/WBC/native 各5/5（旧4加循环），WBC archive/retirement2/2；普通逃逸类不在范围。源 VM 普通 fresh confined class 直接局部 move 新发现 22aff strict0 但3个强引用计数2≠1，`9516bf1a` 精确受检绑定转移并保留旧槽 tombstone 后 source4/4（const/var/分支/合法借用），合法 Rc.Get 别名1/1，E_MOVE_USE 负例不变；不代表 WBC/native direct move、赋值/返回类所有权。`Rc.New(new Holder{child:w.Upgrade()})` source1/1、WBC/native0/1，不能为最后 wrapper 盲释放仍活 class alias。待独立 checked typed ownership/host roots、last-strong destructor 与 exactly-once LIFO 清理；无通用/跨平台签收。 |
| TLS raw facade 安全/语义 | `8925c54a` 私有状态与实际 Mac stock TLS 定向6/6 已公开；VM/WBC raw11 typed parity 及当前冻结官方协议相邻拒绝仍待。保留同一 trust/name/无 replay、无 hosted fallback。 |
| PascalCase canonical module 与类型命名空间/诊断/工具 | `b1baa38d` canonical registry、`package:<Canonical>` 独立授权、35 个旧精确别名同一身份、同模块类型重复双位置 `E_DUPLICATE_TYPE`、qualified mismatch 与旧归档授权相容性已公开；最终 CLI4068185b 36 canonical、35 对清单逐字节一致、7 错拼写/保留名拒绝；API 1358 真声明、884 审阅双语（868 原内容不变+16 TimerWheel，6 私有 TlsRaw 移除）、474 结构，双语全部锚点和生成 guide36 精确可重复。`1d861eca` bf10f793 核心3/3及真实 CLI checked exact `lookup-type` 同名模块多结果/精确 wsym1、`import-names` 仅局部文件显式 alias 已证明直接限定调用的只读计划（哈希、冲突/过期拒绝）；`a1a781c7` 内置 direct-call preview 和具体审核后的单文件 Mac POSIX apply 实测，内部九模块 12 checked plans/135 edits，八实际 source/WBC/Mac native 选中各8/8；ByteMsg canonical emitter 定向真实生成 wire 各1/1；仍有 typed/member、三严格 apply 拒绝、script graph 拒绝和内部其余工具/旧 Git 键待验，不做全局文本替换、casefold、native authority 遮蔽、锁身份换轨。 |
| 既有 stdlib 测试文件严格所有权 | `2dc20104` 迁移九份源码 canonical 组合 strict ownership0，选中小用例三执行链各8/8；同批八历史 test-file 全文件 strict 初始5/8。精确 CLI22aff831 在隔离原文件重现 Framing2 只读借用写、Wav2 借用写/逃逸、Server4 已移动旧 owner 使用；修正**测试自身**为独立结果/原拥有者追加、独立标量 block 副本、同一 owner 重复 close，未改生产或 checker。三个完整修正版 strict ownership0，实际受影响 Framing2/Wav1/Server2（本地微型 loopback）source/WBC/Mac native 各5/5；`tests/fixtures/ServerMovedOwner.wang.txt` 单独负例复制为自有临时 .wang 后仅 `wang check --ownership`，实际 E_MOVE_USE 1 个（行1列91），不执行连接。旧 exact CLI 未保留，不能断言更早编译器全文件基线；未运行所有 stdlib 用例。后续 compiler5326b62c 独立所有权审查：Binary 借用 bytes 返回及 matcher 列表写、SoaFloat 借用类返回、CsvStream/Utf8Stream 借用列表写明确拒绝；修正四个测试文件自身为合法本地 bytes 显式共享、独立 receiver 求值顺序和 owned backing 检验、独立批与调用者追加。四个完整文件 strict ownership0；实际六个受影响 filters source/WBC/Mac native 各6/6；两个独立 `BorrowedByteReturn.wang.txt` / `BorrowedSoaReceiver.wang.txt` 只运行 strict check 负例 `E_BORROW_ESCAPE`。未修改生产、checker 或 canonical import。 |
| TimerWheel 编译器内置 | `b1baa38d` 内置 canonical `import TimerWheel;` 无 Git 依赖；独立 external `cf049b62` body SHA0da68a34，内置仅加 provenance header。精确 CLI e1490b1e explicit CWANG=0 strict ownership0、Mac source/WBC/native 各8/8；最终 naming CLI4068185b 同 body/清单，catalog/API/Agent guide 已验。不是后台 reactor、跨平台全量、生产吞吐证明。独立 Git distribution 与 ExternalTimerWheel alias 不变。 |
| CLI init/add/scaffold 事务性与模板 | `8a0c6ae3` 本地初始化和依赖编辑事务性、现有文件/锁冲突拒绝、生成插件模板 `Assert` 实测修复已公开 main；用户现用旧安装版本尚未包含此安全修复，不得宣称已安装/1.0.11 已发。实际冻结候选定向 init/add/失败回滚/模板与旧失败语料复验。 |
| Mono-repo 增量及 stock native cache | `5ae7e358` Mac 五成员六帧语义输出一致，cold syntax miss9→5、共享修改4→1（仍实际语义重查4）、失败签名与权限拒绝、恢复实际；`05b603e8` stock mode/runtime key 私有 test-store Win64 cross-codegen1/1，变更 leaf 与无关复用、warm/cold COFF/PE 字节一致，不宣称物理 Win DPAPI/执行或整体耗时。持久模块 DAG、接口变更传播、跨成员共享 native 产物及物理 gate 仍待，见 §2.4.1a。 |
| 冻结发布与 provider/SDK | `4a1a0f1e` Mac arm64 stock0 最低 macOS12（声明非物理12实测）/Darwin21 拒绝更低显式目标 `E_APPLE_STOCK_DEPLOYMENT`、伪造对象与无效跳转目标前置拒绝公开。仍须同源冻结 Apple/Windows x64/Linux x64 对应 stock0 provider/SDK/ABI 与受影响真实执行矩阵；既有 Mac 实机、Win Wine 兼容/个别物理、Linux Kiri amd64 guest、link-only 均按范围区分。统一1.0.11、源/编译器/内置 provider/产物 hash、拒绝/错误/恢复，无偷跑1、无 user SDK/CC；正式 release、安装/更新资产及文档按已有授权/流程，`5a6da936` 后 hosted release/site 为显式手动。任何未冻结或已知红项不能当可发布。 |

**2026-12-30 01:42 最终语言方向（用户硬规范）**：不为错误旧语言设计维持普通运行时、loader、API 或 wire 双语义；canonical PascalCase 内部 stdlib、生成器、脚手架、工具与受检语义全部先闭环。现有旧精确别名兼容及旧格式读者的实际收据仅为历史当前实现证据，不是新版本长期承诺或发布必需兼容项；最终普通入口应明确拒绝废弃拼写/格式，必要的显式只读迁移工具与正式运行入口隔离，不能把旧 signed lock/artifact/data 静默改写或按新语义接受。旧下游 Git repo 可在主平台验收期间独立使用精确编译器与明确迁移工具处理，不模糊改名或扩大 native capability。合法当前借用与独立对象别名语义保持。

**阶段隔离**：当前补丁先关闭上述实际问题及此次发现的相邻缺陷，WBC2 wide/sparse、大规模持久 DAG/cache/资源写入等第一等长期设计继续按 §2.4.1a 真实分阶段推进，不伪装成本补丁已经实现。语言及其内置/脚手架/语义工具优先闭合；主平台验收期间可独立分批按已验证精确编译器和 exact lock 迁移旧下游 Git 仓库，不以此替代完整正式发布。不要真的生成 GB/TB 数据，不启动百万工作线程，不以新产品功能清单掩盖当前 Bug。

## 1. P0 · 语言语义与运行时（必须闭合）

### 1.1 WBC 全语言 lowering 与差分

- [ ] 补齐 IR → WBC 的剩余语言路径：类字段/继承对象、接口虚调用、闭包/upvalue、异常表与 unwind、泛型实例化、真 async/Task/调度、跨模块和标准库绑定。
- [ ] WBC 加载期验证器补齐虚调用、异常边、泛型实参类型、跳转/栈图/常量池边界；不降低即显式失败。
- [ ] 全量差分门禁：Tour、错误、堆栈/源码位置、取消、确定性、热更状态在同语料上 VM ↔ WBC ↔ Cranelift 逐字节/逐事件一致。
- [x] `a5b0787e`：WBC 对同名跨模块类使用受检对象创建时的精确名义身份（镜像命名空间与类型标识），字段/容器重新载入不再按 DisplayName 猜测，过期/伪造身份拒绝。同名 Reader 实际 VM/WBC/native、受影响 stdlib 严格消费者及 WBC 热 schema 10/10；仍非任意动态擦除/对象图迁移签收。
- [x] WBC 热更已覆盖 `@WangSchema` 类按持久字段编号迁移、字面量默认值、旧帧存活和失败回滚；`ec92720d` 新增同模块标注无环对象 DAG，source/WBC 保留别名、独立候选迁移/失败回滚、canonical 身份及旧 scalar 镜像，定向6/6；不是任意容器图及循环迁移，见[受证范围](docs/hot-reload.md)。
- [ ] 一般嵌套对象与容器图的热迁移仍须证明布局兼容和失败清理。
- [ ] WBC 基准：包体、启动、解释吞吐、AOT 命中、内存峰值，和 VM/Cranelift 同机同输入对照。

### 1.2 类型系统、泛型与数据模型

- [x] `315ac4f3`：受限局部 POD 泛型值记录支持精确限定类型参数（如 `Envelope<world.Leaf>`），Mac strict、VM/WBC/native 实测，12/8 字节布局、实例复用和同名隔离；仍受 16 字节/既有字段上限，不是通用泛型（[泛型规范](docs/specialized-scalar-generics.md)）。
- [ ] 泛型：通用约束、显式类型实参、推断失败诊断、泛型数学、静态抽象接口、递归实例化边界与缓存；保持模块隔离与实例上限。
- [x] `6df86d85`：受限局部宽 POD 5–8 标量字段支持、布局/复制/真实 VM/WBC/native 夹具通过，core 定向 9/9。不扩展任意引用、公共 ABI 或通用布局。
- [x] `57455f8c`：受限私有局部 3–8 个 i32/u32/f32/i64/u64 标量字段，20–32 字节自然对齐 4/8；core 4/4、旧/新非法镜像各 1/1、Mac strict/layout VM/WBC/native 实际夹具及 Linux x64 静态实跑。通用布局、嵌套与 ABI 不在此签收。
- [ ] `struct`/布局：继续拓展受证局部 POD 之外的一般值结构、固定数组、嵌套及对齐规则；布局查询、复制、跨 ABI 与拒绝边界同时验收。
- [x] `2527a63f`：受限名义载荷枚举允许全部变体带载荷；同一精确声明比较有效标签及活跃载荷，浮点按 IEEE；Mac strict/VM/WBC/native 实际夹具通过，跨名义比较、排序、集合/字段/任务/FFI 等仍拒绝（[语言参考](docs/language-reference.md)）。
- [ ] 枚举/Match/迭代：补齐载荷枚举与模式匹配的完整类型/载荷/穷尽性、解构、列表/切片模式和常规遍历；不把当前有限标量枚举当作完成。
- [x] `cf94eeb4`、`b80d592f`、`1265562d`：Result 双 owned string/bytes、双标量 float32/float64 与 float/owned 的受检载荷组合；13×13（169）当前原始/owned 类型描述矩阵，338 个有效 tag/register 验证；Mac strict + VM/WBC/native 实际夹具，float-owned 受影响 core 25/25。没有改变 ABI 版本，不扩大到任意 class、嵌套泛型、逃逸/异步或匿名闭包（[基础契约 errors](docs/foundation.md)）。
- [ ] `Option`/`Result`：补齐通用载荷、组合子和错误传播边界（含 owned string/bytes 载荷、回调/闭包组合），保留不可恢复 Panic 与可恢复错误的单一模型。

### 1.3 异步、并发与任务

- [x] `2f9ec303` / `7ec2bbcd` / `c7d6ba01`：受检宽标量捕获续体最多 8 个直线 await、4 个固定捕获、12 个标量 spill；实际三处挂起，保留 int64/uint64 极值与 float64 负零。core 计划 4/4、单 worker 独立 Probe 可运行、WBC 实际挂起计数至少 3；Mac VM/WBC/hosted native 和 Linux x64 Kiri 静态 ELF 四种终态输出一致。32 个休眠观察者 Mac/Linux 线程基线/峰值均 2/2（先前独立压力夹具）。Windows 本轮未实跑；循环/分支挂起、整体引用结果逃逸、通用 async 和任意结构化并发仍未开放（[续体证据](docs/resumable-task-join.md)）。
- [ ] 真 `async/await` 状态机与挂起/恢复，不再把普通 `async fn` 同步求值当作异步完成。
- [ ] 结构化并发：任务组/父子树、取消传播、超时、通道选择/背压/关闭、线程局部、锁与原子内存序；等待不占 worker，退出/失败/取消资源清理可证。
- [ ] 与 WBC、Cranelift 和宿主嵌入一一对拍；不引入 tracing GC、源码级 `try/catch/finally` 或第二套并发语法。

### 1.4 闭包、委托与函数值

- [x] `75b8338f`：受检局部标量快照闭包，直接作用域调用、精确拒绝逃逸等不支持形态；实际 Mac strict VM/WBC/native 与 Linux x64 静态夹具通过。
- [x] `d6f585b4` 真实局部运行时具名标量委托：同签名复制/赋值、0–4 个窄/宽整数、bool/浮点实参及标量/void 返回；WBC 代际句柄/规范值校验、native 有类型间接调用。Mac strict+VM/WBC/native 各2/2，核心定向4/4、内部2/2；显式函数参数返回、环境捕获、逃逸、FFI 与全平台仍单独待验（[委托契约](docs/runtime-scalar-delegate.md)）。
- [x] `7aac7092` 私有普通同步函数显式标量 `fn(...)->...` 型变量/参数/返回及受检调用边界；WBC section19 必需标记和真实错误签名/代际拒绝、Cranelift 内部有类型 ABI。Mac strict VM/WBC/native 各1/1，core3/3 + prior4/4；公开宿主 ABI、闭包捕获/容器/任务等未泛化（[委托契约](docs/runtime-scalar-delegate.md)）。
- [x] `99c44b42` 受检局部借用捕获 callable 环境及私有调用边界，合并1.0.10后重建精确 CLI `35f2e625`，Rust 作用域/相邻9/9、私有2/2，strict source VM/WBC/native各1/1；仍拒绝通用逃逸/跨 ABI/任务环境（[作用域 callable](docs/scoped-callable.md)）。
- [ ] 一般匿名函数/闭包、引用捕获、逃逸与跨线程限制、ABI/调用约定、热更换代后的旧闭包寿命。
- [ ] 命名函数引用之外的一等委托/函数值调用与错误处理；保持 `@NoAlloc` 等证明边界不被静默破坏。

- [x] 普通 Map 条件更新 AddIfAbsent/ReplaceIfPresent/RemoveIfPresent/GetOrInsert：准确 present/empty/zero/false、覆盖/删除重插顺序及一次实参求值；string/bool/int32/int64 键，值同类或 float64。Mac strict + source VM/WBC/native 各 3/3，核心 7 个只读/不支持/参数拒绝及直接 WBC 畸形引用拒绝，80 个受检签名；不宣称 owned/嵌套/其他键值类型、跨线程原子或全平台签收（[容器方法](docs/stdlib.md)）。

- [x] 普通 Set.AddRange/RemoveRange/Union/Intersection 与 Queue.PeekOr/DequeueOr：稳定顺序、直接 self/no-alias 增删、只读并集/交集生成独立结果、int32 预检边界，FIFO/eager fallback 精确；Mac strict + source VM/WBC/native 各 4/4，核心类型拒绝/极限算术 2/2、畸形 WBC 引用 1/1 与 26 个受检签名。仅支持普通 string/bool/int32/int64（Queue 另 float64），不含 owned/嵌套/其他类型、原子跨线程、巨大实际分配或全平台签收（[容器方法](docs/stdlib.md)）。
- [x] 动态 List/Array InsertRange、RemoveRange、GetRange、LastIndexOf：自插入有界、非法范围先拒绝、独立只读结果与结构判等，direct owned Option/Result 保留/释放；Mac strict source check，source VM/WBC/native 各 5/5，核心 2/2、原始 WBC 保护 1/1、CLI 三路径拒绝 1/1。仅 string/bool/int32/int64/float64 和受检 direct owned sums；其余类型/平台以及全容器契约尚未签收（[容器方法](docs/stdlib.md)）。

### 1.5 所有权、借用、视图与热更

- [x] `712df933`：受检直接 `var bytes` 仅允许已证明独占本地所有者或同类形参重借，禁止逃逸/重绑/别名重叠/任务捕获；正例实际 strict VM/WBC/native，相关 core 28/28。`6b260480` 退役持久 SoA wrap 别名，改为作用域原缓冲区操作，无整块复制；34 内置包显式 strict import 全过，Soa/SoaFloat/Hit2D VM/native 各 33/33，实际 CLI WBC、错误窗口及布局通过。receiver 字段独占借用、SIMD/记录返回等仍不在该窄证明内（[所有权模型](docs/ownership-model.md)、[SoA 迁移](docs/soa.md)）。
- [x] `sync.Once` 改为一次性初始化终态发布：唯一 begin 租约、complete/fail release 发布、acquire 查询/有界等待、外实例/重复拒绝；旧认领语义迁移至明确的 OnceClaim/once_claim。Mac strict + VM/native/WBC 各 4/4（3 个屏障门控竞争者、2 个成功/失败观察者、超时及租约拒绝），既有迁移用例 VM 1/1；不含自动异常清理/重试/进程崩溃恢复或同候选跨平台全签收（[Sync](docs/sync.md)）。
- [x] 1.0.10（433ffe0c）便携内存序复审夹具：五个原始源 strict check，source VM/WBC/native 各 11/11 精确身份，零 unsupported；16 次 release/acquire Join 前观察、失败 CAS acquire 观测及实参顺序 10/20/30/40,true,37,true，合法/非法内存序、默认 SeqCst、checked channel 与 Once。历史借用类计数器改显式 atomic；非任意共享别名或跨平台最终签收（[Sync](docs/sync.md)）。
- [x] Wang 1.0.10（433ffe0c 精确编译器）便携视图生命周期：同作用域读写穿透、独立 Slice、Clear 后新空视图；旧 Get/Set/Sub/AsString 各自拒绝且无后续执行，Mac source VM/WBC/native 各 5/5（含预期拒绝）；迁移参数/稳定全局所有者作用域读取各 1/1，返回参数借用静态 E_BORROW_ESCAPE。不是任意生命周期返回或跨平台签收（[所有权](docs/ownership-model.md)）。
- [ ] 补齐借用/所有权剩余边界：复杂别名与逃逸、泛型/擦除视图、跨 ABI 布局、致命 trap 前后清理、Arena/Weak/Arc 长期内存曲线。
- [ ] 开发期热更：在途帧安全换代、旧代回收、迁移钩子与状态保留；发布期继续使用签名、epoch、防回滚和原子提交。
- [ ] 持久身份与迁移：公开持久 `SymbolId`、`SchemaId`/`FieldId` 及跨版本/跨进程迁移边界；禁止把加载序号、内存偏移或 DisplayName 当持久身份。

### 1.6 原生后端与标准库语义一致性

- [x] `ff66de5f`、`31984c20`：Linux x64 musl 可选静态 H2C 与独立组合 TLS1.3 ALPN H2，成熟 pin 归档，不增加默认链接依赖。真实 Kiri/Go 双侧，单连接多 stream、256 KiB 双向、消费归还 credit、trailers/reset/GOAWAY；严格 CA/SAN/ALPN、错误 scheme 和缺归档拒绝。VM 实跑拒绝；WBC 共享拒绝路径未独立运行。非公网网关、H3、生产压测或其他平台签收（[H2C](docs/native-h2.md)、[TLS H2](docs/native-h2-tls.md)）。
- [x] `Math.Random`、`Random.Int`、`Random.Float` 三后端区间语义与 VM/WBC 实例种子重放。原生进程仍独立播种，见[定向验证](openspec/changes/isolate-wbc-random-streams/tasks.md)。
- [ ] Cranelift AOT 与 VM 的剩余差异逐项清零或明确拒绝，包括闭包、泛型、异步、接口、反射与动态入口、日志和容器视图边界。
- [ ] 每个拒绝路径有稳定错误码/诊断，不静默退回 VM，不把 unsupported 算通过。
- [ ] 完整运行 VM/native/WBC 对应严格套件并记录 unsupported 清单变化。

## 2. P1 · 工具链、标准库与交付（语言可用性）

### 2.1 内置标准库收口

- [x] 逐项核对 34 个内置包的真实实现与测试：`libraries.json` 历史 34/34 `implemented`（当时无 `partial`）；当前 35 项注册，新增 tlsraw 明确 partial，逐项源码/测试/文档与历史该次 VM/native 计数见 `docs/builtin-package-audit.md`（历史该次 VM 4326 passed/1 skipped、native 4326 passed/0 unsupported；34 个直接测试逐包通过，不外推到当前冻结候选）；跨平台目标显式屏蔽或宿主桥接矩阵见 `docs/platform-capabilities.md`。
- [ ] `d9bab37d`：新增可选 tlsraw 内置门面（35th，partial）。纯名称/端点策略 Mac VM/native 各 2/2、直接 WBC 纯导入、catalog 1/1、数据库适配器 strict compile；737d90dc 接入截止上限与安全调用≤60秒的纯策略 hardening strict+Mac source VM/WBC/native 各3/3；真实完整数据库 transport 与平台生命周期待验（[tlsraw](docs/tlsraw.md)）。
- [x] `f01a2e38`：`Sys.FsWriteTextNewAtomic` 与 `fs.write_text_new_atomic_result` 提供新建文本的原子无覆盖发布；macOS 源 VM、WBC 归档、native 定向验证，冲突可恢复。Linux x64 静态 native 定向实跑见 `efb18353`；Windows、Linux 源 VM/WBC 与全部文件并发尚待单独验证（[文件规范](docs/fs.md)）。
- [x] `4d8bb6fd` + `7f0ebf0f`：JsonWire 精确 uint64 十进制读入、有界对象内解码键唯一性；实际内置包 macOS VM/native 各 16/16 通过，本轮 WBC/其他平台另证；不表示全部 JSON/YAML 精度、深度、往返已验（[JsonWire](docs/jsonwire.md)）。
- [x] `e99b6a3e`：Decimal 精确可恢复限额除法，实际内置包 macOS VM/native 7/7 各；WBC/其他平台与最大预算性能另证（[Decimal](docs/decimal.md)）。
- [x] `7c94ebd5`：YamlConfig 可恢复有限配置文档解析，macOS VM/native 22/22 各，独立 CLI 配置消费 VM/WBC/native；仍非通用 YAML 读写器（[YamlConfig](docs/yamlconfig.md)）。
- [x] `6251b1b9` + `da122b0e`：recoverable Io 文件生命周期轮询，内置包 macOS VM/native 15/15 各，独立实际 CLI VM/WBC/native 通过；Linux x64 Kiri 静态 native 真文件树生命周期定向通过，Windows/全部平台另证；不承诺 OS 无损事件订阅（[Io](docs/io.md)）。
- [x] `d39227c9`：有界严格结构化日志分页扫描，JsonWire 内置包 macOS VM/native 18/18 各，独立实际日志文件消费者各 1/1 与 CLI VM/WBC/native；撕裂末行拒绝，未证明生产日志耐久/轮转（[JsonWire](docs/jsonwire.md)）。
- [ ] 关闭核心缺口：JSON/YAML 浮点精度/重复键/深度/往返，文件并发与 watch，异步 I/O 命名与真实行为边界，日志滚动/字段/刷新。
- [x] 34 包清单指定的每个直接测试文件已有历史 VM/native/WBC 逐例证据；当前 `a5b0787e` + `6b260480` 完成严格 import 修复（34/34），不是当前冻结候选的全库重测。见[审计表](docs/builtin-package-audit.md)、[所有权模型](docs/ownership-model.md)。最终在同一 Rust 工作区门禁使用 `WANG_WBC_STDLIB_FULL=1` 扩大现有 WBC stdlib suite，不重复整套测试；`719fa20b` 已有实际 `wang test --wbc --strict --result-json`（Mac 4/4 + VM 相邻 9/9），稳定检查身份、完整镜像无 fallback、每例子进程限时；Linux 缓存工具链实际离线预检，但确切 CLI 缓存已旧、缺依赖，完整 root 同候选 VM/native/WBC 差分与 Windows/Linux 新 runner 执行仍待。无需因已实现入口虚报全量签收。
- [x] `129d0d4b`：有界资源虚拟路径/GUID 配对索引，接受精确 32/36 十六进制形式、归一化 32 小写、拒绝 nil/重复/路径冲突，保留原始位置并二分查找；VM/native 各 15/15，实际 CLI VM/WBC/native 1/1；不读取磁盘，不生成 GUID，不宣称 TB 实盘或跨页唯一（[文件规范](docs/fs.md)）。
- [x] `3fd4e214` 独立 8 MiB 限额完整资产读取（旧 1 MiB 不扩容）；新增原始 `fs.read_byte_range` 非负 int64 偏移、最多 1 MiB、检查溢出及 held-file 路径权限、错误返回稳定完整名称、成功无 JSON/hex；实际 Mac strict VM/WBC/native、WBC import-only、malformed gate 1/1、Linux x64 静态原生通过，>32 位稀疏逻辑 4 GiB 实际 4 KiB。Win64 初次跨主机 PE 真实失败（Types 源标记过期），修复后同一源范围在 NEKO233 两条原生夹具均 exit0；仅小偏移与 1.05 MiB 输入，非 Win64 全量、超 32 位偏移或 WBC/VM 签收。所有宿主 Win64 链接拒绝过期 Types 对象。无跨调用快照、TB 实盘或零拷贝性能签收（[文件规范](docs/fs.md)）。
- [x] `086617a9` 可恢复持有源的同目录 no-replace rename：Windows x64 默认原生、本地固定 NTFS、write/delete/traverse、源与祖先身份及目标不存在守卫；NEKO233 实际 same-parent/nested cwd/race/negative 通过，Mac 明确 Unsupported 1/1；source VM/WBC/POSIX、跨目录、跨卷、目录移动均拒绝，不以覆盖/copy-delete 回退，非持久事务签收（[文件规范](docs/fs.md)）。
- [x] `74698fc1` / `4fdf71a0` 持有普通文件二进制 reader，按同一已准入描述符的 size/raw window/close，受限令牌、权限撤销/根变化/失效拒绝；Mac strict VM/WBC/native 与 NEKO233 实际 Win64 生命周期夹具通过，Linux 原生确证仍待，不作事务快照或跨线程签收（[FS](docs/fs.md)）。

### 2.2 包与依赖

- [x] F04：真实获准 HTTPS 源从空缓存首装根包/子包（`git_https_fixture` 4/4：根依赖、受准 HTTPS 端口、子包 `--install --commit` Unix/Windows 契约）；传递依赖自动选版与冲突链（HTTPS 传递 `require` 选版/更新 + `git_version_selection` 3/3）；断网按锁 `get`/`run`/`check` 复用、显式升级、失败保留旧锁和回滚（`git_update_rollback` 2/2、`git_package_unix` 2/2）。
- [x] `e7878f74` + `4bff321a`：显式私有 Git HTTPS 认证文件（Unix 持有者 0600 普通文件、精确 repo scope、Basic/Bearer 值最多 64 组/64 KiB），只通过匹配的 Git 网络子进程环境传递，不写入命令行、manifest、lock 或缓存配置，默认隔离 Git config/askpass/trace 并拒绝重定向。macOS real loopback TLS/smart-HTTP 受影响 6/6 通过，收紧文件/兄弟路径及缓存检查后定向 1/1；合成 Basic 冷安装、tag 选版、子包精确安装、拒绝更新保留旧锁/离线值、有效凭据更新、跨源重定向未触达目标（[包文档](docs/packages.md)）。
- [x] `d63492ab`：`git_package.require` 可在一个仓库的多个直接子目录包之间选最高共同稳定标签（含同来源根包区间依赖）；显式 `--install --commit` 仍核准准确提交，只发布一次不可变 checkout；普通已安装成员图无锁不联网，已有直系区间锁不一致整批拒绝。macOS HTTPS fixture 7/7 + root 稳定选版 3/3，收紧分裂锁定向 1/1；重叠范围选 v1.2.3、两模块锁与离线运行、错误提交/无交集/冲突锁保留。不承诺全图远程自动求解/更新。
- [x] `64761b89`：只读有界 `wang cache inspect`，可配置 WANG_HOME/pkg 分槽/独立 generation、逻辑字节数（非实际占用或释放估算）、截断/不完整统计；Mac 实际 CLI 小样本 4/4，无删除、无真实用户缓存扫描（[包文档](docs/packages.md)）。
- [x] `a1e0a916`：明确 `--reachable` 历史分支安装，仅同一授权 origin/named branch；32/128/512 深度加深，校验不变 tip 及真实祖先、全精确 commit，离线再验证；tag/require 仍精确，锁不自动前移，无任意 SHA 获取。实际 HTTPS 正/反及既有回归；`880a9ff1` 验证冷 HTTP/AI 历史依赖重现（[包文档](docs/packages.md)）。深度界限非磁盘/字节配额。
- [x] `cc71171a` / `b55b8884`：显式 cold multi-source 根包/成员包 1–32 个精确仓库别名及提交，完整检查后单次原子 v3 锁提交，拒绝重复/不可达/冲突、缓存离线显式复用。真实 HTTPS fixture3/3；实际独立公开 Redis/jobs 两仓精确冷缓存→禁网 strict、VM/native lease lifecycle，非隐式跨源拉取或全图 solver/平台签收（[包文档](docs/packages.md)）。
- [ ] 私有源认证补证：Windows 文件 ACL 验证前显式拒绝该入口；Linux x64 实跑、真实企业 Git 服务、Bearer/OAuth/SSO 等按实际支持范围验证，不把 loopback 合成认证冒充公网私有服务。
- [ ] manifest/锁校验的剩余边界：已有 `afd2521e` 原子发布根锁/冲突守卫；继续覆盖错误输入、并发锁冲突、离线约束与失败回滚，不能把该提交当完整包管理签收。

### 2.3 跨平台工具链与交付

- [ ] 自包含原则：默认产物零目标机环境依赖；Linux musl/纯 glibc 静态；glibc + `dlopen`/插件/宿主按 `bd2822e5` 动态链接并有回归；Windows x64 不依赖 MinGW 运行时；macOS 仅系统库。
- [ ] 零目标工具链覆盖活跃目标（Linux x64/arm64、Windows x64/arm64、macOS arm64）；Android/iOS 保留 NDK/Xcode 平台 SDK 例外并记录。
- 当前发布目标仍包括 Windows x64/arm64、Linux x64/arm64、macOS arm64；v1.0.9 起 Intel Mac 已退役。Android/iOS 支持与 SDK/模拟器验证单列。当前阶段用户指定的主验是 Windows x64，跨平台实跑只要求 Linux x64（Kiri 可用）；其他目标的编译、结构与运行证据分别记，不把交叉生成冒充实跑，不把 ARM64 或移动端补证作为此次两条阶段门禁的分母。
- [ ] 交叉编译实测矩阵：各宿主构建、真实产物头/导入表/无动态解释器（按目标政策）、逐字节可重复、对应目标实跑；交叉插件边界明确拒绝或提供目标宿主。
- [ ] 工具链用户可见命名统一为平台短名（`linux-x64` 等），不把 `musl` 作为用户可选 flavor；历史资产不改写。
- [ ] Windows x64、Linux x64 当前冻结候选实跑（按 §0.1）；Windows MSI 隔离安装/升级/失败回滚/卸载 + PATH/哈希。
- [ ] 其他支持目标的补充证据（不阻塞当前两条平台门禁）：Linux arm64、Windows arm64 实跑，macOS arm64、Android/iOS 对应交付验证。

### 2.4 诊断、编辑器与增量工具

- [x] Agent 精确符号上下文初始子集：`wang refactor context` 复用受检本地普通函数快照与直接调用证明，返回带哈希、UTF-8 区间、截断与遗漏计数的限额 JSON；后续跨包、泛型/方法、持久索引仍独立待完成（见 [Agent CLI](docs/agent-cli.md)）。

- [x] `00bd2dcf`：`wang refactor context-batch` 按输入顺序收集 1–16 个不同普通函数，共享一个源码快照 pin、预算总上限 32768 字节（每项至少 128），各自限制调用点；重复、无效、过期快照或越限则整批拒绝，不写/执行源码。macOS CLI 定向测试 4/4 通过（2 个新批量 + 2 个既有精确上下文测试）；后续批量实现构建一次受检图与调用索引，所有选择共用，最后重新读取整个快照拒绝中途变更。Mac 定向 CLI 5/5（16 项与独立查询完全一致、重复/预算/过期拒绝），core 仪器化测试 1/1（单次检查计数与中途修改）；不宣称跨请求持久增量缓存、泛型、方法或跨包查询（[Agent CLI](docs/agent-cli.md)）。
- [x] `a559bdc4`：双语 API HTML/JSON 自动生成，该次 1,045 个标准库公开声明索引（25 个有双语语义说明、1,020 个仅结构化条目；未覆盖宿主与外部库）；以 `semanticMetadata` 判断是否仍需阅读实际源码/测试。仓库生成物，不宣称网站已部署（[生成器](docs/api/README.md)）。
- [x] 1.0.10 (7866ae4d)：独立限 8 MiB 原始字节 no-replace 原子发布（AOT83/WBC796，严格 string+bytes、固定 WBC 权限/载体检查）；Mac source VM/WBC/native 实际完整二进制、空、NUL/非 UTF8、冲突/并发唯一赢家、过限先拒、权限/跳转拒绝，实际 CLI2/2 + WBC forged1/1。Win64/Linux x64 native 链接验证，实际目标机执行另行；不保证断电目录持久性、VM 恶意祖先并发变更（[FS](docs/fs.md)）。
- [x] 1.0.10 最新双语 HTML/JSON 1,274 个已注册标准库结构声明索引；874 有双语说明（690 行为 + 184 内部状态/句柄警告）、400 结构化；新增私有持有文件2、os全12、server全23（ceb6cbd0，35行为+2内部警告），本阶段全部67 baseenc 与14 binary_float（48 行为+33内部警告，b0f1664c 精确生成）：严格原始字节编码/流限额及错误位置、IEEE 端序/half 舍入与 recoverable 窗口；前阶段全部74 PNG/PNG_Compressed/zlib/checksum 及原始二进制排他发布1项，前阶段全部50 cli（ANSI/OSC8、显示宽度与内部状态）；更早全部48 UTF8及4个 held binary reader，全部英语/中文1272锚点与确定性 Preview/Check 通过；之前 FS/IO/JSON wire 155 项保留。退役 SoA wrap 不再列出，外部库独立[参考生成器](docs/api/external.md)，不宣称网站部署或全部语义完成（[内置生成器](docs/api/README.md)）。
- [x] 核心 35 个已注册 Agent 内置包已更新真实编译器索引（34 历史 implemented + 1 可选 partial tlsraw），外部 94 个独立仓库（54 官方目录、40 补充）均有公开 skill 发行证据；93 个精确本地核对（其中 12 个手写技能精确审阅），125 个直接 AGENTS/skill 范围（94 根+31 子包）、1 个 JSON 精确远程 docs-only 发行，不改分歧本机源码。Agent skill 覆盖不是库生产验收（[skill 策略及收据](docs/library-agent-skills.md)）。
- [x] `e3706a40`：`wang package-graph --why-package` 按精确相对包根解释本地已检查导入图；最短路径最多 64 跳，声明入边 0–64 与遗漏计数，不运行/改写/联网，同名不猜测。实际 Mac CLI 1/1（双父依赖、同名隔离、限额/拒绝）及环/不可达/歧义投影单测 1/1；非增量全仓索引（[Agent CLI](docs/agent-cli.md)）。
- [x] `8f6386cc`：`wang explain` 新增 17 个确切私库、包版本、缓存、依赖解释、语法迁移、批量重构拒绝码，注册表 363 项有序唯一快照；不可变绑定修复建议用 `const`。实际 CLI 4/4、内部注册表 4/4；不是全部诊断覆盖（[Agent CLI](docs/agent-cli.md)）。
- [ ] 稳定诊断码/结构化 JSON/源码位置贯穿所有入口；trap/native 位置可移植（`7d7f4a07` 的持续回归）。
- [ ] 模块级名义类型与人/Agent 精确查找（2026-12-30 用户要求）：无源码 package/Java namespace，顶层 class/struct/interface/enum 同一模块共用精确类型声明名字，跨模块同名显式 PascalCase qualifier，禁止全工程全局唯一与静默 casefold。现有同模块五种碰撞拒绝但 code:null/位置依收集阶段（class+enum 可重复诊断），跨模块 mismatch 同名文本；现有不同 module 类型键与显式 provenance stable-symbols 受证（[语言规范实际探测](docs/style-guide.md)）。验收：稳定诊断后+先位置与同模块跨种类碰撞，跨模块同名合法/错误转换拒绝并可读限定身份；按精确 module/种类/声明位置和来源查找、确定性候选/歧义拒绝、snapshot checked 重构计划及局部/跨模块冲突；持久增量索引与范围见 §2.4.1a。优先完成 Wang 自身标准库/脚手架/CLI/规范与正式候选验证；主平台验收期间允许按已验证编译器与精确来源锁独立迁移外部 Git 仓库，不以批量下游迁移替代语言验收或宣称正式发布。
- [ ] 持久化按模块语义索引、真正增量检查/生成/缓存与源码读取量/命中率证据；不全量重查冒充增量。
- [ ] 重构（应用补丁/跨包/方法/泛型/动态引用）、补全、跳转、调试、覆盖、LSP 与 Rider/IntelliJ、VS Code、OpenIDEA、TS API 同步验证。
- [ ] OpenIDEA 插件收录与原生 Wasm：完成签名 `.oiplugin`、插件 Release、`l0ng-ai/openidea-plugins` 注册表 PR 与真实 OpenIDEA 宿主安装验证；OpenIDEA 插件 WebAssembly 由 Wang 直接编译（需 `wasm32-wasip2`/WIT component-model 后端与 SDK 绑定，当前 `[blocked]`，见 `docs/openidea-marketplace.md`）。
- [ ] AOT profiler/OTel/分析端点按需要补证；不作为语言语义阻塞项。

#### 2.4.1 编译速度专项（P1 独立测量，不改变 21 P0 分母）

[实际基准与后续编译路径](docs/compile-speed.md)。

借鉴 Go 1.28 early export/type-check 后尽早发布接口、构建动作与产物分离指纹及并行关键路径；及 Rust 2026 Fast Builds/check→build 复用、red-green 依赖查询图。Wang 已使用 Cranelift；先减少重复前端/IR/代码生成与链接工作，不为速度牺牲检查/诊断、所有权、路径与权限验证。参考 [Go 1.28](https://go.dev/doc/go1.28)、[rustc incremental](https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html)、[Rust Fast Builds](https://goals.rust-lang.org/2026/roadmap-fast-builds.html)。

- [x] 基线实测工具：同一精确 Wang 1.0.10 f8c5daa1，5 模块、241 函数、strict 正例 12 warm、真实叶子实现修改、公开签名拒绝/修复、删除/恢复；同路径 6 个唯一状态冷检查与 session JSON 字节相同。历史 Windows test-plan 当前源码 strict 4 个 E_BORROW_WRITE，独立冷/热错误一致，不放宽检查、不当作成功基准。首轮 Mac warm 中位数 2.29–2.83 ms（短样本）；不宣称大型工程或跨平台收益。
- [x] 同进程精确成功检查投影复用：每次正常发现/加载/策略/锁校验后，仅不可变 checked graph Weak 身份+所有权模式命中；失败清空，workspace 按成员独立。实际 session/workspace 7/7。Mac f8c5daa1→020b1af7 合并候选，两轮各12 warm 中位 2.459→0.839 与2.647→1.114 ms，24次 ownership hit1/check0/us0；每轮21 frame 字节相同、6个唯一状态各 cold 对照，历史 strict 失败各2/2。叶子16.603→17.058、17.289→16.934ms；cold 首轮771ms 异常保留、次轮35.239→38.631ms，不宣称冷构建或叶子提速；组合候选非同编译器因果实验。（[原始指标与约束](docs/compile-speed.md)）
- [x] 同编译器安全 A/B control（fa4ad0eb）：WANG_CHECK_OWNERSHIP_MEMO=0 与默认，5模块241函数，warm 12帧中位2.365→0.754ms、max2.716→0.992ms，每次 ownership check1→0；21帧及6个唯一 cold 状态字节一致、历史负例各2/2。仅关闭复用不关闭实际检查。
- [x] 窄直接导入普通 i64 私有函数检查复用（fa4ad0eb）：5模块185函数8次真实叶子实现编辑，body_checks185→5/replays0→180，全局 ownership仍1；签名变化0重放，每模式11帧各11 cold 字节相同。leaf 中位3.477→3.280ms（约5.7%），初次11.392→11.873ms；不是普适build提速。core23/23、CLI8/8，实际 VM/WBC 新实现/alias结果与cold一致，WANG_CHECK_BODY_REPLAY=0仅禁用复用。PascalCase public wrapper不具资格，通用接口图仍待。
- [ ] 接口与实现指纹分离：按安全依赖边发布 checked public export；叶子仅实现变更时复用已证明不变的下游接口查询，真实变更依赖传播；泛型、宏、导入闭包、全局/布局、所有权推断与生成代码指纹按实际语义触发失效。不得将不重跑错误检查或失效代码冒充增量。
- [x] Mac arm64 单命令 native-test 普通 C runtime 双对象共享（dfcf9d9e）：默认保守门槛1–2 worker≥3文件、3–4 worker≥8文件，其余原路径；真实3-j4早期共享慢44.6%已拒绝，最终自动普通6/0；8-j4 exact A/B 3.104→2.064s、C16→2且8/8同结果，早期8-j2 59.3%、3-j2 16.4%、3-j1约6.4%。工具实际127.8MB SHA同值4.641s→0.053s，保留工具/SDK/header/driver/对象验证、私有只读对象和自定义CC普通回退。仅Mac同命令 scoped native tests，不宣称 build-bin或跨平台（[阶段计时及拒绝样本](docs/compile-speed.md)）。
- [x] Native TestFile worker 本地精确语法复用（16d90d10）：128模块/4MiB source bytes aggregate预算除实际worker，单波或>16 workers不留；每次读现源、重新解析当前owner/import/profile/lock并新鲜语义检查，不共享checked graph。8文件4共有模块72,127B：-j1 misses40→12/hits28，loader169.932→22.379ms，frontend median38.560→16.031ms；-j2反序40→16/hits24，loader132.732→41.842ms、frontend median35.835→19.902ms；完整wall5.100→3.264、2.847→2.451s（小样本启动噪声），每种模式实际8/8字节一致、check8/8。core2/2及真实installed HTTPS nested v3锁1/1（0→3 hits、错误/锁/路径拒绝，无后续网络），VM/WBC共享另验。（[阶段计时](docs/compile-speed.md)）
- [x] VM普通文本目录、顺序VM JSON、完整WBC共享同一有界worker语法复用（086874b8）：8文件4共有模块同一编译器A/B，VM-j2 loader123.227→46.528ms、wall153.901→120.988ms；VM JSON j1 loader106.334→22.590ms、wall240.918→161.049；WBC-j2 loader118.756→44.294ms、wall885.420→832.775ms。misses40→16/12/16、hits24/28/24，每模式check8/8及实际8/8相同结果（仅时间字段排除）；core6/6、VM JSON9/9、WBC4/4、installed HTTPS nested v3锁1/1含各自0→3 hits与malformed/lock/path拒绝，无后续网络。不复用checked graph/WBC产物，不宣称全量签收。
- [x] 退役不安全旧 native-test persistent executable cache（59714783）：旧版16d90d10独立真实缓存损坏样本曾复用未验证内容、退出1且缺失fresh输出；现在兼容 --native-cache-dir 明确警告走普通编译，不查读/写入/复制/删除目录或旧文件。Mac CLI1/1，VM/native同长度源修改标记1→2实际正确，旧文件/目录及占位普通文件保持不变；不宣称此收缩提速。未来只在完整checked readset/lock/compiler/tool/link/SDK+独立产物校验后启用新格式，Win64独立对象缓存不变。
- [x] Mac arm64 本地 check→完整WBC候选（895a2d1d）：build-lib --session 固定本地profile/strict，显式包无声明deps/hooks，不联网；真实consumed源/manifest/lock held-root复验、原子独占目录发布archive+pack，旧gen不写/不激活。8帧实际3次check→build hit1/check0及ownership1/0，4份候选、实跑WBC4→5→6且旧仍4，2份普通cold pair字节相同；非法源无产物/恢复、manifest更改fresh。core3/3、CLI2/2、既有protocol7/7，显式schema identity另用普通build-lib，不剥语义；Linux x64内部实现未验暂拒启动，Windows旧PE会话不变。不宣称native build-bin提速。（[协议/阶段计时](docs/compile-speed.md)）
- [x] Mac arm64 WBC session 标量 hot/record schema follow-up（ceb6cbd0）：实际consumed manifest stable_id+checked Arc/root/profile/policy，旧 checked 图在活体manifest更改后仍产旧namespace相同bytes但发布拒绝、混配readset拒绝；core4/4 CLI3/3，双标注旧/新普通cold archive+pack字节相同，独立WBC registry迁移20→27、换namespace拒绝且仍27，未声明namespace/嵌套graph无新gen，恢复旧byte/前两gen不变；不自动激活、不扩大Linux/Win/graph支持。（[实际证据](docs/compile-speed.md#follow-up-consumed-scalar-hotrecord-identity-mac-arm64)）
- [x] Mac arm64 WBC session 消费式graph/type map/WNGR2 namespace（5edf6c74）：四处schema身份仅同一immutable consumed namespace读取；root-local checked词法路径/完整identity集，缺失/混配拒绝；core4/4、相邻cross-module3+record4+collection5、CLI4/4。实际旧/新跨模块hot nested+List字段/根+Map字段普通cold archive+pack字节相同，独立WBC registry迁移35→63、换namespace拒绝仍63；WNGR2嵌套record hp17/count2 roundtrip及新版同bytes；旧gen不写、不自动激活、不扩大平台/graph能力。（[证据](docs/compile-speed.md#follow-up-consumed-graph-namespace-and-portable-records-mac-arm64)）
- [x] hosted AOT correctness-first runtime cache退役（d96b5252）：实际旧项目runtime对象+邻接sha可接受惰性坏对象直到链接器拒绝、换CC仍零C编译；现在Unix held mode0700 fresh C base/types/sync/TLS/H2/H3 shim、旧 .wang-aot 完全不触碰。AOT stage3/3+Mac相邻5/5、CLI1/1 实际CC2C+1link/真实marker、占用路径不改；Mac普通1.220/1.188s 对旧cold1.242s/不安全warm.318s，不虚报加速；verified单命令3文件3/3/2 C/3 hits维持。Linux TLS ELF/Win64 stock PE仅crosslink，H2/H3未重建；Win宿主外部C暂DACL未验拒绝，stock自链接不变。（[证据](docs/compile-speed.md#hosted-project-runtime-object-cache-retirement-correctness-before-speed)）
- [x] Mac arm64 内部AOT同图object memo实验（exact test70713c09，非CLI/default）：128函数2模块<16KiB，readset/strict/AOT admission每次仍执行，单row完整object23192B+WHM14851+metadata74字节一致，3交错A/B handler p50 31.724→2.245ms（codegen3→0），fresh link仍~103–110ms、C verified一次2.006s/2编译。8个实际Mac原生进程，叶子新object/输出8260→8261，旧/混配/签名失败拒绝。普通Cargo ambient工具复用拒绝，未改规则直接exact test binary1/1；无公开session/持久缓存/整体build提速。链接器SDK/搜索链/held原子gen单列待实现。（[证据](docs/compile-speed.md#internal-mac-arm64-exact-checked-native-object-memo-experiment)）
- [ ] check→build/test/Agent 批次复用，严格复用已检查内容+权限+编译器/选项+模块策略；不重做可安全复用的 parse/check/lowering；保持独立 action key 与产物 hash 及 recompute 校验、可删除共享本机缓存、版本无效即冷构建。
- [ ] 分阶段计时/可回归基准：同一冻结候选及前版在 Mac、Windows x64、Linux x64 各实测小/中型固定语料，冷构建/热重复/叶子实现修改/公开签名变化、失败与恢复；输出 parse/check/ownership/lowering/codegen/object/link 分项、语义/IR/产物缓存 hit/miss 与可观察失效、读量和执行结果。当前 AOT 已有前端聚合、codegen/object/link 局部 timing；真正分解和可移植增量 native 缓存仍需实现。报告原始分布/中位/P95，区分 OS 文件缓存及进程 startup；只使用有界样例，不虚报规模加速或 20%。
- [ ] 基于真实热点推进模块并行及关键路径、增量原生编译/链接，确定性产物与错误拒绝对照；接口/产物安全稳定后再考虑持久化跨进程查询，避免重复缓存序列化成本或无限增长。

#### 2.4.1a 超大型工程 · 架构验收条件（2026-12-29 用户硬规范；实施待验）

超大型 mono-repo、游戏及 TB 级资源工程是从语言/编译器架构开始的第一等目标，不是事后放大固定数组。此节明确 §1 WBC/类型/所有权及 §2.4.1 编译性能已有工作项的可核验退出条件，不另设完成率或把 D08 全部产品工作强加到 21 P0 分母。现有证据只支持具体受证子集，以下均是设计约束和后续验收，不表示已实施。

| 领域 | 已有边界/不足（现有实现） | 待验收的架构与可重复证据 |
|---|---|---|
| 模块/包 DAG，单仓多包 | `3e5b0f61` 迭代式 no-follow workspace 发现受限实际3/3；`6b7096f1` 安装包 owner 原生组件前缀索引替换旧 O(P²) 两两扫描，独立微型/虚拟对照实际受证（4096 路径的参考 8,386,560 对 vs 24,576 索引步骤，非耗时/真实超大工程）。仍有4096 owner/64 depth/16384 edge、loader 深度64 等当前边界；Git v3 exact root/member 与离线锁/归属已受证，identity lock 批量16路径、256 tree rows、64 blob memo/4MiB，未缓存 blob 可能逐个 Git 查询。历史平坦 portable store 512文件/64MiB/单文件4MiB只是该格式/传输 profile。 | 显式单根 workspace + 多个独立成员项目（每项目根、入口、版本、target/profile、兼容约束、精确依赖），local/shared module DAG 与外部 Git 单包/同仓多个 subdir 精确锁统一；没有源码 package 声明、隐式全局类型命名空间或按显示名合并。按规范化 owner/path、module checked identity、精确 package/version/origin/subdir/commit/权限隔离，明确拒绝重复绑定、版本/根冲突、循环、重叠、symlink、过期 lock。近 O((V+E) log V) 或实际更好；一次解析共享依赖，成员复用同一合法语义/产物身份，不为每个成员重复整个缓存。使用有界小型多成员共享依赖图验证冷图等价、拓扑确定性、错误双位置、权限隔离与真实访问计数；超32位 ID/边界虚拟算术，不制造数 GB 源码。 |
| 增量前端 + 持久语义图 | [source watch](docs/incremental-syntax.md) 每次命中仍真实读取配置/源码并重解 import；轮询对已知文件逐个 hash（8KiB 窗口）；语法缓存默认256模块/16MiB源文本，AST clone/线性 eviction，不含完整 AST 字节预算。已有同进程整图相等、弱 checked proof、窄直接 leaf body replay，不等于按模块持久增量。`5ae7e358` 五成员 diamond 实际同一六帧旧/新 CLI4068185b→73629472，冷语法 miss 9→5（5 独立源码）、共享 leaf 实现/签名/恢复4→1（四成员仍语义重查）、单应用1→1，输出一致；签名变化三消费方准确失败、独立成员成功，恢复及权限拒绝通过，CLI2/2。仅语法调用计数改善、当前单会话有界共享，不是耗时、持久语义 DAG 或跨成员产物。 | 从精确 observed readset 构建持久模块/语义查询 DAG；独立语义接口、实现、依赖、配置/lock、生成项/泛型/布局/授权指纹；维护反向边与稳定共享模块查询身份，dirty 仅传播到受影响下游；叶子实现不改已核验接口/布局时避免无关成员语义重查，ABI/公开签名/锁/权限变化传播到该边界真实用户，不漏重编译/重链接。文件事件只作提示，溢出/丢失/跨进程变更进行有界核验；mtime/size 不作内容身份。小型实际多层 DAG 对照 unchanged/leaf-only/signature/ABI 修改、权限变化、删除恢复、中途保存与跨进程重启，冷/增量当前输出和错误一致，输出每阶段实际读 bytes、parse/check/ownership/recheck/invalidation 和命中率；不得把没有检查错误当提速。 |
| 内容寻址共享 cache + 并行构建 | [native object cache](docs/native-object-cache.md) Win64 freestanding opt-in，fresh whole graph 检查与链接；`05b603e8` 绑定精确 CWANG mode/stock runtime provider/编译器身份，Mac 私有 HMAC test-store 实际 Win64 cross-codegen1/1，冷双 leaf→变更1重编、1无关复用，当前 COFF/PE warm/uncached 字节一致，错误 mode/身份/损坏拒绝；真实跨 host CLI incremental 前置拒绝，无物理 Windows DPAPI/执行签收；Mac 同图 memo、WBC session scoped 正式事实分开；现有 OpenSpec local check 会话不是持久增量 artifact store。 | 跨请求/进程可复用 immutable artifact CAS，action key 与内容 SHA 分开，绑定精确 compiler/target/ABI/backend/flags/lock、checked interface+implementation/transitive readset/policy、provider/tool provenance；按模块/函数等实际安全边界分片，不跨私有 package/用户/权限共享未授权内容。独立校验、原子新代、并发/损坏/中断/错误拒绝与冷构建可恢复；可清理、有限 bytes/entry/live lease、lazy index，不全目录扫、无界复制或每次全图反序列化。确定性并行 topological scheduling，独立就绪节点可并发、共享工作去重，精确先决条件和 action key 单飞、失败/取消不发布缓存、结果/诊断顺序稳定。真实两个 workspace 成员/双进程小图重复、叶实现变更、公开签名或 ABI 变更、坏缓存拒绝及当前执行输出一致；指标记录 peak RSS、worker/queue、artifact bytes、eviction/IO/临界路径，不能以固定磁盘配额冒充语言规模限制。 |
| WBC/编译器身份及验证 | 当前唯一生产 WANGWBC1/wbc/1：fixed8 指令 u8 a/b/c + u32 immediate、每方法256寄存器/2^20指令、每单元2^16方法；u32 section 长度且 eager clone，逐指令保留 dense 类型与 initialized 状态（1Mi 指令×256 即每张至少256MiB载体，未计容器；直接扩至4096则每张至少4GiB，非实测内存）。`SourceFile` spans unchecked usize→u32，`ExprId` u32、parser 未检查递增、checker.rs:1052–1060 全工程 dense 重新编号（待按模块稳定身份+局部 checked ID 切分，而非仅扩大一个全局向量）。新的 WBC2 宽 wire/稀疏验证是协调中的目标，不是可用格式。 | 全工程/跨段 ID、长度、offset、索引用 checked u64/宽表示，禁止 silent truncation；较窄本地 ID 仅在已证明独立 scope/可诊断边界内使用。WBC2 按统一版本、互斥魔数、精确长度/校验、分段索引、sparse/live-state 验证与受控增量加载设计，验证复杂度按实际指令/边/活跃状态与 admitted working set，不按最大 ID/全部方法×全部寄存器分配，不降低 verifier 或 strict completeness；目标明确迁移生产单一格式，旧格式/旧解码只按明确迁移契约处理，不建立长期双语义。用 tiny sparse ID/offset near-limit、伪造宽尺寸、交叉段/重复/乱序/截断、峰值计数和真实小 archive VM/WBC/native 等价验证；报告版本/未支持；不写真实大 archive 充数。 |
| 大数据/游戏资源、GUI/Agent | 已有 raw held range 非负 int64 offset/≤1MiB 窗口，Mac/Linux 本范围验证 >32-bit 稀疏逻辑4GiB/实际4KiB；SHA256 state/held new-only writer scoped，现有 GUID/资源 page 与 hierarchical partition index（per-node 256、bounded 1MiB reads）等受证局部能力；无 TB 实盘、跨调用快照、通用 Win writer/保护 anchor 或大图完整索引证明。 | `bytes`/资源/文件/封包/网络使用显式可验证的64位逻辑长度/offset，分区/chunk/window streaming、bounded backpressure，懒加载索引+分页、稳定路径独立 GUID 与版本/owner、内容摘要、分片增量发布，不需把整文件/整资源集/整压缩包或全图在内存中展开，不靠全盘扫描或一次 JSON/hex。使用 ≤MiB 级真实窗口、4GiB/1TiB 虚拟逻辑偏移（不分配对应数据）、边界 arithmetic、错误权限/ETag/摘要/截断/占用/取消/回收及 process RSS/文件读写字节/对象数量/索引访问计数证明 bounded working set；不把 logical quota、单次 window 上限、旧 transport/store profile 等混成全工程规模限制。D08 完整资源分片/引擎/分布发布实际验收仍是独立产品轨道。 |

通用资源策略：语言/格式表达能力和工作集配额分离。逻辑对象数量、pending graph、代码/数据总长不能受任意小固定上限约束；运行时有界内存、磁盘、CPU、队列、实际 I/O 是必须的，默认预算有依据、可观测、按目标可配置/协商，拒绝必须给精确 code、请求量/边界/实际资源（不得泄露秘密）。不允许通过提高全量 Bytes/数组上限解决流式设计问题；不从虚拟计数推算真实吞吐。**高写入量**另要求有界多生产者 admission/背压、64 位顺序 append 和增量摘要、分片写入、持有身份的临时 stage/原子 no-overwrite 发布、明确 committed/unknown outcome 与恢复/撤销，不因超时自动重放非幂等写入；缓存复用/保留与可安全清理的临时物分开，按 quota/lease 管理写入、索引更新、回收和压缩，保持旧代可读。测试用小窗口重复写入、虚拟 64 位长度/offset 溢出、故障注入（部分写、磁盘/配额满、关闭/取消、占用、断点/崩溃前后、恢复）、写入/临时占用计数，不生成真实超大文件、不将模拟计数作实测吞吐。每项同冻结候选只跑受影响小型实际对照，记录精确 compiler/source/target/命令、输入实际 bytes、logical size、峰值线程/RSS/缓存/读写量、失效范围、结果/拒绝/恢复；全平台及高负载实证后续单独，不制造百 GB/TB 磁盘占用。

#### 2.4.2 默认无系统 C 工具链（CWANG，独立交付轨道）

- [x] 显式0初期 Linux x64 musl 原位 ELF 链接 + Win64 stock PE 路由（**实验性，非最终默认/生产**）：[精确资产、许可、政策、实际收据](docs/cwang.md)。577,808B 发行时固定 ET_EXEC 模板，28 源输入/资产/许可校验并内嵌 notice，Rust in-process 有界 relocation/页 W^X/NX/TLS；最终 CLI ce3e6a5e 独立干净环境无工具/网络7/7（6二进制逐字节与此前00463a9a相同，Linux x64 guest on AArch64 Kiri 实跑3/3；Win仅结构），AOT拒绝2/2、实际 stale/hash/notice防护、policy18/18（显式1 Mac C FFI3次真实clang）。显式0旧Win cache/session/publication及原生hooks暂拒，不触碰旧文件；Mac stock与静态PIE/ASLR仍欠。此前默认未设值过渡行为未全局切换，不改变21 P0签收。

- [x] Apple arm64 compiler-owned Mach-O 初期 stock0 实验（f9141c34）：compiler037f6ff，模板/自有导入修正/内部 ad-hoc signature、PIE 声明且仅 OS libSystem，真实 Mac arm64 空 PATH/fresh HOME Hello/TCP/entropy3/3，独立拒绝外部 exec/网络3/3 零探针、codesign strict3/3（仅验收工具）、AOT2/2/native test1/1；Mac12 minimum 声明不是实际12验收。完整 Apple ABI、官方协议 provider 与正式全默认仍待，[CWANG 证据](docs/cwang.md)。
- [x] 未设环境变量与显式0实际同路由（f53016a3）：独立清洁无工具/网络20/20，18构建+2官方 provider 拒绝，9组 unset/explicit0 SHA逐字节一致，Linux/Apple6产物与此前真实执行的精确 cohort 相同，Win3仍仅结构；policy21/21（独立1外部FFI3 driver calls），ELF2+MachO2。默认验证脚本PS10/10、shell/Actions5静态、前置拒绝4/4，无全量运行或正式签收。已写用户 AGENTS 核心/官方全 stock0、GUI自绘、CI发行0规范。
- [ ] 默认完整覆盖：普通 Wang 程序原生构建仅用随编译器交付的代码生成器、运行时和链接器；不探测宿主 CC、SDK、Zig、Rust linker、PATH、第三方共享库或自动下载。系统 OS ABI 仍是平台边界，不等于无操作系统依赖。纯 VM/WBC 和 Wang 自有插件不因此依赖 C 工具链；自注册 host callback 与原始内存操作不应误判为第三方 C 动态 FFI。
- [x] 用户明确 Git 获取源码允许（非代码编译器/链接器），不将消除外部 Git 列作 CWANG0 完成阻塞。显式 Git 依赖仅按现有 exact URL/commit/lock/cache custody/隔离认证契约使用配置安装 Git（含 `wang build` 已锁定依赖归属校验），不自动安装、不绕过校验；普通本地无依赖构建不调用 Git，依赖安装验收可按需单独允许 Git，仍禁外部 C/SDK/linker/工具下载。
- [ ] 分阶段迁移，非当前默认已完成：Win64 现有内置 COFF/PE 自链接为基础；Linux x64 优先静态 musl compiler-owned runtime/startup 与内置或随发行物交付且校验的链接器；Apple arm64 用 compiler-owned Mach-O 链接器及自有公共 OS ABI 导入信息，不复制未经许可的专有 SDK stubs。宿主 C 工具只可用于发行时构造并验证 runtime 资产，不可要求终端用户安装。未设变量与显式0统一不探测、不回退；已具三条真实普通自链接路径，未实现/未资格目标明确拒绝，正式发行/本机验收仍待。
- [x] Apple arm64 scalable stock0 Mach-O（仍为受限实验性 PIE）：[实际收据](docs/cwang.md#apple-arm64-scalable-stock0-provider)，旧固定64KiB 实际 updater/installer 阻塞已关闭本范围。16KiB 物理占位 + 每个4MiB 有界虚拟间隙，按实际 section 增长，校验/更新 LinkEdit offset 和原 CodeDirectory 全页签名后内部重签，无 user SDK/CC/codesign。新资产296,752B→旧461,808B，AOT3/3，clean4/4（真实81,922B literal RO98,304B），物理 Mac27.3 Hello/TCP/entropy3/3、native Test1/1、实际独立 OpenSpine updater5/5、installer CLI20/20；未声称物理 macOS12/所有 relocation/Apple TLS/GUI宿主/真实安装。
- [x] Linux x64 musl 首个官方 stock0 TLS/H2/H3/QUIC bundled provider（实验性 ET_EXEC）：[精确收据](docs/cwang.md#official-linux-x64-secure-stock-provider-verified-experimental)，单一 pinned Rust graph、release-time 静态 asset2a18bba9、许可证 notice 内嵌、精确8 typed ABI signature 签名/宽度/参数数量校验，CWANG=0 clean8/8（5 ELF + 3拒绝）、AOT3/3，最终五 ELF 与实际 Kiri gate 字节一致。H1/H2 独立 Go TLS/ALPN/trust/duplex/cancel/no replay，H3 同成熟栈生命周期/drain，ARM64 host amd64 guest；不计生产 PIE/吞吐/独立 H3 互操作/Apple/Win provider 完成。
- [x] Apple arm64 官方 stock0 secure TLS/H2/H3/QUIC/Ed25519 独立 profile（受限实验性 PIE）：[实际收据](docs/cwang.md#official-apple-arm64-secure-stock-provider-verified-experimental)，精确5,235,608B资产940b81ab、50输入来源、九typed ABI签名、59 registry许可notice内嵌，无用户 SDK/CC/外部archive/工具。CLI13d2b4c4 AOT1/1、clean8/8（六实际签名Mach-O + 两输出前拒绝），物理Mac27.3 Ed 两RFC8032向量/错误/边界、普通profile、H1 Go TLS1.3/32KiB duplex、H2 Go 256KiB/独立stream/ALPN/取消/信任、H3同栈32KiB/trailer graceful/forced/stale/dangling drain 全实际；该独立profile收据当时GUI+secure明确拒绝（下方新combined已实跑）；Win完整secure provider/独立H3/吞吐与生产全验收未计。
- [x] Apple arm64 独立第四 combined GUI+secure stock0 profile（实验性 PIE）：[实际收据](docs/cwang.md#official-combined-apple-arm64-gui--secure-stock0-provider)，4,324,208B资产4755a8ff、59精确来源、4 GUI+9 secure ABI双指纹、283全局定义仅270普通+13 typed；旧普通/GUI/secure资产逐字节不变。CLI7d276614 AOT1/1、clean4/4（真混合Wang Mach-O+3输出前拒绝），物理Mac真实四进程Ed RFC+边界、Metal 24x16 RGBA8实际像素/所有权/回读d899dea3、独立Go H1 TLS1.3/32KiB/错误CA名称拒绝及恢复。无外部工具/SDK/archive，无回退。可见UI/texture/combined H2/H3/Win GUI/生产与全平台未计。
- [x] 有界官方 Ed25519 验签（[精确收据](docs/ed25519.md)）：`Crypto.VerifyEd25519(bytes,bytes,bytes)->Result<bool,string>`，Ring0.17.14，WBC810 exact Crypto capability；key32/signature64/message≤1MiB，空消息有效、尺寸错误Error/错误签名Ok(false)，VM/WBC2/2含RFC8032两向量、core3/AOT1/asset ABI3，C carrier guard实跑。Linux stock0 secure asset10f9c302，九typed签名、原60许可notice不变，最终CLIafc6a807清洁无工具构建ELF47c787a2与Kiri amd64 guest实际执行逐字节一致；当时Mac/Win0和旧显式1目标在输出目录前拒绝；上方新Apple scoped gate已实跑，Win 后续独立有界 stock0 Ed-only PE 已获 Wine amd64 guest 实际兼容性2/2，physical Win和TLS/H2/H3仍待。不是publisher信任/安装/更新签收，Windows完整官方secure provider及生产Linux静态PIE仍待。
- [ ] 明确 `CWANG=1` 仅用于任意用户自带外部 C ABI/动态 FFI/非官方第三方 provider。全部官方/第一方模块（包括可选 TLS/H2/H3/QUIC/crypto、GUI 和官方库）**最终必须在 CWANG=0**：优先 Linux x64，将已定向实跑的成熟 pinned Rustls/H2/QUIC provider 作为发行时 compiler-owned 目标匹配可选资产/模板，精确许可/ABI/体积/源码及产物 hash，随后 Apple arm64、Win64 及其他承诺目标逐端实跑；不要求用户提供/安装 archive、C 工具、SDK、第三方环境或下载，不自研密码学。官方 Wang GUI 采用尽可能全自绘的控件/布局/文本/主题和一致交互，OS 只提供最低层窗口/输入/IME/GPU 表面 ABI；不要用户 GUI 框架/SDK/CC。链接器段容量/有界重定位须覆盖真实中型 OpenSpine 等应用，而非仅 Hello；GUI provider 同样随编译器以目标匹配、许可/ABI/体积/哈希校验的官方资产交付。当前官方 operator archive1 是待消除过渡缺口，不是可选 hosted 的最终例外；无明文/VM/其他系统工具隐式回退。内置 socket、timer、OS entropy 的安全实现保持 stock0。read-only build plan 报告 effective mode/provider，不提前探测宿主工具；缓存/会话不得跨 mode 混用。非法值与显式0不支持的目标在生成输出、发现工具之前清晰拒绝。
- [ ] 独立产品 `wang-pc-installer`（不纳入21 P0完成数）：Win MSI、Mac DMG，安装/修复/卸载/可选更新，CMD/PS1/SH 与 Agent/unattended/dry-run/结构化JSON/退出码，明确目的地、签名 publisher 与 artifact size/hash、已安装所有权/代际、幂等冲突/回滚；AOT 默认新签名不可变二进制、重启后切换，VM 可选签名兼容WBC事务热更新，不补丁正在执行的二进制。真正 MSI/Cabinet/Installer OS API 与 DMG/UDIF安全安装须官方随编译器交付 stock0 typed provider（无用户 WiX/SDK/CC/第三方 runtime），无 Linux installer；纯 Wang 计划/事务模型非安装成功，必须按真实 Win/Mac 执行/授权另验。
  - [ ] MSI stock0 Win64 native candidate: WMSI envelope, typed12 tables, embedded Cabinet/readback, strict scratch custody, [bounded evidence](docs/msi-stock-provider.md). Actual parser530/writer mock401 and stock Win64 link green; Wine actual ACL custody rejected with no MSI bytes. Independent physical NTFS custody primitives and COM localized database/readback pass f18c27d, pure WMSI2 and fixed 24-row managed sequence17e1ff6 tested, but physical Wang stock PE result/cleanup, native standard sequence and managed lifecycle still open; no install claim.
- [ ] GUI 文件选择：默认独立 `WangSelfDrawn` 自绘文件浏览器（Wang 控件、目录模型/过滤/选择/取消/Agent 语义），可显式 `SystemNative` 通过已随编译器交付的 stock0 typed 系统文件对话框 provider（Win IFileDialog、Mac NSOpenPanel/NSSavePanel、Linux portal 若可用）。OpenFile/SaveFile/ChooseFolder、明确允许的多选、过滤/title/数量/长度上限，结构化 Selected/Cancelled/Unsupported/Denied/Error；UI 线程异步/cancel，默认不自动弹原生 modal，不静默降级或依赖 GTK/Qt/外部 SDK，不把选中文件变成全盘或父目录权限，按明确选路径+请求操作授权并独立验权限/越界/取消与实际宿主。
- [ ] GUI stock0 D3D12 + 无 GPU + 高清高性能文字（用户新增）：Windows 实际硬件 D3D12/WARP 各自 provider；无可用 GPU/WARP 独立 CPU 软件栅格，同一 Wang 自绘控制/排版语义，显式 backend 选择/诊断及可观察 fallback，绝不以 WARP 当硬件或链接当实际。高 DPI/小字号清晰像素、Unicode shaping/CJK fallback/kerning/基线/换行正确性、atlas/glyph/layout 缓存及批处理；硬件、WARP、CPU 分别验证实际像素与性能/帧时/吞吐、资源压力和无外部工具，未全平台/高性能签收。 自定义字体显式加载/切换、字体内容身份与不可变 frame 生命周期、按 face/字号/DPI 等缓存隔离，清晰 hinting/shaping 与许可约束；禁止隐藏下载/替换，格式/错误明确，未全部验收。
- GUI 文字 P0 局部实证（非新增签收项）：Apple arm64 stock0 独立字体 provider，官方 FreeType2.15.0/HarfBuzz15.2.0 源码库独立重建字节一致，仅 OS libc++/libSystem；asset0476b260，CLI66f643d9，实际 Wang 10.56/14.81MiB OFL Sans/Serif held ≤1MiB 上传、digest/face/Latin+Han shaping/小字灰度、旧 face 保留及 close，synthetic CFF 真机；TTC direct native、owner/cap/allocator/recovery/forged descriptor 实证，VM/WBC 明确 Unsupported；AOT1/CLI2/ID1 定向通过。**不是 GUI 全签收**：Metal+font/Win/Linux、复杂 Unicode fallback/图集/frame/DPI 综合实证仍待。[精确证据](docs/font-stock-provider.md)
- [ ] Linux x64 释放包/链接器实证：干净 HOME/cache、禁网络、假 cc/clang/zig/curl/tar 等失败/记录探针及无效 CC/target overrides；真实 Hello + TCP + OS entropy，检查 ELF 无 PT_INTERP/DT_NEEDED，Kiri 实跑与构建时宿主进程探测分别验收。初期固定 ET_EXEC 无 PIE/ASLR 仅可行性实验，不作生产安全签收；W^X、栈 NX、重定位/符号/段/大小/来源验证及后续 PIE 或成熟 bundled linker 单列。Windows PE 跨链接与真实执行分别报告；Mac 同样验证无 SDK/CC 安装的预期路线。

### 2.5 验收门禁

- [x] `f3247b22` 只读 [21 P0 最终矩阵](docs/final-candidate-matrix.md)：所有领域与实际 tracked 测试入口对应，当前 9 项优先复审、12 项仍有实施缺口；同一冻结候选签收数仍未核实（null），不能据此算完成率；main-only 夹具与 @Test suite 分列，禁止空测试冒充签收；`python3 scripts/final-candidate-plan.py --check-markdown` 可验证，给定精确 commit/CLI SHA 且干净源码才判 frozen preflight。Windows 已有单次 `verify-main.ps1 -Stable`，Linux Kiri 离线工具链/资源上限与结构化收据仍需预检，不把规划脚本当作执行结果。
- [x] 10,000 帧纯整数独立 oracle：逐帧状态与 rolling 摘要、最终 state=192/digest=18430，注入首帧/第 2500/末帧偏差精确定位；Mac strict source check、source VM/WBC/native 各 2/2。最终矩阵新增只读 `--recheck-plan ready|all`，按 Cargo package 去重并分隔 Wang 夹具、平台脚本和延后的全量目标；仍需同候选 Windows x64/Linux x64 实跑，不把局部结果计入签收。
- [x] 复用旧 UTF8 Windows corpus 与独立 298 字节 golden，新增 POSIX 有界验收脚本：Mac strict、source VM/WBC/native 各 24/24（1 精确输出、23 应拒绝），组合字符、NUL、ZWJ、UTF-8 相对字节位置和边界，首分歧字节诊断；Linux x64 Kiri 忙暂缓，同候选 Windows/Linux 仍未签收（[UTF-8 门禁](docs/utf8.md)）。
- [x] 复用旧 IEEE28+有符号最小值 golden 与三个已有小型 FMA/固定归约/整数回绕及失败任务测试组，新增 POSIX 有界验收脚本；Mac 四文件 strict、source VM/WBC/native 各14/14，零 unsupported，golden 输出 29 行精确。同冻结 Windows/Linux 及全数值回归仍待（[数值验收](docs/binary-float.md)）。
- [x] 五个旧 SIMD main 夹具 strict 所有权修复：3 个显式 var bytes、2 个独立新建 marker scratch 验实参求值及直接同拥有者读写验尾部/防护字节；Mac source VM/WBC 各5/5，NEKO233 默认 Win64 真实5个 PE逐字节输出一致且重复交叉生成哈希5/5。当时 Mac hosted native 明确 0 passed/5 unsupported，Linux hosted 同 Win64-only guard；当时 SIMD 迁回 implementation-gap、不是已完成契约下降（[SIMD 定向收据](docs/simd-portable-verification.md)）。
- [x] 1.0.10 普通同步 hosted SIMD 精确准入 Linux x64 GNU/musl 及 Apple arm64 小端64位，Win64 默认不变，保留类型/所有权及 fallible/未知目标拒绝。AOT 对象/目标2/2、Mac strict source VM/WBC/native 各7/7，动态 tail 边界各8/8，Linux x64 musl ELF8/8结构链接无 PT_INTERP；Kiri 独立CI饱和未实跑。实现缺口已闭、恢复可复审，仍需同冻结候选 Linux/Win 实跑，不是签收（[定向证据](docs/simd-portable-verification.md)）。
- [ ] 冻结候选上的完整 VM/native/WBC 对拍（正例、边界、拒绝、恢复），各平台分别留证；不为单平台结果冒充全平台。
- [ ] 长稳与性能：解析/装载变异输入、并发取消、热更回滚、服务长跑、固定输入回放；记录吞吐/延迟/峰值/产物大小。
- [ ] 文档、规格、测试与实现同步；发布资产/安装脚本/校验和/许可证一致，禁止覆盖历史资产。

## 3. 非语言阻塞项（独立产品/生态轨道）

以下不应计入“Wang 语言还没落地”，由独立版本和验收推进：

- **D07 原生代码保护**（混淆/加密/受保护会话/生产信任存储与客户端闭环）：安全与发行轨道；当前仅局部 API/夹具证据，不为语言核心阻塞。
- **D08 大型游戏工程**（百 GB/TB 目标、资源分片、分区增量发布）：规模性能轨道；沿用 KB/MB 与虚拟偏移验证边界。
- **WBC native slab / 热点 native 化 / 额外 JIT**：性能可选轨道；不进入语言正确性或下载型热更包。
- **54 个外部官方库**（目录标记 19 implemented / 35 partial，以 `libraries/libraries.json` 为准；见[后端生态生产计划](docs/backend-ecosystem-plan.md)）与 F04 之外的服务生态：独立仓库逐库验收；不把库清单当语言核心完成度。
- **新增独立生态轨道（P1，首阶段 6/6 已公开，生产未签收）**：wang-kcp（可靠 UDP 游戏传输）、wang-spark / wang-hdfs / wang-s3 / wang-flink / wang-doris（数据处理、存储与分析连接），分别按真实协议、资源限额、取消/重试/安全和独立服务互操作验证；不将名称/仓库创建、mock 或本机语法检查当作生产完成，不改变语言 21 P0 分母。高价值功能优先源代码+有界真实夹具，长期吞吐/分布式故障与平台验收另列。
- **proxysss-wang**：`b3bdd663` / `3061ccd4` 固定 loopback 双侧 H2C / TLS1.3 ALPN H2 网关，Linux x64 静态 Kiri/Go 实跑；单 TCP 每侧、多流、96 KiB 方向队列、256 KiB 双向、trailers、取消后同连接存活；拒绝非法转发字段及错误证书/名称/ALPN，无重放。限定 4 双向会话；未签收公网、持续饱和、优雅 drain 或 H3。
- **BlackEngine / BlackEngine-Editor / wang-gui / OpenSpine / 应用模板**：独立项目；语言发布不等待引擎功能；不再维护独立 BlackEngine-Hub。GUI 已有 Mac 独立 Dev/Release 构建、失败重建保留、原生截图与安全退出；`wang-gui e969db2` 在 NEKO233 实测 Windows NTFS owner DACL、私有 Job、原生 headless inspector action、独立失败候选/进程清理。Windows 当前兼容编译器完整 Dev/Release 构建及真正窗口输入仍另验，不能代替语言平台全量门禁。
- [x] **限定 Apple arm64 GUI stock0 Metal 离屏**（`cee7e757`）：GUI Sys 811–814，编译器 `0e5cca784e06c41dea1f259b2ca2af40bf61fbf2220c4f8d932457198c9f61b9`、独立 provider asset `de99d4b3`；CWANG=0 空 PATH/新 HOME/无外部工具或网络实际 native GPU RGBA `d899dea30337bc611d1092c62833d274946ce17348b97884e28d57ec2ce6491d`，可执行 `e3b2eeb7e00e74962ceb69fa2f84d7aa832c0c15b393d5398064dbcd0417deca`。限定 CLI2/2（VM/WBC 显式 Unsupported、伪造能力/ID/carrier 拒绝，普通非 GUI 基础不加载 Metal）；实际窗口/输入/贴图/完整 GUI 与安全组合仍另验，不算全平台验收。见 [GUI stock0 证据](docs/gui-stock-surface.md)。
- **Wasm 实验后端、物理设备商店签名、真实 OTel collector、网站/编辑器插件/ci 格式治理**：按产品需要单列。

## 4. 建议执行顺序

| 阶段 | 目标 | 关闭条件 |
|---|---|---|
| 1 | WBC 全语言 lowering + 差分闭环 | Tour/错误/堆栈/取消/热更语料 VM=WBC=Cranelift；缺口显式列出 |
| 2 | 泛型/枚举/异步/闭包/所有权与持久身份 | 每项有正例/边界/拒绝和 VM+native+WBC 证据；无静默回退 |
| 3 | 原生 AOT 与标准库一致性 | unsupported 清单清零或稳定拒绝；34 历史 implemented 内置包逐项复核及可选 partial tlsraw 独立验收 |
| 4 | 跨平台打包/交叉编译/平台执行与安装 | 当前两条主验平台真实执行、可重复产物、glibc dlopen 回归、MSI 生命周期；其他支持目标补证单列 |
| 5 | 工具链与包管理 | F04 HTTPS/锁/选版/回滚；诊断/增量/编辑器同步；长稳性能门禁 |

## 5. 历史记录

旧 W 批次、历史加权百分比、7/25 与 Foshan 13/25 快照和旧平台计数只保留在 [EVIDENCE.md](EVIDENCE.md) 与历史验证文档，不再作为当前计划口径。

- [x] macOS arm64 stock0 typed Metal WGDL/v2 immutable RGBA texture scoped
  provider: `GuiTextureUpload/Close` WBC822/823 append-only, Reader816–821
  untouched, 515 named numeric builtin IDs unique (exclude interval LIMIT),
  VM/WBC explicit Unsupported; exact v1 retained, actual 32×16 nearest/
  premult-linear UV/tint/clip/order, mixed stale/foreign frames preserve prior
  actual GPU pixels, resource close/cap. Scoped CLI GUI4/4 + lexical Reader1/1,
  clean HOME/PATH empty/deny network/child exec actual native RGBA
  `fb962b5621ac0250a6245a45392b527df0c9ab8e27d88f038c9cfc8d540d11f5`.
  GUI e5dbae77 + combined f1dfce88 exact 285 exports, actual combined Ed25519+
  v2 GPU, ordinary/secure-only unchanged. [Receipt](docs/gui-stock-surface.md#actual-v2-immutable-texture-follow-up).
  No general visible GUI, Windows/Linux GPU, sampled v3 or engine signoff.

## 6. Agent-first testing, coroutine lifecycle and large-suite contract

This is a plan, not a new release percentage or a claim every driver exists.
Stabilize the language and primary test runner first; GUI/game adapters follow
language release. No enormous physical dataset or desktop automation is required.

- [x] Shared checked test discovery, PascalCase annotation, exact/filter/group selection,
  strict zero-execution/invalid-signature rejection, ordered framed native receipts,
  bounded owned WBC/native capture, and conservative current-graph affected planning
  (wang-tests-affected/1, primary Mac focused receipt ef4dba8e). Existing per-file
  concurrency remains bounded; affected planning is not historical coverage proof.
- [ ] Awaited coroutine test lifecycle: actual successful/failed async tests, explicitly
  observed terminal failure, unobserved root failure, cancellation and owned child drain.
  Failures must be structured, not inferred from arbitrary captured output. Verify the
  current source changes on the frozen language binary before checking this item.
- [ ] Large-suite runner: stable portable test identity (member, normalized project-relative
  file, qualified declaration), independent of ephemeral numeric compiler handles; exact
  collision rejection, explicit deterministic opt-in shards, conservative workspace-aware
  affected plan including manifest/lock/deletion uncertainty.
- [ ] Streaming machine results with versioned header/row/final aggregate, bounded VM capture,
  bounded reorder buffer and backpressure, no unbounded per-worker retained output; explicit
  incomplete prefix/infrastructure failure on cancellation. Existing JSON inventory distinct.
- [ ] Cooperative test deadlines/cancellation and resource budgets per case/file/run,
  structured teardown even after assertion/panic/timeout, scoped fixtures with owned
  scratch or loopback endpoints, no process-name kill/global cleanup. Unsupported
  cancellation/isolation must report its boundary, never falsely pass. Tiny synthetic
  cases and virtual counters/offsets verify huge logical scales; no huge data allocations.
- [ ] Optional agent-native test-driver contract, after language release: explicit authorized
  app/session, versioned capability discovery and semantic inspect/action/wait/capture/replay
  operations; stable element IDs, structured results/errors, local loopback or in-process
  transport, bounded input/output, explicit cancellation and deterministic fixture control.
  Default deny arbitrary shell, public debug ports, whole-desktop input/capture,
  unrequested application access or arbitrary network services. Record which adapter and
  app state a receipt proves: headless service, VM simulation, native app window, or
  supported game client. A game adapter may inspect scene/UI IDs and perform explicit
  authorized semantic click/keyboard actions; screenshots scoped to declared app/session.
  Keep providers optional stock CWANG=0 and never substitute a screenshot for interaction
  or full-platform validation.


### Current primary feature checkpoint (2026-12-30)

- Mac stock0 exact source candidate `1975465df82c77aa5a1f0f45088ec0c3f355f11a955b85b089da4dc1e821930b`: typed managed class collection/global roots and direct checked moves, native and WBC selected execution; WBC cooperative console, portable pair select/timer and explicit timer capacity, structured async test terminal observation, typed Mock, bounded JSONL/VM capture, and checked DateTime arithmetic covered by affected actual tests. Latest retry 16/16, prior focused pass rows and exact per-feature evidence remain separate (overlapping tests are not summed into a coverage percentage).
- Accepted eight Mac stock profiles manifest `d9bee71a2b3aeed65ad81eb182825bdf3bb2eb243223f6a31597c1d92c6fc0c0`, all source/hash/signature receipts validated; nonprimary old assets refuse on stale source. This is a verified primary feature checkpoint at workspace version 1.0.10, not a release or final all-primary pass. The 1.0.11 version-only source/asset freeze, complete primary-platform final acceptance, then all four remaining official desktop target gates are required before one complete release, as the owner selected.


### 1.0.11 primary candidate checkpoint (2026-12-30, not released)

- Normal main candidate keeps workspace version 1.0.11 and all eight Apple arm64 stock0 profile assets from exact manifest `d558d7c095d34486b798d62e714d917fb3899fe376ea7b62d24307fe4582bbde` (40 verified files, eight repeat links and strict signatures, exact source closure; 32 asset bytes changed). Other provider assets remain historic/stale and are not promoted.
- Primary Rust execution reached all 330 core targets (initial 2284 passed/99 failed/6 ignored, then exact core units 7/7 and affected 28 targets 273/273 repaired); additional focused ownership, worker snapshot, capture, SQL, batch and CLI/API fixture controls are recorded separately. CLI affected final 61/61, AOT Mach/typed catalog 13/13, host/embed/wasm original 92 passed/3 failed subsequently exact 3/3 cleared. Counts overlap and are not a release coverage percentage.
- Exact source baseline tracked493 files, 57,059 discovered cases. Old protected candidate prefix and independent roots plus affected TaskLambda retry: raw 57,048 pass, 6 fail, 5 explicit platform skips, zero unsupported. The six failures are exact backend/hosted-only scope cases in `tests/BackendScope.json`; raw statuses and provenance retained; not a same-hash full aggregate. New checked float-match and Weak count controls add tracked candidate coverage and must be included in the next inventory.
- Old first WBC test root was bounded at 600.094s: 321/399 completed files, 5,120 pass, 11 fail, 57 unsupported, 3 skips, 47,362 missing cases, no full summary. Current candidate fixes actual source/WBC typed decimal, log, task independent cancellation/join, immutable worker-global view snapshot, affine local Rc, scoped Weak count and synchronous helper memview lifetime; targeted actual positive controls passed. Closed pure-vector batches: strict actual 1,024/1,024 Divmod, 16 owned 64-case children, elapsed 1.70s; no global/task/host effect permission broadened. Exact float-match positive now WBC; original CheckedIntegerOperationWidth still reports seven unresolved methods (was 13). Remaining whole-project/individual WBC support gaps and untouched generated cases explicitly pending, not inferred pass.
- Mandatory WBC global initialization now fails closed before either executable or library publication if any required slot, initializer lowering, ordering or dependency is unrepresentable. Protected compiler `86f1e65be8b0fb6336766dd3e92ecc4c228b878c5ebf9d409b9f9e2c79f6b13f`: targeted core and CLI 5/5; actual strict valid initializer emits `INIT-WITNESS`, adding an unused unsupported pointer global now exits 1 with `E_WBC_INCOMPLETE` and no output (previously false-green). No global state is silently omitted.
- Next scoped protected compiler `5fa43c543dfc8c80aef901c483268b579ba654c6b2e2c61bf38d163040516d3c`: actual strict WBC 13/13 across CheckedIntegerOperationWidth (resolved), CheckedBoolIntegerCasts, StatementFlow, CheckedIntegerContextExtension, F2ResultTryReturn, and ErrorsResultFlow; core exact range/hidden pair 2/2. CheckedWideIntegerLiterals still has two unsupported selected tests due to one unresolved unsigned-magnitude function and its caller. Installer targeted local synthetic units 5/5 and integration 9/9; no live install or physical Windows qualification. Prior missing WBC lane (86f1) ran Utf8 1,024/1,024, but View and Calendar Format each exhausted 120-second owned watchdog with zero batch-eligible methods and no complete case rows; 75 files remain unrun in that lane. This is not a full same-candidate acceptance.
- Next affected compiler `5042b563e0cbba5d72662d3add62ac7ea2143958b944acd1cd328fd3914ee07a` strict WBC original and new cases 12/12, including CheckedWideIntegerLiterals (both resolved), exact fresh local uint64 Array/List constructor/push/get (marker and host refusal controls), scalar flat Option and one-visit flow, lexical paired Arc strong counts, and ordinary task/token cancellation. No general unsigned collection/Any/task or raw handle authority claim. Native primary main root: 52,549 passed, two failed, two unsupported files, 379 attempted (exact 379 runnable file identities; 22 zero-test files, three explicit platform skips), elapsed 52.003s. Native smaller roots 111 pass (four WangFetch files unsupported), stdlib root 4,384 pass/71 files, separate compiler receipts retained. The native target-specific timer/completion refusals and WBC-only blocking assertion plus independent ordinary native control were directly checked in the exact case scope manifest.
- Exact later compiler `ac510ece6a2f9d146565ab39adc4f198ae9a79d8705f669740f0436ab8b71c66`: existing native affine class and new self-vs-target await cancellation + wide outcome three actual passes after two direct await cancel checks; source/WBC/native DateTime 23/23 each with allocation-free label/quote path, Calendar Format 1,024/1,024 with exact 16 owned 64-case pure batches, plus earlier View 1,024/1,024. Sealed concrete scalar-class proof retains exact owner/field/virtual checks and rejects reference fields/unknown effects. The prior two missing WBC files are now verified on later pins, other 75 still pending, and WangFetch stock transport/typed String field parity remains unqualified. Raw WBC older small roots 98 pass, four fail, one skip, 18 unsupported; example cancellation now fixed; three WangFetch Parallel field identity failures remain pending. None is a same-candidate complete acceptance.
- Lexical paired Arc actual three core tests pass: original repeated counts/scope/loop/return, partial RHS failure before old retirement with exact StrongCount4 and recovery, and explicit escape/cancellation refusal. The initially observed five live registry handles are exactly the immutable interned dispatch strings Arc.New/Downgrade/StrongCount/Get/Upgrade; every handle resolves to the exact unique string, identical IDs over 16 calls, only these known test cache entries released and registry returns to zero; reexecution repeats proof. No owner, Weak, Option or prefix root left. No generic cache or lifetime cleanup change.
- Exact selected direct-test archive stage `46cbf127b5c0d14fdaeed67d0b9d5e4bfbe2d71a0f0be582b557ae4eab8f7c1d`: core5/5 including unread mandatory init, recursive exact calls, only selected export/closure, normal Build byte/visibility parity and hard global refusal, CLI1/1 exact selected artifact. Actual formerly unsupported SoakLoopbackProtocol1/1 now strict WBC. Existing F2InlineOption3, F2DefiniteInitialization2, F2Float32Bitcasts3, F2ArrayElementInference3, CheckedTake2 and F2ExplicitVar2 remain unsupported under whole selected scope, no arbitrary rescue, nominal/opaque/unknown graph stays refused.
- Frozen WBC continuation at exact `46cbf127b5c0d14fdaeed67d0b9d5e4bfbe2d71a0f0be582b557ae4eab8f7c1d`: 58 files/34,048 passed, additional disjoint 11 files/5,120 passed, and untouched golden runner2/2 passed. Separate prior3 files/3,072 remain earlier-pin receipts; no cross-hash aggregate. Four unqualified 1,024-case file wall watchdogs: ordered Replace and Cron Step 120s, KeyCollision and SetMembership 180s; Cron Weekdays untouched. No partial case rows; remaining 5,120 identities to be executed as bounded disjoint exact shards. No arbitrary worker cleanup or synthetic summary.
- Exact String channel field resource candidate `5e3cb06574e513ad3b05ecbd2bb9c5cd903ae698931f892512f72d5722e53270`: actual core host1, adjacent i64 field1 and all four synthetic typed field/constructor/public parameter/custom-host integration controls passed (two source-invalid fixture-only corrections). Verified local immutable source constructor flow, exact String-only payload and field pin, typed public parameter guard before user effects, unrelated ordinary String channel and integer Select preserved, public generic custom host cannot enter typed archive even via forwarding wrapper; ordinary custom untyped Probe42 still passes. No generic raw Ref/coroutine/unsigned archive authenticity claim. WangFetch Parallel original three no longer fail channel identity; all three reveal separate `expected a Task receiver` from `Flight.task:Task` field generic storage, still unqualified, not a completed tool migration.
- Exact protected `5e3cb06574e513ad3b05ecbd2bb9c5cd903ae698931f892512f72d5722e53270` finished the five remaining generated WBC files via 160 disjoint 32-case exact checked identity shards: 160/160 verified, 5,120/5,120 pass, zero fail/skip/unsupported, no watchdog. Terminal receipt SHA `06ef2895d1c4338d659b54126f4158618ed9587fea4bceb4722118e7b61e8269`, lane `98fa8da645875d3469fe4d3407e76cd77fa9a8200693586feacc40ff2b0a1294`. All original 78 missing files now have completed actual separate receipts (early 3,072, current 46cb separate lanes 39,170, final five 5,120 = 47,362). This is distinct-pin diagnostic evidence for exact previously missing cases, not complete frozen acceptance or removal of 57 prior unsupported identities.
- Exact protected `461dcd5253e94bfbbb0211434ccf34862ec10de37bb5a6f3d8bb38c4b0468c4b`: task-field pin/marker/worker/readonly/custom-host controls 4/4, lexical tagged Arc controls 3/3, actual original WangFetch Parallel 3/3 and OwnedLocalArcRecords 1/1 strict WBC. This is the narrow ordinary launched detached unit local task field and exact lexical unsigned-tag/Arc claim scope only; no generic raw task fields or implicit cancellation on field release, and no wider record ABI. A separate marked-class direct-host pre-effect ingress probe reproduced four invalid arguments (wrong nominal, null, stale and foreign image) reaching the body and incrementing its trace. Exact pre-effect validation now admits existing tagged complete lexical owners and live nominally exact same-image ordinary objects (typed or erased slot), rejects those four plus an untagged lookalike before effects, and refuses public generic custom-host entry on an archive with marked borrow obligations while preserving ordinary custom-host execution. Final targeted integrated Rust 10/10 (including adjacent lexical class), new protected `c0fa25605b25a12228138e1d7ffe4e88df7270931be417f9b0884c6329de45e7` true original WBC Parallel3 and OwnedLocalArcRecords1 all pass; no generic mandatory lexical-tag or ordinary class ownership claim.
- Exact protected `c0fa25605b25a12228138e1d7ffe4e88df7270931be417f9b0884c6329de45e7`, all 57 previously unsupported first-root case identities rechecked: 28 actual pass, 26 unsupported and three hard preparation failures, zero missing/watchdogs; terminal receipt SHA `281bfd5fc428d26cf652121f3d30a7c52bdf5614b7a71d5346d5a3eed3f7bba4`. Six of 26 are explicit raw native-pointer capability boundaries, current exact source/native 6/6 each and WBC exact E_WBC_INCOMPLETE unsupported retained in the named BackendScope manifest. Remaining 23 are genuine portable WBC coverage gaps (20 unsupported: checked take2, narrow array inference3, definite init2, explicit var2, binary32 bitcasts3, inline Option3, reflected write1, void slots3, generic RcOption1; three hard global preparation failures). No release result promotion.
- Exact `c0fa25605b25a12228138e1d7ffe4e88df7270931be417f9b0884c6329de45e7` standard library WBC diagnostic: 71/71 tracked checked files, 303/303 bounded disjoint shards, 4,386 identities; raw 4,380 pass, 0 fail, 5 unsupported raw-pointer cases, one explicit Windows-only skip, no watchdog; summary SHA `6648b91b30cc9ff2ca38220d27afb1e93f76bfca04ca2c57fa2c17965de8e191`. All five raw pointer cases actually pass source/native under the same pin (5/5 each), exact named WBC refusal recorded in scope manifest, Windows-specific raw extern call remains unqualified outside Mac. No other observed stdlib WBC red in this diagnostic or candidate release promotion.
- Exact current WBC stage: fresh scalar-class constructor match3/3 and original F2DefiniteInitialization2/2; missing-literal reflection2/2 and original1/1; local stamped narrow arrays four exact widths (owner lifetime, pre-spawn refusal, stale/foreign/range controls) and original F2ArrayElementInference4/4; two-phase global reference defaults and old-view preservation, original F2GlobalBufferQuery1/1; exact generic RcOption identity inline without emitted method/export, original1/1 and all five corrected ownership/specialization/reflection/dynamic controls. Final protected `bfbd3bb6aaca6ef8df5c91fd2fc3407b7a7227569cb117318d7049fa308135bd` exact Any global typed values and same-image replacement refusal actual Rust2/2, erased controls2/2, InitializedAnyGlobals strict WBC1/source1 and F2GlobalBufferQuery strict WBC1; earlier integrated current focus raw18 pass/3 fail, corrected exact9/9. Nine of 23 previously identified real WBC gaps now have actual focused resolutions, 14 remain. The five strengthened Any typed dynamic cast assertions expose a real native capability gap: InitializedAnyGlobals native strict returns E_NATIVE_ANY_INT (one unsupported file, exit1), retained as a release-blocking implementation gap rather than weakening the fixture. No general Any native carrier, raw class ownership, unbounded task handle or hot generation promotion claim.
- Exact later `bfbd3bb6aaca6ef8df5c91fd2fc3407b7a7227569cb117318d7049fa308135bd` remaining-14 selected WBC identities rechecked: all three F2VoidValueSlots pass, ten unsupported and one hard preparation failure, zero watchdog/missing. Summary SHA `911f0343c521d2420987ee323edbe5df2c8017ac6a05ac45c4c71d52cfb28bd6`; 11 real WBC cases remain (CheckedTake2, F2ExplicitVar2, F2Float32Bitcasts3, F2InlineOption3, RcOptionGlobalStorage1) before the next verified fix phase.
- Release scope clarification: `tools/wang-fetch` is an independent standalone hosted transport utility using system libcurl/WinHTTP, separately built/scripted, not packaged by the 1.0.11 stock compiler/host distribution or used by the normal Get/resolve/install Git path. Its known four native unsupported files and older raw 18 WBC unsupported cases are retained as separate unqualified ecosystem evidence; full stock0 WangFetch public transport migration follows the language release under the owner’s release-first direction. Private HTTP root/task/prepared-upload proofs do not qualify the public tool. No claim the entire ecosystem is stock0. The five actual stock0 desktop compiler/host packages and required declared builtin/runtime capabilities remain mandatory, not waived by this separate optional-tool boundary.
- Latest protected `aec3822bb63a4e3119bc269769ee38e7e6a358cfedd7a9de01a5c0bb1ad61020`: closed private nonhot signed-int64 Any initializer/call-domain proof, actual strengthened InitializedAnyGlobals native1/1 CWANG0 and AOT Any family7/7 (not arbitrary dynamic Any; no C ABI widening). Exact original WBC F2Float32Bitcasts3/3, RcOptionGlobalStorage1/1 pass. Root-local optional Rc generation custody and private class-var direct-call proof controls after source-valid fixture-only correction all8/8, including failure cleanup, alias/foreign/stale/forged high bits, generic/public/raw helper denial, exact section42/marker and failed-init old-generation retention; existing class lease/marked host/mandatory global negatives passed in previous focused group. Actual prior WBC gaps now seven (CheckedTake2, F2ExplicitVar2, F2InlineOption3). An isolated original var-before-take control passes; full original var still fails mandatory certified-root preflight, including a separately isolated ordinary worker, and actual take semantics remain open. No broad raw pointer/ownership or worker claim.
- Exact isolated original F2ExplicitVar fallible worker contextual signed-field read proof: new targeted core integration3/3 actual, including original worker source with unchanged panic/channel/Arc cleanup assertions, signed minimum widening, and Any/unsigned/readonly rejection. WBC-only declared I32 field→checked I64 read, exact nominal/slot/receiver and no write widening. Full original F2ExplicitVar project still includes unresolved take path, so no promotion of its raw file-level prior identities until current comprehensive take proof. Seven prior WBC cases remain unqualified despite this underlying worker defect being fixed.
- Exact protected `ba77ff2579aae436f4a5fb805bd1bc4887575b7cbefc32e66175f5014d10a363` private scalar class take scope: one-shot verified last-argument direct call transfer with exact fresh/local snapshot, complete preflight, caller alias retirement, reinit/shadow and failure cleanup, no public/dynamic/native/task/branch/owned-return widening. Corrected exact targeted take4/4 actual; affected existing var4/lease2/isolated worker3 passed preceding focused compiler, source alias/consume negative retained. Original CheckedTake2/2 and full F2ExplicitVar2/2 strict WBC pass (including worker/channel/Arc cleanup). Last three prior real WBC identities remain unsupported within F2InlineOption, sole conditional match move method and its caller; no whole-file skip or fabricated pass.
- Required editor release input custody: isolated exact official npm lock packages (TextMate9.4.1 and oniguruma2.0.1) verified and offline dependency installation passed; exact pinned OpenIDE SDK ZIP verified, safe selected SDK/license/NOTICE extraction retained without global tool install. OpenIDE package now requires its own MIT LICENSE plus exact SDK Apache-2.0 LICENSE/NOTICE, and exact six archive identities and byte hashes; synthetic packaging control accepts exact archive and refuses unexpected seventh entry. No editor or SDK final-compiler package/release qualification claimed yet.
- Exact final previously unresolved InlineOption cohort `eacca3df340aaff92ca3e806b18c7c8c51dd9dd66306850e6b11c9e7c6bbe4b3`: checked conditional match with one fresh untouched scalar class root, one selected direct take arm, exact non-taking branch retirement, ordered subject/guard/result and strict matching live/dead join; no after-use/reinit/escaping owner/class-param/dynamic/task/native/handler widening. Focused 12/12 actual (new3, take4, lexical lease2, flat Option flow3), original F2InlineOption source/WBC/native each3/3 actual CWANG0. All original 23 real portable WBC gaps from the prior57 exact recheck now have successful affected original-case receipts across distinct protected candidates; remaining six of prior57 are the explicit raw native memory boundary (actual source/native pass, WBC refusal). This is completed targeted defect remediation, **not** same-candidate final qualification, formal P0 signature, or cross-target release. Required final coherent provider source/asset freeze and complete current Mac primary gate before actual other desktop regression remain.
- Windows x64 required provider structural candidate: exact coherent 28 source/asset paths manifest SHA `76d578529db4be11cca6df677739ebc4904e68faf42e02121b6ee58440974599`, current ordinary four AMD64 COFF objects with fresh Types marker, Ed/D3D12 templates deterministic and current source/import/notice closure, new secure canonical PE5ded494f (69 exact exports, 241 unique named imports, alias descriptor normalization verified), locked secure archive actual30,774,252 bytes. Shared actual Rust structural validation 4/4 (secure/Ed/D3D12 current actual COFF+refusals and ordinary pair), all 64 Mac renderer inputs unchanged. No Windows process/package/install/runtime execution on physical target, not a P/5 signature; remaining Linux/ARM64 provider source/asset coherence and final Mac full gate first.
- Linux x64 and ARM64 required provider structural candidate: exact coherent 18 source and 20 asset paths (36 changed, two notices unchanged), manifest SHA `96957648b8bce0f1d3d59ed0763853654c2a3fcd3c939ca4e05a6bdcacf6dcfd`. Same-distribution Zig CRT/libc/compiler_rt custody and locked offline base/secure deterministic links, actual ELF ET_DYN static PIE x64 base/secure (56/14613 RELATIVE) and ARM64 base/secure (72/12607 RELATIVE); NX/W^X/RELRO, no interpreter/needed, exact imported-entry relocation authority and no unsupported PC32 external fallback. Independent source/asset/ELF peer checks, shared actual Rust structural10/10 and target predicates7/7; no Linux process/runtime/install qualification (0/5 unchanged). Final required Windows ARM64 provider and same-candidate Mac full gate remain.
- Windows ARM64 readiness only: public manual standard free `windows-11-arm` run [52710369834](https://github.com/neko233-com/wang-mig/actions/runs/52710369834) at exact `652a6eac8b178d8076173ee8d6dc42b060aae959`, actual native ARM64 OS/process, image win11-vs2026-arm64 20261213.244.1/Windows build26200, VS18.13.12503.80/SDK10.0.26100.0; all four exact System32 export lookups resolve and release (UCRT SEH resolves ucrtbase.dll), all six volume probes NTFS at this image. No invocation of resolved symbols, Wang build/runtime/package/install or provider qualification. Final runner must recheck actual process ISA and NTFS writable installation/rollback path, not assume future images retain NTFS.
- Scope separation for the release-first decision: current supported 1.0.11 candidate must close the identified defects, validate the exact declared stock0 compiler/runtime and provider capabilities on all five required desktop targets, exact source/WBC/native corpus and named refusal controls, SDK/editor/package/install/rollback, with no missing or pending result promoted. The broader 21 P0 architecture ledger remains separate (9 review-ready, 12 implementation gaps, signed count null); generic ownership/Any, full coroutine/runtime/schema/hot evolution, persistent graph/cache, and other not-yet-implemented architecture are explicitly not claimed as complete. No implied waiver of current bugs, mandatory platform/capability tests, or whole ecosystem stock0.
- Coherent final common-C candidate structural refresh: exact Windows Runtime.Platform/CPU canonical target/architecture macro and complete string length (no NUL/truncation), strict test assertions; Mac8 candidate manifest `5e8d2eac63b402e1a3cbce71fc9c0a439789887db1733499e73a6b3499552b22`, Linux final20 `c8ae6b27efe9d248807bdb088c052934abd2107c0010303dd980d9f57d695f51`, Win x64 final17 `bb98dfaf1ba7b3ed83f24771cf518d508c2625e7cd9814773d1d2d07b81db679`, Win ARM64 final combined `4941cf48852308d12646668b9ac059efd4e12ccdf64524a3a1e8759c619323ac`. Actual coherent deterministic links and independent source/hash/import/export/relocation/unwind structural peers; ARM64 exact base210 and secure219 checked maps, scoped scalar owned Task/local nonblocking Channel and typed platform dispatch, same-distribution native LLVM SEH/CRT custody, opt-in Cranelift final frame guard with original source/license and exact path-only lock change. No arbitrary task/coroutine/FFI/GUI/font feature coverage implied. All five target provider structural link cohorts now exist; **0/5 same-candidate actual package/runtime qualification until hosted final gates**. The user now prefers genuinely free standard public hosted runners all architectures over local machines, Mac ARM64 primary before the four other actual targets; one same-source Wasm input bound to exact commit/tree/hash/bytes is shared, no paid/larger/private or repeated full matrix.
- Final primary same-candidate qualification, remaining WBC/native scoped gaps, physical Apple packaging and four other official desktop targets remain pending. Release denominator stays 0/5 verified, formal P0 domain signature unchanged. No release tag, no global Latest or site deployment, no nonprimary binaries represented as current.

中文：这是已修复范围的阶段源码候选，不是 1.0.11 正式发布或 Mac 完整验收。保留原始失败、未支持、跳过和未执行数据；各平台实测及正式签收仍按用户选定五目标集中完成。
