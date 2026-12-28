## Why

长期运行的源码 VM 每次 Channel.Create 和 Task.Launch 都会增加进程级表项。完成、关闭和离开作用域后表仍强持有记录。短生命周期批处理会持续消耗内存。

## What Changes

- 源码 VM 的 Channel 与 Task 由本地对象及跨线程载荷共同保留观察权。
- 通道在观察权耗尽时退役，任务还须等待终态发布。关闭和等待不会消耗可复用别名。

## Capabilities

### New Capabilities

### Modified Capabilities

- `interpreter`: 进程注册表必须释放不再被观察的已完成记录。

## Impact

仅涉及源码 VM 句柄装箱、工作队列载荷、表项退役和测试。WBC、原生 ABI 及显式循环引用不在范围内。
