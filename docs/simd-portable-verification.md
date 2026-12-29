# SIMD portable recheck and actual Win64 receipt

Five existing standalone SIMD main probes now satisfy strict ownership. The canonical float32, raw bits and lane permutation fixtures use explicit `var bytes` for in-place little-endian word writes. The float and integer tail probes use a separate fresh owned marker buffer for eager argument order; direct operations on the original source/destination independently verify value detachment, exact same-owner bytes, zero-filled inactive lanes and preserved sentinel/guard bytes. No borrowed buffer is returned, no destination is silently copied, and the original expected output/assertions remain. The previous five sources were strictly rejected by `E_BORROW_WRITE` (both tails also `E_BORROW_ESCAPE`).

## Optional byte-scan acceleration

This switch applies to builds from main after 1.0.10. Byte search and UTF-8 counting automatically select supported SIMD paths. Set `WANG_SIMD=off` before starting the VM or a newly built hosted native program to use scalar loops. A new process with the variable unset or set to `auto` restores capability detection. `on`, `true`, `yes`, and `1` also request automatic detection. Unknown settings select scalar code. The process caches its choice. A setting cannot enable instructions outside the target baseline and runtime CPU checks.

This policy covers optional runtime optimizations. Explicit `Simd.*` operations still use their declared backend contracts. Code intended for other targets needs a scalar implementation when their backend lacks the operation. BlackEngine applies the same opt-out to its optional decompression and texture upload loops.

## Reproduce

- POSIX: `python3 scripts/verify-simd-corpus.py --compiler /absolute/wang --compiler-sha256 EXACT_SHA256`. The harness copies the exact five bodies, changes only each main into a test entry, verifies strict and executes bounded VM/WBC/native groups. Complete WBC only; compare exact output and identity. Default requires native success, not an empty or unsupported test. The separate `--expect-limited-hosted` flag verifies the current known explicit native refusal, reports zero native passes and is not a native acceptance gate.
- Crossbuild exact tiny PE bundle: `python3 scripts/prepare-simd-win-proof.py --compiler /absolute/wang --compiler-sha256 EXACT_SHA256 --output /new/owned/bundle`. Generates five native PE artifacts and individual source-VM output/PE SHA-256 manifest, with own temporary cleanup. Crosslink is not execution.
- Actual Win64: `pwsh -NoProfile -File scripts/verify-simd-win-proof.ps1 -Bundle /transferred/bundle -ExpectedCompilerSha256 EXACT_SHA256`; independently verifies hashes, approved names/counts/size, bounded actual subprocess exits, and byte-for-byte stdout with first differing-byte diagnostic. No admin, desktop, installation or system registry changes.

## Scoped 2026-12-29 evidence

Exact compiler SHA-256 `c9920faadccf02bb16526f75d3e7483bac4bf053b89dbb042debaea0174c9652` (held-reader source stage 74698fc1; fresh Win64 Types object SHA-256 `7f58e327e90455ab2125d1b716ac6421458c222e5dfc3974e28366f9715e9e3f`). Mac arm64 strict checks, source VM5/5, WBC5/5 exact identities/outputs. On actual NEKO233 Windows x64, the five independently crosslinked default native PEs exited zero with exactly matching source output; the automated preparer reproduced all five PE hashes. Only synthetic files, 95,744 total executable bytes, owned scratch removed.

| Existing main fixture | Actual native PE bytes | Exact stdout bytes / SHA-256 | PE SHA-256 |
|---|---:|---|---|
| SimdFloat32Canonical | 18944 | 233 / 922462d4b125fe1e42c7feb44c63b377f1fdefe267cab93cde9f434f3514f6fc | aa195eab2e2f4c2bedc9505ff9347bfd5072ea3dd5f7016da178dc36012bd5c4 |
| SimdFloat32RawBits | 17408 | 84 / 95311e9204dda9f3f2c28af2a3303bff51cde40ac21ca975308e372fbae1423a | a7e5de76e047e9ad9af3b8d6000d55f174ea6ad4114ae9db7e1b18e0823a84b6 |
| SimdFloat32TailWindows | 22528 | 113 / 50b74ed391a81d9a756a282436c86df06daf82b05ed740a1f6ce03b0d7826948 | b10bc45cd432296bb568d7c77ff3e7e4c3898b8349f3a5331d75fff9aa3f86e4 |
| SimdInt32TailPackets | 18944 | 105 / f6e860f5fde1ab942ed92975baebe0634635ab8195d66b1782e6fcbade158c59 | 4780f018a6bef67d8f14ef9cd0545d363a5398d5d636e332ab04e618f75bb843 |
| SimdLanePermutation | 17920 | 111 / 844128b4e022549bdf0b8570cdd8ae3b9055d7bd8606f55acf4736f991afe63a | 256ee78b93d74fbcb6656b53f2918846d72c14c1dc443c200e4f378823962cd8 |

**Historical hosted native blocker (before hosted admission):** same Mac compiler reports **0 passed, 5 explicit unsupported**. `crates/wang-aot/src/simd.rs` admission of tail, canonical arithmetic, raw bits, lane permutation and integer word operations requires `self_link_win64`; this excludes required Linux x64 hosted native as well. The separate hosted-refusal run checked all five expected failures; no fallback or pass. The contract matrix initially moved this domain to implementation-gap pending actual hosted native implementation, platform-specific exact ABI/ownership/range/trap/lane validation and Linux x64 execution. Do not remove guards wholesale or claim SIMD production-wide parity.

中文：五个历史 SIMD main 夹具已修复严格所有权，真实 Mac source VM/WBC 各 5/5、NEKO233 原生 PE 5/5 逐字节一致（再生 PE 哈希一致），但 Mac hosted native 明确 0 通过/5 不支持。当时 Linux x64 同一 Win64-only guard，因此 SIMD 被判定为实施缺口，不是完成契约；最终同候选双平台证据未签收。


## Hosted native admission after merged 1.0.10

Exact merged 1.0.10 compiler `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df` admits existing checked packed SIMD128 register/tail lowering for ordinary synchronous hosted Linux x64 GNU/musl and little-endian Apple arm64 macOS with 64-bit pointers. Default Win64 unchanged; hosted Windows, Linux ARM64, Android/iOS, unknown targets and fallible task frames remain refused for extended operations. Exact type/operands/ownership and preflight checks remain: the tail path checks 64-bit byte header ABI, offset/count/length before payload access, zero-count never accesses payload. No new C ABI or fallback.

`cargo test --locked --offline -j1 -p wang-aot --lib hosted_extended_simd` **2/2** (exact target admission/refusal and object compilation/architecture Linux x64 GNU/musl, Apple arm64; not execution). Mac strict portable default gate adds int32 word bits/shifts and canonical sub/div special values: **source VM/WBC/native each 7/7** with identical stdout and zero unsupported. `scripts/verify-simd-tail-bounds.py` **8/8 per VM/WBC/native**, one zero-width success with sentinel unchanged and seven deliberate refusals (dynamic negative/excess count, negative/high/past-end offset, short int/float store); exact error identity and no continuation. Checker still rejects invalid literal count before execution. Earlier Win64 native5/5 above remains scoped to exact prior compiler.

Linux x64 musl cross-link only, all eight exact ELF64 AMD64 artifacts without PT_INTERP (20,778,944 bytes total, owned scratch removed); execution deferred due independent Kiri CI ~197% CPU:

- SimdFloat32Canonical: 2597400 bytes, `1f0ebf365df8d3e6ba428615c03b15d55d46a9e2974adaac0ae6e1d013767ef5`
- SimdFloat32RawBits: 2596360 bytes, `f7de09a64a040332eb0a51514e5bc5d72a304bbb928c8d4aae22b5e84c50ec20`
- SimdFloat32TailWindows: 2605968 bytes, `ba8ab46e78996297516e221385f65076bd2842ecc7cdb9b315bee560a8e40730`
- SimdInt32TailPackets: 2602848 bytes, `d538c527ebdeddc41232f7536458c3b4f5a9366e33066272172c700bf516c229`
- SimdLanePermutation: 2596856 bytes, `cd80054a209ebc3e1ca35555cf5469f9267785db8569b1554db14af3fa71b7a2`
- SimdInt32Words: 2584600 bytes, `faa42b4cba608cd695954f7ab2cf3c5155e283b20eafaea1e8bca318006ed431`
- SimdHostedCanonicalSpecials: 2590568 bytes, `8f59c4c62b4a6576ee1dc914519e2f9cc953fb7903b7e9bcb11da25b70894f1f`
- SimdTailBoundsProbe: 2604344 bytes, `9a13e42bdf449defe401d2b7c0dfe0d62dab0a857f410e1034e4d6c4b663b548`

SIMD is eligible for final recheck now that ordinary hosted implementation is present and actual Mac is green; Linux x64 native execution and same frozen Windows x64 recheck remain unsigned. No broad platform-wide performance/FFI/task claims.

中文：1.0.10 补齐 Linux x64 GNU/musl 和 Apple arm64 普通同步 hosted native SIMD，Win64 默认不变；Mac 三后端行为7/7、边界8/8 实跑一致；Linux x64 八个 ELF 仅结构链接通过、不宣称实跑（Kiri 正忙），SIMD 恢复可复审而非签收。
