## Why

PLAN 1.2 显式类型实参长期缺失；泛型函数/方法只能依赖实参推断，且特化泛型方法在 WBC 被方法身份检查误拒绝。

## What Changes

- 解析器在函数/方法 callee 后识别 `<Type,...>(`，生成 `ExprKind::TypeApply`；`wang ast --json`、references 遍历支持。
- 检查器对 `TypeApply` callee 走 `check_explicit_generic_call`：仅允许已证明的泛型模板函数/具体类泛型方法，校验显式类型参数数量/具体类型域/实参形参类型，复用私有特化实例和 64 实例预算；非泛型目标、错误个数/域、标称接口约束泛型以 `E_GENERIC_INFERENCE` 拒绝。
- 修复 `enqueue_specialization` 为特化方法保留 `Owner.` 名称前缀，使 `method_owner_key`/WBC 标量寄存器图接受泛型方法；`ir/call.rs` 与寄存器 lowering 解包 `TypeApply` callee 提取 receiver。
- 同步语言参考、泛型文档、变更日志、台账、OpenSpec 与 VM/WBC/native 回归/拒绝测试。
