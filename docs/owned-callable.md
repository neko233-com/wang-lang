# Owning scalar callable values

`owned closure() -> scalar` is an explicit, independently owned immutable
snapshot value. It is distinct from creator-frame borrowed
[`closure() -> scalar`](scoped-callable.md) and non-capturing
[`fn(...)->scalar`](runtime-scalar-delegate.md). A factory may return
the closure through a checked private ordinary call. The caller may copy
and replace its local value without changing the previous snapshot.

~~~wang
fn make(value: int64, bias: int64) -> owned closure() -> int64 {
    var current: int64 = value;
    const operation: owned closure() -> int64 = () => current + bias;
    current = 99;
    return operation;
}
fn apply(operation: owned closure() -> int64) -> int64 {
    return operation();
}
fn Demo() -> int64 {
    var operation: owned closure() -> int64 = make(10, 7);
    const old: owned closure() -> int64 = operation;
    operation = make(20, 3);
    return apply(old) + operation(); // 17 + 23
}
~~~

## Exact supported contract

- Zero arguments, one exact bool/numeric primitive result; capture one
  through four exact lexical bool/integer/float scalars by value at
  creation. Pure checked expression, at most 128 syntax nodes.
- A top-level explicitly typed local lambda in an ordinary synchronous
  free function, at most four creation sites per creator. Explicit
  typed local copies/assignments, private synchronous parameter and
  return boundaries, branch selection and repeat invocation; owning
  value operands outside loops (no per-iteration retained environment),
  at most 32 checked operand sites and four owning parameters per
  function. No mixing borrowed and owned callable boundary kinds.
- Captures are immutable. Changing a source local or reassigning a
  callable binding does not alter a prior value. No aggregate, Any,
  global, task, asynchronous, method, generic, external/FFI or host
  callable exposure, arbitrary capture references, recursive general
  closure type, implicit callable conversion or heap closure claim.

## Backend lifetime

Source VM uses an immutable reference-counted snapshot value, with
deterministic last-reference cleanup; existing borrowed callable
admission remains separate. Native AOT materializes the existing
40-byte, eight-byte-aligned environment (private thunk address plus four
8-byte scalar lanes) and copies it into independent caller/callee
storage. Owning callable return uses hidden caller-owned sret (physical
void result); no pointer to a dead creator stack, no public C ABI
change. The actual typed indirect thunk runs after factory return.

WBC reserves the owned bit in the exact callable TypeRef17/AbiType5
descriptor, with a separate verified `$wang-owned-callable$` thunk
prefix. Required section25 (`wang.owned-callable/1`) derives canonical
rows sorted by method ID, full ABI bytes, owner, flags, code and
thunk name; the old borrowed section20 remains required where relevant.
Old readers reject the new descriptor/section. A live handle belongs to
one pinned image and frame. Private owning arguments copy into the
callee frame; a valid return is copied and transferred into the caller
before creator cleanup. Local copies may refer to the same immutable
snapshot; overwriting a local never mutates that snapshot. Frames bound
owning values to 64 and reclaim them on return/unwind. Generic erased
builtin/native/virtual/indirect operations, global/field/aggregate/task
publication, throws and suspension are rejected for live private
callables. A malformed archive cannot substitute a borrowed handle for
an owned signature. This is exact admission, not a signature/authenticity
claim for arbitrary unsigned rewritten archives.

## Exact incremental receipt

Mac Wang 1.0.10 compiler SHA-256
`2dcb5f22773f6d4a134db167619eaa9b3b5f58f4fabc22b122f50b03136f3882`.
[Fixture](../tests/fixtures/OwnedScalarClosure/Main.wang) strict
ownership zero diagnostics; actual source VM/WBC/hosted native each 1/1,
unsupported 0. The factory returns after mutation of the original
capture, two distinct values are selected across a private branch,
copied and reassigned, then invoked after creator exit; exact uint64
maximum and binary64 negative-zero bits are preserved. The CLI AST
reports `owned_closure`; format/check preserves source; existing
builtin binary API JSON remains valid.

Core `owned_callable_boundary` 3/3 including 13 explicit unsupported
context refusals, 32 repeated archive calls with no growing handle count,
actual wrong lifetime descriptor, wrong thunk/arity and rehashed
missing/changed section25 rejection. Adjacent borrowed scoped and
typed named delegates 6/6. WBC private lifetime/foreign pinned
namespace unit1/1 checks independent return handle remains live while
the creator handle becomes stale, then parent cleanup makes it stale;
borrowed descriptor and foreign namespace rejected. Native object
symbol/signature test1/1 checks four owning returns use physical void
with hidden caller storage, private helpers and thunks are Local and
absent from host metadata. No Linux/Windows execution or full P0
IR/ownership signoff for this stage.

中文：`owned closure() -> 标量` 是独立拥有的不可变捕获值，
与借用创建帧的 `closure()` 及无捕获 `fn()` 委托区分。
允许私有同步工厂返回、显式值复制/替换及分支选择；
旧值仍可调用。native 固定40B对齐环境与隐藏调用方返回槽，
WBC 精确类型和镜像、创建帧清理、返回值所有权交接，source VM
确定性引用计数。只支持一至四个具体标量快照，不开放任意
引用捕获、容器/任务/全局/Any/FFI 或通用 heap closure。
