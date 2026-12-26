## Why

`Result<string/bytes, E>` 已有 boxed owned 载体，而 `Option<string>` / `Option<bytes>` 仍被检查期拒绝，导致可空文本/字节结果必须绕用 Result 或哨兵。补齐 owned Option 载体并让 `Result.ToOption` 支持 owned Ok/Err，同时保持不引入 GC、不扩展组合子所有权模型。

## What Changes

- `Function`/`VM`/`WBC`/`AOT` 支持 `Option<string>` 与 `Option<bytes>` 局部、普通同步函数参数/返回值，构造、`match`、`IsSome`/`IsNone`/`UnwrapOr` 保留值并区分空值/`None`。
- `Result.ToOption` 接受标量或 owned Ok/Err 载荷的 Result；AOT/WBC owned sum layout/tag 按 Option/Result family 区分。
- owned Option/Result 的整值 `==`/`!=` 支持同布局结构比较（VM/WBC/AOT 对拍，比较字符串/字节内容而非句柄地址）；组合子、字段、全局、容器、异步/任务/FFI 限制保持。

## Impact

纯语言/运行时新增 owned Option 能力；不改变 C ABI、紧凑布局或 GC 模型；owned 结构比较按标签与载荷内容精确对齐。
