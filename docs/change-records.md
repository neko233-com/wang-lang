# Wang 语言变更、改革与审核记录

本台账是 Wang 语言的**完整治理记录入口**：记录发布了什么、改了什么行为、为什么改、是否破坏兼容、如何迁移、用什么测试/审计证据验收、发布状态如何。用户可读的发布说明在 [CHANGELOG.md](../CHANGELOG.md)；规格在 [openspec/](../openspec/)；历史证据在 [EVIDENCE.md](../EVIDENCE.md)。

## 1. 维护规则

- 任何语言行为、运行时、AOT/WBC、工具链、内置库、包管理、编辑器插件或发布流程改动，必须在同一批提交中更新本文件与 `CHANGELOG.md`，并补齐对应 `openspec/specs/`、`docs/` 与测试用例。
- 破坏性变化必须写清“旧行为 → 新行为 → 迁移命令/替代写法 → 拒绝边界”，不得保留静默兼容双轨。
- 审计记录必须包含：日期、范围/提交、命令或夹具、通过/失败/跳过/unsupported 数、证据路径、未覆盖项。不得把单平台结果写成全平台结论，不得把 `planned`/`partial` 写成已实现。
- 发布版本号只允许补丁小版本（`1.0.x`）自动推进；中版本与大版本必须用户事先确认。标签必须与 `Cargo.toml` 版本、`CHANGELOG.md` 当前节、Release 资产一致。
- 历史边界：`v0.1.0..v1.0.0` 的 3723 个提交与 456 份 OpenSpec 验证/验证记录作为 1.0 基座归档在 Git 与 [EVIDENCE.md](../EVIDENCE.md) / `openspec/changes/*`；从 `1.0.0` 起的每次发布和每个可观察改动逐项登记在本文件。所有提交的权威完整列表始终是 `git log`（可用 `git log --reverse v1.0.0..` 导出）。

## 2. 发布台账

| 版本 | 日期 | 标签 | 状态 | 说明 / 证据 |
|---|---|---|---|---|
| `0.1.0` | 2026-12-06 | `v0.1.0` | 已发布 | 初始公开版本；后续 1.0 基座历史见 `EVIDENCE.md` |
| `1.0.0` | 2026-12-22 | `v1.0.0` | 已发布 | 首个正式 1.0 线；发布与本地 macOS 打包证据见 `EVIDENCE.md` |
| `1.0.1` | 2026-12-26 | `v1.0.1`（`adba18a3`） | **已打标签，未发布资产** | Kiri Stable 在 `adba18a3` 通过，但 Release workflow `51922865510` 的 `editors / packages` 在 `wasm32-unknown-unknown` 编译失败，无任何 release 资产；`1.0.2` 修复并取代 |
| `1.0.2` | 2026-12-26 | `v1.0.2`（`8a05566f`） | 已发布 | Release 工作流 `51935460200` 全绿（6 目标构建 + Draft Release）；15 个资产，SHA256SUMS 校验全部 OK；macOS arm64 与 Kiri Linux x64 资产实跑 `wang 1.0.2`/`Hello.wang` 通过；`site/releases.json` 已同步 |
| `1.0.3` | 2026-12-26 | `v1.0.3`（`f203d059`） | 已发布 | Release 工作流 `51944729907` 全绿（6 目标构建 + Draft Release）；15 个资产，SHA256SUMS 14/14 OK；macOS arm64 与 Kiri Linux x64 资产实跑 `wang 1.0.3`/`Hello.wang` 通过；`site/releases.json` 已同步；Kiri Stable 在 `1bed9f49` 56875/2 skipped/native 56875 0 unsupported |
| `1.0.4` | 2026-12-26 | `v1.0.4`（`91b3d877`） | 已发布 | Release 工作流 `51953233589` 全绿（6 目标构建 + Draft Release）；15 个资产，SHA256SUMS 14/14 OK；macOS arm64 与 Kiri Linux x64 资产实跑 `wang 1.0.4`/`Hello.wang` 通过；`site/releases.json` 已同步；Kiri Stable 在 `77c0adf8` 56877/2 skipped/native 56877 0 unsupported |
| `1.0.5` | 2026-12-26 | 未发布（`v1.0.5` 标签/工作流已取消） | 聚合开发中 | 用户要求剩余所有功能落地后再统一发布；`v1.0.3`/`v1.0.4` 已在收到该指示前发布；`fast-check` 6/6 与 Kiri Stable `9c17f21f`（56878/2 skipped/native 56878）仅供参考，后续新增功能后须重验 |

## 3. 改革记录（不可逆地基）

| 编号 | 改革 | 决策与原因 | 兼容/迁移 | 证据 |
|---|---|---|---|---|
| R-01 | Go 风格类型全称 + `;` 字段分隔符 | 可读性与新人可预测性优先；禁用 `i32`/`i64`/`f64` 等短名与其它字段分隔符 | 破坏性；按语言参考改写全称与 `;`，无兼容层 | `docs/language-reference.md`、`docs/foundation.md`、`v1.0.0` |
| R-02 | 无 tracing GC，显式所有权 | 稳定低延迟与可预测内存；只用 `rc`/`arc`/`weak`/`arena` 与显式释放 | 不提供 `gc.collect`/收集器；环引用为设计内需 `weak` 断环 | `openspec/specs/gc-memory/spec.md`、`docs/ownership.md` |
| R-03 | 单一生产/热更格式 `WANGWBC1` | 统一 AOT+WBC 混合热更真源；物理删除旧 `WANGLIB\x01/\x02` 与 `--format` | 旧归档直接拒绝，无读取兼容 | `docs/hot-reload.md`、`docs/wbc-full-runtime-target.md`、`tests` |
| R-04 | 显式错误模型 | 可恢复错误统一 `Result<T,E>` + `?`/`Result.Try`；`Panic`/`Assert` 为 trap；禁止源码级 `try/catch/finally` | 新增代码按 Result 编写 | `docs/foundation.md`、`openspec/specs/` |
| R-05 | 值 `struct` / 引用 `class`、公开布局单一真源 | 值语义与引用语义不得混用；`layout.rs` 维护公开数据布局 | 不支持的布局显式拒绝，不猜测 ABI | `docs/foundation.md`、`docs/layout` 相关规格 |
| R-06 | Linux glibc `dlopen` 动态链接 | 防止静态 glibc 再加载第二份 libc 导致 SIGSEGV；musl/纯 glibc 保持静态 | 平台打包策略按是否引用 `dlopen`/`wang_ptr_resolve` 区分 | `bd2822e5`、`docs/developer-gates.md` |
| R-07 | 分阶段 push + 补丁版本发布门禁 | 功能组边界推送；仅补丁自动发布，中/大版本需确认；验证通过后自动 commit/push/tag/release | 流程规范，不改变语言语义 | `AGENTS.md`、`docs/developer-gates.md`、`75730739` |
| R-08 | 批量扫描 + 增量快验证 | 一条聚合命令扫描问题并整批修复，重型门禁只在阶段/发布边界运行；避免轮询后台任务 | 流程规范；新脚本 `scripts/fast-check.ps1` | `cdb37437`、`898e4cb8`、`docs/developer-gates.md` |
| R-09 | 变更日志 + 变更/审核台账 + 原生 `wang changelog` | 稳定性依赖可追溯记录；人类读 `CHANGELOG.md`，Agent 用 `wang changelog --json`，审计证据统一登记 | 新增原生只读命令与文档约束；不改变既有指令语义 | `CHANGELOG.md`、本文件、`crates/wang-cli/src/changelog.rs`、`docs/language-reference.md` |
| R-10 | OpenIDEA 插件独立仓库与主仓子模块引用 | 插件独立发布/迭代，主仓通过 `.gitmodules` 锁定提交；OpenIDEA 市场通过社区注册表签名收录 | 插件仓库 `../wang-openidea` ↔ `editors/openidea` 子模块；市场需账号与签名 | `.gitmodules`、`editors/README.md`、`docs/openidea-marketplace.md` |
| R-11 | OpenIDEA 插件 WebAssembly 由 Wang 编写（目标） | 当前 Wang Wasm 仅支持实验性解释器 bundle，不含 WIT 组件导入/导出后端；暂由 Rust WIT 胶水承载并共享 `wang-core` 语义 | **[blocked，待编译器能力]**；不得宣称已由 Wang 编译为 Wasm 组件 | `docs/openidea-marketplace.md` §6、`PLAN.md`、`docs/wasm.md` |
| R-12 | 内置标准库全量非 partial + 平台屏蔽/桥接 | 游戏引擎跨平台要求标准库不残缺；Web/引擎目标通过显式能力矩阵屏蔽或宿主桥接（如 Web `fs` 桥接），不可用即显式拒绝 | 发布硬门禁：34 项全部 `implemented` 且逐项有 VM/native/WBC 证据前禁止发布；详见 [平台能力矩阵](platform-capabilities.md) | `libraries/libraries.json`、`docs/platform-capabilities.md`、各 `docs/<pkg>.md` 与台账 §5 |

## 4. 变更记录

### 4.1 `1.0.5`（2026-12-26，补丁候选）

| ID | 类型 | 范围 | 变更 | 兼容/迁移 | 验证与证据 |
|---|---|---|---|---|---|
| CR-1.0.5-01 | Feature | 命名载荷枚举 | 载荷 lane 扩展到 `int8`/`int16`/`uint8`/`uint16`（保留 bool/int32/uint32），构造与模式绑定检查/恢复精确宽度；64 位、浮点、字符串仍拒绝；VM/WBC/AOT 对拍 | 纯新增可表示类型；既有载荷枚举不变；不扩 ABI/布局 | `tests/PayloadEnumWidths.test.wang` VM/native 1/1、`wbc_payload_enum_widths` 1/1、`crates/wang-core/tests/payload_enums.rs` 5/5、`docs/language-reference.md` §4.7 |
| CR-1.0.5-02 | Fix | WBC 图像/字节码 | WBC `PayloadExtract` 对窄有符号/无符号 lane 归一化，修复 WBC 读出 `128/32768` 与 VM/AOT `-128/-32768` 不一致；`WangImage::validate` 拒绝重复导出名、重复字段名与缺失 interface TypeHandle | 修复窄载荷错误值；畸形元数据此前可加载，现在显式拒绝；合法旧归档不变 | `crates/wang-core/src/hybrid/lower.rs`、`crates/wang-core/src/hybrid/image.rs`、`cargo test -p wang-core --lib hybrid::image::tests` 7/7、`cargo test -p wang-core --lib` 486 passed |
| CR-1.0.5-07 | Feature | owned Option/Result | `Option<string>`/`Option<bytes>` 使用既有 boxed owned carrier，支持局部/同步函数参数与返回值、构造/匹配/IsSome/IsNone/UnwrapOr；`Result.ToOption` 支持 owned Ok/Err 与 `Option.OkOr` 单 owned 臂；AOT result tag 按 family 区分（Option Some=0/None=1、Result Ok=0/Err=1），WBC layout code 12/13 启用；owned sum 整值比较支持同布局结构比较（VM/WBC/AOT）；字段/全局/容器/异步/任务/FFI 拒绝 | 扩展 Option 载荷；owned sum 比较从 AOT 指针比较改为按标签/内容结构比较；字段/全局/容器/异步/任务/FFI 与匿名闭包仍拒绝 | `tests/OptionOwnedPayloads.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_option_owned.rs` 1/1、`crates/wang-core/tests/option_combinators.rs` 2/2、`crates/wang-aot/src/lib.rs` 结果 tag family、`docs/language-reference.md` §7.8/§7.9 |
| CR-1.0.5-08 | Feature | owned Option 组合子 | `Option<string>`/`Option<bytes>` 的 `Map`/`AndThen`/`OrElse`/`Filter` 接受具名同步回调：Map 支持 owned/标量输入输出，AndThen 支持 owned 输入与标量/owned 输出，OrElse 惰性调用且 Some 时复制载荷到独立 box，Filter 保留/丢弃 owned 载荷；`Result.ToOption` 与 `Option.OkOr` 与 owned 组合链一致；VM/WBC/AOT 对拍 | 从检查期拒绝扩展为合法 owned 组合子；目标回调签名不支持/非 Option 返回/布局不一致仍检查期拒绝；匿名闭包、字段/全局/容器/异步/任务/FFI 不变 | `tests/OptionOwnedPayloads.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_option_owned.rs` 1/1、`crates/wang-core/tests/option_combinators.rs` 2/2、`crates/wang-aot/src/lib.rs` `OptionCombinator`、`crates/wang-core/src/checker.rs`、`openspec/changes/owned-option-payloads/` |
| CR-1.0.5-28 | Fix/Containers | owned 只读容器视图转换 | `check_expr` 的 owned 列表/只读强制转换匹配新增 `Type::Array(inner)` 源类型（`Array<Option/Result<...>>` → `ReadOnlyList`），与既有 `List`/`ReadOnlyList` 强制规则一致；补齐 owned `Map`/`Set` → `ReadOnlyMap`/`ReadOnlySet` 视图与只读写拒绝回归 | 修复 `Array<owned>` 到 `ReadOnlyList` 的误报 `E_OPTION_CONTEXT`；允许只读视图共享可变容器并保持元素所有权；写入方法、索引赋值、元素类型不匹配与反向可变转换继续检查期拒绝；非 owned 行为/ABI/容器布局不变 | `crates/wang-core/src/checker.rs`、`tests/OwnedReadOnlyViews.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_owned_readonly_views.rs` 1/1、`crates/wang-core/tests/owned_readonly_views.rs` 2/2、`docs/language-reference.md` §7.8、`docs/foundation.md`、`openspec/changes/owned-readonly-views/` |
| CR-1.0.5-27 | Feature/Containers | 显式 `Array<T>` / `[T]` 类型拼写 | 类型解析新增 `Array<T>` 别名并复用共享 `array_type` 校验；owned `Option/Result<string/bytes>` 元素允许显式 `Array<T>` 与 `[T]` 拼写（同既有推断数组类型 `Type::Array`），支持局部、函数参数/返回、类字段与非热全局；拒绝标量内联 sum、owned `Option<Rc<...>>`、值结构、SIMD、`void` 和错误参数个数 | 开放此前显式 `Array<...>` 拼写拒绝边界并统一 `[T]` owned 元素解析；推断数组、容器运行时、ABI/归档/布局不变；owned 键与嵌套容器仍拒绝 | `crates/wang-core/src/checker.rs`、`tests/ExplicitArrayTypes.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_explicit_array.rs` 1/1、`crates/wang-core/tests/explicit_array_types.rs` 2/2、`crates/wang-core/tests/owned_storage.rs` 2/2、`docs/language-reference.md` §4.2/§7.8、`docs/foundation.md`、`openspec/changes/explicit-array-types/` |
| CR-1.0.5-26 | Feature/Generics | 泛型值 struct 嵌套记录与固定数组 | 泛型值结构字段扩展为同模块非泛型 POD 值结构、标量/值结构元素固定数组（1–4 字段、4 标量叶子）；`ClassFieldKind` 记录嵌套记录与固定数组，构造固定数组走既有 `initialize_fixed_field` 形状检查，参数推断接受非泛型值结构并用 `ref_` 十六进制编码实例键；显式元组仍限值标量 | 放宽泛型值结构字段类型；bool/string/float64/类/泛型子结构/裸参数固定数组/方法/接口/注解仍显式拒绝；非泛型值结构、类、ABI/归档不变 | `crates/wang-core/src/checker/generic_class.rs`、`tests/GenericValueStruct.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_generic_value_struct.rs` 1/1、`crates/wang-core/tests/generic_value_struct.rs` 2/2（10 实例布局与拒绝边界）、`docs/specialized-scalar-generics.md`、`docs/language-reference.md` §4.3、`docs/foundation.md`、`openspec/changes/generic-value-structs/` |
| CR-1.0.5-25 | Feature/Generics | 推断泛型值 struct 布局 | `register_struct` 将带类型参数的 `struct` 路由到泛型模板注册；`prove_template`/构造推断支持裸类型参数与 `int32`/`int64`/`uint32`/`uint64`/`float32` 固定字段，实例键按有序参数类型编码并生成私有具体值结构，`layout::check`/AOT 校验跳过模板、计算实例 POD 布局，WBC `value_keys` 注册泛型值结构实例；复制语义与显式元组支持 | 新增泛型值结构切片；拒绝 bool/string/float64/数组/嵌套/方法/接口/注解/未使用参数/共享参数不同类型/错误显式元组；非泛型值结构、类与 ABI/归档不变；仅局部同步自由函数使用 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/checker/generic_class.rs`、`crates/wang-core/src/layout.rs`、`crates/wang-aot/src/simd.rs`、`crates/wang-core/src/hybrid/build.rs`、`tests/GenericValueStruct.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_generic_value_struct.rs` 1/1、`crates/wang-core/tests/generic_value_struct.rs` 2/2、`docs/specialized-scalar-generics.md`、`docs/language-reference.md` §4.3、`openspec/changes/generic-value-structs/` |
| CR-1.0.5-24 | Feature/Generics | 泛型类可写字段 | `ClassField` 记录 `readonly`，`prove_template` 接受可写只读混排字段并保留字段类型/布局规则；实例 `readonly_fields` 只包含声明为 readonly 的字段，其余可写字段按具体实例字段类型允许赋值/复合赋值，readonly 字段继续拒绝；固定标量字段与参数字段同样支持可写 | 放宽泛型类字段只读限制；构造函数仍要求每个字段初始化一次，错误类型/数组/只读写入显式拒绝；不改运行时/ABI/归档 | `crates/wang-core/src/checker/generic_class.rs`、`tests/GenericMutableFields.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_generic_mutable.rs` 1/1、`crates/wang-core/tests/generic_class_mutable.rs` 1/1、`generic_classes` 6/6、`generic_class_pairs` 6/6、`docs/specialized-scalar-generics.md`、`docs/language-reference.md` §4.3、`openspec/changes/generic-mutable-fields/` |
| CR-1.0.5-23 | Feature/Generics | 泛型类重复参数与标量字段布局 | `prove_template` 允许同一类型参数出现在多个只读字段（每个参数至少出现一次）并接受内置标量只读字段，getter 按同名字段绑定并核对返回槽/类型；`ClassTemplate` 记录参数数，实例键/显式元组按参数个数而非字段数；构造检查每个字段唯一初始化、共享参数字段推断同一具体类型、固定标量字段精确检查，实例字段按参数 ordinal 或固定类型布局 | 放宽泛型类“一字段一参数”限制，支持重复参数字段、内置标量字段与多字段布局；未使用参数、重复字段/重复 getter、共享参数不同类型、固定标量字段类型不符与错误 getter 槽继续拒绝；不改运行时/ABI/归档 | `crates/wang-core/src/checker/generic_class.rs`、`tests/GenericRepeatedFields.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_generic_repeated.rs` 1/1、`crates/wang-core/tests/generic_class_repeated.rs` 3/3、`generic_classes`/`generic_class_pairs` 8/8、`docs/specialized-scalar-generics.md`、`docs/language-reference.md` §4.3、`openspec/changes/generic-repeated-parameter-fields/` |
| CR-1.0.5-22 | Feature/Containers | owned 序列结构相等查询 | 放开 owned Option/Result 的 List/ReadOnlyList/推断 Array `Contains`/`IndexOf`/`CountOf`/`RemoveValue`；WBC 新增 `BUILTIN_SEQ_SUM_INDEX_OF/COUNT_OF/REMOVE_VALUE`（592–594）并在 hosted 序列上按 `values_equal` 查询；AOT 生成结构相等扫描循环、`CountOf` 计数与 `RemoveValue` 移除并释放匹配槽；VM 复用既有 `values_equal` | 放宽 owned 序列查询方法；Linq 回调方法仍显式 `E_OPTION_CONTEXT`/`E_RESULT_CONTEXT`；无布局/ABI/归档格式变更 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/ir/register/{lower.rs,verify.rs}`、`crates/wang-core/src/hybrid/{bytecode.rs,vm.rs}`、`crates/wang-aot/src/{lib.rs,wbc_backend.rs}`、`tests/OwnedOptionList.test.wang` VM/native 5/5、`crates/wang-cli/tests/wbc_owned_option_list.rs` 1/1、`crates/wang-core/tests/owned_storage.rs` 2/2、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-sequence-membership/` |
| CR-1.0.5-21 | Fix/WBC | WBC await task join 布尔语义 | `run_wbc_task_builtin` 对 `BUILTIN_TASK_AWAIT_BOOL` 单独返回 `state == Completed` 的 Bool，不再落入 typed await 结果强制转换路径（原实现把 unit worker 的返回 0 转为 false 并可能跳过后续分支）；VM/native 旧语义不变 | 修复 WBC 对 `await task.Join()`/`await Task.Join(task)` 在成功时返回 false 的偏差及续体条件挂起；仅改变 WBC 运行时布尔交付，无 IR/归档/ABI 变更；typed Task<T> await I32/I64/F64/REF 路径保持原样 | `crates/wang-core/src/hybrid/bytecode.rs`、`crates/wang-cli/tests/wbc_examples_corpus.rs` `async_continuation_example_matches_vm_and_wbc` 1/1、`examples/Async.wang` VM/WBC/native 输出一致、`docs/language-reference.md` §13.2、`openspec/changes/finish-sync-async-callers/verification.md` |
| CR-1.0.5-20 | Refactor/AsyncPrep | 普通 async 同步调用前置迁移 | 迁移最后两个旧同步 async 调用方：`examples/Async.wang` 换成受检续体挂起/恢复示例（调用 `Task.LaunchResumable(collect,...)`，`collect` 内 `await target.Join()` 后 `TrySend(427)`）；旧示例移至 `examples/SyncCalls.wang`；`tests/TypedTaskAwait.test.wang` 两测试改普通 `fn` 并移除 await；`foundation.rs` 的折叠/IR 断言改普通调用无 await 指令，并新增新异步样例 `await.task.join.sync` 断言；`language.rs` 旧异步求值测试改普通同步调用 | 仅迁移同步调用方与测试/文档断言；默认 `async fn` 直接调用返回 `Task<T>` / `TaskOutcome<T>` 语义切换尚未执行，旧语义代码与 29 个续体夹具保留；不改运行时/ABI/归档 | `examples/Async.wang`、`examples/SyncCalls.wang`、`tests/TypedTaskAwait.test.wang`、`crates/wang-cli/tests/foundation.rs`、`crates/wang-core/tests/language.rs`、`.github/workflows/ci.yml`、`docs/developer-gates.md`、`docs/language-reference.md` §13、`openspec/specs/async-await/spec.md`、`docs/ordinary-async-cutover.md`、`openspec/changes/finish-sync-async-callers/` |
| CR-1.0.5-19 | Feature/Containers | owned Option/Result 数组与 Values 快照 | 检查器将推断 `Type::Array<owned>` 纳入 owned 容器（数组字面量及 Map/Set.Values 快照）；Map/Set.Values 放开并保持插入顺序快照；Array 接收相同列表读写语义与不可用方法拒绝；AOT 为 Map/Set.Values 快照逐项 retain，数组写入/覆写/清空按 owned 元素释放；WBC 复用 InlineSum↔Ref 数组内建；显式 `Array<...>` 类型拼写与相等/回调方法继续拒绝 | 扩展 owned 容器到推断数组与 Map/Set 快照；快照变为独立持有元素副本；无布局/ABI/归档变更 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/foundation.rs`、`crates/wang-aot/src/lib.rs`、`crates/wang-core/tests/owned_storage.rs`、`tests/OwnedOptionArray.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_owned_array.rs` 1/1、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-option-result-arrays/` |
| CR-1.0.5-18 | Feature/Containers | owned Option/Result Set 元素 | 检查器放行 `Set`/`ReadOnlySet` 直接 owned Option/Result 元素（局部/参数/返回/类字段/非热全局；拒绝 scalar sum、嵌套与 `Set.Values` 快照）；WBC 复用 InlineSum↔Ref Set 内建（结构相等由 HostValue values_equal 提供）；AOT 生成结构相等扫描循环实现 Add/Has/Remove，重复 Add 释放新值、Remove 释放被移除值、Clear 逐槽释放 | 扩展 owned 容器到 Set；Set 按值去重语义与非 owned Set 一致；Array/嵌套容器仍拒绝；无布局/ABI/归档变更 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/foundation.rs`、`crates/wang-aot/src/{lib.rs,set_method}`、`crates/wang-core/tests/owned_storage.rs`、`tests/OwnedOptionSet.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_owned_set.rs` 1/1、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-option-result-sets/` |
| CR-1.0.5-17 | Feature/Containers | owned Option/Result Map 值 | 检查器放行 `Map<K, Option<string/bytes>>`/`Map<K, Result<...>>` 直接 owned 值（K 非 owned sum，局部/参数/返回/类字段/非热全局/ReadOnlyMap；拒绝 owned 键、嵌套值、scalar sum 与 `Map.Values` 快照）；WBC 复用 InlineSum↔Ref Map 内建；AOT Set 取新值所有权并释放旧值、Get/GetOr 保留返回值、GetOr 释放未用回退值、Remove 转移所有权、Clear 通过 values 快照逐槽释放 | 扩展 owned 容器到 Map 值；Map 键/Values/空值语义保持，其他容器拒绝不变；无布局/ABI/归档变更 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/foundation.rs`、`crates/wang-aot/src/{lib.rs,map_access.rs}`、`crates/wang-core/tests/owned_storage.rs`、`tests/OwnedOptionMap.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_owned_map.rs` 1/1、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-option-result-maps/` |
| CR-1.0.5-16 | Feature/Containers | owned Option/Result Queue 元素 | 检查器放行 `Queue<Option<string/bytes>>` 与 `Queue<Result<...>>` 直接 owned 元素（局部/参数/返回值/类字段/非热全局）；WBC 复用 InlineSum↔Ref 序列内建（Push/Enqueue/Pop/Dequeue/Peek/Clear/Len）；AOT queue Push/Enqueue 取所有权、Peek 返回保留副本、Pop/Dequeue 转移所有权、Clear 逐槽释放。保持 Set/Map/Array 与嵌套容器拒绝 | 扩展 owned 容器范围到 FIFO Queue；原有队列 FIFO/空 trap 与非 owned 队列语义不变；无布局/ABI/归档变更 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/foundation.rs`、`crates/wang-aot/src/{queue_read.rs,lib.rs}`、`crates/wang-core/tests/owned_storage.rs`、`tests/OwnedOptionQueue.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_owned_queue.rs` 1/1、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-option-result-queues/` |
| CR-1.0.5-15 | Feature/Containers | owned Option/Result List 元素 | 检查器允许 `List`/`ReadOnlyList` / `List<Result<...>>` 直接 owned 元素（含类字段与非热全局引用）、索引读写和列表方法；拒绝 Set/Queue/Map/Array、嵌套 List 及需要元素相等或回调的方法。WBC 扩展 `ElemOps::InlineSum` 与 hosted `BUILTIN_SEQ_SUM_*`（remove_at/add_range/fill/truncate/swap/reverse/last）并放行 InlineSum↔Ref 宿主句柄验证；AOT 为 owned 元素补 Get/Last retain、Push/Set/Insert/Fill/AddRange 取得/复制所有权、Set/索引覆写/Truncate/Clear 释放旧槽，类字段/全局/局部均按容器共享引用。VM 复用 `Value::List` 的 Rc 所有权 | 容器类型放宽：原检查期拒绝改为 `List`/`ReadOnlyList` 直接 owned 元素支持；其他容器/嵌套/相等回调方法仍显式错误；不改变非 owned 容器行为、语言语法、布局/ABI 或归档格式 | `crates/wang-core/src/checker.rs`、`crates/wang-core/src/foundation.rs`、`crates/wang-core/src/ir/register/{lower.rs,verify.rs}`、`crates/wang-core/src/hybrid/{bytecode.rs,vm.rs}`、`crates/wang-aot/src/lib.rs`、`tests/OwnedOptionList.test.wang` VM/native 4/4、`crates/wang-cli/tests/wbc_owned_option_list.rs` 1/1、`crates/wang-core/tests/owned_storage.rs` 2/2、`docs/language-reference.md` §7.8/7.9、`openspec/changes/owned-option-result-lists/` |
| CR-1.0.5-14 | Feature/Generics | 多接口联合泛型约束 | 解析器接受 `T: A + B` 多约束；`nominal_bound` Template 保存有序真实接口列表，多约束时构造私有 `#bounds` 合成接口检查模板体并校验跨接口方法名唯一，实例化要求具体类 `implements` 全部接口、逐调用点绑定真实接口并核对签名/可访问性；重复约束、带类型实参、重复方法名、缺失接口/方法显式报 `E_GENERIC_BOUND_DECL`/`E_GENERIC_BOUND_ARGUMENT`/`E_GENERIC_BOUND_BODY` | 扩展普通同步泛型约束语法与检查；既有单约束行为与全部无约束函数不变；不改变运行时/IR/ABI，实例仍为私有特化直接调用 | `crates/wang-core/src/{parser.rs,checker/nominal_bound.rs}`、`tests/NominalMultiBound.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_nominal_multi_bound.rs` 1/1、`crates/wang-core/tests/nominal_multi_bound.rs` 2/2、既有 `nominal_bounded_generics` 2/2、`docs/specialized-scalar-generics.md`、`docs/language-reference.md` §4.3、`openspec/changes/nominal-multi-interface-bounds/` |
| CR-1.0.5-13 | Feature/Async | hosted 原生续体状态机 | AOT 放行本地 hosted Unix（macOS / Linux-glibc，target==host，排除 musl）的 `Task.LaunchResumable`，复用既有 `runtime.c` hosted 段 `WResume`/`wang_task_spawn_resumable` 调度与已发射 `wang_resume_thunk_*`；跨目标/Linux musl 保留显式拒绝，`Task.AfterMs`/plugins/hot/Channel.Select 边界不变；`resumable_task_parity::verify_case` 在 hosted Unix 增加 `build-bin --no-plugins` 原生构建运行并逐字节比对 VM stdout/stderr | 仅平台准入与原生对拍范围扩展；VM、Win64 ABI、IR、WBC、归档与语言语法不变；原先非 Win64 AOT 对续体的显式错误改为本地 hosted 合法路径，跨目标仍失败 | `crates/wang-aot/src/lib.rs`、`crates/wang-cli/tests/resumable_task_parity.rs`、`docs/resumable-task-join.md`、`docs/language-reference.md` §13.2、`openspec/changes/hosted-posix-resumable-native/`、`resumable_task_parity` 27/27（unix verify_case 覆盖 Join/Race/TwoJoins/Branch/Graph/Accumulator/GuardedBreak/CountedLoop/NestedGraph/SequenceLimit/Scope/ScopeRace/TwoRace/Chain/BranchScopeRace/LimitDrain 等 16+ 原生夹具） |
| CR-1.0.5-12 | Feature | owned Option/Result 存储 | `InlineSum::is_explicit_class_field` 扩展 owned 载荷；普通非泛型类字段允许 `Option<string>/<bytes>` 与 owned `Result`（单 owned 臂），非热模块全局允许同类类型且缺少初始化 `E_GLOBAL_INIT_REQUIRED`；AOT 构造字段按 Call/Match 转移或局部/字段读取 retain、字段赋值先 retain RHS 再释放旧槽，全局赋值改为先求值/retain RHS 再释放旧值（修复自赋值/读旧值顺序）；WBC global type code 3 支持 owned sum handle；Reflect.New/FieldSet 与 hot owned 全局显式拒绝，容器/擦除/异步/任务/FFI 保持拒绝 | 扩展 owned Option/Result 从局部/函数到类字段与非热全局；既有标量 Option/Result 字段规则与反射边界不变；新增拒绝路径有稳定诊断 | `tests/OwnedStorageFieldsGlobals.test.wang` VM/native 2/2、`crates/wang-cli/tests/wbc_owned_storage.rs` 1/1、`crates/wang-core/tests/owned_storage.rs` 2/2、`crates/wang-core/tests/explicit_class_option_fields.rs` 3/3、`crates/wang-aot/src/lib.rs`、`crates/wang-core/src/{types.rs,checker.rs,checker/initialization.rs,reflection/field_write.rs,hybrid/build.rs}`、`docs/language-reference.md` §7.8/§7.9 |
| CR-1.0.5-11 | Feature/F04 | Git 稳定选版/冲突链 | `Dependency` 新增 `require` 稳定区间字段（与 tag/branch/path/成员/工作区选择器互斥，非法声明 `E_GIT_VERSION_REQUIREMENT`）；`manifest/version_select.rs` 经受准 `git ls-remote --tags --refs` 隔离查询，选择区间内最高 `X.Y.Z`/`vX.Y.Z` 标签，忽略非语义 tag，无匹配 `E_GIT_VERSION_NO_MATCH`、同版本多拼写 `E_GIT_VERSION_AMBIGUOUS`；`graph.rs::version_tag` 在无锁/显式更新时选版并规范为有效 tag 依赖，已锁满足区间时离线复用，锁不再匹配区间显式拒绝；传递重叠区间收敛、不同标签沿既有锁冲突链拒绝；选版结果复用 tag fetch/commit 校验/selector-v2 缓存/更新回滚 | 新增可选清单字段与自动选版；既有显式 tag/branch/path 与锁格式不变，依赖仍写标准 tag 锁行；无远端/无匹配/歧义/区间冲突不静默回退或改写旧锁 | `crates/wang-cli/tests/git_version_selection.rs` 3/3、`git_https_fixture` 2/2（真实 loopback TLS HTTPS 选版与更新）、`crates/wang-core/src/manifest/{version_select.rs,graph.rs}`、`docs/packages.md` §1.3/§3.2/§4.2/§5、`openspec/changes/git-version-selection/` |
| CR-1.0.5-10 | Fix/F04 | 包更新回滚 | `Selections` 新增 `UpdateRollback`：`wang get --update` 在 clone/fetch/checkout 前按缓存路径记录旧 `HEAD`（detached 或 symbolic ref）、`wang.selector-tip` 与路径是否已存在；清单/锁/图校验或根锁发布失败时恢复旧提交与戳记、移除本轮新建 Git 缓存，成功路径在锁发布后 commit 事务 | 修复此前失败更新会留下已前进缓存检出/新克隆目录而仅保留旧锁；失败现在恢复到更新前缓存状态（已取回对象可留存），不承诺并发/断电事务 | `crates/wang-core/src/manifest/{update.rs,graph.rs}`、`crates/wang-cli/tests/git_update_rollback.rs` 2/2、`crates/wang-cli/tests/git_package_unix.rs` 2/2、`docs/packages.md` §3.2/§5 |
| CR-1.0.5-09 | Feature | owned Result 组合子 | `Result<string/bytes, ...>` 与 `Result<..., string/bytes>` 的 `Map`/`MapErr`/`AndThen`/`OrElse` 接受具名同步回调：Map/MapErr 变换 owned/标量臂并保留另一臂，AndThen/OrElse 要求保留臂类型一致且短路不调用回调；双 owned 臂、不支持输出、错误参数/返回类型检查期拒绝；AOT 按输入/输出 layout 使用 `result_matches`/`result_payload_typed`/`result_pack`，VM/WBC 泛型路径对拍 | 从检查期拒绝扩展为合法 owned Result 组合子；匿名闭包、双 owned 臂、字段/全局/容器/异步/任务/FFI 仍拒绝 | `tests/ResultOwnedCombinators.test.wang` VM/native 1/1、`crates/wang-cli/tests/wbc_result_owned.rs` 1/1、`crates/wang-core/tests/result_owned_combinators.rs` 2/2、`crates/wang-aot/src/lib.rs` `ResultCombinator`、`crates/wang-core/src/checker.rs`、`docs/language-reference.md` §7.9 |
| CR-1.0.5-06 | Feature | Option/Result 转换 | 新增 `Option.OkOr(value, error)`：`Some(payload)`→`Result.Ok(payload)`、`None`→`Result.Error(error)`；receiver 后 error eager 求值，起初标量组合（float64 Ok/string/bytes 错误拒绝），后扩展至单 owned 臂（见 CR-1.0.5-07/08），VM/WBC/AOT 对拍 | 纯新增转换 API；既有行为不变；两端 owned 或 float64 Ok 等不支持载荷仍显式拒绝 | `tests/OptionCombinators.test.wang` 8/8 VM/native、`wbc_option_combinators` 1/1、`crates/wang-core/tests/option_combinators.rs` 2/2、`docs/language-reference.md` §7.8、`openspec/changes/option-result-conversions/` |
| CR-1.0.5-05 | Feature | Result/Option 转换 | 新增 `Result.ToOption(result)`：`Ok(payload)`→`Option.Some`、`Error(_)`→`Option.None()`；标量无 owned 载荷限制，VM/WBC/native AOT 对拍；owned string/bytes 与非 Result 拒绝 | 纯新增转换 API；既有 Result/Option/ABI 不变 | `tests/OptionCombinators.test.wang` 8/8 VM/native、`wbc_option_combinators` 1/1、`crates/wang-core/tests/option_combinators.rs` 2/2、`docs/language-reference.md` §7.9 |
| CR-1.0.5-04 | Test/Fix | WBC 并发测试 | `wbc_ownership` 的 OwnershipArc `main_count` 范围从 1..=16 放宽为 1..=8009（覆盖 8×1000 在途循环 clone + 8 capture + base），保留确定性字段与数值范围验证 | 仅测试夹具；不改变 Arc 语义 | `crates/wang-cli/tests/wbc_ownership.rs`；Kiri Linux x86_64 复验 |
| CR-1.0.5-03 | Release/Docs | 版本同步 | Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo`、README/README-cn/i18n/install/OpenIDEA 指引与语言参考同步到 `1.0.5`；重建 Win64 `runtime-types-x64-windows.obj` | 仅版本标识与文档 | `Cargo.toml`、`Cargo.lock`、`crates/wang-aot/src/{posix_os.inc,runtime_types.c}`、`crates/wang-aot/assets/runtime-types-x64-windows.obj`、`tests/RuntimeInfo.test.wang` |

### 4.2 `1.0.4`（2026-12-26，补丁）

| ID | 类型 | 范围 | 变更 | 兼容/迁移 | 验证与证据 |
|---|---|---|---|---|---|
| CR-1.0.4-01 | Feature | Option 组合子 | 新增 `Option.Filter(value, predicate)`：仅 `Some` 调用具名同步 bool 谓词；真保留原载荷 `Some`，假返回 `None`，`None` 短路；VM/WBC/native AOT 共用受检 IR，错误操作数/回调签名检查期拒绝 | 纯新增 API；既有构造/匹配/组合子不变；owned/匿名闭包载荷仍未开放 | `tests/OptionCombinators.test.wang` VM 6/6 + native 6/6、`crates/wang-core/tests/option_combinators.rs` 2/2、`crates/wang-cli/tests/wbc_option_combinators.rs` 1/1、`docs/language-reference.md` §7.8 |
| CR-1.0.4-02 | Fix | WBC 加载安全 | `LoadedLib::from_image` 强制真实 safepoint（跨边界调用/抛出/任务启动/异常处理器入口与清理 PC）与栈图集合精确相等，缺失/多余/重复/非 safepoint 拒绝；校验 catch 类型在镜像类型表；校验 WBC program 异常/resume 表 PC/寄存器边界与 exception_table 下标 | 拒绝此前可装载的不完整/越界镜像；合法镜像/归档格式不变，无迁移 | `cargo test -p wang-core --lib hybrid::` 170/170（含 `malformed_stackmaps`、`program_section` 新增拒绝断言）；WBC CLI 9 套件全绿 |
| CR-1.0.4-04 | Fix | WBC/VM/AOT 求值顺序 | `Result.UnwrapOr`/`Result.ErrorOr`/`Option.UnwrapOr` 的 fallback 参数在 WBC 寄存器 lowering 中 eager 求值（receiver 后 fallback），与 AST VM/AOT 一致；`Option.OrElse` 仍是仅 `None` 调用回调 | 修复此前 WBC 在 Some/Ok 时跳过 fallback 副作用/求值的可观察分歧；OrElse 惰性API保持 | 新增 `unwrap_or_evaluates_fallback_eagerly_in_argument_order`（VM/WBC/native 6/6）；`wbc_option_combinators` 1/1；`crates/wang-core/src/ir/register/lower.rs` |
| CR-1.0.4-03 | Release/Docs | 版本同步 | Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo`、README/README-cn/i18n/install/OpenIDEA 指引、语言参考与 WBC 文档同步到 `1.0.4`；重建 Win64 `runtime-types-x64-windows.obj` | 仅版本标识与文档；无运行时行为变更 | `Cargo.toml`、`Cargo.lock`、`crates/wang-aot/src/{posix_os.inc,runtime_types.c}`、`crates/wang-aot/assets/runtime-types-x64-windows.obj`、`tests/RuntimeInfo.test.wang` |

### 4.3 `1.0.3`（2026-12-26，补丁）

| ID | 类型 | 范围 | 变更 | 兼容/迁移 | 验证与证据 |
|---|---|---|---|---|---|
| CR-1.0.3-01 | Feature | Option 语义 | 新增标量 `Option.IsSome`/`IsNone`/`UnwrapOr` 与 `Map`/`AndThen`/`OrElse` 具名同步函数回调组合子；VM、WBC、native AOT 共用寄存器 IR，不增加堆包装；错误操作数/回调/布局检查期拒绝 | 纯新增 API；既有 Option 构造/匹配/相等不变；owned string/bytes、匿名闭包仍拒绝/未实现 | `tests/OptionCombinators.test.wang`（VM 4/4、native 4/4）、`crates/wang-core/tests/option_combinators.rs` 2/2、`crates/wang-cli/tests/wbc_option_combinators.rs` 1/1、`docs/language-reference.md` §7.8 |
| CR-1.0.3-02 | Feature | 持久身份/WBC | `wang stable-symbols --json` 新增 `schemas`（`wsch1:`/`wfld1:`，包 namespace + 契约域 + 显式 schema id + 数字字段 id；跨版本/改名/重排稳定，墓碑不复用）；WBC 可选 section 13 嵌入同源身份并在 `Lib2Image::decode` 校验后暴露 `schema_identities` | 既有 `symbols` 输出与旧归档无需改动；无 `stable_id` 不写 section 13；不自动执行迁移链 | `crates/wang-cli/tests/stable_symbols.rs` 5/5、`crates/wang-core/tests/wbc_schema_identity.rs` 2/2、`hybrid::container::tests::identity_section_roundtrips_and_rejects_invalid_entries` 1/1、`f4_stable_field_ids` 4/4、`docs/stable-symbols.md` |
| CR-1.0.3-03 | Release/Docs | 版本同步 | Cargo workspace/lock、AOT 运行时版本常量、`RuntimeInfo` 测试、README/README-cn/i18n/install/OpenIDEA 指引与语言参考版本标记更新到 `1.0.3`；重建 Win64 `runtime-types-x64-windows.obj` | 仅版本标识；运行时行为不变 | `Cargo.toml`、`Cargo.lock`、`crates/wang-aot/src/{posix_os.inc,runtime_types.c}`、`crates/wang-aot/assets/runtime-types-x64-windows.obj`、`tests/RuntimeInfo.test.wang` |

### 4.4 `1.0.2`（2026-12-26，补丁）

| ID | 类型 | 范围 | 变更 | 兼容/迁移 | 验证与证据 |
|---|---|---|---|---|---|
| CR-1.0.2-01 | Feature | 工具链/Agent | 新增 `wang changelog [--version] [--all] [--json]`，嵌入 `CHANGELOG.md` 解析为 `wang-changelog/1`；默认人类可读、JSON 结构化；未知版本非零退出 | 向后兼容新增命令 | `crates/wang-cli/src/changelog.rs`、`crates/wang-cli/tests/changelog.rs`、`docs/language-reference.md` §18、`docs/query-diagnostics.md` |
| CR-1.0.2-02 | Docs/Process | 治理 | 新增 `CHANGELOG.md`、本台账、`docs/openidea-marketplace.md`、`docs/agent-cli.md`；更新 `AGENTS.md` 与 `docs/developer-gates.md` 强制同步日志/台账/规格/测试；记录 1.0.1 发布失败原因（wasm32 与 MSVC pragma） | 流程规范 | 文档审查；`wang changelog --json` 与本文件版本节一致 |
| CR-1.0.2-03 | Fix | Wasm/AOT | `wasm32-unknown-unknown` 下按 cfg 隔离 `NetRegistry` 字段/`HybridHost`/`HybridRegistry` 与 `Net.*`/`Websocket*` 分发；wasm 仍对网络能力显式报不可用 | 修复 v1.0.1 Release 编辑器件编译失败；非 wasm 行为不变 | `ddfbd3ac`；`cargo check -p wang-core --target wasm32-unknown-unknown`；`fast-check -Paths ...` |
| CR-1.0.2-04 | Feature | 持久身份 | 普通 `wang check` 增加 `@WangSymbol` 形态校验（保留既有检查/符号行为） | 既有合法声明不变；非法符号形状显式拒绝 | `5f0aea52`、`c850b187`；`tests/wang_symbol_check.rs` / CLI 测试 |
| CR-1.0.2-05 | Feature | 编辑器插件 | `wang-openidea` 新增 `DiagnosticsProvider`：复用 Wang 解析器错误码并映射 UTF-16 范围，支持 `.script.wang`；插件 manifest 声明 `diagnostics`；主仓子模块更新到 `29df9d8` | 新增实时诊断；格式化/跳转/重命名行为不变 | 独立仓库 `cargo test` 3/3；`cargo build --release --target wasm32-wasip2`；`src/lib.rs` 诊断测试；主仓子模块 gitlink |
| CR-1.0.2-08 | Feature/Fix | 标准库收口 + 平台桥接 | 34/34 内置标准库改为 `implemented`：`fs` POSIX `flock` 跨进程锁与 `Host::sys_fs_bridge` 宿主 VFS；`io` 去除未实现 `rw` 声明并闭环有序 gather/scatter、同步 `async_*`、轮询 watch；`os` locale 明确宿主/环境注入契约；`server` 线程化完整契约；新增 `docs/platform-capabilities.md` 明确 Web/Unity/Tuanjie 式屏蔽/桥接（Web `fs`/`io` 宿主 VFS 桥接、server/net 屏蔽或桥接） | 移除 `rw` 模式（显式拒绝）；Web 未桥接操作返回 `Unsupported`/按 profile 屏蔽；全部 34 个内置包非 partial 才允许发布 | `fs_cross_process_lock` VM/native、`host_vfs_bridge` 1/1、`wang test crates/wang-core/stdlib/tests --strict` 4326 passed/1 skipped、`--native` 4326 passed/0 unsupported（macOS arm64）；Kiri 最终复验待回填 |
| CR-1.0.2-06 | Tooling | 快检 | `fast-check.ps1 -Paths` 接受逗号分隔多路径 | 兼容原有数组路径 | `5f0aea52`、`scripts/fast-check.ps1` |
| CR-1.0.2-07 | Release/Fix | 版本/文档/AOT | 版本号/运行时版本常量/资产/文档同步到 `1.0.2`；`runtime_types.c` 的 MSVC `#pragma intrinsic` 移到文件作用域并重建 Win64 runtime-types 资产；`docs/i18n/README-*.md` 版本标记同步；修复 Git 隔离单测并行 `WANG_HOME` 竞态 | 旧 `1.0.1` 标签保留但无已发布资产 | `Cargo.toml`、`Cargo.lock`、`crates/wang-aot/src/posix_os.inc`、`crates/wang-aot/src/runtime_types.c`、`crates/wang-aot/assets/runtime-types-x64-windows.obj`、`tests/RuntimeInfo.test.wang`、`docs/install.md`、`crates/wang-core/src/manifest.rs` |

### 4.5 `1.0.1`（2026-12-26，标签 `adba18a3`，未发布资产）

> 以下为 `v1.0.0..adba18a3` 的主题汇总；完整提交哈希清单见 §4.2.1。

| ID | 类型 | 范围 | 变更 | 兼容/迁移 | 证据 |
|---|---|---|---|---|---|
| CR-1.0.1-01 | Feature | WBC lowering | 降低完整示例语料：单态化泛型类、float32 值结构字段打印、动态 `Channel.TryReceive`/`any` 转换、`Rc/Arc/Weak/Arena`、窄整数插值、`Mock/Net/Websocket/Http/Sys` 类型化宿主调用与标量返回、可变未注解整数局部变量、类型化全局；寄存器帧扩到 256 并回收作用域寄存器；注解标量图与普通分发隔离 | 既有 VM/native 语义不变；不支持路径显式失败 | `94f333f0`、`a716a957`、`f5891fca`、`5bb17273`、`d491a924`、`e0e294d9`、`527c5c5f`、`ea3a0dbb`、`9553ee68`、`dfc3f584`、`6c9da8ef`、`6dc6cf1b`、`62fdb5fe`、`e01db74f` |
| CR-1.0.1-02 | Feature | WBC 安全 | 加载期生成/验证精确 safepoint 栈图；安装或激活库前校验字节码 | 非法归档/栈图/字节码在安装前拒绝 | `dcfe4103`、`44efdfdb`；`test_wbc_*` 套件 |
| CR-1.0.1-03 | Feature | 语言/泛型 | 命名函数不可变别名可调用/传递；`@Specialize` 同类型整数 `+ - * / %`；`@WangSymbol` 身份规格对齐 | 无旧兼容层；var 别名/未知来源仍拒绝 | `aaf7a91b`、`906086cb`、`2a6504db`；`docs/foundation.md` |
| CR-1.0.1-04 | Fix | 视图/内存 | `MemView` 按后备 generation 拒绝陈旧视图，VM/WBC/AOT 一致 trap；陈旧视图回归测试 | 不改变有效视图行为 | `3259410c`、`4ae7240e`、`94119b80` |
| CR-1.0.1-05 | Fix/Feature | 包/HTTPS | Git 获取传输加固与准入；排除源在启动 Git 前拒绝；本地回环 TLS smart-HTTP HTTPS 夹具；`wang.lock` 根锁带冲突保护原子发布 | 兼容现有锁；越界源/传输显式拒绝 | `e1e94497`、`51dfaead`、`3b9e25d8`、`63eeecc2`、`adba18a3`、`afd2521e` |
| CR-1.0.1-06 | Feature | CLI/安装 | 新增 `wang update` 受管安装/回滚；安装脚本支持回滚别名和 pwsh 回退 | 新增命令；旧安装路径保持 | `73124a06`、`1b9ec42f`、`docs/install.md` |
| CR-1.0.1-07 | Feature/Fix | AOT 运行时 | 宿主 native SIMD 归约与 packed list、`Crypto.Sha512`、`Time.NowUs`、共享 xorshift `Random`、`Io.ReadAllStdin`、`Io.ReadChunk(max)`、`FsSetRoot` 迁移、float 一元负号；Win64 runtime-types 资产刷新；musl `Runtime.Platform`；glibc `dlopen` 动态链接修复；可移植 trap 行号；零工具链 Linux zig 交叉 | 各目标按平台策略；不支持的 builtin 显式拒绝 | `f5b169d7`、`91c46ca2`、`0f991458`、`79b46760`、`5e7f3d54`、`2d64668e`、`3413a422`、`28976bf7`、`5478e85a`、`6592d46a`、`41d4de09`、`1d88990f`、`66fee668`、`6a26bb8b`、`b543fe80`、`bd2822e5`、`7d7f4a07`、`2dc64018`、`72ddb26e`、`ec140fd4`、`af72d59e` |
| CR-1.0.1-08 | Test/Tooling | Kiri/跨平台 | 固定 Zig 0.14.1、补 bash/perl、glibc BSS 单 RW 装载、SHA-512 padding 测试、Windows MSVC cfg / git NUL 修复、gitconfig 夹具修复 | 测试/打包基础设施 | `13a71366`、`32a0e628`、`5c77d195`、`9bac2ed1`、`03f80f76`、`f87ff3da`、`af72d59e`、`c36ea77a` |
| CR-1.0.1-09 | Feature/Process | 标准库/规划/发布 | 内置包审计与覆盖补齐；PLAN 重新审核；fast-check 与批量/分阶段规则；版本 `1.0.1` 同步；Arc 计数测试去竞态；格式清理 | 流程与测试；1.0.1 发布失败记录 | `7fb401a1`、`9bc998df`、`898e4cb8`、`cdb37437`、`75730739`、`2f775642`、`277ad10a`、`4e599bec`、`5d3ad6d2`、`3d09cdbc`、`14fc9b46`、`23040ba5`、`e8ca337b` |

#### 4.5.1 `v1.0.0..adba18a3` 全量提交索引（71）

```text
e8ca337b docs(release): record Wang 1.0.0 publication and local macOS packaging
14fc9b46 docs(plan): reset remaining work and default static Linux packaging
2dc64018 Support bounded desktop file operations and parallel HTTP package imports
7d7f4a07 Keep native trap locations portable and report only the failing source line
bd2822e5 fix(aot): link glibc Linux dlopen programs dynamically to prevent dual-libc SIGSEGV
03f80f76 fix(windows): cross-compile MSVC cfg and git NUL config failures
f87ff3da test(core): use regular empty gitconfig file in pinned checkout tests
c36ea77a docs(cli): describe --backend vm as WBC bundle instead of interpreter bundle
b543fe80 fix(interp): register float unary neg, default pure-AOT, zero-toolchain Linux cross via zig cc
6a26bb8b fix(aot): use CPUID+XGETBV for AVX2 detect under clang zig cc cross links
66fee668 feat(io): add Io.ReadAllStdin reading to EOF across AOT and interpreter
41d4de09 chore(aot): refresh Win64 runtime-types object for wang_read_all_stdin
ec140fd4 feat(cross): 16-way parallel HTTP range download for Zig toolchain and wide-char Win64 test fix
1d88990f feat(io): add Io.ReadChunk(max) -> bytes for non-blocking pipe-friendly stdin chunks
6592d46a feat(aot): Win64 runtime-types obj with Io.ReadChunk (clang freestanding, verified on Windows)
5478e85a fix(aot): allow POSIX FsSetRoot to widen/move root like VM and Win32
73124a06 feat(cli): add managed wang update and rollback command
1b9ec42f feat(install): support rollback alias and pwsh fallback
9bc998df docs(plan): audit remaining necessary Wang language work
3d09cdbc style(wang): format wang-fetch and deep file fixtures
6c9da8ef fix(wbc): lower mutable unannotated integer locals
28976bf7 feat(aot): support Random builtins with shared xorshift stream
3413a422 feat(aot): support Time.NowUs on hosted native targets
4e599bec docs(spec): record hosted AOT monotonic clock boundary
2d64668e feat(aot): implement Crypto.Sha512 in native runtime
9bac2ed1 test(aot): cover SHA-512 padding block boundaries
13a71366 test(kiri): pin Zig 0.14.1 for offline Stable cross tests
5c77d195 fix(aot): keep zig glibc BSS in one RW load for Kiri
32a0e628 test(kiri): include bash and perl for cross packaging gate
5e7f3d54 test(aot): align standalone bytes fixture with owner layout
79b46760 fix(wang-fetch): keep static-musl requests usable without dlopen
0f991458 fix(aot): release overwritten list ownership handles
91c46ca2 fix(aot): report musl target from Runtime.Platform
f5b169d7 feat(aot): support SIMD reductions and packed lists on hosted native
277ad10a docs(foundation): record hosted native SIMD and packed list support
afd2521e fix(manifest): publish root wang.lock atomically with conflict guard
44efdfdb fix(wbc): verify bytecode before installing or activating a library
dfc3f584 feat(wbc): lower monomorphized generic classes
9553ee68 feat(wbc): lower float32 value-struct field printing
ea3a0dbb feat(wbc): lower dynamic channel TryReceive and any casts
527c5c5f feat(wbc): lower Rc, Arc, Weak and Arena ownership
7fb401a1 test(stdlib): audit builtin packages and close coverage gaps
e0e294d9 feat(wbc): render narrow integer scalars in text interpolation
d491a924 fix(wbc): keep sys builtin op strings dominating across branches
5bb17273 feat(wbc,aot): lower Mock.* builtins and close native AOT builtin parity
dcfe4103 feat(wbc): generate and verify precise safepoint stackmaps at load time
af72d59e fix(cross): prefer pinned cached zig 0.14.1 over unpinned PATH zig
2f775642 docs: align containers capability scope with foundation contract
f5891fca feat(wbc): typed host-call dispatch and scalar Sys.* returns
a716a957 feat(wbc): lower Net, Websocket and Http builtins and typed globals
94f333f0 feat(wbc): lower full example corpus and widen scalar register frames to 256
62fdb5fe test(wbc): guard all-example lowering, stackmap load checks and scoped register reuse
75730739 docs(release): stage pushes and patch-only releases with user approval for minor bumps
72ddb26e fix(aot): refresh Win64 types runtime asset source marker
5d3ad6d2 fix(test): accept nondeterministic Arc strong count while tasks drain
6dc6cf1b fix(wbc): isolate annotated scalar graph lowering from ordinary dispatch
e1e94497 fix(packages): harden and admit Git acquisition transports
aaf7a91b feat(language): support named function aliases and sub/mul integer specialization
2a6504db docs(foundation): align persistent symbol and schema identity status
e01db74f test(wbc): guard annotated graph cache isolation
23040ba5 chore(release): 1.0.1
51dfaead test(packages): reject excluded HTTPS origins before Git runs
3259410c fix(views): reject stale memviews by backing generation across VM, WBC and AOT
3b9e25d8 test(packages): verify HTTPS acquisition over loopback TLS smart-HTTP
4ae7240e test(wbc): verify stale view generation traps match VM
94119b80 docs(views): sync capability scope with generation guard contract
cdb37437 docs(workflow): require batch issue sweeps and incremental fast validation
898e4cb8 fix(release): update RuntimeInfo version assertions and add fast-check script
906086cb feat(generics): extend closed same-type integer specialization to div and mod
63eeecc2 fix(test): track HTTPS fixture CA certificate
adba18a3 fix(test): serve local HTTPS Git fixture with upload-pack for Alpine parity
```

### 4.6 `1.0.0` 与 `0.1.0`

- `1.0.0`（2026-12-22，提交 `da040ccd`）：`v0.1.0..v1.0.0` 共 3723 个提交完成语言基座重构与正式发行；逐项历史、规格和验证证据保留在 Git、`EVIDENCE.md`、`openspec/changes/*/verification.md` 与 `docs/foundation.md`。核心改革见 §3 R-01..R-06。
- `0.1.0`（2026-12-06，提交 `3d66672d`）：初始公开版本与发行站点。

## 5. 审核与验证证据登记

| 日期 | 范围/提交 | 类型 | 命令/夹具 | 结果 | 证据路径 / 备注 |
|---|---|---|---|---|---|
| 2026-12-26 | `adba18a3`（v1.0.1） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1` | VM 串行/并行 `56871 passed, 2 skipped, 0 failed`；native `56871 passed, 0 failed, 0 unsupported`；`matched: true` | `build/local-ci/kiri/adba18a39a747183a4a1a2327a54f4fadd8ea6ec/wang-kiri-ci-898ae4b0eaad49e2b1950f9eaedf4cba/result.json` |
| 2026-12-26 | `v1.0.1` 标签 / run `51922865510` | Release 工作流 | GitHub Actions `v1.0.1 Release` | **失败**：`editors / packages` 在 `wasm32-unknown-unknown` 编译 `wang-core` 失败（`crate::net` 未按 wasm cfg 隔离）；`Build x86_64-pc-windows-msvc` 在 MSVC 编译 `runtime_types.c` 时因函数内 `#pragma intrinsic` 报 `C2156`（第 4920/4930 行）；无 release 资产发布 | `ddfbd3ac` + CR-1.0.2-07 修复；`v1.0.1` 被 `1.0.2` 取代 |
| 2026-12-26 | `ddfbd3ac`（含 1.0.1 后修复） | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format；cargo check/test all-targets；wang test stdlib/tests/examples） | `build/fast-check/20261226-165425.log` |
| 2026-12-26 | `7fb401a1` 之后目录 + 内置包审计 | 标准库审计 | 目录 `libraries/libraries.json` 核对；内置包测试 | 历史基线：内置包 34：30 `implemented` / 4 `partial`（`aot: true` 9 个）；该 4 项已由 2026-12-26 标准库收口关闭为 34/34 `implemented`（见上一行与 CR-1.0.2-08）；外部库 36 不在本次语言发布门禁 | `libraries/libraries.json`、`docs/stdlib.md`、`PLAN.md` §2.1 |
| 2026-12-26 | `29df9d8`（`wang-openidea`） | 插件单测/Wasm | `cargo test --manifest-path editors/openidea/Cargo.toml`；`cargo build --release --target wasm32-wasip2` | 单测 3 passed, 0 failed；Wasm 组件产出 `wang_openidea.wasm`（1.4 MB，本机验证，未上架） | 独立仓库 `neko233-com/wang-openidea`；主仓子模块 gitlink `29df9d8` |
| 2026-12-26 | `1.0.2` 本地定向 | 增量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Paths 'Cargo.toml,...'`（含 changelog 单测、RuntimeInfo、AOT 资产、manifest 隔离测试） | 10 passed, 0 failed；`docs/i18n` 同步后 `check-readmes.ps1 -Wang ./target/debug/wang` 通过；`RuntimeInfo.test.wang` VM/native 均 2 passed | `build/fast-check/20261226-171700.log` |
| 2026-12-26 | `1.0.2` 当前候选 | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format；cargo check/test all-targets；wang test stdlib 4326 passed/1 skipped；tests；examples） | `build/fast-check/20261226-171829.log` |
| 2026-12-26 | `d9b76029`（1.0.2 基线） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Scope Stable` | VM 串行/并行 `56871 passed, 2 skipped, 0 failed`；native `56871 passed, 0 failed, 0 unsupported`；`matched: true`（新标准库门禁前基线，不用于发布标签） | `build/local-ci/kiri/d9b76029fbd18c02ecf48a6ff675c8de6c811a07/.../result.json` |
| 2026-12-26 | 标准库收口 | 标准库全量审计 | `wang test crates/wang-core/stdlib/tests --strict -q -j 4`；同命令 `--native` | VM `4326 passed, 1 skipped, 0 failed`；native `4326 passed, 0 failed, 0 unsupported`（67 files）；`libraries.json` 34/34 `implemented` | 本机 macOS arm64；`docs/platform-capabilities.md` |
| 2026-12-26 | 跨进程锁 + 宿主 VFS | 定向测试 | `fs_cross_process_lock`（VM/native 分支）、`host_vfs_bridge`、`Io.test.wang`/`Os.test.wang`/`Server.test.wang`/`Fs.test.wang` VM+native | 锁测试 VM 2/2（native 分支由 Linux/Windows 条件 hosts 运行）、宿主桥接 1/1、四包 VM/native 均通过 | `crates/wang-cli/tests/fs_cross_process_lock.rs`、`crates/wang-core/tests/host_vfs_bridge.rs` |
| 2026-12-26 | `6bca31be`（1.0.2 标准库收口候选） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Scope Stable` | VM 串行/并行 `56871 passed, 2 skipped, 0 failed`；native `56871 passed, 0 failed, 0 unsupported`；`matched: true`（含标准库 34/34 收口提交） | `build/local-ci/kiri/6bca31be6727f3a7d9357d9e37caf8b505dda857/.../result.json` |
| 2026-12-26 | `6bca31be` | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format、cargo check/test all-targets、stdlib/tests/examples） | `build/fast-check/20261226-180625.log` |
| 2026-12-26 | `1.0.3` 定向 | Option 组合子 + 持久身份/WBC | `cargo test -p wang-core --test option_combinators`、`cargo test -p wang-cli --test wbc_option_combinators`、`cargo test -p wang-cli --test stable_symbols`、`cargo test -p wang-core --test wbc_schema_identity`、`wang test tests/OptionCombinators.test.wang [--strict --native]` | 2/2、1/1、5/5、2/2；VM 4/4、native 4/4；container identity 1/1；`f4_stable_field_ids` 4/4；`build_lib2_format` 11/11；`RuntimeInfo` VM/native 2/2；`check-capability-docs.ps1` 通过 | `crates/wang-core/tests/option_combinators.rs`、`crates/wang-cli/tests/wbc_option_combinators.rs`、`crates/wang-core/tests/wbc_schema_identity.rs`、`crates/wang-cli/tests/stable_symbols.rs`、`tests/OptionCombinators.test.wang` |
| 2026-12-26 | `1bed9f49`（1.0.3 代码候选） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Scope Stable` | VM 串行/并行 `56875 passed, 2 skipped, 0 failed`；native `56875 passed, 0 failed, 0 unsupported`；`matched: true`（含 Option 组合子、SchemaId/FieldId 查询与 WBC section 13） | `build/local-ci/kiri/1bed9f4918f39b9119c87e495dc7c1679ebcc4b8/wang-kiri-ci-a653753089d348039ae30000e7ae3924/result.json` |
| 2026-12-26 | `1.0.3` 当前候选 | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format；cargo check/test all-targets；stdlib 4326 passed/1 skipped；tests 52427 passed/3 skipped；examples 49 passed/1 skipped） | `build/fast-check/20261226-193016.log` |
| 2026-12-26 | `1.0.4` 定向 | Option.Filter + WBC 加载期校验 | `cargo test -p wang-core --lib hybrid::`；`cargo test -p wang-core --test option_combinators`；`cargo test -p wang-cli --test wbc_*`；`wang test tests/OptionCombinators.test.wang [--strict --native]` | hybrid 170/170；core option 2/2；WBC 套件全绿；VM 6/6、native 6/6；native 二进制运行通过 | `crates/wang-core/tests/option_combinators.rs`、`crates/wang-cli/tests/wbc_option_combinators.rs`、`tests/OptionCombinators.test.wang` |
| 2026-12-26 | `77c0adf8`（1.0.4 代码候选） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Scope Stable` | VM 串行/并行 `56877 passed, 2 skipped, 0 failed`；native `56877 passed, 0 failed, 0 unsupported`；`matched: true`（含 Option.Filter、WBC 精确 safepoint/program 表验证与 eager fallback 修复） | `build/local-ci/kiri/77c0adf8f45150ec37d1a0c09a5b5c84a46dc3c8/wang-kiri-ci-c37723d6073a4d46bf2cf1c1598e540f/result.json` |
| 2026-12-26 | `1.0.5` 定向 | 载荷枚举窄宽度 + WBC 图像校验 | `cargo test -p wang-core --test payload_enums`；`cargo test -p wang-core --lib hybrid::image::tests`；`cargo test -p wang-cli --test wbc_payload_enum_widths`；`wang test tests/PayloadEnumWidths.test.wang [--strict --native]` | payload_enums 5/5；image 7/7；WBC 宽度对拍 1/1；VM 1/1、native 1/1；`build-bin --vm`/native 输出通过 | `tests/PayloadEnumWidths.test.wang`、`crates/wang-cli/tests/wbc_payload_enum_widths.rs`、`crates/wang-core/tests/payload_enums.rs` |
| 2026-12-26 | `9c17f21f`（1.0.5 代码候选） | 平台门禁（Linux x86_64） | `pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Scope Stable` | VM 串行/并行 `56878 passed, 2 skipped, 0 failed`；native `56878 passed, 0 failed, 0 unsupported`；`matched: true`（含载荷枚举窄宽度、WBC 归一化/图像校验与 wbc_ownership 范围修复） | `build/local-ci/kiri/9c17f21fb00745c8672bd9e3549f8a83bf6f335f/wang-kiri-ci-47ccd07cc614458f8cf85a37d098c2d6/result.json` |
| 2026-12-27 | `1.0.5` 当前候选 | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format；cargo check/test all-targets；stdlib 4326 passed/1 skipped；tests 52457 passed/3 skipped；examples 49 passed/1 skipped）；`resumable_task_parity` 27/27（含 hosted native verify_case）；`NominalMultiBound.test.wang` VM/native 1/1、`wbc_nominal_multi_bound` 1/1、`nominal_multi_bound` 2/2、`nominal_bounded_generics` 2/2；`GenericRepeatedFields.test.wang` VM/native 1/1、`wbc_generic_repeated` 1/1、`generic_class_repeated` 3/3、`GenericMutableFields.test.wang` VM/native 1/1、`wbc_generic_mutable` 1/1、`generic_class_mutable` 1/1、`GenericValueStruct.test.wang` VM/native 1/1、`wbc_generic_value_struct` 1/1、`generic_value_struct` 2/2；`OwnedOptionList.test.wang` VM/native 5/5、`wbc_owned_option_list` 1/1、`OwnedOptionQueue.test.wang` VM/native 2/2、`wbc_owned_queue` 1/1、`OwnedOptionMap.test.wang` VM/native 2/2、`wbc_owned_map` 1/1、`OwnedOptionSet.test.wang` VM/native 2/2、`wbc_owned_set` 1/1、`OwnedOptionArray.test.wang` VM/native 2/2、`wbc_owned_array` 1/1、`owned_storage` 2/2、`wbc_owned_storage` 1/1；`OptionOwnedPayloads`/`ResultOwnedCombinators`/`OwnedStorageFieldsGlobals` VM/native 通过；`wbc_option_owned`/`wbc_result_owned` 1/1；`option_combinators`/`result_owned_combinators` 2/2；`git_update_rollback`/`git_package_unix`/`git_https_fixture` 2/2；`git_version_selection` 3/3；`explicit_class_option_fields` 3/3；`examples/Async.wang`/`SyncCalls.wang` VM/native 输出对拍、`foundation` 11/11、`language` 55/55；`check-capability-docs.ps1` 与 `check-readmes.ps1` 通过 | `build/fast-check/20261227-044841.log` |
| 2026-12-26 | `1.0.4` 当前候选 | 本地全量快检 | `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` | 6 passed, 0 failed（format；cargo check/test all-targets；stdlib 4326 passed/1 skipped；tests 52429 passed/3 skipped；examples 49 passed/1 skipped）；`RuntimeInfo` VM+native 2/2；`check-capability-docs.ps1` 通过 | `build/fast-check/20261226-204449.log` |
| 2026-12-26 | `v1.0.4`（`91b3d877`） | Release 工作流 | GitHub Actions `v1.0.4 Release` (`51953233589`) | **成功**：version、Release gates、editors/packages、6 平台构建、Draft Release 全部成功；15 个资产；`SHA256SUMS` 14/14 校验通过；macOS/Kiri 资产实跑 `wang 1.0.4` 与 `Hello.wang` 通过 | `gh release view v1.0.4`；`site/releases.json` |
| 2026-12-26 | `v1.0.3`（`f203d059`） | Release 工作流 | GitHub Actions `v1.0.3 Release` (`51944729907`) | **成功**：version、Release gates、editors/packages、6 平台构建、Draft Release 全部成功；15 个资产；`SHA256SUMS` 14/14 校验通过；macOS/Kiri 资产实跑 `wang 1.0.3` 与 `Hello.wang` 通过 | `gh release view v1.0.3`；`site/releases.json` |
| 2026-12-26 | `v1.0.2`（`8a05566f`） | Release 工作流 | GitHub Actions `v1.0.2 Release` (`51935460200`) | **成功**：version、Release gates、editors/packages、6 平台构建、Draft Release 全部成功；15 个资产；`SHA256SUMS` 14/14 校验通过；资产实跑通过 | `gh release view v1.0.2`；本文件 §5 与 `site/releases.json` |

## 6. 外部收录与账号依赖（OpenIDEA 市场）

详见 [docs/openidea-marketplace.md](docs/openidea-marketplace.md)。当前状态：

- 社区注册表为 [`l0ng-ai/openidea-plugins`](https://github.com/l0ng-ai/openidea-plugins)，不是 `l0ng-ai/openidea` 主仓；主仓 `plugins/official/` 只维护 `openidea.*` 官方插件，新官方插件需先开 issue 并由官方维护。
- 收录需要发布者 Ed25519 密钥（`openidea-plugin keygen`）、签名 `.oiplugin` 包、GitHub Release 资产链接与 SHA-256，然后向注册表提交 `publishers/<publisher>.toml` / 插件条目 PR。
- 本环境 `gh auth status` 显示活动账号 token 失效，无法 fork/创建 PR；需用户执行 `gh auth login`（或提供已登录环境）后按文档步骤提交。未登录前不生成/保存任何私钥或凭据到仓库。
- WebAssembly 由 Wang 直接编写的目标当前受 Wang 编译器能力阻塞（无 WIT/component-model 导出后端）；现状为 Rust SDK 胶水组件 + 共享 `wang-core` 解析/格式化语义，已登记为 R-11/`PLAN.md` 缺口。
