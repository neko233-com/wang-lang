# Scoped capturing callables (borrowed creator frame)

These are real capturing callables, distinct from both the inferred local scalar expression closure and the non-capturing [named function delegate](runtime-scalar-delegate.md). The separate `closure() -> scalar` type intentionally denotes a borrowed creator-frame environment, not general owning `fn`.

```wang
fn apply(operation: closure() -> int64) -> int64 {
    return operation();
}
fn Calculate(value: int64) -> int64 {
    var bias: int64 = 7;
    const snapshot: closure() -> int64 = () => value + bias;
    bias = 99;
    return apply(snapshot) + snapshot();
}
```

`Calculate(10)` is 34. The captures are immutable snapshots from creation, not live references. The expression runs only when the callable is invoked. A private synchronous helper may invoke the callable repeatedly or forward it to another exact typed private synchronous helper, but cannot return it. Existing PascalCase automatic public-export convention means private helper names are lowerCamel (and not `pub`); ordinary public scalar APIs remain PascalCase.

## Exact initial scope

- Explicit immutable `const` binding with a zero-argument lambda in the direct top-level body of an ordinary synchronous free function. One through four distinct lexical bool/numeric scalar captures; exact primitive bool or signed/unsigned integer or binary32/binary64 scalar return (not void).
- The expression is bounded to 128 syntax nodes consisting of scalar literals, captures, pure unary/binary operations and explicit scalar casts. No arbitrary calls or capturing another callable, owned object or reference.
- At most four static creation sites per creator activation. Creation inside loops or nested blocks, mutable/rebound callable binding, arbitrary copies, public/external/FFI, method/generic/async/effect signatures, returning or throwing the callable, globals, containers, fields, Any, task transport and suspension are outside this lane. Existing supported named delegates and inferred directly invoked scalar snapshot closures remain separate.
- The language checker rejects erasure and unsupported lifetime shapes; source uses an actual internal scoped snapshot value and real hidden thunk function. No public host invocation with scoped callable types. Old host/initializer/Win64 stock-root proofs do not reinterpret the opaque dynamic call.

## Backend implementation

Native AOT materializes a creator-frame 40-byte aligned environment: one generated native thunk pointer, then four eight-byte capture slots. The creator writes snapshots of exact scalar types, initializes unused space, and passes the environment pointer only within checked private synchronous calls. The actual native indirect call uses an environment-pointer signature and exact scalar return; the generated thunk loads the captured scalar lanes and calls the checked hidden pure function. This is not static expression expansion or a source interpreter fallback. The direct native path does not expose a host trampoline. The separate native-WBC slab compiler explicitly refuses these opcodes.

WBC append-only `MakeScopedCallable` 114 and `CallScopedCallable` 115 create and dispatch private generational handles. The closure's nominal pinned image/thunk, capture width/signedness and exact result descriptor are checked. The distinct TypeRef17 and AbiType5 carry the exact borrowed signature; required section20 `wang.scoped-callable/1` marks images with the feature. Wrong descriptor/target, named delegate masquerading as a closure, malformed capture words, public exports, missing feature marker and mismatched physical register signature reject. The creator frame owns a maximum of four private closure slots; borrowed helper calls validate the real handle before entry. Normal return and unwind release and invalidate handles, even attempted forged escapes. No ordinary host-value resolution, global storage, suspension or raw host trampoline for these handles. This does not make an arbitrary unsigned bytecode image authentic; capability and publisher verification remain separate.

No broad no-allocation claim: the native environment uses frame storage, while the source VM and WBC host maintain bounded internal capture objects/slots. General owning/copyable escaping closures and asynchronous closure transport require a separately designed ownership ABI.

## 中文概要

显式 `closure() -> int64` 是创建函数栈帧拥有的借用型捕获闭包，区别于无捕获 `fn` 委托和旧的仅局部展开快照闭包。最多四个具体标量快照、零实参、一项标量返回；允许通过私有同步函数参数传递、重复调用和同步转发，不允许返回闭包、存储全局/聚合/Any、异步任务或跨挂起。native 真实环境指针+有类型 thunk，WBC 私有代际句柄+精确描述符+必选 section20，退出创建帧/异常清理并使句柄失效。初始只允许每函数顶层不变声明、最多四个创建点；不要把它理解为通用一等拥有型闭包。


## Exact incremental verification (Mac)

Frozen compiler SHA-256 `87b2e873fc9286d167cb3f1a491cc26bb6ae216989e3d7207ea7af3a5199e656`. The same `tests/ScopedCallableBoundary.test.wang` passed strict single-owner checking and actual VM, WBC and direct native execution 1/1 each (unsupported 0), including immutable snapshots after mutation, repeated private calls/forwarding, exact wide integer arithmetic, bool and binary32 negative-zero bits. Runtime capture evaluation is deferred to real thunk invocation.

- `scoped_callable_boundary` 3/3: actual source/WBC, repeated 64 creator calls with no growing handle count, lifetime negatives, wrong valid return-signature thunk in a same-Ref argument refused before entry, wrong named target rejected, noncanonical narrow captured bits rejected, forged raw Ref return refused with no accumulation, required section20 removed/rehashed refused.
- Core `--lib scoped_callable` 2/2: exact descriptor, private creator frame cap4, foreign kind/wrong signature, nested borrow, attempted global/suspend rejection, unwind cleanup and stale generation after slot reuse.
- Adjacent old `scoped_scalar_closure` 3/3, `typed_delegate_boundary` 3/3, CLI exact closure AST query 1/1, diagnostic registry 4/4. Old inferred local and typed named delegate contracts remain tested independently.

Linux/Windows and general owning closures are not claimed in this stage. No GitHub Actions; bounded scratch removed.

本机定向验收：core 3/3、私有帧与描述符 2/2、相邻两组 6/6，CLI AST/诊断 5/5；strict VM/WBC/native 各 1/1、unsupported=0。实际 64 次创建/退出句柄数不增长，错误签名、伪造返回/非规范捕获、缺失标记、四槽上限和跨挂起拒绝已验证。Linux/Windows 及通用拥有型闭包仍独立。


### Wang 1.0.10 exact follow-up

The original compiler receipt above preceded the separately merged Wang 1.0.10 integration; it was not an exact post-merge candidate. The merged scoped tests were independently rerun with frozen SHA-256 `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df` (core9 + private2, strict VM/WBC/native1/1 each). The next focused correction uses SHA-256 `433ffe0c37a1d43189145746bbfb9574059799c911e056273d65826657e774c3`:

- AOT actual object symbol test1/1: typed private named-delegate helper, borrowed callable helper, generated scalar capture thunk and native environment thunk use object-local Compilation linkage; ordinary public scalar API remains linked and private callable helpers have no hybrid host entry.
- WBC actual suspension dispatch now invokes the lifetime guard before retention. A verified hostile test runs real handle creation then injects a synthetic suspend outcome through bytecode CallNative dispatch; the interpreter refuses that suspension, unwinds the creator frame, invalidates the handle and reclaims every slot. This is a synthetic hostile host outcome, not a claim about actual concurrent scheduler parking. Scalar returns avoid the closure-escape host check; only Ref return/throw and suspension need it. Core callable unit3/3.
- Scoped integration3/3 + typed named-delegate integration3/3, including a forged renamed ordinary method with contradictory program-name mirror refused. Exact final strict scoped fixture passes VM/WBC/native1/1 each (unsupported0), ownership okay. No broad platform or P0-domain claim.

1.0.10 合并后的独立复验通过；随后修复对象符号实际局部链接及 WBC 执行路径的挂起守卫。真实私有句柄创建后注入伪造挂起结果，实际字节码调度拒绝并清理创建帧，旧句柄失效；不是并发调度器真实挂起的性能证明。最终 core callable3/3、AOT 对象符号1/1、相邻集成6/6、strict VM/WBC/native 各1/1。

For explicit owning scalar snapshots that can return through a private factory, see [owned closure](owned-callable.md). This is a distinct lifetime mode; the borrowed creator-frame contract above has not changed.
