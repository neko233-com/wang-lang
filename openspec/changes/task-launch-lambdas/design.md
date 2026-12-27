## Design

- `Checker::make_lambda` 在 `ret == Type::Void` 时用 `Stmt::Expr(body)` 构造合成函数体，否则维持 `Stmt::Return { value: Some(body) }`。
- `make_void_task_lambda` 只对 `ExprKind::Lambda` 调用 `make_lambda(expr, Vec::new(), Type::Void)`；检查器在 Task 启动分支检查 worker 参数前调用它。`check_expr_inner` 的 Lambda 分支若该表达式已有 `Res::FnRef` 与 `Type` 则直接返回预解析类型。
- 任务启动 lowering、AOT `fn_key_of`、WBC `Op::FnRef` 与 VM `Value::fn_ref` 均按 resolution 识别 synthetic worker；无需新增 IR/内建/ABI。合成的私有函数进入 `pending_lambdas`，由既有定点循环完成完整函数体检查。
