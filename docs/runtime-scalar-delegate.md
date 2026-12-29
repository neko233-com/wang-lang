# Runtime-selected named scalar delegates

This is a checked function value with an inferred lexical lane and an explicit private synchronous parameter/return lane. It is a genuine runtime-selected named function, not a compile-time substitution of an immutable alias and not a capturing closure.

```wang
fn Add(left: int32, right: int32) -> int32 { return left + right; }
fn Subtract(left: int32, right: int32) -> int32 { return left - right; }

fn Compute(subtract: bool) -> int32 {
    var selected = Add;
    if (subtract) { selected = Subtract; }
    const saved = selected;
    selected = Add;
    return saved(10, 3);
}
```

`Compute(true)` returns 7, and `Compute(false)` returns 13. A copied delegate preserves the selected function value, independently of subsequent assignment to another local. A call evaluates its target and then its arguments in source order. Reassignment requires the exact same signature, not merely equal register width.

## Supported contract

- Inferred mutable local initialized from a concrete named synchronous free Wang function, with direct local copies (`const` or `var`), reassignment and direct calls. Ordinary free synchronous functions and `@Test` bodies are supported; effect/async/foreign contexts are deliberately excluded.
- Zero through four primitive scalar parameters: `bool`, `int8/16/32/64`, `uint8/16/32/64`, `float32/64`; one primitive scalar or `void` return. No `take`/`var` parameters, generic instances or captured state.
- No extraction into `Any`, aggregate/global storage, equality/serialization, async tasks, public function-type parameter/return ABI, cross-ABI/FFI dispatch, or captured/mutable environments. Compiler rejects these local escapes rather than modeling them as general delegates. The existing direct immutable named-reference callback path remains unchanged.
- Stable diagnostics: `E_DELEGATE_ABI`, `E_DELEGATE_SIGNATURE`, `E_DELEGATE_TARGET`, `E_DELEGATE_CONTEXT`, `E_DELEGATE_ESCAPE`.

## Backend boundary

Source VM resolves the actual selected named function in the checked source program and checks the exact scalar signature. Native Cranelift materializes the real function address and uses a typed indirect call with the platform's 64-bit pointer ABI. The scalar register CFG's unrelated closed-terminal optimization deliberately declines delegate operations; native compilation remains native, not a VM fallback.

WBC append-only opcodes 112 (`MakeDelegate`) and 113 (`CallDelegate`) are independent from the legacy raw `MakeFn`/`CallIndirect` mechanism. A private generational host slot is interned per pinned image namespace and method target. Creation checks the concrete code target, program/module owner and exact scalar method types/ABI. Dispatch validates the canonical 23-bit primitive signature and pinned generation, then enters the local bytecode through the existing checked recursive execution/unwind path. A raw method ordinal, an unrelated host reference, a stale token, a mismatched signature or unknown code target cannot be used as a typed delegate. Argument/result admission checks canonical narrow, Boolean and widened binary32 words before/after a dynamic call; signedness remains in the descriptor even when two physical register types agree. Generic host lookup does not expose the private delegate as a source value. Repeated calls may reuse the current-generation slot; archived generation drain removes stale delegate slots. This is not a general malformed-bytecode security certification, new C ABI, or a no-allocation performance claim. In particular `@NoAlloc` is not certified for arbitrary selected targets.

## Actual focused verification

Mac arm64, frozen compiler SHA-256 `2aa7241d357f2ec864f8c900bb209034dd761345bdf282c3cfbff1259511ee73`:

- `cargo test --locked -j1 -p wang-core --test runtime_scalar_delegate`: 4/4. Actual source and WBC branch/copy/dispatch, exact checker refusals, malformed descriptor and creation target rejected before publication, real forged noncanonical narrow argument and result rejected after a structurally typed image loads, repeated 64 calls stable handle count and old generation drain.
- `cargo test --locked -j1 -p wang-core --lib delegate`: 2/2, descriptor width/signedness canonical encoding and private handle/raw ordinal/wrong-signature/stale generation/cache/release proof. The canonical argument/result follow-up is covered by the final 4/4 integration above.
- `wang check --ownership tests/RuntimeScalarDelegate.test.wang`: passed, strict single-owner check.
- `wang test --strict -j1 tests/RuntimeScalarDelegate.test.wang`: VM 2/2; the same fixture with `--wbc` 2/2 (unsupported 0) and `--native` 2/2 (unsupported 0), covering every admitted scalar lane, unsigned and signed extremes, binary32 negative zero/quiet NaN bits, void, four exact operands and actual runtime selection.

Linux x64 and Windows were not run for this stage; no platform-wide acceptance, general first-class function parameter/return ABI or full closure support is claimed. No GitHub Actions used. Small per-test native scratch was removed.

## 中文概要

这是普通同步自由函数内真实运行期选择的具名标量委托：`var selected = Add; if (flag) { selected = Subtract; } const copy = selected; copy(...)`。赋值要求完全相同的签名，复制保留当时选择的目标，不跟随其他变量之后重新绑定。最多四个 bool/定宽有符号和无符号整数/float32/float64 实参，返回一个标量或 void；局部推断范围不允许未声明的跨函数委托参数/返回；显式私有同步 ABI 见下文。仍不允许全局/容器/Any 逃逸、匿名捕获、任务、外部 ABI 或效应注解证明。WBC 使用私有代际句柄和精确签名的新指令，拒绝旧裸方法序号、错类型、旧代与不规范窄值；native 真实函数地址和有类型间接调用。Mac strict/VM/WBC/native 实跑全部定向通过；Linux/Windows 与一般一等闭包仍是独立门禁。


## Explicit internal function types

```wang
fn Increment(value: int32) -> int32 { return value + 1; }
fn Decrement(value: int32) -> int32 { return value - 1; }

fn select(up: bool) -> fn(int32) -> int32 {
    if (up) { return Increment; }
    return Decrement;
}
fn apply(operation: fn(int32) -> int32, value: int32) -> int32 {
    return operation(value);
}
fn Compute(up: bool) -> int32 {
    const operation: fn(int32) -> int32 = select(up);
    return apply(operation, 10);
}
```

The explicit grammar is `fn(<ordered scalar types>) -> <scalar or void>`; zero through four exact primitive parameters. Both arrow and return type are required. Typed delegate locals and parameters preserve actual selected function identity, including direct named arguments, returned delegates and copies. A private helper may accept and return these types; other parameters and return values must be primitive scalars or void as appropriate. Wang normally exports PascalCase free-function names, so use lowerCamel private helper names (without `pub`) for this internal lane while keeping ordinary public PascalCase APIs unchanged.

The compiler rejects exported, extern/FFI, method, generic, async, effect-annotated and ownership-changing delegate signatures. No nesting inside other delegates, containers, fields, globals, unknown captures, erased Any, or native slab/host boundary. Source VM checks the direct call before entry and validates any function return. WBC uses semantic TypeRef tag16/AbiType tag4 carrying the exact descriptor, distinct from untyped Ref and included in method identity. Required section19 `wang.delegate.abi/1` fails closed when missing, invalid or unexpected; prior local-only images still omit it. The loader rejects invalid descriptors, host exports, code aliasing, malformed code signatures, non-private methods and native slabs. Each checked direct call validates the actual pinned delegate before body execution, including an ignored parameter, and validates a returned delegate before the caller can consume it. Direct native AOT uses its internal typed function address ABI; it exposes no new host trampoline.

中文：支持显式 `fn(int32) -> int32` 变量、私有普通同步自由函数参数和返回值；参数签名精确比较，不是裸 Ref 或仅按宽度比较。按现有可见性规则，大驼峰函数默认公开，因此这类私有辅助函数使用小驼峰且不写 pub，公开业务 API 仍保持大驼峰。依旧不提供公共宿主/FFI、聚合存储、任务/捕获闭包或通用函数类型嵌套。WBC section19 必选标记和实际代际句柄签名检查防止错误 ABI 值进入函数体或返回给调用方。


### Exact incremental verification (Mac)

Compiler SHA-256 `a8fc3a07379ba3a10f11ef987bf60c45a7c3ac60bcbd9b97c313472514d9b536`. `typed_delegate_boundary` 3/3 (actual source and WBC, ignored-argument and returned wrong-signature forged image refused, missing required marker refused, negative syntax/boundaries); previous `runtime_scalar_delegate` 4/4. CLI references 5/5, explicit function AST and reference traversal 2/2, explain registry 4/4 including corrected existing Win64 registry ordering/snapshot. `wang check --ownership tests/TypedDelegateBoundary.test.wang` passed; same strict fixture actual VM/WBC/native 1/1 each, unsupported 0, including bool, numeric and void callable selection, copy, direct named argument and assignment. No full regression or Linux/Windows execution for this stage. Owned native scratch removed; no GitHub Actions.

本阶段本机 strict VM/WBC/native 各 1/1，core 3/3 + 上阶段 4/4，引用查询 5/5、显式类型 AST/引用 2/2、诊断 registry 4/4。伪造同一物理 Ref 但不同精确签名在进入被调函数（即使忽略参数）或返回后即被拒绝。Linux/Windows 和完整闭包契约仍未验收。

Native linkage follow-up (Wang 1.0.10): exact object-symbol test proves private typed delegate and scoped callable helpers use Compilation-local linkage; ordinary public scalar symbols remain externally linked, and internal callable signatures have no hybrid host metadata. See [scoped callable receipt](scoped-callable.md).
