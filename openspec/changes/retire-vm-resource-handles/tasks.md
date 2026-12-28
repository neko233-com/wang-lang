## 1. Reproduction and implementation

- [x] 1.1 重复新建 Channel 和 Task，对照复用通道，观察增长。
- [x] 1.2 验证真实观察权与终态边界，完成无 GC 的精确退役。
- [x] 1.3 复验 Rust、Wang 及长进程压力，记录平台边界。
- [x] 1.4 用等待作用域限制补偿线程增长，覆盖嵌套等待、单核与取消。
