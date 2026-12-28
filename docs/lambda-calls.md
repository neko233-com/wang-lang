# 在无捕获回调中调用游戏逻辑

集合查询的 `Map` 可以直接读取玩家字段、调用具体方法和同步函数。查询依次处理每个元素，空集合不会执行回调。

```wang
class Player {
    hp: int32;
    armor: int32;

    fn Score(bonus: int32) -> int32 {
        return self.hp + self.armor + bonus;
    }
}

fn main() {
    const players: List<Player> = [new Player { hp: 10, armor: 3 }];
    const health = players.Map(p => p.hp);
    const scores = players.Map(p => p.Score(1));
    AssertEq(health[0], 10);
    AssertEq(scores[0], 14);
}
```

同样的结果推断适用于 `Option.Map`、`Option.AndThen`、`Result.Map`、`Result.MapErr`、`Result.AndThen` 和 `Result.OrElse`。例如 `Option.Map(message, s => s.Trim().ToUpper())` 仅对 `Some` 消息执行清理。`Result.AndThen(frame, x => Decode(x))` 要求 `Decode` 返回保留输入错误类型的 `Result`。

## 推断与拒绝边界

- 编译器读取已知签名，包括同模块函数、导入模块的公开函数、具体字段和方法、固定签名的文本与数值操作。用 `p => p.Score(1)` 调用方法时，实参类型、访问权限、所有权与普通函数体使用同一套检查。
- 映射回调允许读取模块全局。若外层局部与全局同名，编译器以 `E_LAMBDA_CONTEXT` 拒绝捕获。把所需数据放进元素或在显式循环中使用外层局部。回调形参可以与外层同名。
- 假设模块函数和外层整数都叫 `Next`，`x => Next(x)` 直接调用模块函数，`x => Next(Next)` 则会读取外层整数，检查器会拒绝捕获。若外层 `Next` 绑定的是函数引用，也不能通过回调间接捕获它。
- 返回 `void`、借用视图或需要为泛型、异步、动态调用推断结果时，改用结果类型明确的同步函数或显式循环。需要保存字节内容时返回拥有数据的 `bytes` 副本。
- 旧具名函数引用可继续使用。表达式回调编译为私有同步函数，语法和归档格式不变。

[完整示例与三后端测试](../tests/LambdaCalls.test.wang)

```pwsh
./target/debug/wang test tests/LambdaCalls.test.wang --strict
./target/debug/wang test tests/LambdaCalls.test.wang --strict --native
cargo test -p wang-cli --test wbc_lambda_maps --test wbc_predicate_lambdas --test wbc_task_lambdas
```
