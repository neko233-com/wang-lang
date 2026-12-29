# 实验性非阻塞 Task Join

`Task.LaunchResumable(worker, args...)` 显式启动一个可休眠的 Wang 任务。具名、非泛型、无 `take`/`var` 参数的 `async fn` 返回 `void`，首句绑定受检的 `await task.Join()`、`await task.Await()` 或 `await Task.Join(task)`。最多支持八个受检挂起位置，每组条件分支的两个潜在位置都计入上限。捕获路径中的目标必须来自已验证的 Task 参数，多个挂起点可以引用同一个参数或句柄。原有单点形式仍支持。另有一个[局部定时器入口](#在续体内创建一个定时任务)，不改变捕获路径。

~~~wang
fn prepare(ready: Channel<int>) {
    ready.Send(1);
}
async fn after(task: Task, value: int) {
    const completed = await task.Join();
    if (completed) {
        Io.Println(value);
    }
}
fn main() {
    const ready: Channel<int> = Channel.Create(1);
    const upstream = Task.Launch(prepare, ready);
    const followUp = Task.LaunchResumable(after, upstream, 42);
    ready.Receive();
    Assert(followUp.Join());
}
~~~

- **目标范围。** 源代码 VM 在全部宿主可用；原生 AOT 在 Windows x64 MSVC 与本地 hosted macOS/Linux-glibc 宿主使用同一 `runtime.c` 调度池（`task_spawn_resumable`/`WResume`）执行，另已支持经过实际验证的跨目标 Linux x64 静态 musl；Linux ARM64、跨 glibc、Android/iOS 等其他跨目标仍显式拒绝。`Task.AfterMs` 原生仍仅 Windows x64 MSVC 默认自链接；源码 VM 另准入 macOS arm64/Linux x64（本轮实际 Mac、Linux 源 VM 待独立复验）。`resumable_task_parity` 在 unix hosted 宿主同时构建并运行同一批 WM/native 续体夹具（正例、失败、取消、作用域、条件、循环与容量排空）。
- **运行语义。** 等待中的续体不占 worker、不进 ready 队列。目标终态尚未发布时注册；已完成目标则立即安排恢复。结果为成功 `true`，取消或失败 `false`。同一受检的 await 指令恢复时直接读取该 `bool`，不重新执行 Join。只有 ready 的工作由 VM/显式 Windows 宿主池调度，默认 Windows x64 PE 在 ready 时才创建线程。
- **结果交接。** VM 和默认 Windows x64 PE 对已完成和休眠后唤醒两条路径都保留目标的成功、取消、失败终态，单独标记依赖环拒绝；在受检 Join 消费时才转为布尔值。等待者自身取消不改写目标状态。这不是普通异步函数的类型化返回值。
- **作用域、取消与失败。** 从有句柄任务内启动，和 `Task.LaunchScoped` 一样挂接父作用域；顶层/无句柄的 `wang func` 启动仍形成根。父任务在所有后代清理完成并发布终态以后才结束。父任务直接取消或继承的绑定令牌被取消时，休眠后代不等被等待目标就能撤销；目标不会被顺带取消，已就绪任务在递交检查点撤销，已经发生的副作用不撤回。子任务失败按现有规则向上汇总为失败，不取消兄弟。等待目标失败只注入 `false`；若目标是自己或祖先，也立即注入 `false`，不注册等待。
- **固定捕获。** 最多四个固定槽。可捕获整数、浮点、布尔、经同一调度器认证的 Task、整数 Channel 和整数 Arc；只用局部变量或标量字面量，先读完槽再 retain Arc。禁止计算型实参、类/借用/转移、令牌、容器和动态回调。续体及可达的直接调用不读取全局量，只允许以同一个受检原语创建挂接的子续体，不能调用其他会等待的任务/通道操作或脱离作用域启动；通道只使用 `TrySend`。其他未证明路径在 `wang check` 拒绝。
- **顺序挂起点。** await 之间只准直线表达式和推断类型的不可变局部量。前序 Bool、标量及从已捕获 Arc 克隆得到的整数 Arc 共用十二个固定保存槽。每个恢复位置验证 PC 和已初始化掩码，只执行当前阶段，不重做之前的副作用；阶段之间复用同一个帧。直接取消可阻止再注册、移除休眠阶段或阻止已就绪结果递交。当前任务发生已检查故障时不再执行后置操作数。
- **条件挂起点。** 支持多个顺序的顶层 `if/else`，共用一张受检续体图，条件边只向前：每组的两个分支都以受检的捕获 Task await 开始，后面只能有推断类型的不可变绑定和受检表达式；分支后下一句必须是共同的顶层 await。每个条件只求值一次，只注册所选的 Task，分支局部量在自己的汇合前释放。每个汇合的外层 spill 掩码必须在两条路径上一致。嵌套分支最多两层词法路径，各自在同一作用域立即汇合。分支中的标量可跨内部挂起，离开所属区域即清除；分支内 Arc 可以在同一步使用并释放，不能跨内部挂起。缺少 else、第三层或未证明的循环挂起、非汇合处的附加 await、分支内提前返回、非立即汇合都由普通检查拒绝；不改普通 async。
- **受检计数循环。** 支持一个顶层 `for i in 0..N`，`N` 是 1 至 8 的有符号整数字面量。循环体首句为受检捕获 Task await，其余只用不可变绑定、受检直线表达式、受检累加器写入，以及一个直接的 `if (条件) { break; }`，之后必须立即接一个顶层 await。条件为真时先释放本轮局部量，再进入原汇合，不执行剩余语句或后续迭代。循环前同一步可声明一个推断类型的外层标量 `var` 做累加器；循环只准写该未被遮蔽的局部槽。普通赋值和复合赋值沿用已检查的顺序和宽度；回边或守卫退出只保存实际完成的更新，不改变帧布局。每次成功迭代推进同一 PC 的归纳槽，离开循环时清除该槽；每次迭代的 Arc 等局部量在原有清理路径释放，不跨回边。运行时对同一回边独立核减预算，和静态挂起位置的八个上限分别计算。动态/零次或越限、嵌套范围、循环内额外挂起、其他提前转移、守卫 break 的 else 或额外语句、归纳变量遮蔽均拒绝。
- **计数迭代的有限选择。** 次数至少为二时，首个 await 可用 `await Task.Join(match (!(i < 2) && i <= 3) { true => left, false => right, })`。检查器只接受同一范围的受检有符号归纳变量、同宽整数字面量的比较、布尔逻辑，以及对正整数字面量取余；按已检查的 1–8 次范围预先证明每一轮的选择。恰好两个无守卫布尔分支都要在范围内可选，且绑定两个不同的捕获 Task 参数和实际认证句柄。每轮只注册选中的一个目标，共用原 PC、帧、作用域和预算。原 `i % 2 == 0` 写法不变；不允许运行时谓词、计时器或任意等待表达式。
- **资源边界。** 每个调度器/原生进程最多 256 个在途固定帧；所有阶段共用一个容量及排空票据。超限返回已失败的、没有运行副作用的 Task。首次分配失败不能返回有效句柄，直接报告运行错误；Win64 线程/队列 admission 失败会清理已交接捕获后发布失败。任务句柄登记仍保留到进程结束；这不是 Task/Channel 句柄回收、零分配池，或任意等待环检测。
- **目标。** 多线程 VM、Windows x64 MSVC Cranelift（默认独立 PE 及显式宿主）、本地 hosted 和 Linux x64 静态 musl。WebAssembly、其他跨原生目标和热更新实验入口显式拒绝，不回退到阻塞。普通 `await`、调用 async 函数及其他 Task 启动方式均不变。任意悬挂点、通用跨点活局部值、任意作用域组合与单线程异步调度仍为计划。

## 宽标量捕获续体

宽标量普通 async 生产者可返回 `int64`、`uint64`、`float64`。观察者的显式 `Task<T>` 参数目前只在顶层返回 `void` 的受检普通 async 捕获路径开放，首句为 `const outcome = await task;`；支持最多八处受检宽 await（直线、已有两层词法分支及一个顶层字面范围 0..N，N≤8），每个宽捕获须出现在受检等待图中，最多四个固定捕获、十二个已有标量保存槽。每处仅使用该处唯一绑定的结果，可将匹配提取的精确标量跨下一次等待保存；整体结果、引用、任意循环/分支及其他未证明路径不得跨等待。其余捕获仍遵守固定槽和纯操作数约束。直接调用观察者（或受检 `Task.LaunchResumable`）在各目标完成之前登记休眠，不占 worker。其他 `Task<T>` 声明位置、动态函数值、宿主导出、复杂控制流或多点活结果仍拒绝，既有 stock TaskResult 路径不变。

~~~wang
async fn Observe(target: Task<uint64>, output: Channel<int>) {
    const outcome = await target;
    const code = match (outcome) {
        TaskOutcome.Ready(v) if (v == 18446744073709551615) => 1,
        TaskOutcome.Ready(_) => 0,
        TaskOutcome.Cancelled() => 2,
        TaskOutcome.Failed() => 3,
    };
    output.TrySend(code);
}
~~~

恢复沿用现有调度器的已登记目标与三态终态交接；源码 VM 验证递交状态与保留目标的终态一致并读取不可变结果，native AOT 读取已就绪交接的 64 位结果而非再次 Join，取消/失败载荷为零。原生私有四字槽不改变任务句柄或公共 ABI。WBC 宽结果以精确 kind/tag 的局部所有者跨帧移动，原始函数引用只有同一固定镜像中确有 WBC 代码的方法才可保存；未知标识及不同代镜像的恢复帧均拒绝。当前实际证据：

- [WideTaskContinuation.test.wang](../tests/WideTaskContinuation.test.wang)：Mac strict/source VM/WBC/native 均通过，两个观察者同一目标，最小有符号 64 位整数、最大无符号 64 位整数、64 位浮点负零、取消及失败。
- `wide_captured_continuation_releases_single_worker_and_cleans_delivery`：仅一个源码 VM worker 时休眠观察者不妨碍独立工作执行，目标取消/观察者取消/错误 kind 均清理登记且无重复尾部。
- `wide_wbc_continuation_parks_twice_and_retains_exact_prior_outcome`：动态本地生产任务的两处宽等待真实挂起计数至少 2；跨第二次挂起保留第一次结果，未知方法引用不能保存。
- [MultiScalarSpills.wang](../tests/fixtures/wide-task-resume/MultiScalarSpills.wang)：三个不同宽类型捕获加输出 Channel、三处直线 await；首两个结果仅提取 int64 最小值、uint64 最大值进既有标量槽，末点读取 float64 负零位。Mac 源码 VM/WBC/hosted native CLI 对拍四种终态（成功、第二目标取消、第三目标失败、观察者中途取消）及完全一致输出/错误。源 VM 单 worker 实测每处登记后仍能完成独立 Probe；中途取消清理三目标等待登记并拒绝重复尾部。WBC 同一固定镜像实际观察至少三次挂起；门控延时只防止测试提前完成目标，计数本身为真实挂起证据。计划单测 4/4，拒绝第九处 await、十三个 spill、过期结果引用/别名及循环/分支；不扩展私有帧 ABI。Linux x64 Kiri 静态 ELF 同样实跑四种终态、输出一致（SHA-256 `79192aa4092ebef49e75e865067039a17308729cbffafa548f7c8af32006c962`，network none / 1 CPU / 128 MiB）；Windows 此轮未实跑。
- [ObserverPressure.wang](../tests/fixtures/wide-task-resume/ObserverPressure.wang)：Mac native 一个门控生产者加 32 个休眠观察者，`ps -M -p PID` 采样真实线程数，基线 2、休眠阶段峰值 2，全部 32 个尾部各执行一次。本轮 Mac hosted 原生证据如上，Linux x64 静态 musl 同样实测通过；Windows 本轮未运行。
- Linux x64 独立平台门禁：本机缓存 Ubuntu 24.04 amd64 Kiri（network none、1 CPU、128 MiB）运行静态 ELF 的宽任务捕获续体与原有 `ResumableTaskCountedLoop.wang`（Arc 强引用恢复、失败迭代清理、正常图排空），输出全部通过。压力夹具提供可选的调用方自有 phase-marker 文件（避免重定向 stdout 缓冲）：在 `/proc/PID/status` 读取真实线程数，32 个休眠观察者前后基线 2、峰值 2，全部各恢复一次。ELF SHA-256：wide `c66a11f137acdd87eebea4f3521062ddadc289a8de9cfef8f48e1d81b86f3fc0`，counted `200188dada8f46e0857fb5a4f3b2036b56d2c30bcaea4a89731050ad9b6aec5c`，pressure `730008d37ff3c905db03d839d1a31ddcfa732367c02eb374509313086658387b`。目标分类单测 1/1；跨 Linux ARM64 与 Linux `Task.AfterMs` 构建均保持拒绝。本轮不扩展其他目标、不外推至任意异步或物理平台全量生产验收。

## 受检定时任务

`Task.AfterMs(40)` 返回一个没有用户函数体的 `Task`。它在单调时钟到期后完成，从有句柄的任务内调用时挂接到该作用域，父任务直接取消或绑定令牌取消会唤醒定时服务并撤销其等候。源码 VM 的索引还负责最早继承令牌实际时限，即使没有显式取消通知，也不必等到更远的定时任务到期。0 毫秒只表示可立即投递，调用返回时不保证 `IsDone()`；同一截止时刻按注册顺序处理，不以内联方式运行用户函数。

~~~wang
async fn after(deadline: Task) {
    const ready = await deadline.Join();
    if (ready) { Io.Println("deadline ready"); }
}
fn main() {
    const deadline = Task.AfterMs(40);
    const observed = Task.LaunchResumable(after, deadline);
    Assert(observed.Join());
}
~~~

每个 VM 调度器或独立 PE 进程只用一个按需创建的定时服务，最后一个截止记录处理完就关闭。256 个在途定时任务共用该服务；超限的新任务立即以失败终态返回，`Join()` 返回 `false` 且 `IsFailed()` 返回 `true`。正常到期返回 `true`；取消也返回 `false`，但由 `IsCancelled()` 区分。定时任务没有自己的 worker；普通同步 `Join()` 仍会阻塞调用者，使用现有 `Task.LaunchResumable` 才能让等候者也释放 worker。单个已完成句柄并不要求另外保留定时记录或系统线程。

在普通同步函数内可以传入有符号 `int32` 表达式，范围 0–60,000 毫秒。不进行隐式宽度转换或擦除；已知越界的常量由检查器报告 `E_TASK_DEADLINE_RANGE`。运行期时长只求值一次；若越界，返回已失败的正常 Task，不套用默认值、不注册定时器，也不抛出非结构化异常。仍不接受全局初始化、普通 async 调用或不受证明的调用闭包；唯一的续体内创建规则见下。

`Task.DeadlineFailureCode(task)` 返回稳定的 `int32` 原因：0 = 此句柄没有自己的定时失败（也用于还未结束、已取消或普通任务），1 = 运行期时长越界，2 = 定时容量耗尽，3 = 定时服务不可用。查询是只读的，可以在续体中确认收到 `false` 的原因。子任务的失败仍向父级聚合，但不会把自己的定时原因写到父任务上。

Windows x64 MSVC、macOS arm64、Linux x64 的普通源码 VM 可以直接运行此有界定时路径（新增实际 Mac 证据，Linux/Windows 当前合并编译器实机尚未复验）。原生仍仅 Windows x64 MSVC 用 `wang build --no-plugins` 走默认自链接。显式 Hosted 原生、其他原生目标、Wasm、插件和热更拒绝。阻塞 `Time.SleepMs`、未获证普通 async、非 Win 普通根错误等待排空的现有行为不变。见 [本轮源码 VM 证据](portable-source-deadline.md)。

## 在续体内创建一个定时任务

上述受支持普通源码 VM、冷启动 `.wanglib` 以及 Windows x64 MSVC 默认自链接 PE 可在同一个
受检帧里开始执行、创建一个局部定时 Task，随后释放 worker 等待它。普通
`async fn` 直接调用的 unit 默认切换已落地为 `Task`/`TaskOutcome<void>` 首切片（见语言参考 §13），但定时续体夹具仍以 `Task.LaunchResumable` 显式启动。

~~~wang
async fn wave(delay: int32) {
    Io.Println("wave queued");
    const cooldown = Task.AfterMs(delay + 1);
    const ready = await cooldown.Join();
    if (ready) {
        Io.Println("wave active");
    }
}
fn main() {
    const delay: int32 = 40;
    const task = Task.LaunchResumable(wave, delay);
    Assert(task.Join());
}
~~~

- 允许具名私有 async 入口，先执行零个或多个固定文本输出，随后以不可变局部
  量绑定一个 `Task.AfterMs`，下一句必须直接 await 它的 Join；只允许这一个
  等待点。延时是受检 `int32` 标量，使用捕获值、整数字面量以及受检加减乘。
  这条分支不接收捕获的 Task，不支持让局部定时句柄离开这次 await，不支持把
  前缀局部状态带过等待。计时前可有一个不可变的 `int32` 局部量，从
  `int32` 捕获或字面量用取负、加减乘求得。它只能直接用作本次
  `Task.AfterMs` 的时长，等待之后不能读取。不改变普通同步 Join。
- 先登记当前帧及父作用域，再在现有 ready 队列上执行一次前缀及延时求值。
  定时服务以该帧为父级创建定时 Task，待完成时释放正在执行前缀的 worker。
  定时 Task 不占 worker；后续只投递一个结果，不重新求值延时或重复执行前缀。
- 有效时限到期给 await `true`。非法动态时限给 `false`，已有定时 Task
  失败规则让作用域保留 Failed；0 毫秒没有同步完成保证。父级取消短路未投递
  的前缀/后续，并撤销定时器的等待。已发生的效果不撤回。
- 这种 worker 只允许以受检的 `Task.LaunchResumable` 入口执行；别名、
  普通直接调用和逃逸在检查期拒绝。不支持 Hosted 链接、插件/热更、其他目标、
  任意 Task 产生式或通用异步 I/O。原有捕获 Task 的续体路径不变。

## 验收

- `cargo test -p wang-cli --test resumable_task_parity after_ms_`：实际 VM 与自链接 PE 运行普通 Wang 源码，校验 0/40 毫秒、到期/取消/继承取消、第 257 个定时任务的拒绝和进程排空；普通检查或构建前拒绝未承诺路径。`pwsh -NoProfile -File scripts/verify-windows-private-deadlines.ps1`：固定时钟顺序、单一服务、尾部挂入时取消信号已被消费的竞争、真实正时限和 native 线程占用。

- 只复验有限选择：在 PowerShell 会话中运行 `./scripts/verify-windows-resumable-tasks.ps1 -Wang target/debug/wang.exe -Fixtures scheduled_workers -Modes VM,PE`。两个实际捕获按第二、第二、第一、第一顺序选择，验证重复就绪、三个门控休眠阶段及父取消，无需重跑整套专项门禁。

- `cargo test -p wang-core --lib scheduler::resume_tests`：VM 只允许一个实际 worker。三个独立 PC 均验证休眠、入队未运行和已递交后的直接取消；每次休眠期间单 worker 能执行独立就绪工作，且同一帧只有一张排空票据。

- `cargo test -p wang-cli --test resumable_task_parity`：普通检查拒绝、运行时拒绝、成功与失败、挂起链、固定槽 ABI、容量拒绝与退出排空。
- `pwsh -NoProfile -File scripts/verify-windows-resumable-tasks.ps1 -Wang target/debug/wang.exe`：VM、默认 PE 与显式宿主三条真实路径，精确输出和退出状态；通道门控 100 次竞争/轮。等待的目标由通道阻塞，额外的文件标记只让外部测试在固定阶段采样真实 OS 线程 ID。注册 128 个仍休眠的帧前后，线程清单必须完全相同，不能用运行时配置并行度冒充实测。三个独立目标分别门控，验证独立 PE 在每次重新休眠前归还前一阶段的 OS worker；宿主池允许运行后空闲线程继续存在，所以总线程数不是占用证明。还覆盖第八个 PC、第十二个槽、两种越界拒绝和同一 Task 重复使用。结构化夹具验证父等待子、父及绑定令牌取消、嵌套故障与兄弟不受影响、祖先 Join 返回 false。条件夹具固定左右两条分支及共同汇合的输出和故障，分别实测选中分支与独立汇合目标休眠时的线程数，并与父作用域取消竞争。Win64 还验证两组依次选择相反目标、八个静态位置、第二条件故障和第二分支继承取消，不重复执行前一条件；嵌套夹具验证标量遮蔽与恢复、挂起不占 PE worker、故障时清理 Arc，以及内层休眠的父取消。计数夹具另验证真实同 PC 回边、故障及取消停在当轮、两个等待目标门控。新增图形以 VM/Win64 证据为准，Linux 此轮未复验。
- Windows 门禁每次使用新输出根目录。显式 Hosted 用例只在本轮共用经收据校验的 C 运行时目标文件；运行时内容（含生成的 C 胶水）不同时使用不同缓存键并按需重编。每个用例仍独立链接，并只从原来的用例目录执行本轮新建的 PE。默认 PE 和 VM 路径不变。


### Wide typed branch and counted loop / 宽类型分支与有界循环

The existing bounded continuation graph now accepts wide typed awaits in
its checked lexical if/else branches (explicit convergence) and one
top-level literal counted range 0..N, 1≤N≤8. It reuses the four capture and
twelve scalar spill slots, eight static await PCs, and existing private
resume masks/loop descriptor; no task handle or persistent frame ABI
expansion. A bounded induction selector may alternate two distinct
exact same-kind captured wide tasks using the existing pure boolean
proof. The checker authenticates per-site payload type, both capture
slots and selector schedule. Separate sites have distinct outcome
bindings; references to another site's carrier, even in a branch
condition, fail closed. Only extracted checked scalars can spill.
Mixed-kind alternates, arbitrary selectors, unbounded loops, erased
result carriers and general async remain unsupported.

The interpreter's exact armed await ID and alternate-site proof and the
native compiler's corresponding checked site guard admit only the certified
match selector. WBC uses the proven exhaustive two Bool arms with exact
same-type captured task references, not a generic Ref-returning match or
ordinary erased value admission. No general exception or platform claim.

Exact Mac Wang 1.0.10 scoped combined compiler
`16d90d10f827f457a0c9c04cace0355a275d4e4da490a84887ae202b360f34a5`.
[Branch and counted-loop fixture](../tests/fixtures/wide-task-resume/BranchAndCountedLoop.wang):
strict ownership zero diagnostics, actual source VM/WBC/hosted native each
1/1 (unsupported 0), both branch choices, exact i64/u64/f64 bits,
four alternating iterations and mid-loop observer cancellation. Core
`wide_task_control_flow` 2/2, prior `wide_task_continuation` 4/4.
Actual WBC park counter unit 1/1 (at least eight pending suspensions);
source VM sole-worker probe unit 1/1 verifies worker remains available
at each pending loop target, normal drain, mid-loop cancellation and
forged wrong-kind Ready payload rejection, all registrations cleared,
no repeated tail. Native execution passes the same fixture; new
cross-host/native thread pressure is not separately claimed for this
graph. No Linux/Windows execution this stage.

中文：实际双分支选择、同 kind 交替四轮、单 worker 休眠/恢复、
观察者中途取消和错误 kind 拒绝均验证。仅受检有界图，并非通用
async 状态机或完整 tasks P0 验收。
