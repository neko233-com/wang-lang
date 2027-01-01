# Wang 贡献协议

本文件是 Agent 和维护者的工作入口。**先确认契约，再写实现，最后集中验收。** [专项门禁与交付规则](docs/developer-gates.md) 是本协议的一部分；按受影响领域读取。**长期授权（2026-12-22）：验证门禁通过后，Agent 可直接 `git commit` / `git push`、打版本标签与执行发布，无需逐次请求授权；凭据与认证材料仍不得写入仓库，内网 SSH 安全规则与独立仓库边界仍按本文件执行。**

## 0. 用户长期规范（2026-12-19）

- **Wang 最新规范与精确版本（2026-12-30）**：所有新项目/库使用当前实际已发布且本目标独立验证的最新 Wang 规范，不维护错误旧语法或旧编译器回退；不得把历史签名数据静默重解释。每个项目必须明确版本（当前使用精确工具链版本 sidecar，后续迁移到唯一严格 manifest 字段）；禁止浮动 Latest 或未验证平台包冒充当前发行。
- **发布完整性与分目标发行（2026-12-31 用户最新更新）**：保留历史 1.0.11 精确标签、已验证资产及逐目标证据，不改写、不覆盖。当前及后续正式发行允许五个桌面目标独立就绪、并行包装和逐目标发布，不因单个环境未就绪阻塞已经真实合格的其他目标；每个目标必须取得同一冻结源码的独立实际验证（本机结合 Kiri），既有用例仅在实际受影响范围、依赖和工具链身份可证明未变时复用，增量修复仅复验受影响用例。包装阶段只生成已就绪目标的发行资产、精确身份/版本/目标记录和校验清单，不嵌入功能、安装或回归测试。包装完成后立即另行对该目标最终实际发行包做短小定向验收（2027-01-01 用户明确），验收合格才发行；具体见下文，不重复既有有效的源码或其他目标测试。分目标发行使用明确受限范围的稳定标签及实际目标收据和目标校验清单；同一标签只允许追加同一冻结源码的已验收新目标资产及字节完全相同的共用资料，禁止覆盖已有资产或标签、混入不同源码；源码变化必须新补丁版本/标签。五目标全部同源完整交付后才可公布全局完整校验清单并提升全局 Latest；分目标发行不冒充全平台、安装执行或完整 Latest。不同 workflow 修订可独立记录，但不得变更标签产品源码/资产归属。
- **执行环境（2027-01-01 用户最新规则）**：后续版本默认在用户 Mac ARM64 上以受控 Rust 交叉工具链并行包装五桌面目标，不要求为包装连接各目标物理机器。仅在目标包装链确实暂不可交叉构建、签名或生成所需正式格式时，按目标使用已授权的免费标准公有 GitHub hosted runner；禁止付费、大型或消耗私有额度的 runner。Mac 本地遵守资源预算；Windows 用户正在使用时总 CPU 不超过30%，达到阈值停止/暂停自身任务，禁止重编译或影响他人进程。必须记录实际运行、避免重复全量门禁；既有有限维护者资格验收脚本允许按已审核路径使用，不增加客户运行时依赖。
- **永久开发、测试与发行平台范围（2026-12-31 用户明确）**：Wang 正式发行范围仅 Windows x64、Windows ARM64、Linux x64、Linux ARM64、macOS ARM64 五个桌面目标；Linux 正式发行使用静态 musl。永久不支持 Intel Mac，不构建、测试、上架或分发 macOS x86_64 产物，不在安装器、更新器或站点提供该入口。Web、Android、iOS、游戏主机及其他平台为独立可选范围，默认不开发、不测试、不构建平台发行资产，也不作为初始或后续桌面正式发行阻塞门禁；保留明确目标能力与拒绝边界，仅用户另行授权后实现和验证，不将未支持/未验证内容标为通过。若桌面产品自身确实需要内嵌共享 Wasm、官方 SDK 或其他构建资产，仍须核对同一冻结源码、版本、ABI、完整性；真实桌面消费验证归入独立验证阶段，不在包装阶段重复。这不等于独立 Web/移动平台资格，也不授权发布其未验证产物。
- 编译器发行体积仅作统计，不设 32 MiB 或其他固定大小门槛。继续检查产物完整性、平台、安装回退及不可信输入的安全边界。

- **工具链只用 Wang**：新增工具、脚本、小工具、自动化、业务代码一律用 Wang（`*.wang` / Wang CLI 子命令），禁止新增 `.py`；缺能力先写/补 Wang 库再使用。

- **默认只验证 CWANG=0（2026-12-29 用户硬规范）**：目标是用户安装 Wang 后尽可能不依赖任何外部东西，未设置变量等价于 `CWANG=0`（默认不再有 hosted 过渡）。默认开发、定向/全量测试、CI、跨平台、安装及正式发布验证统一显式设 `CWANG=0`；禁止历史 unset 的 hosted 回退，不因通过测试而改成 `CWANG=1`、自动安装/探测 CC/Clang/MSVC linker/Zig/SDK/Rust 工具链、第三方动态库、PATH、系统环境或下载工具。普通 Wang 包及系统 OS ABI（socket、timer、OS entropy 等）应使用随编译器交付的已校验运行时与链接器，VM/WBC 照常。**全部官方/第一方 Wang 模块（包括可选 TLS、HTTP/2、HTTP/3、QUIC、crypto、网络协议与官方库）最终也必须 stock0**，通过随编译器交付并按目标验证的官方 provider 实现，不要求用户选择/安装/提供 archive、SDK、C 工具或系统环境，不从零自研密码学。 官方 Wang GUI 也必须 stock0，控件、布局、文本排版、主题、绘制交互尽量全自绘并跨平台一致；系统仅提供底层窗口、输入/IME、GPU/显示表面等 OS ABI，不依赖用户安装系统GUI控件框架、第三方 GUI/SDK/CC。 文件选择器允许用户明确选择 `WangSelfDrawn`（默认，自绘且跨平台一致）或可选 `SystemNative`（官方 stock0 typed OS file-dialog provider）；Open/Save/Folder/多选/过滤/取消按明确选项、数量和路径上限返回结构化 Selected/Cancelled/Unsupported/Denied/Error，不自动弹系统模态或静默切换，不要求用户安装 GTK/Qt/SDK，Linux portal 不可用明确拒绝。仅选择的准确路径和请求操作才可按权限契约授权，不凭选择器自动开放全盘/父目录/删除或其他操作；可行时异步取消和 UI 线程约束，不占用工作线程等待。 官方 `wang-pc-installer` 面向 Windows MSI 与 Mac DMG（不为 Linux 新建安装目标），安装/修复/卸载/可选更新及 CMD/PS1/SH/Agent 无交互、dry-run/JSON/退出码/幂等/回滚必须走同一受检事务；默认 AOT 新签名不可变代际、重启切换，VM 可选签名兼容 WBC 热更新，禁止修改正在加载的二进制或宽泛删除用户文件。真正 MSI/DMG 底层 provider 也须 compiler-owned stock0，不要求用户 WiX/SDK/CC。仅任意用户自带外部 C ABI/动态 FFI/非官方第三方 provider 才单独显式用 `CWANG=1`，不计默认验收；当前官方协议原生 operator archive1 只是过渡缺口，必须迁为官方 stock0，不能长期列作可选 hosted 例外；禁止回退到 VM、明文或别的 hosted provider 冒充成功。编译器本身与运行时资产的维护者发行工具构建、宿主 ABI 夹具可另行验证，不是用户程序编译的外部前置条件；不以这些工具的存在证明 stock0。目标尚不支持、ABI/缓存/资源边界未证明或历史测试依赖 hosted 时明确失败并修复，不跳过/过滤、不虚报。按精确 commit/CLI hash 记录 fresh HOME/cache、无网络、外部工具探针拦截、实际 ELF/PE/Mach-O 与执行证据；链接不等于运行，实验性固定 ET_EXEC 不等于生产安全。初期 Linux x64、Apple arm64 实验性与 Win64 普通 stock0 已有定向证据；官方协议/GUI provider、其他目标、Win stock generation/session 与生产全门禁仍按 [CWANG](docs/cwang.md)/[PLAN](PLAN.md) 实际状态。
- **官方 GUI 渲染与文字（2026-12-29 用户硬规范）**：Windows 要有 CWANG=0 编译器随带验证的 D3D12 硬件 provider，支持时可明确选择/报告 WARP（软件 D3D12）；没有可用 GPU/WARP 时仍必须有独立 CPU 软件栅格 fallback，保持 Wang 自绘布局/输入/主题/图像和文本语义，不静默切换，不把链接或 WARP 当硬件 GPU 验收。实际 backend、失败/不支持原因可查询，回退必须可观察。高 DPI 与小字号文字要求极清晰且高性能：正确 Unicode shaping、CJK/字体 fallback、kerning、基线/换行和像素对齐；glyph/atlas/layout 缓存、批处理和资源上限。分别实测硬件 D3D12、WARP、CPU 的清晰像素、正确性、帧时间/吞吐及压力，不能以单一截图/合成性能替代。所有官方路径 stock0，无用户第三方 GUI/渲染库/SDK/CC；系统原生文件选择器仍为明确可选 typed OS 便利功能。 GUI 必须支持用户显式自定义字体加载和切换，按真实字体内容身份/face/尺寸/DPI/字形变化管理缓存，已提交 frame 的字体资源生命周期不可变；小字号 hinting、正确 shaping/CJK fallback 与 DPI 保持实际清晰。不得隐藏下载、替换或把未支持的字体格式说成成功，明确报告无效/过限/不支持；发行只包含明确选择且许可允许的字体及必要许可文件。
- **Git 源码获取例外（2026-12-29 用户明确）**：CWANG=0 禁止的是用户环境的代码编译器、链接器、SDK、工具链及非官方 C 依赖；允许包管理器为显式 Git 依赖使用配置的已安装 Git（包括 `wang build` 对已锁定安装源码的归属校验），按现有 URL／commit／lock／缓存归属与隔离认证契约精确获取源码，不得自动安装 Git、绕过源码校验或把 Git 作为普通本地构建工具链。无依赖本地构建仍无需 Git；安装依赖的验收只按需要显式放行 Git，其他外部编译器、链接器、下载器和工具发现继续禁止。
- **官方模块全量落地**：用 `scripts/sync-libraries.ps1` 拉取 `libraries/libraries.json` 中可访问的官方外部库到兄弟目录 `libraries/<name>`；所有库迁到最新 Wang 语法（`@Test`、`if (cond)`、PascalCase API、`.test.wang`），并跑 VM、native、AOT 三模式全功能套件；单个数字输出或只跑一个用例不算验收。
- **已发布语言稳定性优先（2026-12-31 用户最新规范）**：Wang 1.1 及后续已正式发布的源码语法、公开语义、ABI（含嵌入 C ABI）、WBC/模块清单与锁格式、稳定公开 API 都是兼容性契约。内部重构及性能优化可以自由推进，但不得改变既有合法程序符合规范的可观察行为；修复偏离既定规范的错误必须说明影响并保留回归证据；声明的规范不变的内部修复、维护者构建/打包/工具脚本及独立周边生态不受语言变更确认门禁阻塞，仍遵守各自验收规则。新增能力优先通过库/API 的兼容增量实现，语言特性须谨慎评审并采用兼容设计、明确 opt-in 或版本边界。禁止静默重解释既有源码、字节码、锁、布局或签名数据。仅确有必要的破坏性变更才可采用明确版本边界，说明理由、受影响调用者、迁移路径及发行说明；不把未兑现的计划、实验或明确不支持的能力当作稳定契约。对受影响契约补充已发布版本输入的兼容对照、正反例与定向回归，按后端/目标记录实际证据，未验证不得宣称稳定。
- **兼容扩展自主落地，语法及破坏性契约保留明确确认（2027-01-01 11:32–11:33 用户最新规则）**：参考成熟 C#/.NET、Go、Rust 最新版本的合理能力，非破坏性新增功能、标准库/生态模块、API 与 runtime 的兼容增量及内部实现/性能/缺陷修复，均可自主设计、实现、独立验证、分阶段合入及发布，不再逐项向用户申请确认。仍应在 [PLAN.md](PLAN.md) 记录必要性、设计、影响与风险、兼容/拒绝边界、真实验证和交付策略；重大架构或安全边界需严格独立审核。仅源码语法变更、破坏既有稳定公开语义或 ABI/WBC/模块清单与锁等契约、改变或降低既有安全/权限/FFI 信任边界或削弱验收门禁时，须先明确 PLAN、影响和迁移，获得用户对该范围明确同意后再实施、合入或发布。新增隔离的显式 opt-in 能力须保持旧默认行为和权限不变，不得以增量名义绕过门禁、静默重解释既有源码、字节码、锁或签名数据。当前 1.1.0 五目标先按独立目标就绪顺序全部完成发行；新语言或通用 runtime 功能归入 1.1.1，不修改 1.1.0 已冻结产品源码/资产或借机混入新特性，五目标发行完成前暂缓新契约功能见证及合入。此前用户已明确批准的两阶段依赖与原生网络方案按其已确认范围推进；不把具体授权扩展为降低既有安全边界的授权。优先推进 BlackEngine/周边生态，不阻塞已授权的非契约维护；未实际支持的依赖能力如实报告，不伪造实现或验收。
- **库优先、核心最小（2027-01-01 用户最新规则）**：不默认新增音频、相机、陀螺仪、媒体、游戏引擎等领域专用公开内置/API 到语言核心。参考 C#/.NET、Go、Rust 最新成熟基础库、并发和工程化能力，以及 Unity 的可选包与版本化适配器；具体领域、平台设备接口和游戏业务优先由独立可选 Wang/BlackEngine 模块实现，可独立版本、测试、按需依赖，保持 CWANG=0 和清晰目标拒绝。核心仅保留通用稳定类型、运行时、ABI、明确授权的 FFI 及无法合理由库实现的必要通用平台契约；兼容增量按上述自主落地规则记录 PLAN、独立审核与实际证据，无须逐项请求用户；语法、破坏性契约和安全边界等仍遵守明确确认门禁。不得把第三方运行时依赖、未验证能力或游戏业务塞进语言内置。BlackEngine UGC 按可复用领域数据模型与本地、网络、商业化可选适配器分层，避免耦合引擎核心、通过稳定版本/接口复用数据层；依赖能力未支持则如实说明。
- **历史 legacy 边界**：继续清理已废弃、错误的预稳定期语法/API/入口及内部实现，不重新引入 1.0 正式版前已退出的兼容分支、旧 WangLib 归档或旧 C ABI 结构/入口；此条不授权删除或破坏已经发布的稳定契约。
- **跨端开发验证必须配合 Kiri（2026-12-31 用户明确）**：Kiri 是其可实际执行目标的默认且必用跨端验证路径，用 Kiri 代替 Docker；不以 Docker 作为当前默认或自动回退。每个桌面目标独立实际验证合格后即可分目标发行，完整全局 Latest 前覆盖全部五目标，使用本机与 Kiri；Linux x64 与 ARM64 按实际 guest OS/ISA、运行器版本及可复现执行记录分别记账。Kiri 在 ARM64 物理宿主执行 amd64 兼容 guest，只能记为 Linux x64 实际 guest 执行证据，不能替代 Linux ARM64 目标实际执行，不得声称物理 x64 真机或本机架构性能。Kiri 无法实际执行某目标时记录明确原因，采用该目标真实本机或免费标准 runner 作为独立必要验证的显式回退，不能以结构检查或另一架构替代；真实目标免费标准 runner 的必要定向诊断仅单独按需执行，不自动启动全端测试矩阵，也不嵌入包装阶段。MinGW 交叉构建仅为结构证据；历史 Wine 实际执行按兼容层 Windows 对应目标证据记账，不能冒充物理 Windows 真机、原生 runner 或另一架构。保持 CWANG=0；Mac ARM64 优先交叉包装，Kiri 用于可真实执行的 Linux guest，无法实际执行 Windows PE 的 Kiri 不计 Windows 证据；按下述资源预算避免影响用户设备。
- **独立验证证据与可选平台（2026-12-31 范围及流程更新）**：不要求物理真机、实体设备、Google Play/商店签名或付费云设备。本机、Kiri、Wine、交叉构建结构检查与可复现本地夹具分别按实际范围记账；结构检查不等于实际执行。包装的五目标产物及其完整性不得冒充该目标功能/安装验证。Web、iOS、Android 及其他平台默认不做当前开发/测试/发行，不阻塞五桌面交付；保留必要目标能力和宿主桥接设计，仅用户另行要求时独立验收，不得伪造未执行的证据。物理设备与商店签名如未来具备，只作为可选平台额外加固。
- **超快编译与并行/SIMD**：workspace 多成员构建默认并行（`WANG_BUILD_JOBS` 可调）；热点字节/字符串扫描优先 SSE2/NEON 等真实 SIMD（解释器 `simd_bytes` 与 AOT C 运行时同步维护）；打包速度改动必须给出实测前后耗时。
- **100% 落地 PLAN 与引擎能力**：Wang 语言、官方库、BlackEngine 引擎与最新能力配套推进；不以规划代替实测。

- **超大型工程第一等架构（2026-12-29 用户硬规范）**：从语言/编译器/运行时设计支持大型 mono-repo 与百 GB/TB 级资源工程，模块/包 DAG 与按变化传播的语义增量、持久 content-addressed cache、分片索引与 lazy/streaming、checked 64 位身份/长度/偏移、高写入量的有界 append/原子发布/恢复、WBC 宽格式与稀疏验证。逻辑规模与内存/磁盘/实际 in-flight/并发限额分离；禁止任意小的工程总量固定上限、全量复制/全图重扫或偷偷截断来掩盖设计缺陷。显式有限工作集、可观测配额和结构化拒绝仍必须保留；不得为验收生成 GB/TB 真实数据，使用小实际 DAG/窗口与大逻辑稀疏边界、实际读写/内存/失效指标。当前格式及已经受证的窄范围不等于目标已完成；逐项参见 [PLAN §2.4.1a](PLAN.md)，保持唯一生产 WBC 格式、统一迁移，不新增未经批准的兼容双轨。

## 0.0.1 Language and API reference

- **规范迁移顺序（2026-12-30 用户明确）**：优先闭合本体编译器、标准库、脚手架、语义查询/重构工具与规范；主平台验收期间允许独立下游 Git 仓库使用精确已验证编译器/锁分批迁移并推送稳定 main（不冒充已发布新版本）。不能因下游迁移推迟语言基座或把旧源码当新规范；每个 Wang 正式分目标发行必须满足该目标独立验证与同一冻结源码包装身份/完整性门禁，五目标全部齐备才提升全局 Latest。

- **语言设计与代码规范（必须先读）**：遵守 [Wang 语言设计与代码规范](docs/style-guide.md)。禁止内部类及任何嵌套类型声明；**Wang 无源码 `package` 声明/Java 式包命名空间，文件模块是类型命名边界**，模块顶层 class/struct/interface/enum 共用唯一类型名空间，跨模块同名合法且须明确 qualifier；不要求全仓库全局唯一、不做 casefold。精确声明身份、文件/字节位置及可验证调用/引用用于人和 Agent 查找、诊断与重构；发行清单/锁/Git 坐标不是语言类型包。公开 API、类型、注解、一方文件、源码可见包名/模块名、`[dependencies]` key 与 `import` alias 一律 PascalCase（2026-12-30 用户硬规范）；新逻辑 `[package].name` 在结构允许分离发行身份时同样 PascalCase。已有受签名发行坐标、Git URL/subdir/commit、锁来源与文件路径必须精确保留或按明确版本迁移，禁止统一 casefold/隐式别名；旧内置拼写与非 PascalCase 普通 import/依赖 key 已退出正常加载，不做兼容映射或大小写折叠；仅显式受检本地迁移编辑器可使用已知旧源码身份进行只读计划与精确受审改写，不授权正常执行。普通模块权限仅接受 `package:<CanonicalName>`、精确 PascalCase native/外部 key，旧 allow/deny 明确拒绝，禁止丢弃 deny；已签名旧数据不重写、不按新格式悄悄激活。保留大小写决定的私有可见性，不得批量重命名造成暴露。新增语法、语义或 ABI 必须先明确规格、拒绝边界、受影响后端与迁移，不以编译通过冒充实现。
- **外部 Git 仓库名（2026-12-31 用户明确）**：Wang 生态的 Git repository slug 不要求 PascalCase，可使用且推荐 lower kebab-case（如 `wang-pc-installer`、`wang-gui`），但不强制；它不是源码可见模块、依赖 key、import alias、公开 API、类型、注解或一方源码文件的命名规则，这些 PascalCase 规范保持不变。现有 Git URL/subdir/tag/commit、锁、签名、精确大小写及发行身份必须保留，不因此重命名仓库、批量迁移或自动折叠大小写。
- **跨平台换行与原始字节（2026-12-31 用户明确）**：源码及通用文本输入同时接受 LF/CRLF，逻辑行语义一致；混合换行、孤立 CR、有无末尾换行按各格式契约明确接受、保留或拒绝，诊断/重构区分逻辑行列与原始字节偏移。生成的普通源码、文档、脚本默认以 LF 输出；调用方明确要求或协议规定时保留/输出指定换行及末尾换行。脚本、夹具、CI 与 Git checkout 以明确 `.gitattributes` 和确定性 EOL 转换核对，不依赖宿主默认；区分规范 Git blob 与 checkout 原始字节哈希。禁止全仓自动换行转换，禁止归一化二进制、签名/校验输入、原始字面量或其他字节精确文本，除非其契约明确允许。受影响路径用微型 LF/CRLF、末尾换行及混合/拒绝、偏移或哈希正反例定向验证，不重跑无关全量套件；所有官方库/模块在触及时同步维护其 Agent 文档。

- Use English-first identifiers, source comments, and diagnostic text for new compiler, standard-library, editor, and tooling code. Preserve intentional localized sample strings, translation assets, Unicode cases, and tests. Do not mass-translate existing fixtures.
- Generate the English and Simplified Chinese API reference from a single compiler-derived declaration inventory plus keyed bilingual semantic metadata. Signatures and stable IDs belong to the compiler; translations never define an independent signature. Keep metadata gaps explicit and distinguish structural generation from curated semantic descriptions. Run `pwsh -NoProfile -File ./scripts/build-site.ps1 -DocsOnly` locally; `scripts/build-api-reference.ps1 -Audit` reports missing locale entries and strict build/check rejects them. See [API reference guide](docs/api/README.md).
- GitHub Linguist recognition is a separate upstream review and deployment: keep `source.wang` grammar updated, submit real licensed samples and honest usage evidence in the existing [Linguist PR #8446](https://github.com/github-linguist/linguist/pull/8446). English-first source and bilingual docs are Wang conventions, not Linguist acceptance requirements. Do not count generated references as language adoption.

## 0.1 混合 AOT 与 WangLib 规范（2026-12-22，最终版热更方案，不可逆地基）

- **最终版热更方案**：AOT 原生 + 内嵌 WangVM 解释执行 **WBC**（`WANGWBC1` / `wanglib/1` / `wbc/1`）就是最终版热更，不存在「第二代/二代热更」之类分期或替代方案；Hybrid AOT/WBC 是唯一正式热更路径，原生优先、按最高性能设计（寄存器字节码、WyABI 零封送、精确 safepoint 栈图、热点可选 native 化）。旧 `WANGLIB\x01` 源码归档与 `WANGLIB\x02` 冷启动线格式均已废弃并物理删除，不保留读取/写入/兼容分支。
- **Wang 语言必须在兄弟目录**：引擎/消费方仓库的 `../wang` 是唯一约定位置；不存在就浅克隆 `git clone --depth 1 https://github.com/neko233-com/wang.git ../wang`，禁止把语言仓库嵌进引擎仓库。
- **唯一真源**：`CheckedProject` / checked typed HIR 是两个后端的唯一来源；`WANGWBC1`（`wanglib/1`）是唯一发行与热更容器，承载 WBC v1 字节码、safepoint 栈图、类型/布局/泛型元数据与可选调试信息，不承载旧源码归档。
- **P0 地基代码在 `crates/wang-core/src/hybrid/`**：`abi.rs`（WyABI v1、`classify`、`MethodTable`、代际 `HandleTable`）、`image.rs`（`wangmeta`、`compute_struct_layout`、`layout_hash`、`InstantiationTable`）、`stackmap.rs`（safepoint + 根扫描）、`bytecode.rs`（WBC v1、双遍验证器、参考解释器）、`container.rs`（`wanglib/1` 容器）。
- **红线**：改调用约定/布局必须递增 `WY_ABI_VERSION`；AOT 与 VM 必须共用 `classify`、`compute_struct_layout`、`layout_hash`，不得各自推导；`wangmeta` 不裁剪，泛型定义全量保留、闭合按 `InstantiationTable` 按需实例化；跨 AOT/VM 长期存活的引用只放 `HandleTable`；解释器写引用前槽位必须是 `Ref` 并有 safepoint 栈图；热更覆盖范围仅限镜像 `exports` 公共 API，`MethodTable::rebind` 的 generation 必须严格递增。
- **持续开发节奏**：不写「强制一小时」。单轮交付不足 10 分钟就继续推进到至少 10 分钟；多个任务连续做，不做一个就停；每项任务必须有验收与收敛条件，不做无意义超时拖延。

## 0.2 并行子 Agent 与长期最优规范（2026-12-21）

- **默认并行多个子 agent 持续开发**：每个活跃任务至少同时启动 2–4 个独立方向（核心 lowering/运行时、测试夹具迁移、host/embed/watch/移动端、旧格式删除等），按文件/模块明确所有权，禁止多个 agent 无协调修改同一文件；公共接口由主线程统一集成。完成的 agent 立即接续下一批可做工作，不等待、不空转。
- **时间有限但必须长期最优**：优先选择符合“无 GC、显式所有权、单一错误模型、单一 WBC 格式、可验证热更、最小宿主边界”的方案；不做短期兼容补丁或双轨语义。方向有误立即停止并回退相关改动，不继续错误路线。
- **允许直接破坏性删除**：完全废弃的旧格式、旧 ABI、旧 CLI 参数、旧 host/embed/watch fallback、旧测试夹具 builder、无引用模块与旧移植文件可直接删除；同步迁移测试和使用文档并验证。禁止以“以后兼容”为由保留垃圾；删除前确认无活跃生产引用，删除后运行受影响定向测试。
- **无 GC 硬规范**：Wang 不提供 tracing GC、mark-sweep、stop-the-world、对象移动/压缩或 `gc.collect`。内存生命周期只由显式所有权、`rc/arc/weak`、`arena` 与显式释放管理；不得新增 GC 命名/API/依赖。
- **显式错误模型**：可恢复错误统一 `Result<T,E>` + `?`/`Result.Try`；`Panic`/`Assert` 为不可恢复 trap；不引入源码级 `try/catch/finally`。
- **WBC 单一生产格式**：`WANGWBC1` / `wanglib/1` / `wbc/1` 是唯一发布与热更格式；旧 `WANGLIB\x01/\x02`、`--format 1|2` 与源码归档生产链只允许作为待删除遗留，不新增依赖。
- **持续验收**：每个子 agent 必须报告改动文件、正例/边界/拒绝用例、定向测试命令与结果；主线程负责合并后复验 `cargo check --workspace --all-targets` 与受影响测试。不得把未验证项写成已完成。

## 0.3 TDD 与 1.0.0 发布门禁（2026-12-22）

- **TDD 驱动开发**：功能/修复一律先写可失败的测试（正例、边界、拒绝、资源/所有权），确认失败原因后再做最小实现，最后重构并跑定向回归。修 bug 必须先有复现用例；禁止先改实现后补测试。纯机械删除旧代码可先删，但必须同步删除/迁移测试并证明无活跃引用与定向回归通过。
- **协程优先、真正并发（2026-12-29 用户硬规范）**：ADK/高并发网络的默认长期路径是受检可挂起协程、就绪队列、timer/cancel、非阻塞 I/O reactor，按实际目标用固定/有界 OS worker；逻辑 pending/inflight 数量与 OS 线程数量、阻塞适配器容量和背压分开。同步阻塞 Model/Tool/HTTP/CPU 任务仅作为显式有界 worker 适配器，不得冒充协程、不默认串行或每任务/每次恢复创建线程。不得以配置 100 万代理、创建 100 万线程或未运行的编译替代证据；定向验证真实独立 peer 重叠、峰值线程/park/ready、取消/超时/关闭/no-leak 与背压，保留未支持目标。
- **无 GC 与内存安全**：任何涉及引用计数、热更代际、worker 所有权、Channel/Task 取消、slab 桥接的改动，必须同时覆盖释放/悬垂/重复释放/取消竞态/代际失配的拒绝或安全路径测试；不得用“以后清理”换取通过。
- **历史 1.0.0 发布门禁（保留历史口径，不替代当前独立集中验证与五桌面包装门禁）**：只有以下证据全部齐备才允许把版本标为 `1.0.0`：无 GC/无 legacy 格式审计通过；WBC lowering/runtime 覆盖清单无未解释缺口；VM/native/AOT/Hybrid 与 host/embed/CLI 全量定向套件通过；Windows/Linux/macOS 目标验证有可复现日志（本机/Kiri/Wine/交叉构建结构检查即可，不要求物理真机或商店签名）；内存/并发/热更/回滚/签名安全用例通过；规格、语言参考、迁移文档与变更日志同步。禁止用本地单测或单平台结果冒充全平台发布验收；不因缺物理设备或商店签名阻塞。
- **自动提交与发布授权（2026-12-22）**：用户已长期授权 Agent 在本地验证通过后自动执行 `git commit`、`git push`、打标签与发布，无需逐次确认；commit message 使用清晰的 conventional commit，禁止把用户凭据、认证材料或构建临时文件提交入库。仍不得绕过门禁、不得伪造测试结果。
- **Wang 正式官网手动部署**：`.github/workflows/publish-site.yml` 仅由 `workflow_dispatch` 指定已发布稳定标签，验证该标签提交、实际全局 Latest、版本清单、Playground 构建及站点冒烟后用 `cf` CLI 部署。同步失败不得部署。平台限定版本不得提升为全局 Latest，须单独明确范围和验证。Cloudflare 凭据要求不变。
- **分阶段 push 与版本发布规则（2026-12-26）**：验证门禁通过后按功能阶段 push，不攒到最后一次推送。发布必须等到明确的一组功能落地并通过门禁；发布版本号只能是补丁小版本（如 `1.0.1`），中版本（minor）和大版本（major）必须事先获得用户明确确认。
- 面向用户的变化更新 `CHANGELOG.md`。发布时在 `docs/change-records.md` 集中记录验证命令、覆盖范围和迁移影响。内部修复用测试与提交说明记录。
- **标准库全量收口与跨平台屏蔽（2026-12-26，发布硬门禁）**：`libraries/libraries.json` 中所有内置标准库必须为 `implemented`（禁止 `partial`）且具备 VM/native/WBC 对应证据后才允许推送发布标签；游戏引擎/Web 等目标对不可用模块必须经显式目标能力矩阵屏蔽或宿主桥接（例如 Web 通过宿主桥接 `fs`，不可用时返回明确 `Unsupported`/编译期拒绝，禁止静默回退）。矩阵与桥接规则见 `docs/platform-capabilities.md`，逐项验收见 `docs/change-records.md`。
- **批量问题扫描与增量快验证（2026-12-26，2026-12-31 流程更新）**：每个阶段先用**一条聚合命令**批量扫描剩余问题（编译/定向套件/格式/示例或夹具失败清单写入日志，一次读取摘要），把发现的问题**整批修复**后再进入定向增量测试；禁止「修一个问题 → 跑一次全量/长门禁」的串行循环。开发循环只跑受影响 crate/文件/模板夹具的定向测试与 `cargo check`；`cargo test --all-targets`、整仓 `wang test`、Kiri Stable 等重型门禁只在功能组边界和发布候选的独立集中验证阶段运行一次，不进入五目标包装或额外自动全端托管验证矩阵。检查输出与后台任务只读一次结果（禁止轮询）；能用一个 shell/脚本聚合的检查不拆成多次 terminal 调用，以降低编译开销与 token 消耗。
- **劝退不合理改动**：对会引入 GC、源码级 `try/catch/finally`、第二套归档格式、静默 legacy 回退、取消版本/ABI/布局校验、绕过平台可复现验收或破坏显式所有权模型的请求，必须明确指出风险并拒绝执行或给出符合长期最优的替代方案。

- **大型 Agent 测试框架（2026-12-30 用户规范）**：优先发布可靠语言与主端测试框架。测试发现、选集、分片、增量依赖与真实执行分开；异步/协程测试必须等待已拥有任务终态，未观察的失败不能冒充通过；结构化诊断不从用户 stdout 猜测；每案例/文件/运行的资源上限、取消及清理只处理本次拥有的资源。大型项目采用稳定测试身份、流式/分片有界报告、缓存与保守影响分析；用微型/虚拟边界样本，不生成巨量磁盘数据。游戏与服务自动化后续走可选、受权限的语义测试驱动；仅用户指定的 app/session 有权检查、执行语义动作、截图、回放，不开启任意 shell/公共 debug 端口/全桌面访问，不影响语言先行发布。实际证据、主端与未来驱动状态分别记在 PLAN。

## 1. 从哪个文档开始

1. [实现策略](docs/implementation-policy.md) → [21 项 P0 + 3 项 P1 基础契约](docs/foundation.md) → [当前计划](PLAN.md)。
2. [README](README.md) 与所改模块的源码、用例和使用文档。需要追溯设计时再查[规格索引](openspec/project.md)。
3. [语言参考](docs/language-reference.md)、[库边界](docs/libraries.md)、[专项门禁](docs/developer-gates.md)。旧计划、历史变更和 [历史证据与旧版远景](EVIDENCE.md#旧版远景) 只供追溯，不能覆盖当前协议。
4. 核对实际调用者、解释器、检查器、原生实现和未提交改动。若旧记录与当前行为冲突，结合用户要求和可执行用例判断，说明兼容性影响。

## 2. 架构红线

- Rust 实现正式编译器和 VM；不安排编译器自举，也不计总进度。用 Wang 实现内置库、官方二方库、上层工具和 App 逻辑。运行时、分配器、平台胶合可保留必要的原生实现；不能把整库下沉再包装。
- 一套语义、一种内存模型、共享核心运行时、成本可查、工具可验证。目标与现状分开记录。VM 是当前语义基准，Cranelift 是唯一原生后端。`build` 默认原生，不生成 C++，不静默回退；显式 VM 包、实验 Wasm、源码归档都不能冒充原生。
- `struct` 按值，`class` 按引用，不能恢复别名。公开数据布局由 `layout.rs` 维护，不等于寄存器、VM 或 C ABI。修改布局必须写偏移、尺寸、对齐、复制及越界测试，并评估热更、持久化和嵌入影响。
- 源码短名只用于展示；项目内限定键不能持久化。ABI、布局哈希、Schema、包身份分别评估。不得取消版本和兼容检查换取通过。
- 效应声明必须经 [静态证明](docs/effects.md)。未证明、未支持的路径显式拒绝。普通注解不能承诺性能、安全或确定性。ECS 和 SoA 属于 Wang 库，宿主只提供无法用 Wang 表达的原语。
- 当前正式发行仅 Windows MSVC x64/ARM64、Linux 静态 musl x64/ARM64、macOS Darwin ARM64；其他平台按本文件最新五桌面范围规则独立可选，游戏主机仅预留目标/ABI/SDK 接口。单主平台先完成功能闭环，再用本机与 Kiri 独立集中验证；已就绪目标先行并行包装、按目标发行，未就绪目标不阻塞其他；包装只构建并检查产物身份与完整性，不执行回归或安装测试。未承诺的历史实现可完全替换；旧 BlackEngine 调用方不兼容，按 [调用清单](docs/aot.md#consumers) 迁往正式宿主，不保留旧工具作为前置。

## 3. 一项改动如何交付

- 先复现问题，直接修改实现并跑定向回归。内部重构、性能优化和修复不要求新建提案。涉及公开语法、语义或 ABI 变化时，补齐示例、拒绝边界、用户文档和必要的迁移说明。
- OpenSpec 可用于跨模块设计评审，按需查看或修订相关条目。开发、合入和发布都不要求安装、提案、归档或全库校验。保留编译、行为、兼容性和发布验收。公共接口由一名负责人协调，语言改动检查编辑器影响，内置库提供 Wang 源、清单、测试与示例。
- Agent 查询优先使用 `wang capabilities --json`，以及 `wang check|layout|symbols|ir <file> --json` 中对应子命令；核对 format、ok、退出码和诊断。不要从 IR 视图推断执行路径，不把能力声明当作实机证据。不具备的命令标为 [planned]。
- **语言基座重构期以本地 `main` 为最终集成主线。** 先确认工作树与分支，不切换或清理他人的工作区。并行按文件划分，公共接口统一协调。整批功能、使用文档、回归用例齐备后集中验收，失败统一修复并复验。零语言错误才分阶段提交本批文件。不要逐项开分支或跑测试。
- 开发中用受影响的 Rust 测试过滤或 Wang 测试文件／局部组，按需核对真实 PE、归档、ABI 和对应规格。不运行整仓 `verify-main.ps1`。本轮先在允许的本机及 Kiri 集中完成独立验证；历史 Windows Foshan Stable/Deep 与发布护栏保留历史证据，不作为每个包装任务自动重复的测试入口。
- **主线先做 Wang 语言，开发机为 Foshan。** 按 [交付流程](docs/parallel-delivery.md) 局部验证、审查后正常快进；阶段提交不是生产稳定版。本轮 Mac arm64 为主验证平台，结合 Linux x64/ARM64 的实际 Kiri guest 验证（替代 Docker）；Kiri 不可用的目标记录原因，确有缺陷时单独按需使用真实原生免费标准 runner 做必要定向验证。后续正式五桌面包装默认由 Mac ARM64 交叉构建，仅生成对应目标及核对身份与完整性；暂不具备生产级交叉链的目标可用独立免费标准 runner，均不重复功能、安装、回归或全端测试矩阵；当前 1.1.0 进行中的已冻结流程保持不变。Web、移动端及其他平台按最新范围规则独立可选。Wang 达生产稳定后才做 BlackEngine 与 Windows Editor；不维护 BlackEngine-Hub。不强推、不绕保护、不启动日常 GitHub Actions；门禁通过后自动 commit/push、打标签与发布，无需逐次授权，凭据不入库。
- **独立增量验证、并行包装与分目标发行（2026-12-31 用户最新规则）**：开发中仅测试改动实际影响的后端与有意义的成功、边界、拒绝、恢复场景；功能与边界覆盖齐备后，对同一冻结候选用本机结合 Kiri 集中组织五个桌面目标的独立验证。已验证且精确读取集、依赖、工具链、实际目标和行为均不受当前变更影响的结果可以复用；其余仅增量修复与受影响用例重新验证，历史版本结果不会自动成为当前冻结候选证据。已发现跨目标缺陷的修复及实际定向证据保留，未实际执行的目标明确记录，不冒充通过。Windows x64、Windows ARM64、Linux x64 musl、Linux ARM64 musl、macOS ARM64 按各自真实就绪情况并行调度包装；包装任务只构建对应产物与生成精确源码/目标/工具链/版本身份及校验记录，严禁在包装任务内运行功能测试、安装验证、冒烟/回归测试或重复全端测试矩阵。各目标包装完成即独立启动一次精确包体验收（仅复验受影响的关键功能，不跑旧全量），无需等待其余目标；失败目标单独修复及校验新包，已合格目标不重跑。先发行已合格的独立目标，后续合格目标仅向同一冻结源码标签追加新资产；禁止串行等待未就绪平台或覆盖历史资产。Windows x64 原生 Embed SDK 是该目标的必需同源交付项，不阻塞其他目标；共用安装资料和许可保持同源字节身份，分目标校验清单和逐目标收据明确范围。只有全部五目标同源完整交付才能公布全局完整校验清单及提升全局 Latest；源码有变新补丁/标签。结构、交叉链接与构建完整性不等于实际运行或安装。Web、Android/iOS、其他目标不作为此门禁；桌面产品必需的共享 Wasm/SDK 仍核对身份与完整性，真实消费验证归入独立验证阶段。阶段稳定 main 推送可以继续，但不是版本发布；不启动日常托管 CI，不伪报五端测试通过。
- 交付报告区分已写待验、本机通过、CI 通过、合入、发布。每次稳定推送按 PLAN §0 报总进度估算、Windows 语言核心和其他平台本轮正式验收；不以用例通过数冒充进度。写明破坏性变化、迁移命令、未覆盖的消费者和回滚点。用户凭据、认证材料、构建临时文件不得写入仓库。

- Windows 启动的构建、watch 和测试进程都要有期限，从取得的进程句柄／验证过的 PID 与启动时间追踪归属；异常也清理并等待本批进程树。验完复核残留，不按进程名批量终止，不碰他人的工作。重型 Cargo 本地组默认 -j 2，再按资源调度。
- **开发期磁盘与临时产物治理（用户硬规范）**：每批先检查真实可用磁盘、预计构建峰值与活跃任务，指定唯一重型编译负责人；磁盘压力时仅在本批进程环境设置 `CARGO_INCREMENTAL=0`，合并受影响的定向验证，避免并行重复编译。每批验证结束即清理本 Agent 确认归属、已无消费者的临时目录、生成缓存、旧编译器副本、测试产物和不再需要的备份/压缩包；记录精确路径、清理前后可用空间及必要的精简证据（提交、工具/产物哈希、测试命令与结果），禁止制造或长期堆积重复大归档。保留当前交付产物、活跃任务所需中间产物、可复用且有界的依赖缓存、必要的未发布实现与验证证据。不得删除受版本控制的源码、Git 历史/对象、用户文件及未提交修改、其他 Agent/进程仍使用的工作或未知归属的内容；清理共享生成缓存须先协调所有消费者并确认具体路径和可再生性，禁止通配或无边界递归清理。达不到本批安全磁盘余量时暂停重型构建，先完成已授权的精确清理或向负责人报告，不制造更大的备份来替代清理。

- **Rust 维护者构建提速与体积治理（2026-12-30 用户硬规范）**：只针对编译器/宿主/stock 资产维护者，不增加用户 `CWANG=0` 的外部工具链依赖。每批固定已核验 stable rustc/Cargo 完整版本、平台、lock、features/profile/flags；禁止每次追 nightly 或自动升级、下载/安装工具。已具备依赖用 `--locked --offline`，缺失仅经批准按确切 lock/target 获取并复验 checksum。开发先 `cargo check -p <受影响 crate>` 或已有精确过滤测试；检查成功不等于代码生成通过，实际改动门禁及最终主平台完整验收不减。沿用唯一编译负责人和一份受控 workspace `CARGO_TARGET_DIR`，不要按 Agent/测试复制完整 target；特殊目标、profile、签名资产冻结与可复现渲染按各自输入隔离，独立已验证阶段有界保留，失败不重复无关阶段。磁盘压力本批显式 `CARGO_INCREMENTAL=0`，必要且不影响追踪时才对 dev/test 设 `CARGO_PROFILE_DEV_DEBUG=0` / `CARGO_PROFILE_TEST_DEBUG=0`；不要修改全局 Cargo/Rust 配置，更不能默认 `cargo clean`、清空 registry 或删除活跃/已验证产物。
- **Mac ARM64 主包装机、并行交叉构建与独立验证（2027-01-01 用户最新规则）**：后续版本在 Mac ARM64 优先交叉构建 Windows x64/ARM64 MSVC、Linux x64/ARM64 静态 musl、macOS ARM64；固定 Rust host/target、标准库、目标 linker/sysroot/SDK、源树、provider/嵌入 Wasm、Cargo.lock、profile/features/flags 及许可来源和输入 SHA。允许已认证的维护者交叉工具或同冻结身份的预构建 provider/宿主资产，不改变用户 CWANG=0 或增加用户外部工具链依赖。正式 PE/Mach-O/ELF、Windows MSI 及 x64 必需 Embed SDK 等须保留各自精确格式、ABI、签名/许可（如要求）和包内哈希门禁；未证明的交叉封装不能改后缀、改目标或静默改用 GNU ABI。一个冻结候选只生成一次可复用共享输入；只读共享缓存、每目标独立工作/输出目录与已验证缓存键，禁止并发修改受控源码或共享派生文件。目标 job 独立并行、最大 5，按实测 Mac 负载/可用内存/磁盘峰值分配总 worker，资源不足暂缓重型 job，不复制完整 target、不争抢用户活动；共享输入或工具链缺失先核对可再生性与授权，不自动更改系统/全局配置。包装只生成资产、核对精确源码/工具链/版本/目标、哈希、大小与完整性，严禁功能/安装/冒烟/回归测试。交叉构建链未受证或确实需要原生签名/正式格式时仅该目标允许真正免费的 public 标准 runner 回退，无需逐次询问，不使用付费/大规格/私人额度，不以回退重新编译已合格的其他目标；当前 1.1.0 进行中流程及已发布资产不改。实际资格验证与包装分开，包装完成后立即验证最终精确目标包（2027-01-01 用户最新明确）：先核对冻结源码/目标、归档 SHA256/size/清单、内部受检 payload（含必需 SDK/host/Wasm 身份），在隔离自有临时布局中通过正式安装入口或只读解包途径启动实际 CLI/App，核对 version、目标/架构、启动与一个最小 CWANG=0 真实关键功能；有安装器语义变更或须证明安装时另走真实安装/卸载/修复的小样，不能用解包冒充已安装。无须重复源码阶段全量、无须再次执行可证明精确未受影响用例；既有相同包哈希的充分真实验收收据可复用，不重复已经发布的合格包。Mac 本机执行 macOS ARM64，Kiri 执行实际 Linux x64/ARM64 guest，Windows 使用真实对应 OS/ISA 的已授权最小本机或免费标准 runner（兼容层按明确范围独立记账）；未证明 Kiri 可执行 Windows 不计 Windows 证据。每个目标仅安排短时受控小样并记录实际包/工具链/环境/命令/退出码及 stdout/stderr，失败仅修该目标，清理自有验证布局和进程，不新增持久配置、不影响用户环境；构建、结构、文件格式、签名或另一 ISA 不能冒充功能/安装执行。每个目标独立真实合格后发行，上传后复核远端发布身份、全部资产原始 SHA/大小、校验清单与精简证据，再清理该批确认归属且无消费者的可再生 staging/归档副本及已释放中间输出；保留活跃输入、当前发行证据、源码及可复用有界缓存，不碰用户文件、其他任务或全局配置。Windows 30% 整机上限继续适用。
- **Windows 本地物理机 CPU 上限（2026-12-30 用户硬规范）**：有人正在使用 Windows 本机时（包括 NEKO233/Foshan/Poko 等实际本机），整机总 CPU 必须不超过 30%，不是只限制本任务的进程。开始前实测整机 CPU；已达 30% 则延后，不启动重型编译或全量回归。必要的最小物理验证采用低优先级、受控 worker/亲和性、连续有界采样；触及 30% 时停止调度并暂停/结束仅本任务拥有的进程，先等待余量恢复，禁止终止无关用户进程。优先 Mac 私有交叉构建及已授权的免费标准公开 ARM64 runner（非本地物理 Windows）；不以此规则伪造 Windows 运行证据或跳过当前目标独立验证或包装完整性检查。
- **Rust 定向维护者入口（仓库局部 Cargo alias）**：在同一工作区、唯一编译负责人的已有 target/cache 运行 `cargo wang-check wang-core --lib -j 1`、`cargo wang-test wang-core --test <exact-target> -j 1 -- --test-threads=1`；CLI/AOT/Embed 同理替换明确 crate/target。两个别名固定 `--locked --offline -p`，遗漏包名明确报错，不创建新的 profile/target。仅需要测量时在本来要执行的定向命令追加 `--timings`；必要时按资源调度调整 jobs、进程环境显式设 CWANG=0。定向 check 不是测试或代码生成通过，不替代最终完整门禁；不自动构建其他平台或改变发行 profile。
- **Rust 提速/减包按测量采用**：优先在本来要运行的定向构建用 Cargo `--timings` 找热点；用 `cargo tree --duplicates`、`cargo tree -e features -i <crate>` 分析实际目标依赖和 feature，消除确无用项，不为减少数量跨版本强行合并或删除必要 ABI、安全、签名/许可、平台支持。已有 release `lto="thin"` / `codegen-units=1` / `strip="symbols"` / `panic="abort"` 与 stock provider 专属 profile 不盲改；评估编译耗时、峰值磁盘/RSS、裸产物及压缩包字节、实际运行/ABI/签名/安装回退再调整，不能以更小包换功能或安全。已配置的全局 `sccache` wrapper 保持原状，普通维护者构建沿用；需独立确定性/ABI/签名资产渲染时只在该批进程按固定依据隔离 wrapper，禁止改写全局配置。新增 `sccache` 缓存参数或推广策略须先单独有界试验（本地、显式 `SCCACHE_CACHE_SIZE` / `SCCACHE_DIR`、`RUSTC_WRAPPER`、关闭 rustc incremental、记录命中及耗时且无远程缓存），确认正确性与净收益才推广；nextest 只在已有工具、可复用测试产物且不减少覆盖时评估，替换链接器（如 lld/mold）只在实际目标受证、不会改变正式资产重现/ABI/签名前提下做独立 A/B，不在日常构建或用户安装时增加依赖。使用 [Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)、[Cargo build/cache](https://doc.rust-lang.org/cargo/reference/build-cache.html)、[Cargo tree](https://doc.rust-lang.org/cargo/commands/cargo-tree.html)、[sccache Rust](https://github.com/mozilla/sccache/blob/main/docs/Rust.md) 官方契约；无真实测量不得声称提速或减包。

## Shell 规范（2026-12-27）

- 继承仓库工作目录，使用相对路径。仅在确需不同工作目录时传入工作目录参数。日常命令不重复写 `cd` 或仓库绝对路径。批量检查保留日志，只输出失败摘要和汇总计数。

- 宿主命令、脚本和文档使用 **pwsh（PowerShell 7）**，不使用 Windows PowerShell 5.1 的 `powershell.exe`。隔离的 Linux 镜像内可用镜像自带的 POSIX 工具。
- 本机已实测 `pwsh 7.7.1`；缺失时安装：`winget install --id Microsoft.PowerShell --source winget`。
- 调用脚本统一用 `pwsh -NoProfile -File ./path/script.ps1`；内联命令用 `pwsh -NoProfile -Command "..."`。

## 内网机器与 SSH 登录规范

- 本项目中用户指定的 `192.168.0.0/16`、`10.0.0.0/8`、`172.16.0.0/12` 及用户明确标注的其他内网主机（含 `wang-mac`）按内网环境处理。仅连接本次任务明确授权的目标。
- **必须保留账号密码登录**。优先使用 SSH 自带的交互式密码提示，允许用户直接输入密码；已有公钥作为后备，禁止擅自改成仅密钥登录。密码不写入仓库、命令行、配置、环境变量或日志。工具不能交互时，由用户在自己的终端输入。
- **默认只连接，不改 SSH。** 未经用户针对具体主机和变更项明确授权，不得改动客户端或服务端 SSH 配置、账号、端口、认证策略、密钥、`authorized_keys`、`known_hosts`、文件权限或 SSH 服务状态。不得以调试、自动化或加固为由顺带修改。若目标不支持密码登录，只报告现状，不自行开启或关闭任何认证方式。
- 沿用已核验的主机身份。认证成功后，远端命令缺失、PATH、编译及 Kiri 执行错误分别排查（历史 Docker 日志仅作为历史诊断资料，不启动 Docker 自动回退），不把它们误判为登录失败，不反复尝试密码。内网测试目录与清理规则见下文「日常跨平台冒烟」。

- 官方字体 provider 当前 Apple arm64 stock0 font-only 独立 scope 见 [font-stock-provider](docs/font-stock-provider.md)：只允许明确授权的 held bytes + 原始 SHA256/face，内部 owner/有界资源、真实 hinted grayscale/typed shape；其他目标/profile、复杂 fallback/atlas/frame 不得冒充已验收。

- **并发资源容量显式配置**：主平台 timer 单一服务、按需增长；`WANG_TIMER_CAPACITY` 默认 65,536，十进制 1–1,000,000，超出/无效须明确拒绝。初始 256 行不是永久上限；不得按每个定时器开线程。以小型边界（257/512 与拒绝后恢复）验证结构，不用百万实际分配。非主平台旧运行时须独立回归后再标为支持。
