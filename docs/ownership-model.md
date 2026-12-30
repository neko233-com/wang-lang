# Wang 所有权模型（owned 模式，无 GC）

> 状态：`[partial]`。静态检查 v0 已落地：`wang check <path> --ownership` 报 `E_MOVE_USE`（use-after-move），测试见 `crates/wang-cli/tests/cli_tools.rs::ownership_check_flags_use_after_move`。
> 已实现可追踪的借用返回与显式存储检查，以及限定的[显式转移](#显式-take-限定子集)和[独占可变借用](#显式-var-限定子集)。完整借用逃逸、`clone` 与 owned 模式 arena 未完成。
> 目标：给游戏引擎与超高性能系统用，**没有 GC 停顿**，但比 Rust 心智负担低。

---

## 1. 为什么不照抄 Rust

Rust 的心智负担主要来自三件事：

| Rust 的机制 | 代价 | Wang 的替代 |
| --- | --- | --- |
| 显式生命周期 `'a` | 每个含引用的类型/函数都要标注 | **不要引用类型**。对象只有“所有权”一种形态，区域由编译器推断 |
| `&` / `&mut` 到处出现 | 调用点全是符号噪音 | **参数默认借用（只读）**，写操作显式标 `var` |
| `&mut` 独占 + NLL 借用检查 | 借用跨语句、跨结构体字段时难推理 | 借用**不跨语句存活**，不能存进字段/容器；需要长生命周期就转移所有权 |

结论：Wang 不引入引用类型。要么拥有（`const a = obj`），要么临时借来看一眼（调用参数）。没有第三种。

---

## 1.5 可变性用 `const` / `var` 表达，不用 `&mut`

Wang 使用明确的不可变绑定和可变绑定：

```wang
const hp = 100;        // 不可变绑定（允许运行时初始化）
var state = new Ctx { n: 0 };   // 可变绑定
```

- `const` 是唯一的不可变声明关键字。`let` 和 `val` 已移除；`wang format` 不改写关键字。
- 没有任何位置的 `&mut`：可变性只存在于**绑定**（`var`）和**参数修饰**（`var`，[限定子集](#显式-var-限定子集)）。
- 对比 Rust：`let mut x = Foo; foo(&mut x);` → Wang `var x = Foo; reset(x);`（`reset(var c: Ctx)` 声明可变借用）。
- 对比 Kotlin：`const`/`var` 对应其不可变/可变绑定；额外多了“单所有者”的移动规则，防止无 GC 下的悬垂。

---

## 2. 五条规则（全部）

1. **每个对象只有一个所有者。** `const b = a;` 把所有权从 `a` 移到 `b`，此后 `a` 失效。
2. **参数默认借用，不转移。** `fn draw(s: Sprite)` 里 `s` 是只读视图；调用方仍然拥有它。要拿走，写 `fn consume(take s: Sprite)`（仅支持下文限定子集）。
3. **借用不跨语句。** 借来的东西不能存进字段、容器、闭包或返回值；编译器报 `E_BORROW_ESCAPE`。需要留下就转移所有权。
4. **返回即转移。** `return local` 把所有权交给调用方，不需要任何标注。
5. **arena 是作用域，不是堆。** `arena { ... }` 内分配的所有对象在块结束时整体释放（O(1) 指针回退），不能逃逸；要逃逸写 `escape(value)` 做一次深拷贝。

没有第 6 条。没有生命周期参数，没有 `'static`，没有 borrow checker 的“这个借用活了多久”。

---

## 3. 写法对照

```wang
// 所有
const a = new Ctx { n: 0 };
const b = a;          // 移动：a 之后不可用
b.n = 1;            // ok

// 借用（默认）
fn tick(c: Ctx) { }  // c 只读借用，不消耗
tick(b);             // b 仍可用

// 需要可变借用
fn reset(var c: Ctx) { c.n = 0; }
const fresh = new Ctx { n: 1 };
reset(fresh);       // 独占借用，返回后 fresh 仍可用

// 需要留下引用 → 直接转移
const owned = b;       // b 失效，owned 拥有

// 每帧 arena（引擎热路径）
arena frame {
    const v = new Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    // ... 本帧所有临时对象
}   // 整块释放，零 GC
```

Rust 里需要写 `fn tick<'a>(c: &'a Ctx)`，Wang 里什么都不用写。

---

### 显式 take 限定子集

```wang
class Item { count: int32; }

fn count_and_take(previous: int32, take item: Item) -> int32 {
    return previous + item.count;
}

fn use_item() -> int32 {
    const item = new Item { count: 21 };
    return count_and_take(item.count, item);
}
```

输入顺序重要：换成先取走 `item` 再去读它的字段会被普通检查拒绝。直接构造、刚由构造初始化且还没有暴露的局部值、以及同一直接调用链中的 take 形参可以转移。局部别名、把句柄交给未证明的普通调用、从全局或容器取得、或通过擦除类型取回的值，都不能作为这项证明。

这是具体非泛型类的浅层转移，不改变垃圾回收或底层分配策略。类的字段限标量、枚举和字符串。方法、接口、扩展、任务、外部函数、函数值及宿主调用不是可转移入口。原生产物中的 take 函数只用作内部链接符号。语言模块可按公开可见性直接调用它。wang symbols --json 在这些函数行额外给出从 0 开始的 take_parameter_indices。没有显式 take 的程序不会改变语义；其他移动与借用规则仍由 `--ownership` 检查。

### 显式 var 限定子集

```wang
class Item { count: int32; }

fn update(previous: int32, var item: Item) {
    item.count = previous + 1;
}

fn use_item() -> int32 {
    const item = new Item { count: 41 };
    update(item.count, item);
    return item.count;
}
```

浅类 `var` 形参只借用具体非泛型浅类的句柄，不转移所有权；返回后调用方可继续读取、再借用或显式 `take`。类字段只支持标量、枚举和字符串。函数体可读取并修改这些字段、复制字段值，但不能重绑定形参、保留或返回整个句柄，也不能把句柄转交其他调用（包括另一个 `var` 函数）。与 `take` 一样，仅模块级、直接、同步、无注解的普通函数受支持，原生符号不会导出。按模块可见性允许导入后的直接调用，宿主、任务入口和动态函数值不得绕过检查。

可借用实参必须是尚未暴露且能证明由独立构造得到的局部句柄，或仍拥有的 `take` 形参；不能直接借临时构造、全局、字段、容器或 `any` 句柄。`const`/`var` 局部绑定均可使用，只借用对象本身，不重绑调用方的变量。同一调用从左到右求值：先复制字段再借用可行（上例）；借用一旦开始，后续实参不能再访问同一对象，即使是字段读取。两个独立对象可以同时借用。此有限证明不需要 `--ownership`，也不改变没有显式修饰符的程序。`wang symbols --json` 只在对应符号行附加从 0 起算的 `mutable_parameter_indices`。

另一个受限子集是 `var data: bytes`（`byte[]`）：调用方保留同一缓冲区，不克隆、不转移所有权。仅接受尚未暴露的独立局部缓冲区（字面量、`Bytes.New`、直接 `Slice` 产生的新缓冲区）或另一个独占 `var bytes` 形参的同步直接再借用，另外支持下文严格限定的本地唯一对象私有只读字节字段投影。函数可以使用索引、`Len/Get/Set`、已解析的同步 SIMD Load/Store，返回 `void` 或值标量；禁止别名、重新绑定、除下文受检投影外的字段/全局/容器/临时实参、任意普通调用转发、任务、函数值、捕获或返回缓冲区。普通调用可能使本地独占资格失效，不自动推断无逃逸；读取可直接使用索引/Get/Len 或同样的限定 `var bytes` 辅助函数。参数按从左到右独占保留，后续参数不得再次访问该字节对象，包括读取。该证明无须 `--ownership`；Mac VM、WBC、native AOT 使用同一调用方缓冲区对拍通过。WBC 方法在内部标记 `SOURCE_ONLY`，不导出且拒绝宿主入口；此断言不宣称任意手工篡改内部 WBC 的别名数据流均已证明。原生 AOT 保持内部链接、不扩大公共 ABI。示例见 [ExclusiveBytesBorrow](../tests/ExclusiveBytesBorrow.test.wang)。

### 带一个强引用字段的局部值

普通检查允许一种明确的非 POD 值结构：**私有、非泛型、字段依次为 `uint32` 和 `Arc<int64>`**。声明不写 `pub`，类型首字母也不要大写，否则 Wang 会导出该类型。字段名不限。

```wang
struct ticket {
    serial: uint32;
    payload: Arc<int64>;
}

fn inspect() {
    var current = new ticket { serial: 7, payload: Arc.New(4000000000) };
    const first = current.payload.Downgrade();
    {
        const saved = current;
        current = new ticket { serial: 8, payload: Arc.New(5000000000) };
        AssertEq(saved.payload.Get(), 4000000000);
        AssertEq(first.StrongCount(), 1);
    }
    AssertEq(first.StrongCount(), 0);
}
```

这里的复制不是移动。`saved` 保留原对象，覆盖 `current` 时先取得新成员，再释放旧成员。即使是 `current = current`，最后的引用计数也不变。构造按字段声明顺序求值，与初始化器书写顺序无关。成员可直接来自 `Arc.New` 的 `int64` 结果，或由它初始化且从未重新赋值的当前局部变量。读取强成员只允许立即调用 `.Get()`，或在局部绑定中调用 `.Downgrade()`。

作用域正常结束、`return`、`break`、`continue` 和受支持的可恢复错误路径均释放当时的成员。进程因致命错误终止没有用户清理保证。逻辑布局为大小 16、对齐 8、偏移 0/8；不能把它当作同尺寸的裸标量记录存入连续行、嵌套、传参、返回或交给宿主。这个规则不提供通用析构函数。见[可运行示例](../tests/OwnedLocalArcRecords.test.wang)和[检查用例](../crates/wang-core/tests/owned_local_records.rs)。

## 4. 诊断码

| 码 | 含义 | 状态 |
| --- | --- | --- |
| `E_OWNED_RECORD` | 强成员来源、局部作用域或用途未获证明；不合规声明另报 `E_VALUE_LAYOUT` | 普通检查 |
| `E_MOVE_USE` | 使用已移动的值 | 已实现（v0，`--ownership`） |
| `E_BORROW_ESCAPE` | 逃逸显式 `var` 借用；返回或显式存储保留可追踪的默认输入借用 | 显式 `var` 普通检查；默认输入部分实现（`--ownership`） |
| `E_RETURNS_SELF` | 接收者返回约定的声明或返回表达式不符合要求 | 普通检查 |
| `E_BORROW_WRITE` | 通过已追踪的只读参数借用写入字段、索引或已识别的内置修改操作 | 部分实现（`--ownership`） |
| `E_VAR_SIGNATURE` | 可变借用的函数签名或类型不支持 | 普通检查 |
| `E_VAR_TARGET` | 试图间接调用可变借用函数，或作为任务入口、全局初始化调用 | 普通检查 |
| `E_VAR_OWNER` | 可变借用实际绑定或类型无法证明独占 | 普通检查 |
| `E_VAR_EXCLUSIVE` | 在可变借用开始后，又在同一次调用的实参求值中访问该值 | 普通检查 |
| `E_ALLOC_IN_NOGC` | `#nogc` 函数里出现无法证明走 arena 的隐式分配 | 规划 |
| `E_ARENA_ESCAPE` | arena 内对象逃逸出作用域 | 规划 |

`--ownership` 检查局部拥有值移动后的确定存活性。直接返回也是读取。分支只合并仍可到达下一语句的路径，无 `else` 时保留未走分支的状态。赋值可恢复已移动绑定，但必须覆盖所有到达读取点的路径。内层同名变量与外层绑定独立。循环保留零次迭代路径；`continue` 回到循环头，`break` 仅到循环出口，`return` 不再回到函数内。

边界：这不是无初始值变量支持，也不改变 VM 或原生后端的内存管理。此移动检查不证明字段/容器的引用别名、类型擦除、跨线程传递或 arena 有效期，也不推断条件常量。用例见 [Rust 拒绝和诊断位置回归](../crates/wang-core/tests/f2_move_liveness.rs)、[VM/native 正例](../tests/F2OwnershipMoveLiveness.test.wang)。

`E_BORROW_ESCAPE` 检查返回值是否保留可追踪的参数或 class 接收者 `self` 引用。来源随局部变量、分支/循环、透明字段/下标/转换、`match` 结果、直接构造及部分已解析的内置投影传播。已知来源即使赋给 `any` 局部也会保留；返回字段中的标量、独立新对象或 `Bytes.Slice` 拷贝可以通过，直接返回输入的 `View().Sub(...)` 不可。另检查显式的全局/字段/下标赋值和指定的内置容器保留参数。它不覆盖构造时存储、任意调用副作用、已擦除的未知输入、异步/跨线程和 arena。见 [诊断回归](../crates/wang-core/tests/f2_borrowed_returns.rs) 与 [双后端正例](../tests/F2BorrowedReturns.test.wang)。
写入检查见 [拒绝位置回归](../crates/wang-core/tests/f2_borrow_retention.rs) 与 [双后端复制正例](../tests/F2BorrowRetention.test.wang)。容器方法使用已解析的类型与操作身份，用户类同名方法没有自动的保留语义。
---

### 链式方法的接收者

`@ReturnsSelf` 适用于同步、非泛型、未实现接口的具体 class。方法的返回类型必须是所属 class，每个返回点都要直接写 `return self;`，也不能遮蔽 `self`。编译器在普通模式下就会检查这个约定。该标注不引入新对象或额外的引用计数包装。

```wang
class Counter {
    value: int32;
    @ReturnsSelf
    fn step() -> Counter { self.value += 1; return self; }
}
fn example() -> int32 {
    const a = new Counter { value: 0 };
    a.step().step();
    const b = a.step();
    return b.value;
}
```

开启 `--ownership` 后，忽略结果仍可继续使用 `a`。把结果绑定给 `b` 会移动原本由 `a` 持有的对象。若接收者来自借用参数，结果沿用相同的借用和只读来源，不能返回或保存进容器。普通方法、同名方法和返回字段的表达式继续执行原检查。

### 可选只读写入检查

普通模式不改变。启用 `--ownership` 时，本包从入口、测试和全局初始化可达的代码，不能通过已识别的默认只读参数或其别名写入字段、索引、容器或字节视图。无应用或测试入口的独立库检查自身声明，不将内置和独立依赖的实现算作使用方。接收者 `self` 的既有可变行为和借用逃逸检查不变。

新建容器自身仍可写，即使其中含只读对象；再次取出引用时才按可追踪借用处理。同一容器的不同引用字段目前可能保守合并。所有到达路径都从独立值重新绑定后才可以写。此检查不证明经 `any` 未知输入、`Rc` / `Arc` 取值、动态分派、宿主或其他未识别调用的效果；显式 `var` 根据上节独立证明。

## 5. 引擎怎么用

| 层 | 模式 | 说明 |
| --- | --- | --- |
| 帧内热路径（ECS 更新、粒子、动画采样） | `#nogc` + 帧 arena | 每帧一个 arena，块结束整体释放；禁止堆分配 |
| 资源/句柄（纹理、网格、音频） | 单一所有者 + 句柄池 | `Res<T>` 句柄是整数，不参与所有权；真实对象由资源管理器独占 |
| 编辑器 / UI / 工具 | 引用计数 + 显式 arena | 无 tracing GC；开发期也不需要收集器停顿 |
| 热更模块 | 解释执行 + 所有权规则同语义 | 模块卸载时整块 arena 释放，天然无悬垂 |

历史性能目标（非[当前 §9 门禁](../PLAN.md#9-长稳与性能门禁)，不表示已达标）：帧 arena 路径下 10 万实体、每帧 1 万次更新，p99 帧时间 ≤ 普通引用计数路径 50%，运行期无收集器停顿。运行时不存在 `gc.collect` 或收集器开关。

---

## 6. 实现路线

| 阶段 | 内容 | 状态 |
| --- | --- | --- |
| v0 | `wang check --ownership`：`const b = a` 移动 + use-after-move 检测 + 测试 | `[implemented]` 2026-12-09 |
| v1 | `take` / `var` 参数修饰、`clone` 显式深拷贝、借用逃逸检查 | `[partial]` 限定 take、var 与可追踪返回值和显式写入；完整契约待做 |
| v2 | 解释器 arena 分配器、`arena { }` 语句、`E_ALLOC_IN_NOGC` | `[planned]` |
| v3 | AOT 侧 arena + 零分配验证（`wang bench --alloc`） | `[planned]` |
| v4 | `#nogc` 模块默认开启，BlackEngine 热路径迁移 | `[planned]` |

默认模式：引用计数即时回收无环值（无收集器），环引用为设计内泄漏。owned 模式是显式选择，不破坏现有代码。

## Embedded library strict import ownership sweep

The strict checker is independent of `wang test --strict`. The earlier grouped Mac arm64 CLI regression imported 31 builtin packages with explicit `wang check --ownership`; the consumer also checks and executes in source VM, executable WBC and native. That historical all-34 import check retained exactly one explicit `E_BORROW_ESCAPE` at `soa.wrap_int32`, whose intentionally shared mutable backing bytes cannot be safely represented under the current strict ownership model. At that stage soa, soa_float and hit2d were not signed off for strict import; do not suppress it or silently clone large buffers. Prior io WatchPoll failure was independently repaired and verified with restored gRPC io consumer. This phase fixes the other escapes in yamlconfig, heap, bigint, csvstream, csvbytes, cron, wav, framing and cli by constructing fresh owned results, local result mutation, scalar snapshots or exchanging existing heap slots without node copies. Fragmented framing adds one bounded independent completion copy; unfragmented path retains its single slice, and no copy is added to descriptor-only inspection. See the relevant module docs for the exact semantic and memory boundaries.

Final targeted runtime receipt on frozen compiler SHA-256 `8127c1b4dd42e6ddf46c3a66d0e6edd1f852a616edb261be900a2b6974ebe62b`: 11 directly affected embedded test files passed 136/136 in VM and 136/136 native, zero unsupported. Combined strict source/VM/WBC/native consumer 1/1; exact duplicate nominal class fixture 1/1; runtime negative nominal tag 1/1; WBC hot schema 10/10. All-34 strict import check produced only the one explicitly known SoA diagnostic.


Follow-up after narrow mandatory exclusive `var bytes` validation: retired the persistent `soa.wrap_int32` alias instead of weakening the checker. Owned tables allocate directly, and caller-owned raw layout operations borrow the existing unaliased bytes for each checked scalar/SIMD mutation/row ordering or scalar query without copying or retaining a table alias. Byte-window descriptors are value-only. Field actuals, escaping references, arbitrary forwarding and SIMD/record returns through a `var bytes` formal remain outside that narrow proof. All 34 bare builtin imports now pass explicit strict ownership; this is not a signoff for all possible consumer code or all platforms. Focused Mac arm64 compiler SHA-256 `dcf6e9bb5ab39c3621f7415eb72ca6ca5b8c83c0a655be8929bc3780cbf3cc1b`: all-34 strict import and repaired consumer source/VM/WBC/native 1/1; scoped raw SoA golden fixture strict source/VM/WBC/native 1/1; invalid column/vector window VM/native 1/1; direct window layout 2/2; Soa, SoaFloat and Hit2D embedded VM 33/33 and native 33/33 (zero unsupported); existing level-table migration canonical output matches VM/native. The particle replay example was checked only. See [SoA migration](soa.md).

## Portable memview lifetime gate

`scripts/verify-view-lifetime.py --compiler <exact Wang path> --compiler-sha256 <sha256>` verifies one owned bytes buffer and a scoped subview: exact write-through, detached slice independence, then owner Clear and a fresh empty view. Four independent operations on the stale view (Get, Set, Sub, AsString) each fail with the expected backing-window generation diagnostic and no continuation. The former borrowed-return example is now a checked same-scope parameter read returning a scalar, plus a stable global-owner local read; the separate negative source must report E_BORROW_ESCAPE. Returning a parameter-derived view is not a supported lifetime contract.

Wang 1.0.10 exact compiler SHA-256 `433ffe0c37a1d43189145746bbfb9574059799c911e056273d65826657e774c3` (privacy follow-up 7d2ec809), Mac arm64: strict positive and negative checks passed; source VM, executable WBC and ordinary native each accepted the exact positive, rejected all four stale operations, and passed the migrated local-read case 1/1. This is scoped lifecycle evidence, not whole-domain/platform signoff or proof of arbitrary aliased receiver-field/lifetime-return support. Linux x64 and Windows x64 final candidate execution remain pending.


## Exclusive private readonly byte-field projection

A directly constructed, still-unexposed local ordinary concrete class may
lend its single **private readonly bytes** field to an existing direct
synchronous `var bytes` helper. The immutable field location does not
imply immutable bytes content. The class is declared in the same module
as the caller, has no generic instance/annotations/interfaces, and all its
other fields are copy scalar/enum/string types. The field initializer
must be a direct byte literal or `Bytes.New`, never an existing byte
reference or opaque returned value. This is independent of the existing
shallow-class `take`/var authority.

For example:

~~~wang
class Holder {
    private readonly data: bytes;
    marker: int32;
}
fn patch(var data:bytes, value:int32) {
    data.Set(0,value);
}
fn demo() {
    const holder=new Holder {data:Bytes.New(16),marker:7};
    patch(holder.data,9);
    AssertEq(holder.data.Get(0),9);
    patch(holder.data,11);
    AssertEq(holder.data.Get(0),11);
}
~~~

The proof reserves the whole local receiver over operand evaluation and
the direct call: repeated/sibling field or receiver reads within that
loan are refused. Distinct independently allocated receivers may be
borrowed together. Safe direct scalar field or byte index/Len/Get/Set
inspection does not publish the buffer. Reading the field as a value,
exposing its owner (including reflection, assignment to a global,
ordinary arguments, aliasing or deferred capture), and suspension revoke
the independent fact; branch joins intersect it. Async observers,
parameter/self/nested/global receiver projections, public or mutable
field locations, multiple owned fields, returned factories, arbitrary
reference borrowing and escaping var remain outside this scope.
Reborrowing uses the existing byte object, not a cloned buffer or
copy-back transform. Existing source-only WBC private-call/field checks
and native local ABI are unchanged; this does not authenticate arbitrary
rewritten unsigned bytecode alias flow.

Exact Mac Wang 1.0.10 combined candidate SHA-256
`5971478393463dc7aa63ad6f4f634126a4fa9cb8977f6648cca1d5a07be8c83c`.
[PrivateFieldByteReborrow](../tests/PrivateFieldByteReborrow.test.wang):
strict ownership zero diagnostics, actual source VM, executable WBC and
ordinary native each 1/1 (unsupported 0). Repeated direct and nested
reborrow, SIMD mutation through existing helper, exact original buffer
observations and disjoint two-owner writes. Core
`private_field_byte_reborrow` 3/3 including 16 exact diagnostic refusal
cases and 3 rejected task/deferred captures; adjacent
`exclusive_bytes_borrow` 2/2. Source-only var methods retain code
and no host export. No new Linux/Windows execution or general ownership
P0 signoff.

中文：只有同模块直接构造、仍未暴露的唯一具体对象的一个
`private readonly bytes` 字段可同步独占再借用；字段句柄不重新赋值，
缓冲区内容直接修改。整个接收者在参数求值期间保留，别名、全局、
反射、任务/捕获或挂起使资格失效。三后端实际对拍通过，不涉及一般
成员借用或无签名存档的真实性。

## Certified lexical local class field / 受检局部类字段的所有权

A fresh, immutable local instance of a concrete, non-generic top-level class
with exactly one explicitly initialized `Option<Rc<T>>` field can be lowered
as that existing lexical owned slot in executable WBC and native code. The
proof checks the actual constructor, nominal class and field types, and every
use of the unambiguous local binding. Only its direct checked field read or
replacement may remain; a bare class alias, argument, return, captured class,
shadowed name, callback or unproved suspension retains the ordinary class path.
This is scalar replacement of an unobservable allocation, not implicit class
reference counting or a change to the public class ABI. Ordinary class
composition and the source VM are unchanged. Replacement retains the new
owner before releasing the old, including self-assignment. The existing
lexical owner cleanup handles scope and early return without a new C symbol,
new WBC opcode, or broad object free. WBC additionally accounts for the real
Rc temporary produced by a `match` payload even when the subject is a local.

An exact earlier scope observation was strong count `1 → 2 → 1` in source VM
but `1 → 2 → 2` in WBC/native. The corrected compiler SHA-256
`6165a514bd27dbc907f671c20e32ec9cc05030620c1259cf13078f889384b24a` on physical
Mac arm64 passed strict ownership and [four focused tests](../tests/OwnedLocalClassField.test.wang)
4/4 each on source VM, WBC and stock native (`CWANG=0`). These include direct
scope release, self-replacement/None/reacquisition and early return,
independent Rc match temporary retirement, and shadowed/borrowed ordinary
class identity with explicit field clearing. The existing `RcOptionFieldStorage`
borrowed call and ordinary class/List/Map composition also passed WBC/native
1/1 each. General escaping or passed owner classes do not acquire a new
lifetime guarantee here: an ordinary `read_child(holder)` class argument is
still accepted, but automatic lexical child retirement through that alias
boundary has not been proved. General class owner transfer/cleanup and
arbitrary match-guard lifetime edges remain separate work. No blanket class
free, cycle collection, tracing GC, or cross-platform native signoff.

中文：该优化仅覆盖可证明不逃逸的单字段局部类，不是通用类析构机制。
未获证明的别名、普通类参数等保持现有行为，不宣称字段自动释放已经实现；
以上实测只覆盖对应的 Mac arm64 源码 VM、WBC 和 stock native 范围。

### Checked native lexical class objects passed through confined borrows

The stock native backend can preserve the actual class object/header and its
stable address for a confined synchronous lexical region, rather than only
scalar-replace a direct field. A bounded shared checked proof admits a fresh,
explicit concrete class constructor tree with `Option<Rc<T>>` owned slots,
plain scalar fields, and explicitly constructed child classes. It admits
actual exact direct synchronous callee argument reads/forwards when all uses
of that formal parameter prove nonescape; it rejects alias/return/container,
unknown or recursive call, shadowing, class-valued field replacement,
callback, task or suspension as authority for this confined storage. A
failure to certify leaves the ordinary class path unchanged. The 64-bit
native object has its actual checked `WangObj` prefix and slots in bounded
stack storage, no user C compiler, no new runtime ABI. Native initialization
zeros unacquired owned slots, installs cleanup before evaluating the first
initializer, and uses existing retain-before-release for field replacement.
The cleanup reads and clears the *currently held* optional strong reference,
including return/branch lexical edges; no arbitrary heap object is freed.

The earlier exact source VM four cases passed while WBC/native all four
failed because class-field owners outlived lexical scope (counts 2 or 3
instead of expected 1). The new source checker proof tests accept the direct
borrow/relay and nested class trees, and reject alias, escaping returns,
ambiguous shadowing, replacing a nested class path and recursion. An isolated
maintainer probe of the existing physical Mac arm64 C object ABI (not a
Wang-generated binary) also passed 16 bounded borrowed/nested/partial-init
and replacement cases; user builds remain CWANG=0. Final exact grouped compiler SHA-256
`bf10f793bfeafb4f28db3d052af9cb637e513c56f8fb3096b6a4f0e160fdfaac`, Mac arm64
stock0: source checked proof 2/2; targeted CLI actual source VM 4/4 and
native 4/4, zero unsupported. The previous direct local class field fixture
4/4 native and existing RcOptionFieldStorage borrowed call 1/1 native passed.
The legal Rc.Get alias-outlives-wrapper fixture passed source/WBC/native 1/1
each. At that native-only phase, the general WBC four cases were still outstanding;
the subsequent WBC lexical-owner phase below addresses that scoped cohort.

That native-only phase did **not** supply the corresponding WBC lexical object
owner marker (now covered below), nor independent object lifetime accounting
for ordinary escaping class aliases. In particular `Rc.New(new Holder{child:w.Upgrade()})`
remains a distinct last-strong class payload destruction gap; source passed
while WBC/native failed count 2 vs 1 in the earlier exact fixture. The
existing legal `Rc.Get()` class alias returned from a helper can outlive its
wrapper and remains supported; blind last-wrapper raw class deallocation
would violate that contract. Separate typed object ownership/refcount and
canonical WBC host roots, with old archive compatibility and exact cleanup,
are still required. No tracing/GC or whole-platform sign-off.


### Verified WBC lexical class ownership through confined borrows

The WBC counterpart uses the shared checked lexical class plan, not a
general heap-class destructor. New private instructions `NewOwnedObj` and
`ReleaseOwnedObj` and mandatory section 37 (lexical class owner v1) admit
only exact checked constructors and bounded synchronous nonescaping direct
callee borrows. Encoding and loading recompute the marker from the image,
program and bytecode, rather than taking a serialized assertion on trust.
The verifier tracks sparse per-block owner and definite initialized field
paths; it rejects unproved/foreign/cyclic child attachments, escapes, stale
registers, mismatched owner joins, borrowing before full initialization and
release by a borrower. Each proved class tree is bounded to 64 objects,
256 fields and eight field-path components. Explicit owner slots are
released at lexical exits, including branch/break/continue and frame errors;
partial constructor cleanup does not acquire uninitialized fields.
Exception-handler and suspension/reload ownership transitions are not
admitted by this marker. Ordinary unmarked archives remain unchanged.

The runtime stamps the actual private class cell with the canonical
generational handle, table and pinned nominal namespace. Exact child
attachment transfers the subtree into its parent; field reads reuse its
canonical handle and generic re-insertion cannot mint extra roots. Before
granting a callee borrow it verifies the complete initialized subtree,
including exact owned option carriers and canonical child identity. Scope
retirement drops only the validated owned tree, not arbitrary object handles.

Exact final compiler SHA-256
`79a01a703aba60cf2f41d4c0c4444a5dbf36592cd272c9b0fbd11acd21825845`,
Mac arm64 CWANG=0: scoped actual source VM/WBC/native each 5/5, including
direct borrow/relay, multiple fields, nested ownership, replacement, early
return and loop cleanup. Final WBC archive/retirement tests 2/2: repeated
partial constructor trap returns strong count 1 without growing the warmed
handle table; missing marker, foreign constructor, borrower release, stale
return and skipped initializer before a borrow are refused. The preceding
same-wave build also passed the checked class and adjacent scalar-sum
integration tests 2/2 each and retained old scalar archive compatibility
1/1. This is not general escaping class ownership, arbitrary class fields,
or a platform-wide release sign-off. At that earlier phase, Rc.New class
payload and Rc.Get escaping alias lifetime accounting were still open; the
subsequent scoped WBC phase below addresses part of that work.

中文：WBC 已补齐该已证明局部类树的所有权与直接同步借用；局部初始化不完整、
伪造归属、逃逸、跨挂起及越权释放不能获得该能力。此结果不代表普通逃逸类、
Rc.New/Rc.Get 类对象生命周期或全部平台已经完成。

### Source VM exact lexical class move retirement

The source runtime now consumes only a checked direct lexical binding move
from a fresh confined concrete class tree. The source move plan is distinct
from native/WBC class lease certification: one exact expression ID and
nearest lexical declaration, original class key, and a new local const/var
owner. The shared confined proof requires nonescaping field reads and direct
synchronous checked callee borrows, rejects later old-owner references,
shadowed binding names, loop-carried moves, persistent stores, assignments,
return/capture and uncertain calls. No blanket move of every identifier or
change to unproved aliasable class programs. The source slot is exchanged
only before any clone when the actual object cell has the exact nominal key
and a single strong root. It remains a tombstone rather than removing the
name and revealing a shadowed outer binding; an invalid class read reports
`E_MOVE_USE`. Missing, foreign or multiply rooted checked move custody
refuses, without mutating the slot. Register execution is bypassed only
for the specifically planned source frames.

Exact former compiler `22aff831b0db326aa894ad5b08bac246d0bb6a7ea06a0356c64f36c6a21f7fb8`:
strict ownership zero yet direct local const/var and taken branch tests
failed actual strong count 2 vs 1; borrowed formal positive passed (1/4).
Final exact stock0 Mac compiler `9516bf1a96b4c15cbf24dc138d3c8badedce913d186350ec5bb983459169fd6f`:
strict ownership zero (1 module, 7 functions, 2 structs), source VM 4/4
including taken and untaken branch, with strong count 1 at the intended
inner scope exit; independent legal `Rc.Get` alias-outlives-wrapper 1/1.
The no-execution moved-owner negative remains `E_MOVE_USE`, line 3 column
133. Focused checked proof and runtime foreign/multiple/missing slot tests
passed. This does not close native/WBC general direct class transfer,
assignment/return ownership or the distinct `Rc.New` last-strong class
payload destruction issue.

中文：只对已证明的单次局部类 move 精确转移旧槽，不对普通标识符全局 take；
借用参数及合法 Rc.Get 别名不受影响。源码 VM 已实测，native/WBC 移动、
赋值/返回所有权及独立 Rc 析构问题尚未解决。


### Scoped WBC shared Rc class payload and independent alias owners

This is a distinct checked WBC ownership cohort, not the confined-class
marker or a blanket destructor for ordinary classes. A bounded checked
project pass identifies concrete Rc-payload class nominal shapes and their
closed direct synchronous uses. It is cached once per checked snapshot;
class-containing collection and global roots, ordinary identifier moves,
Arc/task/opaque class paths and unproved shapes do not acquire this new
authority. Their lifetime coverage remains separate. No arbitrary native
pointer, raw object free, tracing collector or global heap scan is used.

The private WBC instructions 118–122 (NewSharedClass, BindSharedClass,
ReleaseSharedClass, GetSharedClassField and GetSharedClassRc) require
section 38. The archive verifier recomputes exact sites, nominal shapes,
typed argument/return boundaries and bounded sparse owner-role flow from
the actual bytecode; stale/ambiguous registers and borrower release are
not class ownership authority. The host independently verifies the exact
generational slot, current owner frame, pinned nominal namespace and
actual ordinary ObjectCell identity. An explicit initialized-field stamp
belongs to the shared cell, not an individual alias; class publication,
borrow, projection and Rc.New/Get require the complete admitted class
tree. A partial constructor can retire its already acquired slot without
publishing a partially initialized class.

Rc.New retains the actual class value; the constructor's extra host slot
retires at the checked statement/frame boundary. Rc.Get produces an
independently retained class slot rather than borrowing the wrapper's
lifetime. Binding adopts a current temporary or retains a distinct alias,
and replacement acquires before release, including self-replacement.
Returning the class transfers its exact slot to caller (or host root),
and validated lexical and host release drop only their own actual Rc
reference. This preserves legal aliases outliving their Rc wrapper.
A nested field holds its own actual value; slot retirement does not free
objects independently held by fields or another alias.

The certified WBC cohort checks strong class edges before mutation with
a bounded identity traversal (no tracing/collection): a strong cycle
is refused and weak backedges are the intended cycle-breaking relation.
This is stricter than the documented ordinary RC semantics, under which
strong cycles are programmer-responsibility leaks. The cohort is
compiler-selected, not a new source annotation. Exact source VM probe
of the same self-backedge accepted the store and observed strong count
2 instead of 1; the WBC certified cohort rejects it before mutation.
That source/WBC/native certified-scope policy parity remains an explicit
release issue, not a claim that ordinary source RC cycles are newly
forbidden everywhere. The broader shared checker/admission and native
typed class ownership ABI are still separate. No general cycle collector
or automatic cycle breaking is introduced.

Actual Mac arm64 stock0 evidence: grouped compiler SHA-256
`5326b62cc4b9ec1f7bc0735716e49737d5d4143b72f8671e78de4397e0a1fae1`.
The targeted WBC shared-class integration 3/3 includes last-wrapper
child retirement, returned independent alias and self-replacement,
nested field retention, partial constructor trap with stable warmed
handle count, host-returned class slot release, stale/reused generation,
wrong nominal, strong-cycle refusal, required marker and forged
borrower release. Its separate legal ordinary class-containing List
fixture keeps its existing result, without asserting complete collection
root retirement. Adjacent confined class and scoped CLI checks passed.
The same grouped compiler actually ran the new source VM positive
last-wrapper/independent alias/nested field cohort 3/3. The separate
source cycle probe failed the negative no-cycle assertion (2 vs 1), as
described above. No new native general-owner execution is claimed.

Final direct-host guard hardening is independently tested on exact core
unit executable SHA-256
`f29284de4dd2d08a765012691faa7491d0c673befe024707311ba4f20ac85031`
(1/1). Direct Rust VmHost.call_builtin cannot bypass actual shared-class
preflight: uninitialized Rc.New refuses before allocating a wrapper,
checked initialization then permits it, opaque collection builtin
refuses, and exact frame cleanup leaves only the interned operation name.
Task and LINQ special dispatch reject this carrier before their
separate paths. This last guard was exercised in the final core-only
build; no disk-expensive final CLI rebuild/whole platform rerun is
claimed here. Ordinary class moves in WBC/native, general escaping
class ownership in native, typed class collection/global root lifecycle,
and certified cycle policy parity remain release work.

中文：该阶段只闭合了受检 WBC Rc 类载荷与独立别名的句柄生命周期，不是通用
类析构或三后端全量验收。已认证 WBC 强环写入拒绝，而普通源码 VM 的 Rc 强环
仍按原契约由程序员负责；该认证范围的三后端一致性、普通 move、类容器/全局根、
native 真实类引用计数仍待完成。

### Verified checked lexical class moves and branch cleanup

A checked ordinary move from a fresh local class tree transfers its
existing ownership to the new binding, rather than cloning the source
owner. The source binding becomes unavailable; an independently retained
`Rc.Get` alias is not such a move. The current proof covers confined
constructor trees, direct local `const`/`var` moves, conditional moves,
and exact nonescaping borrowed formals. It does not certify arbitrary
escaping class aliases, unproved stores/calls, or class containers.

WBC uses `MoveSharedClass` (opcode 123) and `ReleaseMaybeMovedClass`
(opcode 124), with the required section 38 owner certificate version 2.
The verifier recomputes exact binding-origin sites, including ordinary
release, and merges bound/moved states only for the same origin. The
runtime retires the original generation, transfers to a fresh binding,
and records a one-shot frame-private move ticket. A moved source's empty
slot is accepted for lexical cleanup only with that exact ticket; an
untaken branch releases the still-live source at the same certified
origin. Wrong origin, stale generation, forged null and duplicate
cleanup are refused. Method return also retires remaining frame owners
and tickets. Checked nominal dependency components are computed once;
an unproved overlapping class/container component does not disable an
independent certified class component. No general collection lifetime or
heap-cycle collection is implied.

Native confines this move to the checked stack class layout and exact
constructor tree; per-owner SSA cleanup flags transfer only along the
executed CFG edge. Untaken branches keep the original cleanup, taken
branches clear it and the old owning location before re-registering the
exact tree at the destination. This uses the existing class view ABI,
not a new heap destructor or runtime asset. A borrowed formal alias
remains non-owning.

Actual Mac arm64 stock0 compiler SHA-256
`f01e7e2e9dde28981d1f7188a37dbe696f19d0f062085160ce83bcd09e58e457`:
`shared_class_move_native` targeted integration 1/1, comprising 5/5
strict source VM, 5/5 WBC and 5/5 native cases, including const/var,
taken/untaken branch, borrowed formal and nested class tree; moved-source
use is rejected (`E_MOVE_USE`). Core `wbc_shared_move` 3/3 checks both
implicit method-return and explicit nested lexical cleanup, repeated
taken and untaken execution with stable live handle count, forged live
release or stale rebind, and independent nominal cohort admission.
Direct `class_move_wrong_origin_and_one_shot_cleanup_ticket` 1/1 verifies
same-nominal wrong origin rejection, no arbitrary null, source generation
retirement and one-shot consumption. Adjacent confined/scoped/shared
class tests 7/7 passed. This is targeted evidence, not cross-platform or
full release signoff. General native escaping heap class reference
counts (including wrapper payload destruction), typed class
collection/global-root retirement, other unproved move shapes, and
certified cycle-policy parity remain explicit release work.

中文：本阶段闭合的是已证明词法类树的普通 move、分支清理与借用形参，WBC
按绑定来源及一次性 ticket 验证，native 按实际控制流转移清理责任。Mac arm64
定向三后端各 5/5，另有 WBC 伪造/独立 cohort 及邻接回归证据；未宣称通用逃逸
类引用计数、容器/全局根生命周期、全部 move 形态或跨平台正式发布已完成。

### Detached receipts from an exclusive byte writer

A synchronous function with a `var bytes` formal may return a fresh detached
concrete class receipt. Each admitted return constructs the exact class
directly from checked field initializers. The receipt has only scalar,
immutable string or payload-free enum fields, no reference to the destination,
nested class, container, bytes, generic type/instance, interface or annotation.
Returning an existing receipt object is rejected; this does not admit
mutable-byte methods, escaping the exclusive formal, or duplicate owners in
call operands. The caller can inspect the receipt and reuse the same exclusive
buffer with a subsequent write. Scalar indexing/length observations preserve
the byte owner proof; generic function arguments still invalidate it unless
the checker recognizes a specific nonescaping operation.

Actual Mac arm64 stock0 compiler SHA-256
`f01e7e2e9dde28981d1f7188a37dbe696f19d0f062085160ce83bcd09e58e457`:
`DetachedReceiptAndVarWindow` strict ownership zero, source VM/WBC/native
each 1/1. Two refused windows leave exact bytes unchanged, the successful
write updates only its two-byte window, and the prior receipt stays independent.
Three no-execution fixtures reject a nonfresh receipt (`E_BORROW_ESCAPE`),
duplicate byte owner (`E_VAR_EXCLUSIVE`) and reference field
(`E_VAR_SIGNATURE`). This does not establish general borrow-return classes,
arbitrary byte aliasing or cross-platform execution.

### Exact nonretaining hex snapshot

`Crypto.HexEncode` on an already-proven fresh local bytes owner or detached
local slice preserves that existing scoped write proof. The exact checked
intrinsic returns independent immutable text; it does not create a byte-owner
fact, upgrade take/TCP authority, admit exclusive formal escape or recognize
arbitrary calls as nonretaining. Unknown calls and existing aliases still
invalidate or lack the required proof.

Actual stock0 Mac primary source compiler
`ee3c1086f37f3090fa053355fb808f60ff6b14b457f35296c9517f98a02a2645`:
`ExactHexReadPreservesOnlyExistingOwner` strict ownership zero, source VM
1/1 (two repeated writes, independent old text and detached slice). Both
unknown-exposure and aliased-owner negative fixtures reject with
`E_VAR_OWNER`; the old compiler had refused both positive writes after
hex observation. Native output-length arithmetic and cross-platform execution
remain separate gates.

### Checked native escaping class owners and Rc payloads

The primary Mac native backend now has a checked heap-owning cohort for
actual `Rc<Class>` payload trees with scalar, nested class and local
`Option<Rc<Class>>` fields. The compiler identifies closed nominal
dependency components once from checked declarations and uses; a class
with an unproved collection, global, asynchronous, foreign or opaque
escape is not admitted. An independent eligible component is unaffected.
The contextual `Option.None()` is admitted only for the exact checked
optional-reference layout and zero arguments. The scoped stack-move
cohort remains separate.

An admitted class has its own reference-counted heap storage and checked
immutable version-1 field descriptor, rather than relying on the life
of an `Rc` wrapper. A wrapper owns one class reference. The independent
owner returned by `Rc.Get()` keeps the class and its child fields alive
after the wrapper has retired; borrowed field/parameter observations do
not acquire arbitrary owning authority. Checked stores retain the incoming
owned edge before releasing the displaced edge, including self-assignment.
The final strong owner destroys its initialized owned children once; weak
wrapper cells survive only as required by their weak references. Native
cleanup uses an iterative intrusive release queue, with nested destruction
outside the refcount guard. This does not introduce garbage collection or
collect arbitrary strong cycles.

Actual primary Mac arm64 stock0 compiler SHA-256
`b7c9c8a64b3e59d69c2d40139d49d520bb4056db38e4ac94c7d5b29cd414964b`:
`shared_class_heap_native::checked_heap_class_payload_and_alias_native`
1/1, comprising 8/8 strict native tests. These cover nested final wrapper
retirement, aliases returned after wrapper exit, a temporary wrapper's
`Get`, independent alias scopes, retain-before-self-field replacement,
weak wrapper extinction and failed upgrade, nested self/displaced owner,
and direct class return. Each applicable child strong-count assertion
checks the actual 1→2→1 lifecycle. `native_heap_tests` 2/2 verifies exact
nominal cohort admission and exclusion of an overlapping opaque collection.
A separate maintainer-only C ABI proof exercised descriptor version
rejection, 4096-node iterative retirement, and weak-upgrade/release
coordination; it is not itself a Wang-generated end-to-end test.

This stage qualifies only the above primary native scope: ordinary typed
collection/global roots, unproved move/escape shapes, the full cycle-policy
parity across backends, nonprimary native assets and final cross-platform
regression remain separate work. The runtime assets must match the exact
compiler/runtime sources; stale nonprimary stock profiles are not qualified.

中文：本阶段实际闭合 Mac arm64 原生 AOT 已检查类树的独立堆引用计数，以及
`Rc.Get()` 合法别名在包装器释放后仍然存活的生命周期。8/8 原生用例和 2/2
cohort 证明通过；没有引入 GC，也未宣称未知逃逸、容器/全局根、所有循环策略或
其他平台全部通过。

### Checked typed owning class collection roots and moves

For the checked native heap class and WBC shared-class cohorts, the
compiler now admits direct `List<Class>` and `Map<Key,Class>` storage
when the element nominal is a proven owning class tree. Map keys are
the checked string, boolean or signed/unsigned integer carriers. Each
occupied slot retains one class reference, not an arbitrary raw pointer;
replace retains the incoming edge before retiring the old one. Remove
transfers the exact removed reference, Clear retires all entries, and
final container retirement releases remaining entries. An independently
retained element alias survives Clear and container retirement. Return
and direct borrowing preserve the checked container carrier.

For an admitted strict local direct binding or assignment move, the
source slot is retired at the actual executed move and destination
becomes the owner. The source VM uses the same strict ownership proof;
native clears the owning SSA location and WBC retires the exact
generation with the existing one-shot moved-source cleanup authority.
There is no general clone-on-move or null-as-stale-owner interpretation.

Native uses a separate managed class-collection carrier over its
sequence/map view and the existing checked class retain/release
primitives. Its sequence/map capacity-growth paths check arithmetic
and allocation before publishing new storage, preserving prior
pointer/capacity/contents on failed reserve and freeing displaced
allocations only after success. A small maintainer-only C allocation
fault probe (seven growth faults and five managed-edge faults) checked
failure preservation and zero live allocations; this is not a separate
Wang-generated production acceptance claim.

WBC uses versioned typed collection opcodes 128–134 and mandatory
section 40. Verification checks exact nominal/key/action/arity and
provenance alongside the shared class owner marker. The actual host
carrier is generation/namespace scoped, with no generic raw host slot,
untyped collection mutation, native callback or ordinary field/global
escape authority. Typed insert requires a complete initialized class.
Typed global slots use dedicated initialized roots and replace their
previous ownership explicitly; old/foreign handles cannot substitute
for checked typed roots.

The admitted non-hot global collection roots start as empty/default or
exact New and are currently limited to synchronous projects. A project
containing a task launch/spawn/async path may be refused conservatively
even if that worker never accesses the root. Precise per-global worker
reachability and safe shared mutable root synchronization remain
separate work; neither native nor WBC silently claims them. Unknown
collection operations and unproved overlapping nominal components
are explicit unsupported scopes, including class-valued List.Contains
in the present certificate. This is not general nested or erased
collection ownership, arbitrary class globals, coroutine suspension,
hot reload of live typed roots or arbitrary strong-cycle collection.
Explicit Rc strong cycles retain the documented ordinary reference
count semantics; Weak (or explicit edge retirement) is required to
break a cycle. A WBC image containing these typed ownership operations
is not silently translated by the narrower standalone archive-to-AOT
backend.

Actual primary Mac arm64 stock0 compiler SHA-256
`2aff45ee1b2479f8c9d6eba8facd1811bad4e2421d30c428c8e09531904a060c`:
`shared_class_collection_native` 2/2 CLI selectors (strict source VM
10/10 including the two previously failing direct List/Map moves;
native 10/10), and `shared_class_collection_wbc` 1/1 (WBC 10/10).
The fixture observes actual child strong counts after Clear, lexical
drop, self/field replacement, insertion, remove, element alias, return,
borrow, typed global replace/clear and both local moves. Core
`wbc_shared_class` 3/3, `wbc_class_lease` 2/2, native heap admission
3/3, and corrected adjacent `wbc_shared_move` 3/3 passed in the grouped
primary wave. The latter admits the previously ordinary List and
overlapping class nominal graph, checks explicit typed collection
opcodes, and refuses a List.Contains use outside the exact typed
certificate before image publication. The malformed typed descriptor,
arity and missing section tests also pass. These are affected primary
receipts only; nonprimary assets and final cross-platform regression
remain separate release work.

中文：本阶段实际闭合已证明类元素的 List/Map 容器槽位保留与释放、独立元素
别名、直接借用/返回、非 hot 的已检查全局容器根，以及直接局部绑定/赋值 move。
Mac 主平台 source、WBC、native 各 10/10，包含原先失败的 List/Map move。
WBC 采用独立类型操作及必需证书，拒绝未知/未证明的容器操作。目前全局容器
根的任务限制仍为保守策略；未宣称所有容器形态、跨线程全局共享、热更新或
其他平台全部通过。


### WBC scoped local owner and synchronous-view lifetime (1.0.11 candidate)

A worker-owned Rc/Weak/Option carrier may cross a verified affine park only with exact tracked local allocation identity, bounded graph charge, valid unique mutable-byte controls, and no foreign or unproved strong cycle. A direct/virtual typed RcOption parameter transfers only an exact actual parent temporary receipt or creates an independent counted owner; repeated same temporary arguments remain independent. Guard-false and normal match arms retire exact payload claims, results retain their own claim before release, and direct call throw retires exact transferred aliases. Scoped callable/delegate/worker boundaries cannot adopt the direct-call receipt. This is not general caught-match, arbitrary cross-thread class or erased-container lifetime support.

A completed synchronous cooperative helper retires its exact created unique unpinned MemView handles only when not returned and not retained by a global or hidden alias. A returned candidate transfers to the parent's checked frame; live view and aliased byte-buffer suspension checks are unchanged. Actual exact candidate `19288ecafadc442e51ecff0a412456cf11882c54a51b6a16c2f52f67e5a05618`: WeakClassUpgrade 4/4 strict WBC including repeated/owned nested count; AsyncViewBoundary 1/1 strict WBC; new direct owner transfer/cancel/throw and view-return/hidden-alias/ordinary controls passed. The existing source live-view rejection remains green. RcOptionAsyncFrame 1/1 and IndexTaskTraps 3/3 on the immediately preceding precise candidate; immutable literal const worker byte/view snapshots preserve original initialization, alias/backing/offset and reject unproved raw foreign globals, not mutable reference sharing.
