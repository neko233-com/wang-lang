# SIMD portable recheck and actual Win64 receipt

Five existing standalone SIMD main probes now satisfy strict ownership. The canonical float32, raw bits and lane permutation fixtures use explicit `var bytes` for in-place little-endian word writes. The float and integer tail probes use a separate fresh owned marker buffer for eager argument order; direct operations on the original source/destination independently verify value detachment, exact same-owner bytes, zero-filled inactive lanes and preserved sentinel/guard bytes. No borrowed buffer is returned, no destination is silently copied, and the original expected output/assertions remain. The previous five sources were strictly rejected by `E_BORROW_WRITE` (both tails also `E_BORROW_ESCAPE`).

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

**Hosted native real blocker:** same Mac compiler reports **0 passed, 5 explicit unsupported**. `crates/wang-aot/src/simd.rs` admission of tail, canonical arithmetic, raw bits, lane permutation and integer word operations requires `self_link_win64`; this excludes required Linux x64 hosted native as well. The separate hosted-refusal run checked all five expected failures; no fallback or pass. The final contract matrix moves this domain to implementation-gap pending actual hosted native implementation, platform-specific exact ABI/ownership/range/trap/lane validation and Linux x64 execution. Do not remove guards wholesale or claim SIMD production-wide parity.

中文：五个历史 SIMD main 夹具已修复严格所有权，真实 Mac source VM/WBC 各 5/5、NEKO233 原生 PE 5/5 逐字节一致（再生 PE 哈希一致），但 Mac hosted native 明确 0 通过/5 不支持。Linux x64 同一 Win64-only guard，因此 SIMD 目前是实施缺口，不是完成契约；最终同候选双平台证据未签收。
