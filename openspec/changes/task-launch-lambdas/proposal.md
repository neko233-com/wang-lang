## Why

`Task.Launch` 系列此前只接受模块级具名函数引用；1.4 匿名回调已覆盖查询/组合子，但任务启动仍缺失最简单的无捕获零参数闭包。

## What Changes

- 检查器对 `Task.Launch` / `Task.LaunchWith`（第 2 实参） / `Task.LaunchScoped` / `Task.LaunchFallible` 的 worker 位置识别 `() => expr` 并调用 `make_void_task_lambda` 合成私有同步 void 函数（表达式语句 body、无参数）。
- 已合成的 lambda 在后续 `check_expr` 直接返回其 `Type::Fn`，沿用 `Res::FnRef` 任务启动 lowering；捕获外层局部自然报未知变量，带参数 lambda 触发 `E_LAMBDA_CONTEXT`。
- `Task.LaunchResumable` 仍只接受具名异步函数；匿名闭包捕获与一等函数值继续显式拒绝。
- 同步语言参考、变更日志、台账、OpenSpec 与三后端回归/拒绝测试。
