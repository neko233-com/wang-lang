## Design

- `ast::ExprKind::Lambda { param, body }` 保留参数名与表达式体；AST `renumber` 递归重编号 body。
- `Parser::parse_unary` 在 `allow_lambda` 开启时三 token 前瞻 `Ident` + `Eq` + `Gt` 或四 token 前瞻 `LParen` + `RParen` + `Eq` + `Gt`（`Eq`/`Gt` 字节相邻）时解析 `=>`；`parse_match_pattern` 暂时关闭 `allow_lambda`，避免把 match arm 的 `n =>` 当作 lambda。不新增 lexer token 或关键字。
- `Checker::make_lambda` 为每个 lambda 按所需参数（谓词一个、`Option.OrElse` 无参）分配唯一私有函数名（`$wang-lambda$N`），插入 `self.functions` 并加入 `pending_lambdas`；`check_function_bodies` 以标量特化队列与 lambda 队列的定点循环逐个调用 `check_function_body` 检查合成函数（含返回类型、初始化、所有权与效果分析）；lambda 表达式节点的 resolution 设为 `Res::FnRef { module, name }`，类型设为对应 `Fn(...) -> ret`。
- `check_predicate_arg` 与 `Option.Filter` 生成单参数 bool 谓词；`Option.OrElse` 仅接受空参数 lambda 并生成返回 `Type::InlineSum(input)` 的无参回调；其它上下文与参数个数不匹配落入 `E_LAMBDA_CONTEXT`。
- 由于合成函数是模块级函数，lambda 可读模块全局，但看不到外层 `Checker::scopes`，因此捕获外层局部自然报 `unknown variable`；参数遮蔽只影响 lambda body。
- 后端复用命名函数引用：VM 返回 `Value::fn_ref`，WBC/IR 走既有回调 lowering，AOT 把 lambda 视为编译期函数来源（不生成运行时函数值），调用点由检查器 `Res::FnRef` 解析；`effects`/`ownership`/`scoped_failure`/`static_paths`/`ordered`/`collect_calls_expr` 等遍历对 Lambda 叶节点显式处理。
- 拒绝边界：非 bool 谓词返回由合成函数返回检查报类型错误；捕获外层局部报未知变量；非谓词上下文报 `E_LAMBDA_CONTEXT`。
