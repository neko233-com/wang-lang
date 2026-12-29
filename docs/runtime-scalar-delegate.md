# Runtime-selected named scalar delegates

This is an inferred, local-only function value. It is a genuine runtime-selected named function, not a compile-time substitution of an immutable alias and not a capturing closure.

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
- No extraction into `Any`, aggregate/global storage, equality/serialization, async tasks, public function-type parameter/return grammar, cross-ABI/FFI dispatch, or captured/mutable environments. Compiler rejects these local escapes rather than modeling them as general delegates. The existing direct immutable named-reference callback path remains unchanged.
- Stable diagnostics: `E_DELEGATE_SIGNATURE`, `E_DELEGATE_TARGET`, `E_DELEGATE_CONTEXT`, `E_DELEGATE_ESCAPE`.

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

这是普通同步自由函数内真实运行期选择的具名标量委托：`var selected = Add; if (flag) { selected = Subtract; } const copy = selected; copy(...)`。赋值要求完全相同的签名，复制保留当时选择的目标，不跟随其他变量之后重新绑定。最多四个 bool/定宽有符号和无符号整数/float32/float64 实参，返回一个标量或 void；暂不允许跨函数委托参数/返回、全局/容器/Any 逃逸、匿名捕获、任务、外部 ABI 或效应注解证明。WBC 使用私有代际句柄和精确签名的新指令，拒绝旧裸方法序号、错类型、旧代与不规范窄值；native 真实函数地址和有类型间接调用。Mac strict/VM/WBC/native 实跑全部定向通过；Linux/Windows 与一般一等闭包仍是独立门禁。
