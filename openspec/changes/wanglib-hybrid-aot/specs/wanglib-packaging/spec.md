## MODIFIED Requirements

### Requirement: R3-package-layout — `.wanglib` WBC 容器结构 [implemented]

`.wanglib` 文件 MUST 为 `WANGWBC1` 线格式：前 8 字节固定 magic `WANGWBC1`，随后是小端 `u32` WyABI 版本（当前 `WY_ABI_VERSION = 1`）、长度前缀 UTF-8 target 标签（`app` / `server` / `android` / `ios`），然后是一组带独立 ID、长度、SHA-256 与 payload 的 section，文件末尾为整个 body 的 32 字节 SHA-256。产品格式名称为 `wanglib/1`，运行时标识为 `wbc/1`。

#### Scenario: R3-package-layout 场景
- **Given** 一个 `.wanglib` 文件，**When** 装载器调用 `Lib2Image::decode`，**Then** 可读出一致的 target、`WangImage` 元数据、WBC `CodeUnit`、逐方法栈图、可选 `wbc-program/1` 程序段、可选 section 9 `required_capabilities` 与可选 section 10 策略快照 `policy`；缺必需 section、section 重复/未知、section 哈希或整体摘要错误、capability 名称空/重复/越界、策略 JSON 非法或尾部多余字节 MUST 判定为损坏。
- **Given** 文件以 `WANGLIB\x01` 或 `WANGLIB\x02` 开头，**When** 任一当前装载器打开，**Then** 拒绝该旧格式（`Lib2Error::UnsupportedVersion` 或等价 legacy 诊断），不执行、不安装。

**R3-package-layout 约束与验证依据**

- 依据：`hybrid/container.rs::{WBC_MAGIC,WBC_PRODUCT,WBC_RUNTIME,Lib2Image::encode,Lib2Image::decode}`、`wanglib/target.rs::ArchiveTarget`
- 约束 1：section 表：`1 = wangmeta`（`WangImage`，含类型/布局/方法/导出元数据）、`2 = wbc-scalar/1`（`CodeUnit`）、`3 = stackmap`（与 `code.methods` 一一对应的 safepoint 栈图）、`4 = diagnostic source`（可选，仅诊断，不参与执行；`build-lib` 不写入）、`6 = wbc-program/1`（可选全语言程序段：模块/类型/函数/常量/全局/导入/异常/debug 等）、`7 = native-slab`（可选首发 native slab，校验 target/ABI 等；热更禁止携带）、`8 = assets`（当前解码跳过）、`9 = capabilities`（可选 required capability 集合：模块根与 `Ffi` / `NativePointer`，构建期由 `required ∪ referenced` 排序去重写出；名称非空唯一且数量 ≤ 4096，非法载荷报 `Lib2Error::InvalidCapabilities`）、`10 = policy`（可选 `Lib2Image.policy: Option<ModulePolicy>` JSON 快照：`build.allowed_modules` 为 `Some` 时写出排序 allow 与排序裁剪 deny，显式空 profile 通过 `profiles.default` 保留；非法 JSON 报 `Lib2Error::InvalidPolicy`）。必需 section 为 1/2/3；重复、未知或超界 section 拒绝；整体摘要不符拒绝；尾部多余字节在 section 解码后拒绝。
- 约束 2：`Lib2Image::new` / `encode` 前 MUST 验证 `WangImage`、栈图数量与每个栈图、`wbc-program/1` 方法下标边界，`encode` 校验 `required_capabilities` 名称非空、唯一且数量 ≤ 4096；`decode` 还必须核对头部 ABI 与镜像 ABI 一致、目标标签可解析、native slab 的 target 与容器一致，并对空名、重复名、尾部多余字节、>4096 计数返回 `InvalidCapabilities`，对无法解析的 section 10 JSON 返回 `InvalidPolicy`。
- 约束 3：每个打包操作先在目标目录独占创建临时文件，完整写入并同步后再原子 rename。失败只清理自身临时文件，不得改动旧产物或既有兄弟文件；sidecar `.pack.json` 独立原子写入。
- 约束 4：容器不承载包名/版本/入口文本字段与源码归档 JSON 头；模块与入口由 `wbc-program/1` / `WangImage` 的逻辑模块路径和导出表表达；包名、版本、源码哈希、lowering 统计与 provenance 声明位于 `.pack.json` sidecar（见 [`docs/archive-provenance.md`](../../../docs/archive-provenance.md)）。sidecar 是元数据，不是运行时授权或签名。
- 约束 5：`build-lib` 生成的 `.pack.json` 包含 `format = "wang-pack/1"`、`mode = "lib"`、`target = "wanglib-<target>"`、`archive_format = 1`、`archive = "wanglib/1"`、`runtime = "wbc/1"`、`image.sha256`/`bytes`、`stats` 与 `execution` contract；原生目标 sidecar 还记录 `native_target` 与 `target_layout = "wanglib/1-little-endian-target-neutral"`。
