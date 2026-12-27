## Design

- AST `ExprKind::TypeApply { callee, type_args }` 只在 postfix `<...>` 后紧跟 `(` 且 callee 为 Ident/Field 时生成（`type_application_ahead` 做括号角深度扫描，不破坏 `<` 比较）；renumber/AST 序列化/references/各遍历显式处理节点。
- `check_call` 解包 TypeApply 并区分显式调用；`check_explicit_generic_call` 解析限定模块/当前模块自由函数或 `Struct` 方法模板，做可见性/stock-record/payload 前置检查，再调用 `specialize_call_explicit`。
- `specialize_call_explicit` 解析每项 `TypeRef`（`resolve_type`→`settle_literal`），按 `ScalarDomain::accepts` 校验并逐参 `check_expr(Some(expected))`/`coerce`；通过 `enqueue_specialization` 生成与推断调用相同键的私有实例并设置 `Res::Fn`/`Res::UserMethod`。
- `enqueue_specialization` 对方法模板保留 `Owner.$wang-specialize$...` 名称，使 `method_owner_key` 返回正确 owner；`ir/call.rs`/`ir/register/lower.rs` 的 receiver 提取解包 TypeApply。
