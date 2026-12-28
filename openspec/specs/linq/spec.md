# linq — 集合查询方法

## Purpose

> 范围：`Array` / `List` 上的 `Where` / `Map` / `Any` / `All` / `Count` / `First`，以及作为参数的命名函数引用与无捕获表达式回调。
> 不含：捕获外部局部变量的闭包 / `group_by` / `join` / 延迟查询对象。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-function-ref | 命名函数引用 | [implemented]（无捕获） |
| R2-query-methods | 集合查询方法 | [implemented] |
| R3-type-check | 谓词与映射签名校验 | [implemented] |
| R4-backends | 解释器 / WBC / Cranelift | [implemented] |
| R5-lambda | 无捕获表达式回调 | [implemented] |

## Requirements

### Requirement: R1-function-ref — 命名函数引用 [implemented]

本项 MUST 遵守以下行为与支持边界：

模块级自由函数名 MAY 作为表达式产生函数引用；其类型为 `fn(params) -> ret`。当前函数引用不可捕获局部变量，不可指向方法或 `extern fn` 以外的动态值。

- 依据：`Type::Fn`、`Value::Fn`、`Res::FnRef`、`checker.rs` 的 `Ident` 分支、`interp.rs` 的 `Ident` 分支。
- 约束：函数引用只用于把函数作为参数传递；`const f = is_even;` 可构造，但当前调用 `f(x)` 不是通用能力。
- 约束：`wang func` 的参数仍走 `SendValue`，函数引用不是可拷贝协程参数。

#### Scenario: 以自由函数名作为表达式

- **WHEN** 以自由函数名作为表达式
- **THEN** 得到相应签名的函数引用。

### Requirement: R2-query-methods — 集合查询方法 [implemented]

`Array<T>` / `List<T>` MUST 提供：

#### Scenario: 对集合使用 Where

- **WHEN** 对集合使用 Where
- **THEN** 只保留满足谓词的元素。

**R2-query-methods 约束与验证依据**

| 方法 | 签名 | 返回 |
|---|---|---|
| `Where` | `fn(T) -> bool` | 同容器 `T` |
| `Map` | `fn(T) -> R` | 同容器 `R` |
| `Any` | `fn(T) -> bool` | `bool` |
| `All` | `fn(T) -> bool` | `bool` |
| `Count` | 无可选谓词 / `fn(T) -> bool` | `int` |
| `First` | 无可选谓词 / `fn(T) -> bool` | `T` |

- 依据：`checker.rs::check_linq_method`、`builtins.rs::call_list_method`、`wang-aot/src/linq.rs`。
- 约束：`Where` / `Map` 保持容器种类：数组进数组出，List 进 List 出。
- 约束：`First` 在空集合或无匹配时 MUST 报错，不返回零值。
- 约束：`Count()` 无参返回长度；`Count(pred)` 返回匹配数。
- 约束：查询按顺序遍历；不修改原集合。

### Requirement: R3-type-check — 谓词与映射签名校验 [implemented]

- `Where` / `Any` / `All` / `Count(pred)` / `First(pred)` 的参数 MUST 是 `fn(T) -> bool`，允许 `T` 到谓词首参的宽化（例如 `int32` 元素传给 `fn(int64)`）。
- `Map` 的参数 MUST 是单参数函数；返回类型取函数返回类型。
- 非函数实参 MUST 报 `expects a predicate` / `expects a function`。

#### Scenario: Where 的谓词不返回 bool

- **WHEN** Where 的谓词不返回 bool
- **THEN** 检查期拒绝调用。

### Requirement: R4-backends — 解释器 / WBC / Cranelift [implemented]

本项 MUST 遵守以下行为与支持边界：

- 解释器：`Value::Fn` + `Vm::call_function` 逐元素调用。
- WBC 通过函数引用调用已检查的回调，按元素类型选择查询内建。
- Cranelift：谓词为具名模块函数或编译器合成的私有函数；代码生成期内联为循环，不构造通用函数值。
- 原生查询不支持任意装箱函数值；不得回退到 VM 并声称 AOT 成功。

#### Scenario: 解释器执行 Where

- **WHEN** 解释器执行 Where
- **THEN** 按元素调用谓词。

### Requirement: R5-lambda — 无捕获表达式回调 [implemented]

集合查询 MUST 接受单参数无捕获表达式 `x => expr`。检查器将其转换为私有同步函数。谓词必须返回 `bool`。映射结果可从参数、字面量、算术与逻辑表达式、显式转换、模块全局、具体字段、普通同步函数、具体同步方法和已知签名的字符串与数学操作推断。此规则也适用于支持映射的 `Option` 和 `Result` 组合子。

#### Scenario: 读取对象与调用方法
- **WHEN** 对玩家序列执行 `players.Map(p => p.Score())` 或 `players.Map(p => p.hp)`
- **THEN** 按原顺序投影每个玩家，回调只执行一次，空序列不执行回调。

#### Scenario: 回调约束
- **WHEN** 映射结果为 void、形参数量错误、调用实参类型错误或回调捕获外部局部变量
- **THEN** 在检查期拒绝，外部局部变量遮蔽全局变量时也不得静默改读全局。

#### Scenario: 函数名和局部值同名
- **WHEN** 标量局部值与模块函数同名，回调直接调用该函数
- **THEN** 直接调用 MUST 沿用普通函数的解析规则。读取外部局部值、捕获本地函数别名或使用遮蔽模块名的外部接收者仍在检查期拒绝。
