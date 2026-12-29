# Typed stock0 GUI surface (initial macOS arm64 Metal offscreen)

This is an actual scoped native provider, not the complete GUI platform.
Wang owns controls, layout, semantic hits, text and WGDL; Apple system
Foundation/Metal/CoreFoundation/libobjc/libSystem supply necessary GPU
services only, not OS widgets or themes. No external SDK, compiler, C ABI,
`Ptr`, plugin, user provider archive, GUI toolkit, browser or implicit mode1.

Explicit `CWANG=0` AOT API:

```wang
const opened = Sys.GuiSurfaceOpen(24, 16, 1, 0); // Result<int64,string>
// use Result.IsOk and Result.UnwrapOr, close exact owned surface on all paths
```

- `Sys.GuiSurfaceOpen(width:int32,height:int32,backend:int32,mode:int32)`
  `Result<int64,string>`; backend1 Metal, mode0 offscreen. Other backend IDs
  (reserved DX12=2, OpenGL=3) and modes are explicit Unsupported; no fallback.
- `Sys.GuiSubmitFrame(handle:int64,packet:bytes)` `Result<bool,string>`;
  exact owned WGDL/v1 only, checked independent repeat parser and dimensions,
  record count≤4096, bytes≤196640, validated geometry/half-open clip/color/
  reserved fields; synchronous GPU command completion before publication.
- `Sys.GuiReadback(handle:int64,maxBytes:int64)` `Result<bytes,string>`;
  preflight exact completed RGBA8 top-left row-major length, cap≤8MiB, no
  readback before successful submit, no caller output path or partial bytes.
- `Sys.GuiSurfaceClose(handle:int64)` `Result<bool,string>`; exact positive
  generation handle, owner thread, no raw addresses, stale/double close
  rejected. At most four surfaces, each dimensions1..4096 and ≤2,097,152
  pixels; aggregate ≤8,388,608 logical pixels; bounded candidate + prior
  GPU attachments and vertex/packet storage. Invalid submission preserves
  previous complete frame; actual GPU device failure explicitly lost rather
  than a misleading old readback. Scope only actual observed Metal behavior.

VM/source and WBC return checked `Unsupported` results on this initial
provider, never pretend render success. Hybrid IDs 811–814, declared Sys
capability and exact arg/return carriers; malicious WBC removed capability,
unknown ID and wrong signature are rejected. Native other target or hosted
mode rejected before output. Cross-target GPU and VM provider are separate.

## Bundled Apple profile

Only compiler-emitted exact typed `_wang_gui_surface_open`,
`_wang_gui_submit_frame`, `_wang_gui_readback`, `_wang_gui_surface_close`
imports select a separate profile; unknown dispatcher, raw provider or
OS symbol fails. GUI template export map restricted to ordinary base
symbols + exact typed GUI dispatcher set, not arbitrary provider exports.
The original GUI-only receipt had explicit mixed-profile refusal. The later
[combined Apple GUI+secure stock0 profile](cwang.md#official-combined-apple-arm64-gui--secure-stock0-provider)
is now verified on physical macOS with actual offscreen Metal, Ed25519 and
fixed independent Go TLS H1 in the same Wang source application. Ordinary,
GUI-only and secure-only runtime templates remain byte-identical; no fallback.
Combined visible surface, texture and other protocol gates remain separate.

Maintainer `scripts/build-aot-apple-gui-stock.py --maintainer` builds exact
source closure + ARC provider using existing compiler runtime and Apple
system SDK. These tools never enter a user build. Exact release source/
asset/notice/ABI/renderer hashes, ordered direct system imports, repeat
link byte equality and signed sparse Mach-O; no embedded Apple static SDK
stubs. The in-process bounded scalable linker validates exact import profile,
W^X, no user slot fixups, and regenerates signed output. New template SHA256
`de99d4b3127273db4783d1f489e1a4a8dcbd6fc814088b8ed4ba07f4f02a3896`;
ordinary unchanged `2a63b578d1415d696f40f45d2058e5182b98f1c159987597b9892b2eda5c2da5`.

## Actual acceptance (M4 macOS arm64)

`CWANG=0 cargo test -p wang-cli --test stock_gui_surface -j1`: two scoped
integration tests pass. Native `NativeProbe.wang` strict one module,
4 funcs, ownership0. Actual source Wang program read 24×16 GPU framebuffer
from the exact [WGDL fixture](https://github.com/neko233-com/wang-gui/blob/38832dd2530b8c02a53dee07a53b977795993f03/drawlist/SurfaceProviderV1.md),
not a synthetic readback: opaque clear, red rect, half-alpha overlap
127/128/0, half-alpha clear 8/144/24, clipped white triangle and exterior
pixels; independent second surface blue, five malformed submits retained
entire previous framebuffer hash, cap/unsupported/invalid dimensions,
readback before frame, live4 limit, stale/double close and fresh generation.
Independent maintainer adapter probe also verified wrong-owner thread
rejection and borrowed byte-window reject/owned clone success. No actual
physical pointer/window operation or system modal.

Exact final compiler SHA256
`0e5cca784e06c41dea1f259b2ca2af40bf61fbf2220c4f8d932457198c9f61b9`;
actual build and native execution with fresh HOME, empty PATH, explicit
CWANG=0 and macOS sandbox denial of network/child process-exec except exact
compiler or executable passed. Native executable SHA256
`e3b2eeb7e00e74962ceb69fa2f84d7aa832c0c15b393d5398064dbcd0417deca`,
actual GPU full RGBA SHA256
`d899dea30337bc611d1092c62833d274946ce17348b97884e28d57ec2ce6491d`.
Code signature verified, ordered only system framework imports. Test also
checks ordinary GUI-free artifact does not load Metal. VM/WBC `Unsupported`
match; static wrong width/owned byte/arity and unsupported target fail.
No Linux/Windows/other Apple hardware, actual window/input/IME/clipboard,
image/texture atlas, display/refresh rates, full OpenSpine or installed GUI
acceptance claim. Future official GUI migration uses this typed provider,
removing raw legacy Ptr paths as those capabilities become verified.

## Actual v2 immutable texture follow-up

The initial v1 surface API/bytes are retained. `Sys.GuiTextureUpload(surface:
int64,width:int32,height:int32,rgba:bytes)->Result<int64,string>` and
`Sys.GuiTextureClose(surface:int64,texture:int64)->Result<bool,string>`
now actual typed Apple arm64 stock0. IDs822/823 append-only, prior lexical
reader816–821 untouched; VM/WBC explicit Unsupported, strict carriers/Sys
capability, no fallback. Upload source owned copy, exact straight top-left
RGBA8 length, per resource ≤2,097,152 pixels/8MiB, max16 textures per surface,
32MiB logical per-surface / 64MiB aggregate process texture bytes checked
before allocation. Actual provider generation/owner/parent checked, close
retires exact handle (including all children on parent close), no raw path,
OS widget/SDK dependency or pointer. Prior successfully completed framebuffer
remains independent of later texture close. Invalid mixed foreign/stale
resources reject whole frame before any GPU command.

`GuiSubmitFrame` admits exact WGDL/v1 or [v2](https://github.com/neko233-com/wang-gui/blob/5b7ef5e224f224d157bd3d6e689634d22bb07b38/drawlist/TextureProviderV2.md)
(96B records≤4096, ≤393248 packet bytes), Q8 XY, Q16 UV, nearest and
premultiplied-linear reconstruction on the original straight RGBA data
(no transparent-edge RGB bleed), tint and opacity once, clip and painter
order. v3 sampled glass remains unsupported in this native provider.

Dedicated GUI profile `offscreen-metal/2`, exact six GUI declarations,
asset SHA `e5dbae77a069b129406498004e2effc96fb5664278cc2f00bf8594dd5e6204ee`.
Combined GUI+secure profile `wang-gui-secure-stock-v2`, exact 285 global
exports =270 ordinary +15 typed (6 GUI/9 secure), asset SHA
`f1dfce880a77fe0678c8139db10253efc08422010bcd7d5d6b10e0727c580a9e`.
Maintainer offline exact repeat links and both ABI/source/notices checked;
ordinary and secure-only assets unchanged, combined secure source/lock and
notice unchanged, newly rebuilt secure archive hash recorded in its receipt
(not claimed byte-identical prior archive). No private build path strings.

Actual `CWANG=0 cargo test -p wang-cli --test stock_gui_surface --test using_resources -j1`
stock GUI4/4 and Reader lexical cleanup1/1 including 515 named numeric WBC
builtin IDs unique excluding explicit interval LIMIT markers, prior lease
markers816–821 retained, texture822/823. Actual VM/WBC explicit unsupported
and malformed/forged IDs, declared Sys and static type rejects; native v1
and plain artifact profile; actual texture v2 isolated and combined same
GPU pixels with RFC8032 verified Ed25519 in same combined executable.

Final compiler SHA256 `454d33da279383ff1a10bf77bdf90ec0e17f8f60696655c9139491e3f5e98a4e`.
Actual native 32×16 `TextureProbe.wang` fresh HOME, PATH empty, sandbox deny
network/child-process-exec except exact compiler/executable. Genuine 2×2
straight RGBA uploaded, nearest red/green/blue alpha, linear transparent
RGB suppression 11/22/113, tint/opacity72/16/24, UV flip/clip/overlay exact;
seven malformed/foreign mixed frames preserve full previous framebuffer,
owned upload mutation no change, stale resources/parent close, max16 and
v1 clear preserved. Actual full GPU RGBA SHA256
`fb962b5621ac0250a6245a45392b527df0c9ab8e27d88f038c9cfc8d540d11f5`,
actual signed executable SHA256
`57ec8582f21fce8ed9216753161f6848caee3558ed450ea2fa3f228226c0820e`.
Isolated maintainer actual wrong-owner thread and complete first prototype
also passed. Native other backend/window/input/IME/visible app, v3 glass,
larger staged atlas generations and combined H1/H2/H3 repeat receipts remain
separate; native v2 is not full GUI/OpenSpine production acceptance.
