## MODIFIED Requirements

### Requirement: R4-safety — 活跃帧保护与代际切换 [partial]

watch 线程 MUST 只把通过 `Lib2Image::decode` 的 WBC 候选发布到 `WbcReloadSlot`；VM 在 WBC 语句边界安全点（`Op::Nop` 的 `poll_reload`）取候选。`HybridRegistry::load` 在提交前完成导入解析、候选全局初始化与装载预检；提交时方法表逐槽 `bind`/`rebind`（generation 严格递增），失败恢复已改绑槽位快照。旧代库归档至 inflight 帧退出后由 `drain_archived` 回收；句柄表跨 reload 保持，旧代句柄或由其他引擎/已释放句柄按代际拒绝。

#### Scenario: 调用期间提交或拒绝新代
- **WHEN** watch 提交候选时旧代仍有嵌套调用
- **THEN** 在途调用继续使用旧代，后续调用只观察到已提交的方法表。
- 依据：`crates/wang-core/src/hybrid/vm.rs::{HybridRegistry::load,prepare_load,install_prepared,drain_archived,poll_reload}`、`hybrid/bytecode.rs`（`Op::Nop`）、`crates/wang-core/src/wanglib/watch.rs`
- 约束：不得在 WBC 调用中途替换；嵌套宿主调用仍按原代完成。
- 约束：失败候选不得改变当前方法表、全局存储或已观测指纹；拒绝后旧模块继续服务。

#### Scenario: R4-safety 场景
- **Given** 一个长请求正在执行 v1，**When** 发布 v2，**Then** 当前在途帧继续用归档的 v1 完成，后续调用走 v2，旧代在无在途帧后回收。
- **Given** v2 容器解码、初始化或方法表提交失败，**When** 尝试切换，**Then** 旧代与热状态继续服务，错误写入 stderr / 诊断通道（`[wang] WBC hot-swap rejected: ...` 或宿主诊断）。
