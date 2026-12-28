# Proposal

## Why

源 VM 的句柄修复覆盖不到独立执行的 WBC 和原生运行时。长期运行时，需要区分可证明的局部生命周期、可能逃逸的句柄和未结束的生产者。Win64 私有父子任务验证还沿用旧版整数等待表达式，无法运行到交接断言。

## What Changes

- 让可证明无观察者的终态资源退役，保留别名、等待者和队列中的值。
- 按当前 TaskOutcome<int32> 匹配模型检查私有父子交接，验证正常、取消、失败和拒绝。
- 在相同提交上记录 Windows 本机的行为和内存证据，分开报告跨平台结果。

## Capabilities

### New Capabilities

- `runtime-handle-lifetime`：跨执行器的任务、通道与宿主交接保证。

### Modified Capabilities

## Impact

涉及 wang-core、wang-aot、验证夹具和文档。保持 WANGWBC1 线格式和公开调用约定。
