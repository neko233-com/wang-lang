## Why

语言此前只有 `for i in start..end` 区间循环，PLAN 1.2 迭代边界缺少 `for x in list` 直接遍历写法。

## What Changes

- 解析器 `parse_for` 保持 `start..end` 区间分支不变；对非 Range 表达式按 `for x in iterable { body }` 解析并在解析期降糖为一次性不可变绑定与内部索引循环：`{ let $iter = iterable; for $i in 0..$iter.Len() { let x = $iter[$i]; { body } } }`。
- 序列只求值一次、循环入口固定长度；循环变量为不可变 `let` 绑定并支持遮蔽；`break`/`continue`/`return` 与嵌套循环通过同一内部循环 id 保留语义。
- VM、WBC、native AOT、格式化无需新增运行时路径；`List`/`Array`/`ReadOnlyList` 正常，`string`/`Map`/`Queue` 等不可下标序列在检查期显式错误。
- 同步语言参考、变更日志、台账、OpenSpec 与三后端回归/拒绝测试。

## Impact

新增 `for x in sequence` 迭代语法；既有区间循环、后端 ABI/IR/归档不变；`wang ast` 展示内部展开节点，格式化与源码保持原样。
