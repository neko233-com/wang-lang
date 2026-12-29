# 限定标量泛型特化

无注解的模块级函数或下述具体类方法若声明返回自己的裸类型参数，直接调用时按限定声明和参数序号生成具体实例，不再做擦除。这个签名族接受一个或两个独立类型参数，每个都必须出现在一个裸形参位置；实参可为 bool、确定宽度整数、浮点或 string。绑定到同一槽位的实参类型须完全一致，不能混宽，也不能传 any、容器、类或未解析的泛型值。下面另列一个返回 `bool` 的受检比较形状；其余普通函数返回形状仍保留擦除。

```wang
fn choose<T>(left: bool, a: T, b: T) -> T {
    if (left) {
        return a;
    }
    return b;
}

fn main() {
    Io.Println(choose(true, 1.25, 2.5));
    Io.Println(choose(false, true, false));
}
```

类型推断从实参出发，不依赖调用者额外写返回值类型。 同一类型参数内，浮点字面量按已定型的浮点实参选择精度，位置不限；例如 score 为 float32 时，same(score, 16777217.0) 与反向调用都先按 float32 舍入字面量。只有浮点字面量的槽仍默认 float64；其他槽、预期结果和已生成实例都不会提供精度信息。整数与浮点字面量不跨族推断，已定型的 float32 和 float64 也不能混用。对于已经支持的受检模板，同一槽位中有具体整数实参时，尚未定型的整数字面量（包括普通负整数字面量）使用该精确位宽和符号，按普通范围检查；实参位置不影响推断。例如 `const score: int8 = 127; sum(score, 1)` 和 `sum(1, score)` 都按 `int8` 回绕为 `-128`。已经定型的实参仍要求类型完全一致；没有具体整数实参的槽位仍走原有的默认消解。限定函数身份和按声明顺序排列的具体类型元组组成项目内实例键；同一个键只生成一次，实参位置顺序不影响元组身份。在现有检查器中用新的表达式 ID 重新检查具体函数体。VM 和 Cranelift
都调用这一个受检实例；布尔与浮点使用具体类型原有的直接调用约定，不
穿过擦除槽。原生实例是私有符号，不加入反射、普通源码符号或稳定符号 ID。

函数体只能返回和声明返回类型相同的形参，或用嵌套块、固定布尔形参或布尔字面量分支在这些返回值间选择。对于 `fn keep<T,U>(other:U,value:T)->T`，两个类型参数都必须出现在独立的形参上，并且只能返回 `value`；不能把 U 当 T，即使某一次碰巧推断为同一具体类型。原有 `@Specialize` 标量特化仍可用于自由函数和具体类方法；它不接受 string 且不能与其他注解组合。构建最多实例化 64 个不同键，单个模板的结构深度/语句上限为 16/128。

无注解的受检方法与标记 `@Specialize` 的方法都只能属于不实现接口的具体非泛型类。无注解方法允许一或两个裸槽位，实例身份由限定类、方法与声明顺序的类型元组决定；标记方法仍仅允许一个类型参数。给类型参数本身附加类型实参（如 `T<int32>`）不会被擦除，检查器报 `E_GENERIC_SLOT_APPLICATION`。方法条件还可以读取静态已知的 `self` 布尔字段；不能写入字段或返回 `self`。实际接收者仍按现有顺序先求值一次，不改变类的调用约定。不同类即使有同名方法，也使用各自限定类身份。方法体仍不能调用其他函数。

仅单类型参数的标记自由函数可包含一个 `return helper(a, b)`，其中 `helper` 是同模块另一标记自由函数，实参都是当前形参；T 必须传给 T，固定类型也须完全一致。直接调用链不得循环，最多 16 跳。后续实例沿同一个具体类型按需检查，计入原有 64 实例上限。两个类型参数的模板不允许调用或被模板转发。尚不接受任意表达式实参转发、跨模块转发、约束、泛型类的方法或三个以上类型参数。

作为独立的受限算术形式，单类型参数自由函数（不要求注解）可以接收两个同型形参，用唯一的语句返回两者的加、减、乘、除或余：`fn sum<T>(a: T, b: T) -> T { return a + b; }`（同一闭式证书也接受 `a - b`、`a * b`、`a / b` 与 `a % b`）。实参必须推断为完全相同的具体有符号或无符号整数类型；按原有整数位宽回绕，例如 int8 的 127 + 1 返回 -128。普通检查拒绝 bool、浮点、any、不同整数类型、嵌套运算，及指向该形式的模板转发。不会扩大普通标量模板或未标记泛型的适用范围。

### 显式类型实参

验证通过的标量/字符串泛型函数与具体类泛型方法可在调用点显式写出类型实参：`identity<int32>(7)`、`pair<int64, string>(x, y)`、`picker.Choose<int32>(a, b)`。实参个数必须与模板类型参数个数一致，每项解析为具体标量或字符串类型并满足模板域（整数算术模板仅接受有符号/无符号整数）；每个调用实参按对应具体形参类型检查与字面量收敛，不再从实参反推槽位。显式实参仍生成同一私有特化实例与实例预算，不改变省略类型实参时的推断语义；非泛型目标、错误个数/域及非支持语境显式报 `E_GENERIC_INFERENCE`；标称接口约束泛型的独立显式类型实参见下文。解析器在 `<...>` 后紧跟 `(` 时生成 `type-apply` AST 节点，`wang ast --json` 与引用查询保留该节点/被调用名。具体类泛型方法的实例名保留 `Owner.` 前缀，修复 WBC 标量寄存器图将特化方法误判为非类方法的 lowering 缺口（VM/WBC/native 对拍）。见[显式类型实参回归](../tests/ExplicitTypeArguments.test.wang)、[泛型方法回归](../tests/ExplicitTypeArgumentMethods.test.wang)与 `explicit_type_arguments` 测试。

另一个受限形式是用同一类型参数声明两项输入，返回这两项的 `==` 或 `!=`，例如 `fn same<T>(a: T, b: T) -> bool { return a == b; }`。只允许普通同步自由函数或上述具体类方法、单条返回语句及两个不同的形参。不要求注解；每次直接调用必须推断出完全一致的 `bool`、整数或浮点类型。混宽、字符串、容器、泛型类或 `any` 不参与此特化，不回退为擦除比较。具体实例沿用常规比较，因此浮点的正负零相等，NaN 不等于自身。见 [Windows VM、归档与原生证据](../openspec/changes/specialize-checked-scalar-equality/verification.md)。

禁止经函数值、扩展、任务目标、宿主、extern 或全局初始化走此路径。
返回裸类型参数但无法证明函数体时直接拒绝，不回退为擦除函数。返回另一槽位时，`E_GENERIC_SLOT` 标在错误的返回表达式上。源码重新装载会重新检查源码；WBC 归档保存已检查的具体方法，而不是复用项目内源码泛型槽位 ID。

普通检查直接报 `E_GENERIC_DECL`（声明不受支持）、`E_GENERIC_INFERENCE`（
没有满足模板范围的统一标量类型）、`E_GENERIC_TARGET`（不支持的调用入口）或
`E_GENERIC_BUDGET`（实例过多）；从不悄悄回到擦除实现。

## 从只读字段推断泛型类

```wang
class Holder<T> {
    readonly value: T;

    fn get() -> T {
        return self.value;
    }
}

fn main() {
    const a = new Holder { value: 1.25 };
    const b = new Holder { value: false };
    Io.Println(a.get()); // float64
    Io.Println(b.get()); // bool
}
```

支持一个或两个类型参数。每个参数至少出现在一个字段中，同一个参数可以出现在多个字段里（例如 `readonly left: T; readonly right: T;`），每个字段都是独立布局槽但在实例身份中共享同一个具体类型参数；同一参数对应的所有构造值必须推断为完全相同的具体类型。字段可为 `readonly` 或可写；实例推断出具体类型后，可写字段允许同一具体类型的普通赋值或复合赋值（仍为普通类引用对象），`readonly` 字段继续拒绝写入。每个字段可有一个无参数的同步 getter，只能返回同名字段且声明的返回类型必须与该字段的类型参数或内置标量类型一致。字段还可直接声明为内置标量类型（bool、确定宽度的有/无符号整数、浮点或 string），这类字段不占用类型参数槽，构造时按精确类型检查并在实例布局中保持声明顺序。构造参数值必须为 bool、确定宽度的有/无符号整数、浮点或 string。

```wang
class Entry<K, V> {
    readonly payload: V;
    readonly key: K;

    fn GetKey() -> K {
        return self.key;
    }
}

fn main() {
    const row = new Entry { key: 41, payload: false };
    Io.Println(row.GetKey()); // 41
    Io.Println(row.payload); // false
}
```

这里用名字找到参数：`K` 是 int32，`V` 是 bool。与普通类一样，初始化表达式按**字段声明顺序**各执行一次，因此先算 payload 再算 key。实例身份看限定类和**类型参数声明顺序**，本例为 (int32, bool)。改写构造条目的顺序不会产生新实例，互换两项类型则会。即使某次构造传入两个 int32，声明返回 K 的 getter 也不能读取 V 字段。

同一项目内的单参、双参类共享 64 个不同实例的上限，实例键按类型参数声明顺序而不是字段个数编码。VM 与 Cranelift 复用已有类构造、字段访问和方法调用；不会生成公开的值结构布局或稳定 ABI。同步局部可以直接读取字段、调用 getter 或复制引用到同一实例类型的局部。不加类型实参地引用类模板声明、接口、额外字段、可变字段、复杂方法、装箱、容器、全局、异步和反射入口均未开放，检查器不会回退为原有的擦除对象。旧写法 `const x: Holder<int> = new Holder { value: 42 }` 改成 `const x = new Holder { value: 42 }`；使用推断构造时，可先把字段值绑定到具有该宽度的变量；直接写整数字面量也可以用下文的显式整数槽。

## 推断泛型值结构

`struct` 值结构同样支持一至两个类型参数与按需实例化，例如：

```wang
struct ScalarPair<T> {
    x: T;
    y: T;
}

fn main() {
    const pair = new ScalarPair { x: 11, y: 22 };
    const copy = pair;
    Io.Println(copy.x + copy.y);
}
```

每个声明参数至少出现在一个字段中，字段总数 1–4，字段类型可以是裸类型参数、内置值标量 `int32`/`int64`/`uint32`/`uint64`/`float32`、同模块非泛型值 `struct`（POD）或由这些标量/值结构元素组成的 `[T; N]` 固定数组（元素总数遵守既有值结构 4 标量叶子上限）；不开放 `bool`/`string`/`float64`、泛型子结构、类字段、裸参数固定数组、方法、接口或注解。构造可从同名字段推断参数（参数可具体化为值标量或同模块非泛型值结构），也可显式写 `ScalarPair<int64>` / `MixedShape<uint64, int32>`；对于裸参数字段，还可明确选择已可见的非泛型 POD 值记录，如 `new Envelope<world.Leaf> { item: leaf, tag: 1 }`，其中 `leaf` 已检查为同一限定类型。只读局部注解 `const saved: Envelope<world.Leaf> = ...` 只断言初始化器已有的精确实例；不同模块同名记录、私有记录、class、嵌套泛型与超过既有 16 字节布局限制均拒绝。所有共享同一参数的字段必须推断出相同具体类型。实例布局按字段声明顺序与具体类型计算（遵循既有值结构偏移/对齐/嵌套与固定数组规则），保持复制语义；仅支持普通同步自由函数内的局部值，不支持全局、异步、动态擦除、反射与泛型函数签名传递。见[泛型值结构回归](../tests/GenericValueStruct.test.wang)及[限定值记录显式参数](../tests/fixtures/explicit-generic-value-record/Main.wang)：Mac strict check、VM/WBC/native 三端一致，确切 12/8 字节布局、推断/显式实例复用、同名不同模块隔离。

### 一层泛型只读引用组合

已有受检的标量只读泛型类实例也可填入另一个推断泛型类的字段。两个模块各有 `Cell<K,V>` 时，即使类型参数和字段布局相同，外层的实参元组仍使用限定声明，严格区分两个引用；改变构造器字段书写顺序不改变元组。VM 与 Win64 按声明顺序各求值一次，使用普通对象引用字段，直接 getter 保留原来子对象的类型，不复制对象，也不把它变成 POD。子实例必须全为既有标量槽，仍共享原有 64 个实例上限。非泛型对象、继续嵌套、动态擦除、反射、约束、异步、宿主 ABI 和持久身份仍不开放。

### 构造器的显式标量元组

已有的只读泛型类可在构造点写显式元组，例如 `new world.Cell<int8,bool> { coordinate: row, occupied: true }`。`row` 若已定型就须是 `int8`，不会自动变宽或变窄。直接填入该字段的无类型整数字面量（包括普通负号链及已有的二进制、十六进制写法）按显式整数槽的普通范围检查。例如 `new world.Cell<int8,bool> { coordinate: -128, occupied: true }` 可用，但 `128` 越界，负数不能填入无符号槽。任意表达式、已定型值、擦除值和浮点不因本规则改变；推断构造和只读局部注解也不提供该上下文。参数按声明位置确定，字段仍按声明顺序各求值一次。同一限定声明和有序实参对应同一个既有实例，无论类型由推断得出还是显式核对。此写法只接受一至两个既有具体标量参数，不开启一般类型转换、显式嵌套、擦除、异步或宿主 ABI。另见下文的独立只读局部注解。原先一层引用组合仍可按既有规则推断。

### 受检泛型引用的只读局部注解

普通同步自由函数中的 `const` 可以标注已有的只读泛型类类型，例如 `const near: west.Cell<int8,bool> = group.NearCell();`。注解只与初始化表达式独立确认的限定声明及有序具体类型参数比对，不参与推断或转换，不生成额外实例。外层注解可逐槽核对一层标量只读子实例；不同模块的同名类、反序元组和动态擦除值不能互换。普通局部绑定和引用生命周期不变，仍不支持可变局部注解、参数和返回签名、容器、异步或宿主传递。

## 限定接口约束

普通同步自由函数可声明一至两个独立类型参数，每个都必须有一个或多个可见标称接口约束及至少一个裸形参。形如 `T: rules.ICounter`、`T: IAdd + IMul` 或 `T: IAdd + IScore, U: IMul + IScore`。调用可按对应裸形参推断具体类，或显式指定完整限定类型元组，例如 `combine<west.Actor,east.Actor>(a,b,n)`。两者按相同模板与有序具体类型元组复用实例（原有 64 实例预算）；同一槽位的所有实参必须是同一精确具体类，且声明该槽位全部接口。不同槽位可采用不同类或同一类，同名/同布局/同签名不能替代限定身份。同一槽位的多个约束必须互不重复、接口方法名互不冲突；不同独立槽位可拥有同一方法名。其余形参和返回值只能是普通 bool、整数或浮点。函数体可用这些标量做运算、只读局部绑定和 `if (condition)` 分支，也可直接在受约束的形参上调用**该形参自身槽位**的约束接口标量方法。不允许仅由另一个槽位的约束提供方法。

声明即检查，即使从未调用也不能引用仅存在于实现类或约束之外的方法。每个不同的具体类共用原有实例预算，生成私有、受检的直接调用；每个调用点记录其所属真实接口并核对实现类可访问且签名精确匹配，不会改用擦除、动态接口派发表或公开 ABI。现有无约束函数不受影响。见[首个样本](../tests/fixtures/nominal-bounded-generics/main.wang)与[多约束回归](../tests/NominalMultiBound.test.wang)。


### Private nominal boundary / 私有标称实例边界

The checked independent receiver role and exact interface method are rebound
by source expression ID, not by spelling. Explicit arguments and inference
instantiate the same ordered qualified key; reverse order is a different
instance even if the modules' class names and physical layout are identical.
One or two nominal slots are supported; mixed unconstrained slots, class
generics, owned/escaping references, async, arbitrary generic arithmetic,
erasure and recursive general instantiation remain outside this contract.

New WBC nominal instances use a reserved private method name and flag and
required section 23 (`wang.private-nominal-bound/1`). Its canonical rows derive
from actual method/code and parameter TypeRef/class handle/full layout hash,
with exact program method/module/type mirror. The loader rejects missing,
rehashed incorrect or unexpected rows. Before an internal call executes
its body, each class argument (including an unused argument) must carry
the exact pinned ObjectCell nominal identity. Raw host, delegate/callback,
task and native-slab exposure remain rejected; prior unmarked archives
are not claimed to have this stronger new boundary. No general authentication
of arbitrary rewritten unsigned archives is implied.

Native specialization retains real typed private function symbols; no
erased fallback is added. See
[`DualBoundGenerics`](../tests/fixtures/DualBoundGenerics/Main.wang) and
[`dual_bound_generic_specialization`](../crates/wang-core/tests/dual_bound_generic_specialization.rs).


Exact Mac Wang 1.0.10 scoped receipt: final CLI SHA-256
`be29526469f4c97b73ea3e7dbdd71bb639321d04e621fac9aeaaed30ddd0a042`.
Core dual tests 5/5, prior one/multi-bound 4/4; complete executable actual
main run and strict WBC report 0 unresolved / 0 skipped. For the CLI test
runner, copy the fixture to a scratch root and replace only its `fn main()`
entry with an `@Test fn ExplicitAndInferredDualNominalBounds()` entry; body
and imported modules unchanged. Strict ownership 0 diagnostics; source
VM/WBC/native 1/1 each (0 unsupported), adjacent existing multi-bound
WBC 1/1. Actual wrongly swapped ignored class was accepted by the raw
archive framing/register verifier, then rejected at the invoked private
boundary with E_GENERIC_BOUND_ARGUMENT. Native AOT object test 1/1
emitted all four specialized symbols with Compilation scope (Local)
on the immediately prior compiler; final incremental source correction
only excludes checker-certified non-executable templates from the WBC
build report. No Linux/Windows execution or whole generics signoff.


## Private wide POD direct-copy specialization

Ordinary source templates such as `Identity<T>(value:T)->T`,
`Select<T>(left:T,right:T,useLeft:bool)->T` and
`Keep<T,U>(value:T,ignored:U)->T` can specialize on existing concrete
module-private flat wide POD records (natural layout 20–32 bytes). The
checked body must directly return a bare argument or select such an argument
by a certified boolean branch; no forwarding, recursive calls, mutation,
arbitrary expressions over the wide value, generic record declaration,
container, mixed owned-reference/string slot, async or exported concrete
wide-call ABI. One or two ordered slots may contain eligible concrete wide
POD or exact primitive scalar values. Explicit qualified type arguments
and inferred arguments share the exact tuple cache and existing budget.

The generated private instance is independently checked against its original
template and exact substituted signature before admission to the existing
section21 wide ABI. WBC verifies the sealed nominal TypeHandle even when
the argument is unused; equal display names and physical layout/hash are
not sufficient. VM/native retain by-value copies, and native uses the
existing aligned callee copy/hidden caller-owned sret without public C ABI
changes or generic boxing claims outside the verified direct-copy case.

Exact Mac Wang 1.0.10 combined candidate compiler SHA-256
`01ddb5812e38d58660df8bfbfe684ed53042df8cbb119528676e668b5da8a987`.
Core wide generic 4/4, prior private-wide 4/4 and specialization 23/23;
native AOT object test 1/1 (five Compilation-local instances, four private
sret, one ordinary scalar-result instance, no host metadata). Actual
[fixture](../tests/fixtures/WidePodGeneric/Main.wang) strict ownership
zero diagnostics, VM/WBC/native each 1/1, unsupported zero. The full
executable has zero unresolved or skipped specialization templates.
The core fixture also exercises 32 repeated calls without growing record
handle count and an actual forged same-layout other-module specialization
target, rejected at its private wide boundary. No Linux/Windows execution or
whole generic/layout P0 signoff in this stage.

中文：已有具体私有 20–32B 平坦 POD 支持认证的 Identity/Select/Keep
一至两个有序泛型槽，显式/推断共用缓存；仅直接值复制/布尔选择，
禁止复杂泛型、递归、拥有型引用、泛型结构布局及公开 ABI。实际
三后端通过，保留 section21 精确标称和 native 局部 sret。
