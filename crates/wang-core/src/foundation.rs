//! Contract inventory for the CLI. A partial contract is not a platform pass.
#[derive(serde::Serialize)]
pub struct Contract {
    id: &'static str,
    priority: &'static str,
    status: &'static str,
    scope: &'static str,
}

pub const CONTRACTS: &[Contract] = &[
    Contract {
        id: "types",
        priority: "P0",
        status: "signed",
        scope: "mN::Name 跨模块隔离；结构化 Type::key 递归保留类别和限定名，真实 VM 对象携带限定 key，不把 Display 当身份或缓存键。",
    },
    Contract {
        id: "memory",
        priority: "P0",
        status: "signed",
        scope: "显式 Rc/Arc/Weak、Arena；ownership 默认 Strict（`--no-ownership` 显式关闭，`--ownership` 兼容），默认拒绝 `E_BORROW_WRITE`/`E_MOVE_USE`/`E_BORROW_ESCAPE` 及 `E_ARENA_ENDED`/`E_ARENA_ESCAPE`/`E_TASK_CAPTURE_UNSAFE`/`E_UNSYNCED_SHARED_WRITE`；`Option<Rc<Class>>`/`Weak<Class>.Upgrade()`/`Weak.New()` 支持 class 强弱互持环，VM 与 Linux native 双端（`WeakClassUpgrade` 3/3、`weak_class_ring_limit` 8、`ownership_mode_boundary` 6、`async_view_boundary` 6）；活环 Upgrade 得同一对象，强边释放后 Upgrade 返回 None、StrongCount 归零、弱边不阻回收。限制：`Option<Rc<Class>>` 字段/全局/async 帧/List 元素所有权读写在 native AOT retain/release（`RcOptionFieldStorage`/`RcOptionGlobalStorage`/`RcOptionAsyncFrame`/`RcOptionListElement` VM+Linux native 双端 StrongCount 平衡）；`Option<Rc<Class>>`/`Weak.Upgrade()` 放行局部、普通参数、返回值、泛型/注解/async 签名、class 字段、模块全局、List 元素，保留 `E_OPTION_CONTEXT` 拒绝 extern/entry-main 签名与固定数组内联标量槽位（`rcoption_storage_boundary` 13 例：4 拒/9 放）；`@ThreadSafe` 标注冻结记录（字段全 send-safe、禁止写 self 字段）时 `Arc<@ThreadSafe>` 可跨线程捕获，未标注 `Arc<Class>`/不安全字段仍在捕获点 `E_TASK_CAPTURE_UNSAFE`，方法写字段 `E_THREAD_SAFE_MUTATION`（`thread_safe_class_captures` 7 例、`F2ThreadSafeClassCapture` VM+Linux native 双绿）；Windows x64 自链接经 macOS/Linux 交叉构建结构验证（PE/COFF/重定位/逐字节可重复，`cross_windows`）并在 Windows 真机实跑 Hello、GUI、SIMD、Net 与 junction 用例通过（`capability_junction_escape` 1 passed；Win64 交叉 PE 7 例 EXIT=0）。限制：`@ThreadSafe` 无跨线程内部可变性，可变共享走 Channel/原子/`@Synchronized` worker；泛型 @ThreadSafe 拒绝；方法/字段级 @ThreadSafe 仍 `E_EFFECT_UNSUPPORTED`；Windows ARM64 未验；Wine/Kiri Windows x86_64 已实跑全量测试与越界拒绝探针。",
    },
    Contract {
        id: "layout",
        priority: "P0",
        status: "signed",
        scope: "struct 可嵌套或内联固定数组字段，共最多 4 个 int32/float32 标量；class 为引用；布局可查。局部紧密记录数组按逻辑步幅存放，`var` 支持整行替换。",
    },
    Contract {
        id: "ir",
        priority: "P0",
        status: "signed",
        scope: "VM 与 Cranelift 共享受检语句和运算；有限 bool 与同宽整数自由函数（含局部赋值、有符号区间、`while` 和带兜底的同型标量 `match`）执行私有寄存器程序；同模块受检标量叶调用直传寄存器值。",
    },
    Contract {
        id: "generics",
        priority: "P0",
        status: "signed",
        scope: "按限定模板命名空间与有序具体类型序列按需实例化；模块同名隔离、标量类各 64 实例上限、实例私有且反射/符号/stable 排除；普通同步自由函数支持单一或联合 `T: A + B` 标称接口约束（全部接口精确实现、重复方法/实参/声明显式拒绝，VM/WBC/native 对拍）；推断泛型类支持同一类型参数重复出现在多个字段、readonly/可写字段、内置标量字段与逐字段 getter（构造值须统一具体类型，可写字段按实例具体类型检查）；推断泛型 `struct` 值结构支持 1–2 参数、1–4 个参数字段/`int32`/`int64`/`uint32`/`uint64`/`float32` 固定字段/同模块非泛型值结构及标量或值结构固定数组，按声明顺序计算具体 POD 布局并保持复制（参数可具体化为值标量或非泛型值结构，VM/WBC/native 对拍，tests/GenericRepeatedFields.test.wang 1/1、wbc_generic_repeated 1/1、generic_class_repeated 3/3、GenericMutableFields.test.wang 1/1、wbc_generic_mutable 1/1、generic_class_mutable 1/1、GenericValueStruct.test.wang 1/1、wbc_generic_value_struct 1/1、generic_value_struct 2/2）；其余通用约束与递归显式拒绝。；其余通用约束与递归显式拒绝。",
    },
    Contract {
        id: "nullability",
        priority: "P0",
        status: "signed",
        scope: "默认非空；内联标量 Option 有穷尽匹配、合法解包与命名函数回调组合子 IsSome/IsNone/UnwrapOr/Map/AndThen/OrElse/Filter/OkOr（VM/WBC/native AOT 对拍，tests/OptionCombinators.test.wang 8/8）；Option<string>/Option<bytes> owned 载荷支持局部/参数/返回值构造、匹配、IsSome/IsNone/UnwrapOr、owned Map/AndThen/OrElse/Filter（具名同步回调，tests/OptionOwnedPayloads.test.wang 2/2、wbc_option_owned 1/1）；读取前所有入边须确定初始化，分支漏赋、零次循环、未完成构造在检查期拒绝；普通非泛型类字段与非热全局 owned Option/Result 支持（含复制/覆写/自赋值与反射/热全局拒绝，tests/OwnedStorageFieldsGlobals.test.wang 2/2、wbc_owned_storage 1/1、owned_storage 2/2）；List<Option<string/bytes>> 与 List<Result<...>> owned 元素支持 Push/Add/Get/Set/Insert/Pop/RemoveAt/Remove/Clear/AddRange/Fill/Truncate/Swap/Reverse/Last/Len、索引读写、Contains/IndexOf/CountOf/RemoveValue 结构相等、类字段与非热全局引用（复制保留/释放与 VM/WBC/native 对拍，tests/OwnedOptionList.test.wang 5/5、wbc_owned_option_list 1/1）；Queue<Option/Result<...>> owned 元素支持 Push/Enqueue/Peek/Pop/Dequeue/Clear/Len、类字段与非热全局引用（tests/OwnedOptionQueue.test.wang 2/2、wbc_owned_queue 1/1）；Map<K, Option/Result<...>> owned 值支持 Set/Get/GetOr/Has/Remove/Clear/Len/Keys/Values 快照与类字段/非热全局引用（tests/OwnedOptionMap.test.wang 2/2、wbc_owned_map 1/1）；Set<Option/Result<...>> owned 元素支持结构相等 Add/Has/Remove/Clear/Len/Values 快照与类字段/非热全局引用（tests/OwnedOptionSet.test.wang 2/2、wbc_owned_set 1/1）；数组字面量与 Map/Set.Values 产生的推断 Array<owned> 支持列表读写、Contains/IndexOf/CountOf/RemoveValue 与覆写释放（tests/OwnedOptionArray.test.wang 2/2、wbc_owned_array 1/1）；owned 键、嵌套容器及需要回调的 Linq 方法仍显式拒绝；显式 `Array<T>`/`[T]` 类型拼写支持标量数组与 owned Option/Result 数组（含参数/返回/类字段/非热全局，tests/ExplicitArrayTypes.test.wang VM/native 1/1、wbc_explicit_array 1/1、explicit_array_types 2/2）；owned `List`/`Array`/`ReadOnlyList` 可转为 `ReadOnlyList`、owned `Map`/`Set` 可转为 `ReadOnlyMap`/`ReadOnlySet`（写方法/索引赋值继续拒绝，tests/OwnedReadOnlyViews.test.wang VM/native 1/1、wbc_owned_readonly_views 1/1、owned_readonly_views 2/2）；擦除/异步/任务/FFI、owned 整值结构比较已支持（VM/WBC/AOT），匿名闭包回调仍未开放。"
    },
    Contract {
        id: "errors",
        priority: "P0",
        status: "signed",
        scope: "Diagnostic、Panic、受检任务失败；内联标量 Result 与 boxed 非 Copy `Result<string/bytes/int32, ...>` 载荷；`Result.Try` 早返回与 `Result.IsOk`/`IsErr`/`UnwrapOr`/`ErrorOr` 组合子 VM+native（`ErrorsStringResult` 4/4、`ErrorsResultCombinators` 3、`ErrorsResultCombinatorApi` 2）；`Fs.try_exists`/`try_write_text`/`read_text_try`/`try_read_text_result`/`read_text_record` 可恢复文件入口；`Net.TryTcpConnect`/`TryTcpExchange`/`TryTcpSend`/`TryTcpRecv` 失败返回 `Result.Error`（错误码连接 1/发送 2/接收 3，`ErrorsNetResult`/`ErrorsNetExchange` VM+native）；稳定 `E_TRAP_*` 码与 native 编译期 `file:line` 诊断对齐（`errors_native_location` 5、`errors_trap_codes` 6），退出码 trap=1/成功=0 双端对拍。`ErrorsNetExchange` 补稳定断言：`TryTcpSend(0,\"x\")`→`Err(2)`、`TryTcpRecv(0,16)`→`Err(3)`、loopback 关闭后 `TryTcpSend`→`Err(2)`（VM 与 `--strict --native` 双端 5 passed）；native 缺口 `pn_borrow` 对 recoverable TRY_SEND/TRY_RECV 查找失败改为映射 `Err(2)/Err(3)` 不 trap，非 recoverable 入口不变。Windows 真机交叉 PE `ErrorsNetResult`/`ErrorsNetExchange` EXIT=0；Win64 `t_net_lookup` 对未知/类型不符句柄改为可恢复探针（trap 参数），与 POSIX `pn_borrow` 对衬；Option 组合子 IsSome/IsNone/UnwrapOr/Map/AndThen/OrElse/Filter/OkOr 与 `Result.ToOption`（含 owned Ok/Err 及单 owned 臂 OkOr 载荷）支持 VM/WBC/native AOT 对拍（tests/OptionCombinators.test.wang 8/8、OptionOwnedPayloads 2/2、crates/wang-core/tests/option_combinators.rs、crates/wang-cli/tests/wbc_option_combinators.rs、wbc_option_owned.rs）；owned `Result<string/bytes, ...>` 与 `Result<..., string/bytes>` 的 `Map`/`MapErr`/`AndThen`/`OrElse` 具名同步回调组合子支持 VM/WBC/native AOT 对拍（tests/ResultOwnedCombinators.test.wang 1/1、crates/wang-core/tests/result_owned_combinators.rs 2/2、crates/wang-cli/tests/wbc_result_owned.rs 1/1）；List<Option<...>>/List<Result<...>> owned 元素支持 Push/Add/Get/Set/Insert/Pop/RemoveAt/Remove/Clear/AddRange/Fill/Truncate/Swap/Reverse/Last/Len、索引读写、Contains/IndexOf/CountOf/RemoveValue 结构相等与类字段/非热全局引用（VM/WBC/native 对拍，OwnedOptionList.test.wang 5/5、wbc_owned_option_list 1/1）；Queue<Option/Result<...>> owned 元素支持 Push/Enqueue/Peek/Pop/Dequeue/Clear/Len 与类字段/非热全局引用（OwnedOptionQueue.test.wang 2/2、wbc_owned_queue 1/1）；Map<K, Option/Result<...>> owned 值支持 Set/Get/GetOr/Has/Remove/Clear/Len/Keys/Values 快照与类字段/非热全局引用（OwnedOptionMap.test.wang 2/2、wbc_owned_map 1/1）；Set<Option/Result<...>> owned 元素支持结构相等 Add/Has/Remove/Clear/Len/Values 快照与类字段/非热全局引用（OwnedOptionSet.test.wang 2/2、wbc_owned_set 1/1）；推断 Array<owned>（字面量/Values）支持列表读写、Contains/IndexOf/CountOf/RemoveValue 与覆写释放（OwnedOptionArray.test.wang 2/2、wbc_owned_array 1/1），owned 键、嵌套容器与回调 Linq 方法显式拒绝；显式 `Array<T>`/`[T]` 类型拼写开放标量与 owned Option/Result 数组（tests/ExplicitArrayTypes.test.wang 1/1、wbc_explicit_array 1/1、explicit_array_types 2/2）；非 owned 标量 float32/float64 Result 双臂支持现有 packed/split carrier、活跃 IEEE 语义与 strict VM/native/WBC 差分（ResultScalarFloats.test.wang）；混合 float/owned Result 沿用 boxed carrier，活跃 IEEE 与 ResultFloatOwned.test.wang strict VM/native/WBC 对拍；13×13 当前标量/owned 载荷描述符与 338 个有效 tag/register 验证，非任意对象/嵌套或所有上下文。双 owned string/bytes Result 已支持（ResultDualOwned.test.wang strict check 与 VM/native/WBC 对拍、dual_owned_result 编码/验证器拒绝），仍沿用 boxed carrier 与活跃 tag 释放；匿名捕获闭包与其他不支持载荷仍显式拒绝。",
    },
    Contract {
        id: "memory-order",
        priority: "P0",
        status: "signed",
        scope: "原子操作显式序或省略缺省 SeqCst（非法序仍拒绝，VM/native `F2MemoryOrderDefaultSeqCst`）；任务内直接写模块级可变全局或写捕获的 class/数组/容器句柄字段/元素/变更器方法无同步证据时编译期拒绝 `E_UNSYNCED_SHARED_WRITE`（通道/原子/Arc/取消令牌/`@Synchronized`/只读/局部/非任务函数放行，`shared_write_rejections` 5、`F2MemoryUnsyncedSharedWrite` VM/native）；取消可见性与先行关系沿用既有通道/原子/任务终态回归。",
    },
    Contract {
        id: "runtime",
        priority: "P0",
        status: "signed",
        scope: "原语契约与布局共享；字符串、容器、任务、错误四域同一 Wang fixture 在 VM 与 Linux native 对拍通过",
    },
    Contract {
        id: "reload",
        priority: "P0",
        status: "signed",
        scope: "稳定符号、布局指纹与持久化 schema 分离；依赖重排后 hot 槽身份不变，布局冲突或迁移失败时旧模块继续服务并支持回滚；WBC 安装/激活前强制精确 safepoint 覆盖（跨边界调用/抛出/任务启动/异常处理器入口与清理 PC，缺失/多余/重叠重复均拒绝）及 program 异常表/resume 表边界与 catch 类型、param_regs/num_regs 帧匹配、exception_table 归属、import target、常量 handle 与 debug_index 校验（VM 加载期，malformed_stackmaps/program_section 用例，program.rs 4 例 + vm load test）；WBC host 调用补齐 Net.TcpSendWindow、Http.Get/Post、Net.HttpFetch、Http.Serve（加载程序回调）与 Websocket*/Sys.Sync* 分发，动态 Channel.TryReceive 的 any 标量下转（615–618：整数全宽度/符号性精确恢复、bool、float32 精确性、string）与无符号/窄整数通道传输（619–622：保留 UInt 标记与精确宽度，修复 Channel<uint8/uint32/uint64/int8> 的 Send/Receive/TryReceive）VM 拒绝边界对拍（wbc_net 5/5、wbc_sys_dominance 2/2、wbc_dynamic_channel 3/3、wbc_backend::tests 9/9）；WBC 热更按 section 13 持久 SchemaId/FieldId 迁移 @WangSchema 类实例（字段改名/重排保留、多全局别名共享、新增字段按 section 14 已解析 `@Default` 布尔/整数/浮点/字符串字面量迁移、无默认值取类型零值、非法默认值注解/墓碑/类型/版本/类/标记切换拒绝 E_HOT_SCHEMA_INCOMPATIBLE 并恢复句柄与旧代，wbc_hot_schema 9/9；无 section 14 的旧归档按类型零值，@Default(member)/嵌套 class 仍仅源码热更）。",
    },
    Contract {
        id: "numbers",
        priority: "P0",
        status: "signed",
        scope: "整数收窄回绕与 int32x4 逐路回绕；Math.Round 平局取偶；`Simd.SumFloat32` / `MinFloat32` / `MaxFloat32` 固定顺序横向归约全链路；NaN 统一规范为正向安静 NaN（原始载荷不承诺，无损走整数/字节位接口）；",
    },
    Contract {
        id: "abi",
        priority: "P0",
        status: "signed",
        scope: "单轨 checked C ABI v2（`WANG_EMBED_ABI_VERSION=2`，无 v1 legacy 双轨）；`WangConfig` 含 sandbox_root/allowed_modules/allowed_paths/allow_ffi/allow_native_pointer/single_thread/error_cb，策略在构造前校验并在 FFI 注册/派发、FS 路径白名单与 NativePointer 门禁强制生效（`abi_v2` 6、`policy_paths_pointer` 4；`cargo test -p wang-embed` 78 passed）；有嵌入 ABI 和受限 FFI，值结构由 checked C ABI v2 约束。",
    },
    Contract {
        id: "modules",
        priority: "P0",
        status: "signed",
        scope: "清单、锁文件、权限策略和模块级裁剪。",
    },
    Contract {
        id: "strings",
        priority: "P0",
        status: "signed",
        scope: "区分 string 与 bytes，提供字符长度和字节操作。",
    },
    Contract {
        id: "containers",
        priority: "P0",
        status: "signed",
        scope: "已有 bytes、按列连续 int32、受限局部紧密记录数组及显式的局部 PackedList<float32>（Win64 与 hosted macOS/Linux 扩容与分配已验）；通用 List 为显式装箱 `Vec<Value>`，不承诺紧密存储；`ReadOnlyList` 只读查询 `IsEmpty`/`Last`/`IndexOf`/`CountOf`（含 owned 元素）在 VM/WBC/native 对拍，WBC 补齐标量序列查询 builtin；`Map`/`ReadOnlyMap`/`Set`/`ReadOnlySet`/`Queue` 也支持 `IsEmpty()` 三后端对拍；普通 `List<float32>`/`[float32]` 字面量基础读写与只读查询在 VM/WBC/native 对拍，WBC 标量列表 builtin 放宽 float32/float64 私有载体类型格；标量列表 `AddRange`/`Fill`/`Truncate`/`Swap`/`Reverse`/`Remove`/`RemoveAt`/`RemoveValue` 补齐三后端 lowering（新增 append-only 624–635 类型化 Fill/RemoveValue/RemoveAt 内建，复用 585–594 通用变更内建，`float32` 复合赋值与循环累加按 binary32 每步舍入经 `BUILTIN_F32_ADD/SUB/MUL/DIV` 执行；tests/ReadOnlyListQueries.test.wang 1/1、wbc_readonly_list_queries 1/1、readonly_list_queries 2/2、CollectionIsEmpty.test.wang 1/1、wbc_collection_is_empty 1/1、collection_is_empty 2/2、Float32ListContainers.test.wang 1/1、wbc_float32_list 1/1、float32_list_lowering 2/2、ListMutations.test.wang VM/native 1/1、wbc_list_mutations 1/1、list_mutations_lowering 2/2）。",
    },
    Contract {
        id: "simd",
        priority: "P0",
        status: "signed",
        scope: "int32x4 与 float32x4 均有未对齐小端字节读写；float32x4 构造、加乘、取路和原始位模式复制（Win64 已验证）；跨宿主 Win64 交叉 `.obj`/PE 结构性验证含 `shufps`/`addss`（`cross_windows`），并在 Windows 真机实跑 `NumbersSimdSum`/`NumbersSimdMinMax`/`SimdFloat32TailWindows` 交叉 PE 通过（EXIT=0）。",
    },
    Contract {
        id: "views",
        priority: "P0",
        status: "signed",
        scope: "VM 方法路径 backing 守卫 + 公开 `Bytes.Clear()`；VM 与 AOT/native 视图头记录 owner 代际（AOT 复用 `owner_len` 作为代际计数），Clear 与等长扩容后旧视图 Get/Set/Sub/AsString 仍干净 trap（`bytes_clear_then_same_length_regrowth_keeps_old_view_stale`、`runtime_c_tests` Clear/等长 regrow 契约、`ViewsMemviewStale`/`ViewsMemviewBounds`/`ViewsMemview`/`ScopedWriteWindow` VM+native 绿）；本地临时/本地所有者派生 memview 从函数 return 或存全局在编译期报 `E_VIEW_ESCAPE`（`ViewsBorrowEscape` VM/native，参数/全局所有者借用放行）；packed 别名写与跨 async 逃逸既有拒绝回归（`async_view_carriers` 6、`async_view_readonly_field` 5）。窄证明边界：复杂别名/虚分派/extern/泛型特化来源未跟踪。",
    },
    Contract {
        id: "determinism",
        priority: "P0",
        status: "signed",
        scope: "@Deterministic 严格子集拒绝外部副作用；固定种子与重放摘要，同输入 10,000 帧逐帧及最终摘要一致并可定位首个分歧。",
    },
    Contract {
        id: "tasks",
        priority: "P0",
        status: "signed",
        scope: "普通 Task/Scoped/With/Fallible 与 LaunchResumable 共用同一 `TaskSlot` 终态机（Completed/Cancelled/Failed 不可变、父链按 Failed>Cancel >Completed 上卷、等待者经同一终态唤醒）；普通 unit `async fn` 直接调用返回 `Task`，有返回值 int32/bool/int8/int16/uint8/uint16/uint32/float32 `async fn` 直接调用返回 `Task<T>`，均由 VM/WBC/AOT 启动任务；`await task` 交付名义 `TaskOutcome<void>`/`TaskOutcome<T>` 三态匹配（unit `Ready()`，标量载荷 int32/bool/int8/int16/uint8/uint16/uint32/float32 用 `Ready(v)`/`Ready(_)`），VM/WBC/AOT 对拍（tests/AsyncUnitOutcome.test.wang 1/1、wbc_async_unit_outcome 1/1、async_unit_outcome 2/2、tests/AsyncI32Outcome.test.wang 1/1、wbc_async_i32_outcome 1/1、async_i32_outcome 2/2、tests/AsyncBoolOutcome.test.wang 1/1、wbc_async_bool_outcome 1/1、async_bool_outcome 2/2、tests/AsyncNarrowIntOutcome.test.wang 1/1、wbc_async_narrow_int_outcome 1/1、async_narrow_int_outcome 2/2、tests/AsyncFloat32Outcome.test.wang VM/native/WBC 1/1、wbc_async_float32_outcome 1/1、async_float32_outcome 2/2）；顶层 void `async fn` 直接调用在所有实参均为受检纯捕获且函数体通过有界续体证明时自动登记 `ContinuationPlan` 并由 VM/native 复用非阻塞续体调度（tests/DirectAsyncContinuation.test.wang 1/1、async_direct_continuation 3/3、wbc_direct_async_continuation 1/1、resumable_task_parity 27/27），30 个 support 夹具文件的 59 处 `Task.LaunchResumable` 启动已迁移为普通 async 直接调用，111 处旧 `await ...Join()/Await()/Task.Join()` 等待全部迁移为 `const outcome = await task;` + 三态 `TaskOutcome` 匹配，续体 VM/AOT 帧按 0/1/3/4 终态码交付 `TaskOutcome<void>`/拒绝祖先环（`ResumableTaskScope.wang` 同时保留独立同步 Join 对照并验证新 await 祖先环显式任务失败）；WBC hosted 任务补齐父作用域子任务计数与 Failed>Cancel>Completed 聚合，等待全部子任务后发布终态，与 VM/native 一致；WBC 通用非阻塞续体帧（opcode 111、保存 PC/寄存器、释放 worker、去重所有权转移、容量 256、同步取消、退出排空、祖先拒绝与 stderr 对拍，wbc_resumable_frames 4/4、resumable_task_parity 27/27 含 WBC）；WBC 热更按 section 13 持久 SchemaId/FieldId 迁移 @WangSchema 类实例（保留编号跨改名/重排、多全局别名共享、新增字段按 section 14 已解析 `@Default` 布尔/整数/浮点/字符串字面量迁移、无默认值取类型零值、非法默认值注解/墓碑/类型/版本/类/标记切换拒绝 E_HOT_SCHEMA_INCOMPATIBLE 并回滚句柄与旧代，wbc_hot_schema 9/9；无 section 14 按类型零值）；其余返回值类型 `Task<T>` 载荷与完整 `await task.Join()` 旧语法删除待完成",
    },
    Contract {
        id: "schema",
        priority: "P0",
        status: "signed",
        scope: "显式标量记录 C ABI 与热更字段采用独立版本和稳定字段 ID；wang stable-symbols 的 symbols 支持显式 @WangSymbol 公开顶层声明、公开字段/方法及公开 enum 变体成员（kind variant，成员 ID 绑定所属类型稳定身份、同一所有者内唯一、改名/重排稳定、跨所有者可复用；stable_symbols 7/7、wang_symbol_check 1/1），schemas 统一输出包限定 wsch1:/wfld1: 持久身份（跨版本/改名/重排稳定，墓碑 ID 不复用）；WANGWBC1 section 13 内嵌同源元数据（Lib2Image.schema_identities，解码校验；LoadedLib 保留并供 WBC 热更按字段 ID 迁移 @WangSchema 类实例，可选 section 14 携带字段 @Default 已解析默认值，wbc_hot_schema 9/9）；自动跨进程/跨版本任意迁移链仍未开放。",
    },
    Contract {
        id: "capabilities",
        priority: "P0",
        status: "signed",
        scope: "模块令牌 `Ffi`（extern/DLL）与 `NativePointer`（`Ptr.`/`Lib.`）在 check/load/call 三层拒绝且正反例覆盖；反射仅解析已检查声明且禁用内置命名空间返回 `E_MODULE_DENIED`；归档 admission 校验 `required ∪ referenced`。宿主策略 host allow ∩ 归档 ceiling 已接入 CLI cold/watch、embed open/install、hosted/owned 装载与原生插件热候选 apply；Linux 真实 symlink 逃逸拒绝与权限撤销回归绿，`capability_*` 与 `host_policy_admission` 全绿。Windows `Sys.FsSymlink` 源经 macOS/Linux 交叉构建为 Win64 PE，导入表含 `CreateSymbolicLinkA`+`GetFileAttributesA`（`cross_windows`）；Windows 真机实跑 `capability_junction_escape`（`mklink /J` 真实 junction 逃逸被 `Sys.FsReadText`/`Sys.FsNormalize` 拒绝并非递归清理，1 passed）与 Windows-only hosted Rust 测试、`install.ps1` 隔离安装/回滚通过；Kiri Windows（Wine）以 Unix symlink 预建越界路径验证 `SandboxViolation` 拒绝；C ABI v2 策略入参 `allowed_paths`/`allow_ffi`/`allow_native_pointer` 已接入 embed 构造/派发门禁（`policy_paths_pointer` 4）。",
    },
    Contract {
        id: "const-eval",
        priority: "P1",
        status: "signed",
        scope: "强制求值零参纯标量返回，VM / Cranelift 读取同一结果；普通 `@Pure` 保留原运行路径。",
    },
    Contract {
        id: "observability",
        priority: "P1",
        status: "signed",
        scope: "性能事件按符号、任务、模块与源码范围归因；真实调用计数/调用树/分配计数对照，@NoAlloc 有编译期与运行时零分配双证据。",
    },
    Contract {
        id: "incremental",
        priority: "P1",
        status: "signed",
        scope: "有文件图和局部缓存，非全链路增量。",
    },
];
