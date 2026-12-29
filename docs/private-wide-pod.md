# Private wide POD by-value calls

The existing naturally aligned 20–32-byte local record lane now has a separate private ordinary synchronous call boundary. It does not enlarge the small 16-byte register aggregate or the public C/host ABI.

```wang
struct WideAligned {
    head: int32;
    signed: int64;
    scalar: float32;
    unsigned: uint64;
}
fn change(value: WideAligned, head: int32) -> WideAligned {
    return new WideAligned {
        head: head, signed: value.signed,
        scalar: value.scalar, unsigned: value.unsigned
    };
}
fn Demo() -> int32 {
    const original = new WideAligned {
        head: 3, signed: 9007199254740993,
        scalar: -0.0, unsigned: 18446744073709551615
    };
    const result = change(original, 7);
    AssertEq(original.head, 3);
    return result.head;
}
```

Wide value records keep the earlier exact flat layout constraints: 3–8 declared `int32`, `uint32`, `float32`, `int64`, `uint64` fields, natural alignment 4/8, total size 20–32 bytes including zero padding, no partial 64-bit writes or unsealed reads. Declaring type and private helper are module-local; PascalCase functions remain publicly visible by existing convention, so use lowerCamel helper names without `pub`. Private ordinary function parameters and returns may mix wide POD and exact primitive scalars/void. Public methods/exports, externs, FFI/native slabs, async/task transport, uncertified generic/annotated/move or mutable-borrow signatures, class fields/globals, arrays/nesting/containers and Any remain outside this scope.

## Native ABI

The ordinary authored public API is unchanged. Private wide functions have Compilation-local object linkage and no host hybrid trampoline metadata. A wide argument is represented by a checked caller storage address; the callee copies all authenticated words into an independent aligned frame slot on entry. A wide return uses a private hidden **caller-owned result pointer** before normal arguments; the callee copies the exact layout into that caller slot and returns void in the physical signature, rather than returning an address into its dead stack frame. Multiple arguments, forwarding and branch returns preserve by-value semantics. A narrow scalar result retains its normal ABI. Closed terminal scalar register lowering does not silently reinterpret the private pointer ABI.

## WBC ABI

A compact distinct AbiType tag6 stores a nominal TypeHandle only. The ordinary ABI enum is not expanded with a per-parameter hash. The required canonical section21 `wang.private-wide-pod/1` contains only private-wide boundary rows (method handle, ordered argument position or return, nominal TypeHandle, logical size, alignment and **full 32-byte TypeDef layout hash**). Decoder derives the expected table from validated image metadata and compares exact bytes, rejecting missing, unexpected, reordered, duplicated or rehashed incorrect descriptors. Underlying register remains Ref; exact nominal TypeDef and pinned image namespace are checked at runtime, not equal layout alone.

The WBC callee frame creates independent copies of sealed records after checking exact layout hash, initialized/required/pair masks and zero padding. Wide returns are checked and copied then transferred to the caller's owner frame, while all creator/callee temporary record handles are reclaimed on return or unwind. Raw host calls, erased/public return or throw, foreign namespace, generic builtin/field/global or task escape fail closed. Existing immutable local copy/replace behavior remains separate; no general mutable reference carrier or whole-program allocation claim. Source VM clones its boxed wide value record through checked direct calls; raw host entry is rejected.

## 中文概要

20–32 字节自然对齐平坦 POD 现在支持私有普通同步函数值传参和返回。native 形参入栈完整复制，隐藏 caller-owned sret 返回槽（绝不返回被调函数栈地址），私有符号局部链接；WBC 采用紧凑名义 TypeHandle 及独立 section21 全 layout hash 描述，不膨胀所有普通 ABI 类型，实际检查名义、镜像命名空间、完整初始化和零填充然后复制，退出帧清理临时句柄。公开/C/FFI、异步、聚合/嵌套、未获认证的泛型、Any 和拥有型非 POD 布局仍不属于该范围。


## Exact incremental verification (Mac Wang 1.0.10)

Compiler SHA-256 `a1328de48dcd4c51c6f87209a465bf51164716efdd946f1a4349d5e68509e71b`; the actual `tests/PrivateWideRecordBoundary.test.wang` strict ownership check and source VM/WBC/native each 1/1 pass (unsupported 0). Covers 24/32B naturally aligned layouts, signed 64-bit minimum, maximum uint64, exact float32 negative-zero bits, copied original preserved after mutation, two-input conditional returns and scalar mixed result. Native initial verifier rejected the default cancel edge after adding sret; corrected that edge to return physical void with preinitialized caller storage, with no fallback to VM.

Core `private_wide_record_boundary` 4/4 (actual source/WBC, 64 repeated calls no growing handle count, old public/async/nested boundary negatives, forged same-layout wrong nominal ignored argument and wrong nominal return rejected, rehashed bad layout-hash row and missing section21 refused). Adjacent wide-local4/4 and explicit generic2/2. Private unit2/2 proves compact enum stays exactly **12 bytes, alignment 4**, equal to the old ABI shape, and actual WBC private call rejects unsealed record and foreign pinned image namespace before body, accepts sealed value, reclaims callee copies. Nominal lookup maps avoid repeated scans of large type inventories; the full side table is proportional only to private wide boundary rows.

No Linux or Windows execution in this stage; previous focused wide local platform evidence is not a current private-call or whole-P0 signoff. Owned native scratch removed; no GitHub Actions.

本机 1.0.10：新功能 core4/4 + 相邻6/6 + 私有单元2/2；严格 VM/WBC/native 各1/1，unsupported=0。普通 AbiType 大小保持 12 字节/对齐4。错误名义、未完整初始化、外镜像引用和伪造哈希 side table 实际拒绝，64 次调用句柄数不增长。native 修正 sret 的失败边物理返回 void 后通过。其他平台及完整布局 P0 仍独立。


Native object proof 1/1 verifies actual private wide helper symbols have Compilation-local scope and no hybrid host metadata, while a public scalar wrapper remains externally linked. Cranelift signature inspection checks two pointer parameters for one wide return plus one wide input (caller-owned sret first), zero physical return registers, and ordinary single scalar result for the wide-input observer.

The exact CLI above was built immediately before separately authored disjoint optional SIMD runtime commit `6d30e52bc69375ad34903e4e84962565f2488b39` appeared in local main. The targeted private-wide receipt is preserved, but it is not an exact common candidate after that external runtime change; a coordinated current-source rebuild and affected-gate verification are required before broader release signoff.

### Current merged 1.0.10 recheck

After the adjacent independent runtime SIMD-detection commit `6d30e52b` and private wide source commit `3798858b`, the current bounded binary-publication candidate was rebuilt with locked offline Cargo. Exact compiler SHA-256 `7866ae4d622d03709cd6bd9e8bd48910adbb2f0e8e8f006fbd7a86b84d1d3578`: private/old wide/generic core 10/10, private ABI/forged guards 2/2, AOT local-only object symbol test 1/1; actual checked Wang fixture source VM, executable WBC and ordinary native each 1/1, zero unsupported. The adjacent optional SIMD controls were also checked: core SIMD byte tests 4/4 and the POSIX native C SIMD/scalar fallback fixture 1/1. This scoped current-source receipt supersedes the prior pre-merge compiler ambiguity; no broader platform or P0 signoff.


### Certified private wide generic copies

Existing concrete private flat wide records may now be passed through a certified direct-copy generic function instance. Generic record declarations/layouts remain unsupported. See [wide-copy specialization](specialized-scalar-generics.md#private-wide-pod-direct-copy-specialization) for the exact shape, verification and limitations. The private section21 nominal boundary, callee copy and native hidden sret are unchanged; generic source templates do not become executable public wide symbols.

## Certified nested private POD trees

Use explicit contextual `private struct` for PascalCase private types:

```wang
private struct Coord {
    x: int64;
    y: float32;
}
private struct Pose {
    tag: int32;
    pos: Coord;
    flags: uint32;
}
fn copyPose(value: Pose) -> Pose {
    return new Pose { tag: value.tag + 1, pos: value.pos, flags: value.flags };
}
```

Existing implicit public PascalCase declarations stay public; ordinary `private` identifiers stay identifiers. A certified private nested tree contains only concrete, annotation-free scalar POD records and exact nominal child records, naturally aligned at 4 or 8 bytes, total root/child storage at most 32 bytes and nesting at most 16 levels. The existing narrow vector layout and flat wide carrier remain unchanged outside certified trees. All certified descendants remain module-private; ordinary synchronous private scalar/POD parameter/return calls are admitted, including narrow child values. Unrelated record/array, class/global/generic/Any, external/public, task/async and owning/ref carrier boundaries remain refused. The private type modifier applies to structs only.

The source VM and native carrier copy exact embedded values, including child tail/internal zero padding; native narrow child remains I32X4, wider child uses independent aligned local stack storage and caller-owned private sret where required. Field projection copies a child, never an interior stack pointer. Native private tree methods use local linkage even if only a narrow certified child crosses the boundary.

WBC recursively recomputes a checked DAG and scalar required/pair masks using exact TypeHandle edges and validated TypeDef layouts. Required section33 `wang.private-pod-tree/1` binds all certified descendants (including narrow) to full layout hash, natural size/alignment, exact payload/pair mask and child edge. Section21 retains its existing format for private call boundaries. Each certified descendant uses sealed frame-owned storage with pinned image namespace; unsealed, raw equal-size, wrong nominal, expired/foreign, duplicate initialization, partial pair and invalid padding or graph descriptors reject before a child copy. Untouched ordinary narrow records and flat old images keep their existing wire paths. Section33 is not a signature/authenticity assertion.

**Scoped actual receipt:** exact compiler SHA-256 `f42dc6e66451d2ae592d8ab0e88e2d83278db11f7091ba67b1069b03e6845b33`. Earlier exact compiler454d33da rejected the same module-private nested 32B layout at 16B; now PascalCase explicit-private [Pose/Scene fixture](../tests/PrivatePodTree.test.wang) strict Mac arm64 CWANG=0 source VM/WBC/stock native each 1/1, no unsupported or skip. Actual nested wide child Mid24 in Scene32, narrow Coord16 in Pose32, signed minimum, u32 maximum, float32 negative zero, declaration-order initialization, whole-value independence and private child call. CLI layout Pose32 align8 offsets 0/8/24 and AST private/public flags verified. Core3/3 (scope/bounds/parser formatter, real wrong-nominal forged field and uninitialized child, required section33 rehashed/missing rejection, 64 repeated exports no live-handle growth), raw/unsealed child and padding unit1/1, adjacent existing flat wide core8/8 and existing wide verifier units3/3, old narrow nested strict WBC1/1. No C or embedded native runtime assets changed. Linux/Windows common frozen proof and general larger/public/owned fixed-array layout contracts remain separate.

中文：`private struct Coord` 保留 PascalCase 拼写并明确模块私有；公共 PascalCase 规则不变。递归 POD 私有值树按自然布局最多 32 字节、最多 16 层，子字段按名义及精确形状复制，保留零填充及整值语义。WBC 新 section33 验证树中所有类型并使用 sealed frame 私有载体，不是公开 ABI 或一般 owned/数组/异步保证。
