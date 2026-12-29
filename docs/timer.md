# timer：用业务时钟推进的定时器

用于游戏帧循环、可重放的房间逻辑或服务超时表。直接 `import timer;`；[实现](../crates/wang-core/stdlib/Timer.wang) 只依赖 [heap](heap.md)。日历规则用 [cron](cron.md)。这里不提供异步运行时、后台线程或自动执行的回调。

```wang
import timer;

fn main() {
    const s = timer.schedule(0, 32);
    s.every("save", 5, 10);
    s.after("reconnect", 8);
    s.cancel("reconnect");

    const frame = s.advance(36, 4);
    if (!frame.ok) { Io.Println(frame.code); return; }
    var i: int32 = 0;
    while (i < frame.events.Len()) {
        const event = frame.events.Get(i);
        Io.Println(event.key + " skipped=" + ToString(event.skipped)); // save skipped=3
        i += 1;
    }
    Io.Println(s.wait_ms()); // 9
}
```

## 调用约定

`timer.schedule(start_ms: int64, capacity: int32) -> Schedule`。起点须非负，容量须为正，否则 Panic。键为非空、非全空白字符串，按原文精确匹配。所有时间均为同一时间轴上的 int64 毫秒。真实服务可用 `os.monotonic_ms()` 提供起点和推进时间；游戏可用模拟时间。不要混用单调时钟和墙钟时间戳。

| 操作 | 行为 |
|---|---|
| `at(key, due_ms)` | 按绝对时间注册一次；过去的非负时间视为已到期。 |
| `after(key, delay_ms)` | 从上一次成功推进的时刻（初始为起点）算延迟，0 合法。 |
| `every(key, delay_ms, period_ms)` | 首次延迟后按固定周期触发，周期必须大于 0。 |
| `move_to(key, due_ms)` | 改到绝对时间，保留原有周期与同时间的排序次序。新截止时间成为周期基准。 |
| `cancel(key)` | 取消并立即释放名额。不撤回已交付的事件。 |
| `now_ms()`、`len()`、`has(key)` | 当前时间、活跃数量、是否已登记。 |
| `next_due_ms()`、`wait_ms()` | 最近的绝对截止时间、距它的剩余时间；无任务均为 -1，有积压时等待为 0。 |
| `clear()` | 清空所有定时器，不回退时钟。 |

注册、改期、取消返回 bool。非法参数、重复注册、容量或堆序号用尽、相对时间溢出、改期或取消不存在的键都返回 false 且不改变状态。

只查询下一次唤醒时，`next_due_ms()` 和 `wait_ms()` 直接读取堆顶优先级，不创建 `heap.Item` 快照。`advance` 也只为实际派发的任务读取堆项快照；即使空闲或预算为零，返回值仍是独立的 `Batch` 和事件列表。参见[轮询分配对照](../openspec/changes/avoid-timer-poll-snapshots/verification.md)。

## 一次推进

`advance(now_ms: int64, budget: int32) -> Batch` 返回 `ok`、`code`、`more`、`events: List<Event>`。时钟回退返回 `clock_reversed`，负预算返回 `invalid_budget`；错误时不推进、不交付事件。零预算只更新时间。需要用新时刻为基准注册相对延迟时，可先用零预算推进。

每批最多交付 budget 个事件，按截止时间排序，同一时刻按登记顺序。成功且 `more=true` 表示仍有积压，可用同一时刻继续取。需要在两个事件之间执行取消时，用预算 1 重复推进。事件是快照；调用方修改事件不影响调度器。

- `key` 为注册键；`due_ms` 为这次原定截止时间，`late_ms` 为实际推进时刻减去截止时间。
- `skipped` 是合并掉的额外周期数。例如从 5 开始每 10 毫秒一次，推进至 36 时只派发一次，合并 15、25、35 三次，`next_ms=45`。不会从 36 开始重新计时。
- `next_ms=-1` 表示一次性任务或已没有能用 int64 表示的下一次节拍。此时该键已注销，允许立即复用。

容量限制活跃任务数；派发上限不是毫秒耗时承诺。队列和周期表使用 O(n) 空间，批次按实际派发条数分配，不为漏掉的每个节拍创建事件。底层 Map 在解释器中为线性查找。仅供单所有者驱动，不直接跨线程共享。

## 消费和验收

[房间示例](../examples/room_timers/README.md) 处理重连与分帧清理。[回归用例](../crates/wang-core/stdlib/tests/Timer.test.wang) 覆盖预算、时钟、改期、容量、溢出和周期合并。无系统权限、初始化副作用或反射保留项；归档只需 timer 和 heap，拒绝 heap 将导致传递导入失败。未使用时两包均可不导入。解释器、native、归档、最终产物裁剪和五个发布目标待集中验收；Wasm 为实验目标。

## Data-only schedule snapshot and restore

`Schedule.snapshot(max_items: int32) -> Snapshot` captures the current logical clock, capacity and detached ordered entries (`key`, absolute `due_ms`, `period_ms`; zero period denotes a one-shot). Order is the surviving registration sequence, not current priority order, and therefore preserves tie order after priority changes and remove/reinsert. The private heap serial counter is compacted on restoration; it has no serialized identity. No callbacks, native handles, host clock reads, or business objects are captured. The returned typed data is not a persistent file-format/ABI guarantee; callers own serialization and callback-ID mapping.

`Schedule.restore(saved: Snapshot, max_capacity: int32, max_items: int32) -> RestoreResult` constructs a private candidate from the saved ordered entries and replaces the receiver only after complete success. Capacity/entry limits apply before candidate construction. It may set the logical clock back to the snapshot's recorded time explicitly, unlike `advance`. Existing one-shot and periodic due/overflow behavior is unchanged.

- `snapshot` rejects negative or too-small item limits with `invalid_limit` or `item_limit`, and returns no partial entries. An inconsistent underlying periodic index returns `invalid_state` rather than silently dropping a period.
- `restore` returns `{ok, code, at}`. Invalid caller limits, failed/invalid snapshots, insufficient capacity/item budget, malformed entries and duplicate keys are refused with `invalid_limit`, `invalid_snapshot`, `capacity_limit`, `item_limit`, `invalid_entry`, or `duplicate_key`. The index is zero-based for an offending entry and -1 for global errors or success. Negative clock/deadline/period, nonpositive capacity and blank keys are invalid; zero period, overdue nonnegative deadlines, and an empty valid snapshot are allowed.
- The receiver and original snapshot remain unchanged on failure. A successful restore owns new queue/period state so later caller-side snapshot edits cannot mutate it.
- Caller-selected limits bound restored capacity and current entry count; restoration is not a constant-time or exact memory guarantee. The current interpreter Map lookup is linear, so callers with latency-sensitive workloads should choose suitably small max_items. Snapshot uses a linear merge of the heap's insertion-order entries and the insertion-ordered periodic key/value snapshots, avoiding repeated Map lookups. Only live periodic registrations form that subsequence.

Only single-owner schedules are supported; this does not serialize external work or solve distributed transaction/commit semantics.

2026-12-29 scoped receipt: actual embedded Heap VM/native tests passed 7/7 each; Timer VM/native passed 9/9 each, including registration-order independence, invalid periodic-index refusal, periodic phase, restore failure atomicity and the final int64 tick. A separate CLI fixture passed source VM, executable WBC archive and native with restored order after move/cancel/reinsert and rejected insufficient capacity. No cross-platform timing or durable file-format guarantee is inferred.
