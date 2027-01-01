# Fixed offscreen Metal diagnostic, V1

This is a dormant maintainer-only Apple ARM64 reference implementation of the independent WGGB/1 and WGGF/1 packet contract. It is not linked by the ordinary build, is not an emitted Wang capability, and does not alter the existing WGDL/2D provider, signed assets, raw pointer permissions, stock ABI, or provider selector. Do not use this private C surface as general-purpose FFI.

## What the diagnostic exercises

- Explicit Metal fixed opaque, untextured position-morph profile only. No window, screen capture, user-directed shader, arbitrary native call, implicit backend fallback, or device permission change.
- Stable copies of bounded input packets are validated against the shared parser before upload or work submission. Resource generations, owner and frame sequence are checked independently. Geometry is uploaded once into immutable buffers; each frame supplies a bounded fixed affine palette.
- Fixed provider-owned shader computes position morph before skinning. A private RGBA8 target and actual completed command-buffer status precede publication of a tightly packed frame. The test uses a 33 x 17 odd-sized target, 256-byte staging pitch, 132 active bytes per row, and 2,244 packed bytes.
- One session is limited to eight live resources. The registry admits at most four sessions. Cross-thread operations refuse; a session abandoned by its owner can remain inaccessible and consume bounded registry capacity. No automatic owner-death recovery is claimed. Uncertain submitted work can quarantine the session until completion is observed; close may refuse busy. No forced retirement or general recovery guarantee is claimed.

## Maintainer actual evidence

At source readset `7b2ba29603b421fbc4f3cb30e55f7c1b86fb0882` plus the exact three new files, Apple clang 21 on the current Apple ARM64 Mac compiled the shared C parser and separate Objective-C ARC/blocks provider fixture. Compiler commands used C11, optimization O2, no fast math, Wall/Wextra/Werror, Foundation and Metal; the Objective-C link specified macOS 15.0. The C object used the current default deployment target 27.3, producing one linker warning about the newer object. This is evidence on the current Mac only, **not** proof of a macOS 15 minimum, an installed package, or cross-platform compatibility. A future compatibility build must align deployment targets and test the actual minimum.

Build and test returned 0. Actual test stderr was empty. The fixture checks the nonidentity joint affine mapping x → 2x + 1 so a local x=1, delta=2, weight=0.5 produces x=5 (not post-skin x=4); two actors exchange weights next frame. Independent sampled interior pixels and clear controls passed on both frames, with completed fences and two geometry uploads retained before and after the swap. It also exercises malformed input, unavailable profile/backend, foreign thread, stale generation and frame replay, cross-session resource rejection, bounded output and close. No induced GPU hang or owner death was executed.

| Actual artifact | Size | SHA-256 |
| --- | ---: | --- |
| Standalone test binary | 80,824 | a87b99cbcfbac2a0bede60fb35c54d1880c2ad5db83781f7649f49be7bc54b0f |
| Packed frame 1 | 2,244 | 71c9705ab05c5dce83069837854a1375b56fc24d85080d9137a2d0ddc120e979 |
| Packed frame 2 | 2,244 | 9edc05acb4537d83085f3cb752ba9a81ceb75a02707876a7466dbd76e874195b |
| Test stdout (including synthetic frame hex) | 9,125 | de2e93c9c7b44537301163a2c8c6d3b575722df4f4a0fc87476c7399d1aa1c36 |

Only owned temporary synthetic fixture data and build artifacts were used and removed. There is no product GPU claim: future typed lowering, independently signed provider assets, secure selection, minimum-system compatibility, native lifecycle proof, actual Windows hardware/WARP and Linux Vulkan runs remain separate gates.
