# Official stock0 Apple font provider

**Current actual scope**: compiler-owned Apple arm64 Font, GUI+Font,
Font+Secure and GUI+Font+Secure stock0 native AOT. TTF and own synthetic CFF
OpenType have actual typed Wang execution; TTC face-index actual checked
native provider test. This is not a complete onscreen GUI renderer,
Windows/Linux font provider, variable/color font or all Unicode layout
acceptance. VM/WBC return typed `Unsupported`; unavailable native targets,
CWANG=1 font and unbundled profiles fail before output. No raw Ptr, user
SDK/CC/library/archives/system font lookup.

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
| `FontFaceOutline` (next maintenance source) | `int64, int32` | `bytes` |
| `FontFaceRasterRegion` (next maintenance source) | `int64`, nine `int32` | `bytes` |
| `FontFaceShapeAtSize` (next maintenance source) | `int64, int32, int32, int32, string, bytes, string, int32` | `bytes` |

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
At that historical font-only proof, ordinary/Metal/secure/combined/Windows assets were unchanged. Minimum macOS12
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
ordinary no font notice and then-unsupported mixed GUI refusal2/2; existing WBC append-only
numeric uniqueness1/1. No broad platform or GUI signoff.

## Consolidated runtime wave: actual Apple GUI + Font

Exact frozen common-source wave regenerated all six Apple assets; font-only
1,862,568B SHA `b795576f51f602f8c4418c516f9b7c8956d0fd9fbd2bfc08f9cde42715ecaee5`;
new GUI+Font 1,881,776B SHA
`902799f970ef9851662ab5e663a931009a3f98d32d5043906808dfd931db041d`
(284 exact ordinary+typed exports, no internal provider exports, six OS
dylibs/frameworks only, exact FT/HB cache hashes, repeat-link equality and
strict ad-hoc signing). All six Apple source/notice/hash/import/signature
checks passed. At that historical wave font+secure was not yet bundled;
MSI on Apple and VM/WBC custom font remain Unsupported.

Physical Mac actual typed `GuiFontProbe.wang`, frozen compiler
`b0b70e536c15cfb93a9718e68f0fd65470ee0edc696f9b744ae5f0246e9d0c5e`,
strict-signed Mach-O SHA
`5c9a52a0a228c7d9b315838d6b4b4e1502b528d4bece650b00340b4aecb4c8fd`.
Fresh private HOME, empty PATH, CWANG=0 build/run, no user archive/tools.
Actual exact held original licensed Sans 10,559,284B and Serif 14,807,636B
faces, hinted 中 quarter-ppem50/phaseX1, explicit Metal backend1, two
32x32 RGBA frames with every pixel matching the CPU grayscale masks.
The old face was closed and upload RGBA buffer cleared; invalid texture
and frame retained the old accepted image, new face frame committed exactly,
stale old texture submission failed without changing the new frame. Initial
fixture had mistakenly requested D3D12 backend2 and correctly received
Unsupported; fixed fixture only, no change to exact compiler/assets.
This is offscreen actual GPU and lifetime evidence, not onscreen text,
Windows/Linux, arbitrary shaping/fallback or production GUI signoff.

## Primary Mac wave: eight exact stock0 profiles and mixed app proof

The next frozen Mac source wave regenerated all eight independent provider
combinations (ordinary, GUI, secure, GUI+secure, font, GUI+font, font+secure,
GUI+font+secure). Exact 40 asset/source/hash/notice/receipt files, 30,808,102B,
manifest SHA `5b3a5c7fb5516cc09920079b11d2ad10c1f8e57c224e5b2d55a126f6a1a37e0f`;
repeat link and independent strict codesign 8/8, complete frozen source and
constituent hash validation. One exact source-built FT/HB cache (same pinned
archive/config hashes above), one paired secure archive
`1fb14e3862ab3d75bbfff8fefb6889e99cf19e3aff46a5891352d4554e835559` reused
across all four secure profiles. Maintainer-only locked/offline Apple graph
59/59 official verified archives using a config-free isolated cache subset
(13,273,027B copied archive/index inputs); empty process-local Rust compiler
wrapper, no user global configuration or external acquisition at build time.
The two new exact release receipts bind the constituent signatures and notice
union, ordinary+typed export sets (287/293), no arbitrary raw ABI or new
non-system dynamic library:

- [Font+Secure](../crates/wang-aot/assets/runtime-arm64-macos-font-secure.release.json)
  4,597,872B SHA `55d68188619a594f050f36311e763986b393c6b9f067c5bb6d0b91c01677073b`.
- [GUI+Font+Secure](../crates/wang-aot/assets/runtime-arm64-macos-gui-font-secure.release.json)
  4,616,976B SHA `8b88f8781f4ece23679a2fb4e8ee46031eadf42960c207f6b33a895ce53b648b`.

Physical Mac arm64, exact compiler
`b7c9c8a64b3e59d69c2d40139d49d520bb4056db38e4ac94c7d5b29cd414964b`:
AOT Mach-O scoped 8/8, native synthetic CFF+RFC8032+optional Metal mixed
fixture actual pass. The two independent licensed Sans/Serif app probes
compiled with stock0, fresh HOME, empty PATH, build sandbox denied arbitrary
external exec and network, strict codesign, only exact system imports. Each
app ran four actual local synthetic Go peer cases: trusted TLS 1.3 with
HTTP/1.1 SNI+ALPN and exact 32KiB binary duplex, wrong CA refusal, wrong
name refusal, trusted recovery; peer independently saw exactly two valid
requests and zero invalid. RFC8032 correct/wrong message verification while
faces remained held, old/new hinted masks retained; GUI variant compared
all 4096 bytes of the accepted 32x32 Metal frame before/after secure
operations and face/texture generation switch. Original fonts unchanged.

- Font+Secure executable 6,480,240B SHA
  `d8e5ed072e5844d7ea5a5ea889a6d2788fceda9b15f59fb8a22b8903e3d1558b`,
  source SHA `ee543330887784493ee6f15f4c209cc2bd9f2b2665aa5219b4d0066db50dc0ea`.
- GUI+Font+Secure executable 6,532,368B SHA
  `586689aaf16a65ee6c6c4d91ee878d67fa9cb8416bf5535e8fce1b819fc0398e`,
  source SHA `b4509249c9fe862d5f7e77fbc177058a8e179113582fdee67cd1c35a1778a5aa`.

Exact scoped result receipt SHA
`02fabd32e5796f27ac634168947289d807caccdfbffa89cfa06e86b6b597ab2e`.
This proves Mac AOT provider composition, actual offscreen pixels and
independent authenticated H1 only; no install/update action, onscreen
GUI, general VM/WBC font parity, all Unicode shaping, physical macOS12,
Windows/Linux revalidation or common final release qualification claimed.
The Mac stock provider remains `in-tree-macho-experimental` until the
coordinated primary qualification gate, not a metadata-only promotion.


### Subsequent primary runtime closure refresh (Wang 1.0.10 source gate)

The current primary Mac ownership, timer/channel and test runtime C changes
were rendered again in the isolated locked stock0 maintainer graph. Accepted
candidate manifest SHA256
`d9bee71a2b3aeed65ad81eb182825bdf3bb2eb243223f6a31597c1d92c6fc0c0`:
all 40 files (30,945,414 bytes), all eight deterministic repeat-link and
strict codesign checks, and all 64 frozen source inputs independently
verified. Base exact public symbol set is 273, including the three checked
new task/channel symbols; all 5,129 linked Rust-v0 secure symbols had actual
native definitions in the exact paired archive (no relocation whitelist
expansion), and the 336 non-v0 names were exact. The current grouped compiler
passed all eight Mach stock relocation/dispatcher/signature tests. This
updates the primary asset closure, not the prior physical mixed-app evidence or
any nonprimary target qualification. Version-only release rendering and the
full primary release gate remain separate; these are not 1.0.11 assets.


### Next maintenance: typed design-space outline (WFO1)

Source development after the immutable 1.0.11 release adds builtin ID 930,
`Sys.FontFaceOutline(face:int64, glyph:int32) -> Result<bytes,string>`.
The existing 852–859 IDs and hinted raster size limits do not change. Only
stock0 Apple arm64 font-containing native profiles admit the provider call.
Source VM/WBC return typed `Unsupported`; wrong carriers, missing WBC Sys
capability, forged bytecode, unsupported native targets and CWANG=1 refuse.

WFO1 is canonical little-endian **unscaled design units**, not a raster or
tight ink bounding box. Header 80 bytes: magic4, SHA256 digest32, face index,
glyph index, units/em, flags (even-odd bit0, reverse-fill bit1), contour count,
command count, signed control-point CBox xMin/yMin/xMax/yMax (each remaining
field u32 except signed coordinates), record size u16=28 and reserved u16=0.
Rows are opcode:u32 followed by three signed i32 coordinate pairs. Move1 and
Line2 use one pair, Quad3 control/end two, Cubic4 controls/end three, Close5
none; unused pairs are zero. Explicit contour closure, composite resolution
and true empty outline are preserved. Glyph zero/missing, stale or foreign
owner, tricky font, unsupported non-outline and malformed geometry refuse.
Provider bounds: 4096 original points, 128 contours, 4608 commands, coordinates
within ±1,048,576, complete output ≤129,104 bytes. Counting/validation precede
emission; output header is written last and no partial result is admitted.
This does not provide a vector renderer, high-zoom clipped alpha tiles,
all shape/fallback, physical text/UI, or Windows/Linux font support.

Exact development manifest `6a54284d044d5def4998460eb06572684ef26a104e0b43a1c2e06cf6c91b4163`: four independently replay-linked, signed and export/source/
notice-bound v2 font-containing stock assets, exact base273 plus font9 and
optional GUI6/secure9 exports; existing non-font assets and notices untouched.
Actual focused CLI 3/3 on Apple arm64, `CWANG=0` with empty PATH: all four
font-containing profiles ran synthetic CFF old eight APIs and outline, and
TTF quadratic/composite/empty/multiple contours, CFF cubic, bounds and exact
owner refusal. Source VM/WBC actual typed unavailable and archive/carrier
negative controls passed. Raw build/test log SHA256
`6d29c79f827ac7c82ede82ef6a64ac0bc5f8a9fabe20fafd6b5b7baefbe41bde`.
Additional actual AOT Mach-O selectors8/8 and append-only WBC builtin ID1/1
passed on exact WFO development source (raw SHA `ec570be1131adf5bd5eb31c8908ffa71ef43135fa8902e61c469bb3c8a730338` /
`bcb90dd0c3ae09149629e9c86049d02bd65d2d7100a57091dbb6c4786d7f43b4`).
No released 1.0.11 binary is replaced; next-version full platform/runtime
qualification and destination-scale region raster/vector integration remain
separate.


### Next maintenance: clipped destination alpha (WFR1)

Separate builtin 931, `Sys.FontFaceRasterRegion(face:int64,glyph:int32,
ppemQuarter:int32,phaseX:int32,phaseY:int32,hint:int32,left:int32,top:int32,
width:int32,height:int32)->Result<bytes,string>`. Apple arm64 stock0 native
font-containing profiles only; source VM/WBC typed `Unsupported`. Existing
WFM1 and WFS1 endpoints retain quarter-ppem32..256. WFR1 independently
admits 32..2048 quarter (8..512 physical px), hint0..3, phases0..3. No
bitmap stretching, whole-glyph output allocation, raw pointer or font path.
Large-size shaping/layout remains a separate endpoint and verification task.

Canonical LE header108 bytes: magic4, digest32, face index36, glyph40,
quarter ppem44, phases48/52, hint56, signed baseline-relative left60/top64,
width68/height72, signed controlLeft76/controlTop80/controlRight84/
controlBottom88, signed advanceXQ6/advanceYQ6 at92/96, alphaLength100,
reserved104 zero. Followed by exactly width*height bytes (row-major,
x-right/y-down, zero outside coverage). Tile1..128 each, signed crop and
glyph control coordinates within ±16384px, conservative control extent
≤4096px and existing 4096 points/128 contours; control bounds are not
tight ink. Maximum returned bytes=16492. Same advance/control identity
across tiles. Normalize FT outline to the exact integral lower-left
bitmap origin, clip direct gray spans, and restore geometry/phase.
For pinned FT overlap-marked outlines, reproduce its 4× gray sample
rounding/saturation with max512² unique subpixel custody (32KiB bitset),
not a huge bitmap; zero-length terminal crop span is admitted only at
exclusive right edge once per row, no writes, later/duplicate/other
span out-of-bounds reject. Header last; no partial success.

Actual direct maintainer independent full FT bitmap oracle: synthetic
TTF quadratic/composite/empty/two contours, CFF cubic, exact authorized
OFL Noto Sans SC and Serif SC Han 中 and Latin A at selected 96,128,256,512
physical ppem and varied phase/hint (also small old WFM parity). 317 odd
clipped tiles / 1,124,425 byte-exact alpha pixels, 318,194 nonzero, repeated
exact output, old WFS/WFM state and owner/bounds/forged span controls.
Raw stdout SHA256 `30862928b875f3af1f9281aaa75f6b3609ea056a41d81600d6e401f5c3d6d61b`
and provider probe `eac2de2a7b628f89b87a5f607ceb0e70373300769ee9e8ee2435759f7a0bdbe2`.
Observed real pinned FT empty terminal span was corrected without writing;
Noto overlap 108 vs109 initial alpha mismatch was corrected to exact
FT supersampled semantics, no tolerance or fallback. Independent synthetic
complete 512px WFR1 tile SHA goldens verified in actual typed Wang.

Four independently rendered v3 stock profiles retain exact base273 and
font10 exports, optional GUI6/secure9; notices unchanged. Corrected
integration manifest `057b1bb6d71d1f73358cd94050b259743774774a1c19fd21a4606fdc82ffae24`.
Actual scoped CLI3/3 four profiles, old WFO/raster/shape behavior, exact
synthetic 512px tile golden hashes, small WFM alpha/advance, wrong
owner/bounds and typed missing/forged WBC capability or wrong carriers.
Raw CLI proof `8dfa9fa7e6614b808465dd1b111bb1a3b52e7509e6d1717a4ddbf78fc406a756`.
Initial mixed ABI validator correctly refused new 10-arg row under old
1–8 rule; exact named WFR10 exception only, all others unchanged.
Actual AOT Mach-O selectors8/8 and append-only numeric ID1/1
(raw SHA `be0468f98e3c1fcb46a55bc48e1494178a571aeedbf70ba23fdbe37b1780c836` /
`136c99f2dbbbd6c4d295a9fc35d1340f32c72680f670929c1542455639f41605`).
No physical GUI, Windows/Linux native font support, or published 1.0.11
mutation. These are source development gates before independent next
release/large-size shaping/renderer integration.


### Next maintenance: separate high physical-size shaping

Builtin 932 `Sys.FontFaceShapeAtSize` retains exactly the WFS1 owned result
wire and argument types of `FontFaceShape`, but accepts quarter-ppem32..2048
(8..512 physical px) as a distinct endpoint. The original shape and WFM1
retain their 32..256 range; no silent sizing change for existing callers.
All exact held face/owner, text≤4096 UTF8 bytes/1024 scalars, explicit
script/language/direction, feature≤16 and byte-boundary checks, at most1024
glyph records, signed Q6 fields and allocator limits remain. Unsupported
VM/WBC/non-Mac native/foreign-C paths still refuse. Explicit run script
is caller authority: no automatic mixed Unicode segmentation, bidi order
or fallback claim. Pair high-size shape with exact destination WFR1 tiles;
small hinted WFM1 remains available.

Actual direct maintainer independent same-pinned FT/HB face oracle: 42
cases and 136 glyph records, authorized OFL Noto Sans and Serif SC Han
`骨骼中文`, Latin combining/kerning, explicit mixed script and RTL controls,
physical8/64/96/128/256/512, every glyph ID, byte cluster, flags, four
signed Q6 position fields exact. Old-size WFS bytes identical, old cap
refused, WFR1 interleave/repeat and invalid/owner controls. Raw stdout
`0cdbb01d4e4e0dc31bf36eb09d2b9e97af0d724148bb37479d0325862d1787b8`,
probe `f02716cb2f1768e75287c3db36af970bbd9fb9c5e3ea90ecacbfe55fd95da4a2`.
Independent synthetic TTF and CFF high512 A shape complete WFS1 SHA
`78c327f4db9cabb43ced43941ec2a7f247c3af35d3cb28c563e8da284c34898c`
and advance22912 Q6; golden extraction raw `bea420386f8d5e90b1c1156cf0db4b7d2bb30745fcdca2481ace6069acb0d933`.

Four private v4 asset renders independently repeat-linked, signed, exact
base273 + font11 and optional GUI6 / secure9; source manifests/receipts
complete, notices unchanged. Exact integration manifest
`b5d1dbbf607e145f84e65b7490057656d806acf1404f6da2083e856df9c0f1f4`.
Actual scoped typed CLI3/3 (all four native profiles high512 synthetic
WFS complete golden, old WFS/WFM/WFO/WFR behavior and refusal controls),
raw `bbbaa5d840af224cfe06921a556377c25cdefbd2fdbc0a9050df0edd28c9ac01`.
Actual AOT stock selectors8/8 and append-only numeric ID1/1, raw
`83b9d5dffbcc0602aa7b6274712933fb76bcd72844405aac3ef7e1d157b28ae2` and
`0bc25037553fc4d58606f3d1f901e45806cecb83a8e664827ebf9c7f4245e586`.
No released 1.0.11 binary changed; full physical GUI, Windows/Linux native
font providers, and independently qualified next release are separate.
