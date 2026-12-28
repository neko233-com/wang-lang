## MODIFIED Requirements

### Requirement: R6-boundary — 平台与宿主边界 [implemented]

文件系统操作 MUST 遵守[平台能力矩阵](../../../docs/platform-capabilities.md)和宿主授权。native 解释器提供 R1–R5 的全部能力。Cranelift 对未接入的 `Sys` 原语 MUST 显式拒绝，不得返回伪成功或暗中改用 VM。Wasm 和游戏引擎目标 MUST 经宿主 VFS 桥接或按 profile 屏蔽。

#### Scenario: 宿主接管虚拟文件系统

- **WHEN** Rust 宿主重写 `Host::sys_fs_bridge`
- **THEN** 该钩子可拦截全部 `Sys.Fs*` 操作
- **AND** Web 或 Unity 目标对未桥接且不支持的操作返回 `Unsupported`，不得静默访问本机磁盘

#### Scenario: 两个进程争用同一文件锁

- **WHEN** Windows 通过共享模式伴随锁文件或 POSIX 通过 `flock(LOCK_EX | LOCK_NB)` 持锁时，另一进程尝试获取该锁
- **THEN** 争用者收到 `AlreadyExists`，持有者释放锁后保留锁文件

#### Scenario: 宿主区域设置

- **WHEN** 查询 locale
- **THEN** 按宿主或环境注入契约读取 `LC_ALL`、`LC_MESSAGES`、`LANG`，缺省为 `C`
- **AND** 该值不保证与操作系统的界面语言一致

#### Scenario: 按后端报告可用性

- **WHEN** 报告 Cranelift 原生文件、流、锁与进程套件的通过结果
- **THEN** 注明现有证据覆盖 Windows x64、Linux x86_64 和 macOS arm64，不得把 native 解释器的实现当作所有宿主均已实现

**R6-boundary 约束与验证依据**

**非目标**

- 不提供文件监视（watch）、文件锁的跨进程强一致语义、配额 / 磁盘额度。
- 不解析或校验符号链接目标的业务权限；只做沙箱 containment。
- 不引入新的语言语法（无 `try` / `Result` 内建类型）；错误判定走信封 JSON。
