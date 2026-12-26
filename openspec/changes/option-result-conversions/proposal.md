## Why

错误处理代码常需把标量 `Result<Ok, Err>` 的 Ok 臂转换成 `Option<Ok>` 或丢弃错误载荷；此前只能手写 match。补上直接、无分配的 `Result.ToOption` 与对称的 `Option.OkOr`，保持 Option/Result 组合 API 闭合。

## What Changes

- 新增 `Result.ToOption(result)`：`Ok(payload)` → `Option.Some(payload)`，`Error(_)` → `Option.None()`。
- 新增 `Option.OkOr(value, error)`：`Some(payload)` → `Result.Ok(payload)`，`None` → `Result.Error(error)`；两实参按顺序 eager 求值。
- `Result.ToOption` 仅支持无 owned string/bytes 载荷的受检标量 Result；`Option.OkOr` 仅支持标量 Ok/Err 载荷组合。VM、WBC 寄存器 IR 与 AOT 共用同一路径。
- 非 Result 操作数、owned 载荷或不可表示的输出布局在检查期显式拒绝。

## Impact

纯新增标量转换 API；不改既有 Result/Option 布局、ABI、归档格式；owned string/bytes 转换仍不支持。
