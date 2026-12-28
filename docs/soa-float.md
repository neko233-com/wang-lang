# soa_float：SoA float32 列的显式数值访问

`import soa_float;` 在 `soa.Float32Column` 上增加显式 float32 数值访问与点积，保持原始位接口可用；仅在导入 `soa_float` 的模块内启用扩展，依赖 `soa` 与 `Math`（原始 `soa` 不依赖 `Math`）。列数据不复制，行号与后备长度仍按 `soa` 检查。

## 接口

| API | 说明 |
|---|---|
| `column.get(row) -> float32`（`@Extension("get")`） | 以 `soa.Float32Column.get_bits(row)` 读取并重解释为 float32；不修改列数据 |
| `column.set(row, value: float32)`（`@Extension("set")`） | 以 `Math.Float32ToBits(value)` 写回指定行；不分配新列，保留源列位型约束 |
| `soa_float.read(column, row) -> float32` | 显式读取，等价于扩展 get；行号越界按 `soa` 边界失败 |
| `soa_float.write(column, row, value: float32)` | 显式写入；正零/负零、次正规数与无穷大位模式保留，NaN 按 `Math.Float32ToBits` 规范为安静 NaN |
| `soa_float.dot(left, left_start, right, right_start, count) -> Result<float32, int32>` | 两段只读行窗口的点积；按四路 SIMD 乘加后顺序左折叠，不重新结合求和，不修改输入。错误优先级：`1` 负计数，`2` 左窗口无效，`3` 右窗口无效 |
| `soa_float.dot_bits(...) -> Result<uint32, int32>` | 同一算法与错误顺序，结果返回 float32 位模式（`Math.Float32ToBits`） |

## 边界

- 窗口参数为行号/行数（不是字节偏移）；检查 `row/column` 长度与 `count`，越界或负数返回对应 `Result.Error`，不读取越界行。
- 数值访问和 `Math` 位转换是同一数据的精确重解释；不允许隐式 float64 转换或重新关联归约。保留原始位模式时使用 `get_bits/set_bits` 或 `dot_bits`，不要绕经数值。
- 启用模块白名单时需同时允许 `soa`、`soa_float`（启用数值扩展）与 `Math`；禁用 `Math` 时只导入 `soa` 使用原始位接口。见 [soa 文档](soa.md) 的模块策略示例。

## 示例

```wang
import soa;
import soa_float;

fn main() {
    const column = soa.float32_column(4);
    soa_float.write(column, 0, 1.5);
    AssertEq(soa_float.read(column, 0), 1.5);
    const result = soa_float.dot(column, 0, column, 0, 4);
    match (result) {
        Result.Ok(value) => Io.Println("dot=", value),
        Result.Error(code) => Io.Println("error=", code),
    };
}
```

回归：`crates/wang-core/stdlib/tests/SoaFloat.test.wang`（VM 严格套件），覆盖行号/值参数求值一次、零符号/次正规/无穷大、NaN 规范化、重叠窗口点积与列不变性；`crates/wang-core/stdlib/tests/Soa.test.wang` 覆盖原始列布局与越界拒绝。
