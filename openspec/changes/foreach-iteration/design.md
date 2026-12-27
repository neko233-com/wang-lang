## Design

- `Parser::parse_for` 解析 `in` 后的单个表达式与循环体：若表达式为 `ExprKind::Range` 走既有 `Stmt::For { start, end }` 路径；否则构造 `Stmt::Block`，包含：
  - `let $wang_for_iter_<for-offset> = <iterable>;`
  - `for $wang_for_idx_<for-offset> in 0..$wang_for_iter_<for-offset>.Len() { let <var> = $wang_for_iter_<for-offset>[$wang_for_idx_<for-offset>]; { <original body> } }`
- 合成节点使用 `alloc_id`/`parent_id` 维护表达式 Id 与高度计数，变量名使用源标识符无法拼写的 `$` 前缀避免冲突；合成 span 绑定到原 `for`/变量/迭代表达式位置。
- 原始 body 包裹为 `Stmt::Block` 保留词法作用域（允许循环体 `let` 遮蔽循环变量）；内部 range 循环 id 与既有 `break`/`continue` 解析、IR 降级、AOT/VM 语义完全复用。
- 元素复制、迭代器绑定、索引边界与所有权由既有检查器/IR 规则处理；不支持 `Len` 或下标的目标在检查期按既有诊断拒绝。
