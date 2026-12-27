## Why

列表查询与 `Option.Filter` 过去只接受具名同步函数引用，`xs.Where(x => x > 0)` 无法解析，1.4 匿名谓词闭包缺少最小可用面。

## What Changes

- 解析器在表达式位置识别单参数 `ident => expr` 与无参 `() => expr` 无捕获回调并生成 `ExprKind::Lambda`（`=>` 仅由相邻 `=`、`>` 词法形状识别，不新增关键字；match 模式解析禁用 lambda 识别以保留 arm 箭头）。
- 检查器在 `Array`/`List`/`ReadOnlyList` 的 `Where`/`Any`/`All`/`Count(pred)`/`First(pred)` 及 `Option.Filter` 的谓词参数处合成单参数私有同步谓词函数，在 `Option.OrElse` 处合成无参回调函数：类型由位置确定（谓词返回 `bool`、`OrElse` 返回同布局 `Option`），可读模块全局，不可捕获外层局部/参数。
- 非回调上下文或参数个数不匹配（`let f = x => ...`、`Map`、`xs.Any(() => true)`、`Option.OrElse(o, v => ...)`）报已登记 `E_LAMBDA_CONTEXT`；匿名回调沿用命名函数引用路径进入 VM/WBC/native AOT lowering，无新增 ABI/归档/内建。
- `wang ast`/`references`/`format` 处理 Lambda 节点；同步语言参考、变更日志、台账、回归夹具与检查期拒绝用例。

## Impact

新增无捕获、单参数谓词 lambda 语法；既有具名回调、别名与三后端输出不变；捕获外层局部、任意一等函数值、动态调用与 `Map` 匿名回调继续显式拒绝/未支持。
