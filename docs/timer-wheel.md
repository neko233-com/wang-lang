# TimerWheel：稀疏分层时间轮 / Sparse hierarchical timing wheel

`import TimerWheel;` embeds a pure Wang timer wheel in the compiler; no Git dependency, C provider, wall clock read, OS thread or runtime callback. Existing `Timer` remains the heap-based logical queue with distinct coalescing semantics. Neither `timerwheel` nor `timer_wheel` was previously an embedded name. Explicit [external Git library](https://github.com/neko233-com/wang-timerwheel) imports should use the independent PascalCase alias `ExternalTimerWheel`; existing exact Git distribution coordinates stay unchanged.

`import TimerWheel;` 直接使用随编译器内嵌的纯 Wang 稀疏时间轮，无需 Git 依赖或 C 运行时 provider。`Timer` 是不同的堆调度器（周期合并），不替换。未注册 `timerwheel` / `timer_wheel` 旧拼写为内置别名；独立 Git 依赖使用 `ExternalTimerWheel`，明确区分同名内置入口。

```wang
import TimerWheel;
fn main() {
    const wheel = TimerWheel.New("room-42-generation-1", 10, 32, 512, 8);
    const result = wheel.ScheduleOnce("effect", 3);
    Assert(result.Ok);
    const batch = wheel.AdvanceTo(3, 8);
    Assert(batch.Reached);
    AssertEq(batch.Events.Get(0).Ticket, result.Ticket);
}
```

- `New(scope,tickMs,maxPending,maxNodes,maxBatch)`: explicit caller-chosen active generation scope (1–256 UTF-8 bytes) and positive quotas; check `Stats().Valid`. `DelayMsToTicks` checked ceil; zero delay converts to one. / 显式唯一活跃代际、tick 时长和实际工作集/批大小；非法构造不可操作。
- `ScheduleOnce`, `ScheduleFixedRate`, `ScheduleFixedDelay`: positive delay/period integer ticks; duplicate labels allowed, successful receipt contains scope and generation ticket. Fixed rate advances prior due, bounded catchup; fixed delay advances observed target, skipping misses. / 同 tick FIFO，两类周期语义明确，输出受批大小限制。
- `Cancel(scope,ticket)` and `Reschedule(scope,ticket,delayTicks)`: direct slot/generation + exact scope, stale/foreign拒绝，重排在修改前保守核对节点预算。Same due unchanged; moved due joins tail. Scope is not authentication; never reuse it across live wheel generations.
- `AdvanceTo(targetTick,maxEvents)` monotonic absolute caller ticks; `MoreDue` means continue bounded drain on same/later target, no hidden replay or data loss. Return frontier/observation/actual min-search NodeProbes and each event's exact due/next/retirement code. Periodic overflow/node exhaustion gives final real event and explicit retirement. / 时间溢出、节点耗尽、非法参数明确拒绝；取消和释放不扫所有 timer。
- `Pending`, `Stats`: live O(1) count and pool high-water, actual active node and processed/observed clocks. Pools lazily grow/reuse, no time-proportional allocation; 16 levels, ≤16 sibling checks per level, indexed unlink plus bounded prune. Labels bounded per-record, no arbitrary tiny whole-project time limit. Single-owner data structure, not background-task/async/native reactor/runtime scheduler, distributed or persistence proof.

Source provenance: `crates/wang-core/stdlib/TimerWheel.wang` has one origin header; remaining bytes are exactly [wang-timerwheel cf049b62b12fd1cb22058b91e278be4a120fe90b](https://github.com/neko233-com/wang-timerwheel/tree/cf049b62b12fd1cb22058b91e278be4a120fe90b), SHA256 `0da68a342dd8c8d66f44bf77be838ea0dacfe00f67e4b68e8c8777040d3ddfec`. Embedded tests same external source test bodies, only import line replaced. Keep source synchronization explicit and review both scopes; do not fork implementations silently. The external source already passed Mac arm64 explicit CWANG=0 source VM/WBC/native 8/8 and actual tiny 32-timer virtual-int64 jump (861 measured child visits, zero active after; logical clock not large real data). Embedded canonical import actual receipt: frozen Wang 1.0.10 compiler SHA256 `e1490b1e0b614314a0d2e9e2e654c8f0e5adbfacffd7d944587dd0ea371b119f`, explicit `CWANG=0`, strict ownership check 2 modules / 37 functions / 8 structs, source VM 8/8, WBC 8/8, macOS arm64 stock native 8/8. The final naming compiler `4068185b00be7e56c1feab80af39c1cd830d1541219e9e5edf509dff0a72ad0c` retains the exact embedded source bytes and canonical inventory; the subsequent naming compatibility guard did not change the TimerWheel body. No new Linux or Windows native execution claim. / 内嵌入口已独立实测三条执行链各 8/8；其后命名兼容修正未改动时间轮主体，不据此宣称未验证平台通过。
