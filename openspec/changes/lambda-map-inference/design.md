## Design

- `Checker::infer_lambda_body_type` 递归处理 `Int`/`WideInt`/`Float`/`Bool`/`Str`/`BytesLit`、lambda 参数与模块全局 `Ident`、`Unary`（`Not`/`Neg`）、`Binary`（逻辑/比较返回 `Bool`，字符串 `+` 要求两端 `Str`，其余算术镜像 `numeric_result` 的整数/浮点宽度与字面量范围规则）、`Cast`（经 `resolve_type`）、以及未遮蔽的 `Option.Some/None` 与 `Result.Ok/Error` 构造器。构造器使用 `LambdaReturnHint` 提供的输入载荷提示补全 `Option.None`/`Result` 缺失臂并通过 `InlineSum::from_option_type`/`from_result_types` 构建布局。遇到外层局部变量、方法/字段/自由函数调用或其他表达式返回 `None`。
- `infer_lambda_numeric_type` 处理 `LitInt` 与整数/无符号范围收窄、同族整数/无符号取宽、`LitFloat`/`float32`/`float64` 组合与浮点整数结合；返回 `None` 时调用点报 `E_LAMBDA_CONTEXT`。
- `Checker::make_inferred_lambda` 推断后 `settle_literal` 得到具体返回类型并调用既有 `make_lambda`（合成私有函数、解析 `Res::FnRef`、进入 `pending_lambdas` 完整检查）。若推断期间已产生诊断（如非法转换）则不重复叠加推断错误。
- `check_linq_method` 的 `Map`、`Option.Map`/`Option.AndThen` 与 `Result.Map`/`MapErr`/`AndThen`/`OrElse` 回调位置在 lambda 时走推断路径，其余仍使用 `check_expr`；`Option.Filter`/谓词路径不变。
