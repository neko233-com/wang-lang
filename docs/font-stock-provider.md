# Official stock0 Apple font-only provider

**Current actual scope**: compiler-owned Apple arm64 font-only stock0 native
AOT. TTF and own synthetic CFF OpenType have actual typed Wang execution;
TTC face-index actual checked native provider test. This is not a complete
GUI renderer, mixed font+Metal/secure profile, Windows/Linux font provider,
variable/color font or all Unicode layout acceptance. VM/WBC return typed
`Unsupported`; unsupported native targets, CWANG1 and mixed providers fail
before output. No raw Ptr, user SDK/CC/library/archives/system font lookup.

## Exact APIs and custody

| Sys builtin | exact argument types | Result payload |
|---|---|---|
| `FontFaceBegin` | `int64, string, int32` | `int64` upload |
| `FontFaceAppend` | `int64, int64, bytes` | `bool` |
| `FontFaceFinish` | `int64` | `int64` face |
| `FontFaceAbort`, `FontFaceClose` | `int64` | `bool` |
| `FontFaceInfo` | `int64` | `bytes` |
| `FontFaceShape` | `int64, int32, int32, int32, string, bytes, string, int32` | `bytes` |
| `FontFaceRaster` | `int64, int32, int32, int32, int32, int32` | `bytes` |

All errors are typed strings. Begin(byteCount, expected lowercase raw-byte
SHA256, faceIndex) admits 12 bytes..32MiB, face0..63. Exact sequential
Append(offset, owned chunk≤1MiB), no holes/overlap or caller alias. Checked
Bytes canonical owner null or self **and owner_len=0**, actual borrowed
view/bad cap/owner generation/null-data refused. Finish consumes upload,
validates exact length and existing runtime SHA256 over copied bytes,
strict SFNT magic/face count/Unicode charmap/TT or CFF scalability; no path.
Failed finish discards, Abort/Close exact terminal capability, no stale reuse.
Four combined uploads/faces and aggregate source bytes≤64MiB. Internally
derived thread-local owner, monotonic generation and random token component,
foreign-thread use denied, internal pthread destructor cleans remaining faces.
No caller owner integer authority or arbitrary font path reopening.

Caller uses checked held byte reader, current read grant and explicit path;
read exact bounded windows, verify length/EOF and close. Provider copies before
hash; held path is not an immutable snapshot before digest admission. This
supports real 10.56/14.81MiB fonts without unbounded file read or hex-doubling.
Color, variable/named-instance, non-TT/CFF and unsupported formats fail closed.

`WFI1` Info: byte magic4, raw digest32, LE u32 face index, face count, glyph
count, units/em, signed ascender/descender/height, format (1 TrueType,2 CFF),
reserved zero; 72 bytes. No raw font name or system family authority.

Shape(face, devicePpemQuarter, direction 1 LTR/2 RTL, ISO15924 script
integer tag, exact allowed ASCII language tag, feature records, UTF8 text,
hint mode). Text≤4096 UTF8 bytes/1024 scalars, no ASCII control bytes;
explicit supported script/language, no guessed OS locale. Features≤16×16B:
4 ASCII tag bytes, LE u32 value/start/end UTF8-byte boundary. `WFS1` owned
header16B (magic, count:u32, recordSize:u16=28, flags:u16 (RTL=1), input
length:u32) then up to1024 fixed records: glyph ID, cluster UTF8-byte offset,
flags (bit16 missing glyph0), signed X/Y advances and offsets in physical
26.6-pixel integer units. Exact monotone cluster/order and output bounds;
missing explicit, no implicit fallback. Caller handles bidi/segmentation/
fallback/line breaks; whole-run/single-scalar fallback separately verified,
not general context-sensitive multi-font shaping.

Raster(face, glyph ID, devicePpemQuarter32..256, x/y quarter phases0..3,
hint 0 NativeNormal,1 AutoNormal,2 AutoLight,3 Unhinted). `WFM1` header28B:
magic, u16 width/height, i32 signed baseline pixel offsets X/Y, i32 advance
Q6 X/Y, u32 alpha length; ≤128² exact grayscale coverage payload. Checked
outline points/contours and signed extents before renderer, unsupported
bitmap/color/LCD/mode rejected, whitespace empty. NativeNormal default;
actual small glyph quality varies, no blanket contrast or platform match.
No bitmap DPI stretching and no hidden SDF-only fallback.

FT4-face custom heap cap16MiB/face and32MiB aggregate + HB custom allocator
16MiB aggregate incl allocation headers. HB restricted source flags remove
file-open/mmap/getenv/setlocale and tighten shaping expansion/ops
(len factor8,min1024/default8192; ops factor8192,min524288/default8388608),
validate allocation_successful and shape result before output. Exact tested
allocator pressure failure leaves old face and later shape/raster intact.
These are engine/caller resource bounds, not all-process RSS or exhaustive
malicious-font wall-time proof. Actual old native face remains valid until
explicit close; GUI renderer must manage immutable atlas/frame generations
and only commit validated font switch after accepted frame. No automatic OS
font substitution or caller-provided success authority.

## Reproducible release provenance and actual proof

[scripts/build-aot-apple-font-stock.py](../scripts/build-aot-apple-font-stock.py)
maintainer-only, local verified official source archives + Unicode data
license; no downloads in build or application. Exact FreeType 2.15.0
SHA93cd47eb719c325107f2d3cf087d06299e944c3b48a40b55537302304dea1dd5
(official project checksum; detached issuer inspected, signature unverified),
HarfBuzz 15.2.0 official GitHub release asset
SHAe2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb.
Two independently source-built byte-identical final FT/HB archives
SHA `7e60da25e8a3662dfc535628a9f48833c286c1ac772613ac7ecfe132bf2dc609`
/ `dfef7f48bedf628c397fdf83290fc0f788d5f9f908af95721c5857cfa60e0dfc`.
FT static HB integration, disable HVF/OS lookup/stream, optional external
compression dependencies; HB OT/FT only, CoreText/GLib/Graphite2/ICU etc
not linked. Final adapter-only relink used exact independently rebuilt
archive and generated-header SHA-checked maintainer cache, never consumer
archive flags. Source manifest, canonical ABI receipt, exact 270 ordinary+8
font global exports, repeat link equality, strict CodeDirectory and W^X/NX
checked by in-tree Mach-O linker; no proprietary SDK stubs or third-party
dynamic libs. System imports only `/usr/lib/libc++.1.dylib` and
`/usr/lib/libSystem.B.dylib`. Asset1,845,928B
SHA `0476b26046cd39edab38d276c9fc65d6af7c80910231c9f5e66b0a64c51f3ac2`,
full notice23,099B SHA `d8775e9b20641a6e346965d16b0bcb6ebb5deea7808a5b404facb8a0701f65a0`.
This software is based in part on the work of the FreeType Team. Included
FTL, Old MIT, MS USE, Unicode and actual source-specific notices; use exact
asset notices, original OFL license remains with separately provisioned fonts.
Ordinary/Metal/secure/combined/Windows assets unchanged. Minimum macOS12
is deployment declaration only, not physical older macOS proof.

Physical Mac arm64 exact Wang CLI
`66f643d9e8a0f6449a9965459c538d1dc9e08b9457c0ca366a8f54a3fe899721`,
fresh HOME and empty PATH, explicit CWANG=0. Native actual synthetic688B CFF
artifact `9706643f59bdc318c9b79a0813a00743edf2b8f07f1031b5d74450242e8364c8`,
shape A glyph1, exact 8×14 mask digest
`d583aef59874543a14822c32be48385b86bd239a918575d36cf695b0eb1e0c1c`.
Actual two licensed original Noto Sans/Serif held sequential upload native
artifact `cdec14b38873616bd448b0af5e4a4b8843d3f60deaafca5abf1e143427997248`:
Latin combining/Han records differ, exact 中12.5 quarter phase prior
independent Sans mask `950489d5c5b1939289c58259ca9dc80f86216492ef590066e36279da60ab9220`
and Serif `4e8fa64f4ae9a5070a588c52bad8a1028d083035d9469c4e71dc621916cb498b`;
old face stays exact after candidate active and stale after close. Actual
signature independently verified, no user tools/SDK/archives. Font-only,
no GPU or frame-presentation claim.

Maintainer internal native fixture in [font-provider](../crates/wang-aot/tests/fixtures/font-provider/):
actual typed provider direct digest/invalid/malformed/incomplete/caps/foreign
thread/destructor/close, TTF/TTC (temporary own collection from exact licensed
inputs, face0/1 exact masks, face2 denied in isolated reference), synthetic
CFF, allocator exhaustion/recovery (restricted HB), old face exact, explicit
missing glyph. Real native adapter fixture actual canonical null/self and
forged view/cap/owner_len/null data refusal. No TTC/derivative font shipped.
Actual source-built static prototype and [GUI text design](https://github.com/neko233-com/wang-gui/blob/bd5ba798af4fde570d7092025716c3c35fe1044b/font/ProviderDesign.md)
include explicit U+F900 Sans fallback and hint mode comparison.

Scoped tests: AOT exact scoped selector/unknown dispatcher/signature/notice1/1;
CLI font VM/WBC all eight IDs852–859 actual typed Unsupported, forged cap/
wrong-carrier/MemView/target/I/O-no-output and stock0 synthetic native,
ordinary no font notice and mixed GUI refusal2/2; existing WBC append-only
numeric uniqueness1/1. No broad platform or GUI signoff.
