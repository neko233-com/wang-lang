## MODIFIED Requirements

### Requirement: R6-editor-packages — 多编辑器插件 [partial]

插件 SHALL 优先支持 Rider，并为 IntelliJ IDEA、OpenIDEA、VS Code 提供各宿主可识别的包。格式化 MUST 遵循 R5，不得在失败或结果过期时覆盖编辑。构建 MUST 统一使用 Wang 工作区版本，遵循 distribution R7，不自动公开发布。

#### Scenario: 本地构建
- **Given** 所需 SDK，**When** 打包成功，**Then** 生成 JetBrains ZIP、OpenIDEA 独立包、VSIX 和匹配 JetBrains 包的更新索引。

#### Scenario: 无效输入
- **Given** 不可解析的源码，**When** 请求格式化，**Then** 保留原文并报告错误。

- 约束 1：OpenIDEA 插件 MUST 以独立仓库维护并由主仓子模块锁定提交；当前 Wasm 组件为 Rust SDK 胶水并复用 `wang-core` 解析/格式化/单文档符号语义，提供解析器语法诊断（稳定诊断码与 UTF-16 范围）。
- 约束 2：市场收录经 `l0ng-ai/openidea-plugins` 社区注册表的已签名 `.oiplugin` PR；官方 `openidea.*` 插件属 OpenIDEA 维护者。账号、发布者私钥与签名包步骤记录在 `docs/openidea-marketplace.md`，私钥与 token 不得入库。
- 约束 3：OpenIDEA 插件 WebAssembly 直接由 Wang 语言编译为组件是 `[blocked]`/`[planned]` 目标，依赖 `wasm32-wasip2`/WIT component-model 后端；不得把当前 Rust 胶水组件声称已由 Wang 编写。
