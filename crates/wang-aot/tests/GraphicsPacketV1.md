# Fixed graphics packet v1 — private provider validator

This directory's C fixture is a maintainer-only test of the independent WGGB/WGGF v1 parser. The public pure Wang packet/reference is [wang-gui/graphics](https://github.com/neko233-com/wang-gui/tree/e89a371e02153a1383de0dbe8b6c97b3a489c16c/graphics), validated separately on stock Wang 1.1.0. This C parser is deliberately not included in the default runtime, AOT build, old GUI provider, dispatcher or asset selector. It exposes no Wang callable, native service, OS handle or GPU path. It does not change old WGDL or any signed stock object.

## Custody and integration boundary

The provider (a later explicitly enabled, independently qualified target profile) must copy exact bounded caller packet bytes into stable private storage before parsing, and keep that copy for all subsequent reads. Both parser functions accept an immutable byte extent and return scalar checked offsets/counts only on complete success; output metadata is unchanged on any refusal. The parser never allocates, opens files, calls an OS or GPU, validates arbitrary addresses, or authenticates a handle. The caller must supply actually owned stable bytes and output storage and must not mutate the buffer concurrently.

WGGB profile1 accepts only the existing 80-byte base row, separate 12-byte POSITION delta, triangle uint32 indices and local joint slots/normalized weights. Extents are capped before arithmetic; little-endian binary32 lanes must be finite and within the published fixed profile. Untextured opaque flat profile requires white vertex color and zero UV; normals are finite metadata only. No texture, lighting, arbitrary shader or wider geometry is implicitly accepted.

WGGF profile1 validates the exact frame header and ordered actor/draw records with bounded local affine palette rows (48 bytes per joint), contiguous actor groups, identical actor color and weight bits, no duplicated resource slot, exact extents and reserved zero. The later provider must independently check actual native session identity/owner, live generation, resource shape and next frame sequence before any device effect. A structurally valid packet is not admission or a native authority token. Only the provider can own the resource and fence, and only a real completed frame can be read back. A backend failure must not publish an invalid committed frame.

The bounded metadata structs are private C carrier types, not a stable cross-language ABI. Future native dispatcher/asset selection, signed source/import/export/notice closure, generated graphics buffers, distinct hardware/WARP/CPU/Vulkan identities and actual fence/row-pitch proof are separate gates. No raw Ptr permission expansion or user-runtime C compiler dependency.

## Actual maintainer-only check

Apple ARM64 clang 21.0.0 (`clang-2100.5.3.3`) executed in isolated owned scratch, exact three source/test paths, no Wang core build or provider. Example from repository root (output only in a caller-owned temporary directory):

```sh
clang -std=c11 -O2 -fno-fast-math -Wall -Wextra -Werror \
  crates/wang-aot/src/GraphicsPacketV1.c \
  crates/wang-aot/tests/GraphicsPacketV1.test.c \
  -o "$OWNED_TMP/graphics-packet-v1-test"
"$OWNED_TMP/graphics-packet-v1-test"
```

Compile and fixture execution exit 0, empty stderr. Three positive parse cases (geometry and two actor weights/sequence frames) and 29 exact refusal controls preserve output metadata on failure. Actual inert fixture hex matched independently generated expected bytes: WGGB 320 bytes SHA256 `f0ab2825c2b9b88411f9a055b9c53f1bda5902dbbe01cd6a5606d3b0328fc3c8`; WGGF 368 bytes SHA256 `df9e61f099e6fdb62382d3061d00e4d0e2c0c4df04bd0148d9ecea8582ecacc8`. Owned scratch cleanup verified. This is native maintainer parser execution only, not stock emitted Wang graphics, real Metal, GPU, Windows/Linux, signed asset, or installed-package qualification.
