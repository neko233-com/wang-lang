# Portable ordinary source-VM deadlines

Historical scope: the earlier source-VM expansion admitted ordinary checked
`Task.AfterMs` and the existing checked deadline-start continuation on macOS
arm64 and Linux x64, alongside the prior Windows x64 MSVC path. The current
primary Mac extension below also admits stock native AOT. No new
plugin/Wasm/watch/hot execution or typed Windows private executor authority.
This is not unrestricted VM/native suspendable execution or a fixed worker
count for every ordinary task. Synchronous joins and non-proven ordinary
host calls may still block; the ordinary source root error drain semantics
are unchanged.

## Current primary-platform extension

Source VM and WBC share the process-local active timer quota and stable failure
codes. On stock macOS arm64 the native implementation uses one lazy monotonic
heap owner, joined at root drain; its initially 256-row allocation grows only
as needed, with checked allocation and a 64 MiB heap-row budget. `WANG_TIMER_CAPACITY`
accepts decimal digits for an integer in 1–1,000,000, defaults to 65,536 and is
read once per process. Invalid configuration is failure code 3, exhausted
admission is code 2, invalid delay is code 1. This quota is not a thread count
or a per-timer worker pool. Equal due times use insertion order. Cancellation
notifications mark a bounded live scan and heapify; ordinary due delivery
removes the heap root with logarithmic maintenance. Inherited token expiration
is included in the immutable wake time. The Mac pair select path uses a shared
readiness notification and an ordered dual-channel inspection; synchronous
worker waiting is limited to checked `Task.LaunchFallible`. No new nonprimary
native verification is implied. The earlier Windows cap and historical platform
receipts below describe the prior implementation, not this primary extension.

Current actual stock0 Mac compiler `1975465df82c77aa5a1f0f45088ec0c3f355f11a955b85b089da4dc1e821930b`:
ordinary and dynamic i32 deadline fixtures passed source VM, WBC and native;
512 active / 513 capacity refusal, cleanup/restart, invalid process configuration
vs delay failure code, released-observer root drain, and pair tie/duplicate/
close/cancellation/unsupported-shape cases passed the scoped primary gates.
Linux cross admission refused before output because its exact old runtime input
manifest is stale; this is not Linux runtime execution proof.

WBC cooperative `Io.Print`, `Io.Println` and `Io.EPrintln` now enqueue to one
lazy console owner rather than execute an OS writer on a coroutine worker.
The queue is bounded to 1,024 messages and 16 MiB queued + in-flight bytes;
full or unavailable output is an explicit error, not silent truncation or a
blocking worker fallback. The ordinary coordinator and final root/test drain
barrier preserve accepted output order and propagate sink failure. Cooperative
`Io.Flush` and other unproved synchronous host operations remain unavailable.
Two bounded slow/failing-writer owner tests passed; both actual deadline
continuations now deliver the expected output through the WBC lane.


## Historical indexed deadline service

The same root scheduler's generic Rust monotonic timer service remains
bounded to 256 admitted tickets (including an active retirement receipt).
It starts at most one actual reactor thread at a time, joins the retired
thread before another generation, and leaves the worker pool free while the
timer itself is pending. Each ordinary ticket is one typed owner receipt;
no timer-owned user callable or raw pointer.

- Deadline order is indexed by (monotonic due time, monotonically increasing
  registration sequence), preserving FIFO for equal due times. A secondary
  index wakes on the earliest immutable token expiration inherited through
  the structured cancellation ancestor chain, so a far-future timer will not
  sleep until its own due time when an earlier token expires without a manual
  cancellation pulse. Removing a ticket clears its due/cancel/ready index
  entries exactly once.
- Explicit task/token/scope cancellation publishes existing flags first and
  signals the actual service; refresh scans only its bounded live tickets
  on this pulse, not before every due delivery or over historical handles.
  The global current-service notification and bounded live scan remain
  separate from the WBC executor's indexed waiter design; do not claim
  elimination of every scan or global timer service.
- Normal/cancel delivery outside the queue gate preserves existing immutable
  TaskOutcome and owner receipt/actual reactor retirement. Registration
  racing already-published cancellation is checked under the queue gate.
  Sequence exhaustion/capacity/unavailable service reject via the existing
  stable deadline failure code. Logical duration remains exact 0–60,000 ms,
  computed once; dynamic invalid range produces a Failed Task and no timer.
  Failure/cancellation and inherited scope rules unchanged.
- No native AOT runtime or provider asset changes in this scope. Non-Windows
  source `--watch` and native Mac/Linux build still reject the unsupported
  feature rather than silently producing hosted fallback.

## Exact affected validation

Grouped compiler Wang1.0.10 SHA256
`29e23fafa98e85de4dddd9f8b95931b59e6a187cd963fb6e53822a7e03d9b680`,
after exact WBC readiness base `2c23a276` and alongside independently owned
WBC Bytes transfer changes (subsequently published `96a4b27f`).

- Actual grouped Mac arm64 `timer_queue::tests` 4/4: existing equal-time FIFO
  and explicit cancellation/restart, exact indexed cancellation removal,
  32 far-future tickets with a 100ms token expiry and no manual notification.
  All 32 canceled exactly once on one observed reactor thread ID, then
  zero active/index/retained thread after join. Separate isolated standalone
  Rust queue test also 4/4 (maintainer test, not a user compiler dependency).
- Actual Mac arm64 source VM, explicit `CWANG=0`, new
  `crates/wang-cli/tests/support/PortableSourceDeadline.wang` passed
  ownership check (1 module,3 functions,0 structs), manual cancel32,
  inherited deadline32 without pulse, local checked continuation actual
  completion. 1.055 s observed execution, 26 samples of only its child PID
  using macOS `ps -M -p`: total process threads minimum1, peak12. These are
  total process threads including default existing source worker pool and
  reactor, not twelve timer worker threads, and not a fixed cap across
  arbitrary workloads. The queue's independent actual thread receipt
  demonstrates one timer reactor specifically.
- Five directly affected existing source fixtures passed, exact expected
  stdout and no stderr: TaskAfterMs, TaskAfterMsDynamic,
  ResumableLocalDeadline, TaskAfterMsCapacity (256 logical deadlines,
  capacity refusal and cleanup/restart), TaskAfterMsRootDrain. All bounded
  runs exit0. No native build or full regression.
- Exact Mac native build refusal returned exit1 before any output artifact,
  existing default self-linked Windows x64 MSVC requirement; source watch
  refusal likewise exit1. No silent fallback. Linux x64 and Windows x64
  current-source runtime execution still need independent target gates; the
  source cfg extension is not physical platform proof.

Reproduction (ordinary stock source; no extra installed toolchain):
```sh
CWANG=0 wang check crates/wang-cli/tests/support/PortableSourceDeadline.wang
CWANG=0 wang run crates/wang-cli/tests/support/PortableSourceDeadline.wang
```

Maintainer-only affected compiler unit gate:
`cargo test --offline --locked -j1 -p wang-core --lib timer_queue::tests`.

## 中文边界

普通源码 VM 定时任务准入 macOS arm64/Linux x64，与 Windows x64 MSVC 旧路径
复用同一个有界单调服务。真正的继承令牌截止时间加入索引，不再等更远的定时
任务或手动唤醒；等时 FIFO、一次性递交、活动容量、真实退役和归属保持。
本轮 Mac 实际 32 手动取消、32 自动令牌到期取消及局部受检续体均通过，子进程
实际线程样本峰值 12（源 VM 原有池+服务，不是每个定时任务一个线程）、单一
定时 reactor 的单元实证 4/4；五个相邻源码 VM 门禁全部通过。原生 AOT 其他
目标与热更仍明确拒绝，Linux/Windows 此版本实机尚待独立验证。普通阻塞任务
和非受检续体不因此成为完整 M:N。
