## Why

`Map`/`Option.Map`/`Result.Map` 过去只接受具名函数引用；1.4 匿名回调仅覆盖谓词与 `Option.OrElse`，常见映射写法 `xs.Map(x => x * 2)` 仍报 `E_LAMBDA_CONTEXT`。

## What Changes

- 检查器为 `List`/`Array`/`ReadOnlyList.Map`、`Option.Map`/`Option.AndThen`、`Result.Map`/`Result.MapErr`/`Result.AndThen`/`Result.OrElse` 接受单参数无捕获 lambda `x => expr`。
- 新增保守结果类型推断：字面量、参数、整数/浮点算术、比较/逻辑、显式类型转换与模块全局读取；推断得到具体类型后复用 `make_lambda` 合成私有同步函数，由既有 pending lambda 检查完整验证 body 语义/返回与所有权。
- 捕获外层局部、方法/字段/自由函数调用或不可推断结果类型在检查期以 `E_LAMBDA_CONTEXT` 显式拒绝；`Option.Some/None` 与 `Result.Ok/Error` 构造器按输入类型提示补全缺失臂并在返回后由既有组合子校验保留臂类型。
- 同步语言参考、诊断帮助、变更日志、台账、OpenSpec 与三后端回归夹具（正例/拒绝）。

## Impact

新增无捕获匿名映射写法；既有具名回调、函数别名、解析器、ABI、IR/WBC 不变量不变；捕获、一等函数值与复杂匿名体继续显式拒绝。
