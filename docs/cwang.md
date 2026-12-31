# CWANG: compiler-owned native toolchains (staged)

The policy is `CWANG=0` by default, comparable to Go's
`CGO_ENABLED=0`: ordinary Wang native delivery must not rely on an installed
C compiler, linker, SDK, Zig, Rust toolchain, third-party dynamic library or
tool download. Operating-system ABI calls are not external C adapters.
The current implementation has **experimental/native scope limits**, not full all-platform or production security sign-off.

Git is an explicitly permitted source-acquisition tool, not a native code
compiler or linker. An explicitly declared Git dependency may use configured
installed Git under CWANG=0, including custody verification of locked installed
source during `wang build`, with the existing exact URL/commit/lock, cache
custody and isolated-auth checks. Never auto-install Git or relax source
verification. A dependency-free local build requires no Git; its clean gate
continues denying arbitrary external exec and network. An installed-dependency
gate may separately allow only the configured Git acquisition process/network
as needed; it still denies external compilers, linkers, SDKs and tool download.

The owner's default **verification** policy is already explicit `CWANG=0`
and unset is equivalent to explicit stock0. Do not use hosted fallback or
`CWANG=1` to obtain a stock pass. A missing provider is a default-gate
failure, not a skip. **All official/first-party Wang features, including optional TLS, HTTP/2, HTTP/3, QUIC, crypto, GUI and official protocol packages, must ultimately work in stock0.** Ship verified target-matched official providers with the compiler rather than require user archives, toolchains, SDKs or downloads. Use mature pinned Rustls/H2/QUIC implementations; never invent cryptography. Official Wang GUI should draw its own controls, layout, text/style and interaction consistently across platforms; only low-level OS window/input/IME/GPU surface ABI is permitted, not user-installed C/SDK/GUI framework. The default file browser is independent self-drawn Wang UI; a user may explicitly choose optional SystemNative Open/Save/Folder/multi/filter/cancel via a typed bundled OS picker. No automatic modal or fallback; return bounded exact selection and explicit Selected/Cancelled/Unsupported/Denied/Error, grant only the user-selected path and requested operation under the existing capability policy. Linux portal availability is explicit, no GTK/Qt/toolchain prerequisite. The official desktop installer is also a stock0 goal: real Win MSI/Cabinet/Installer and Mac DMG/UDIF safe install providers, no user WiX/SDK/C tools. The separate Wang installer transaction/manifest model must bind publisher trust and signed artifact size/hash, owned immutable generations, install/repair/uninstall/update/dry-run/JSON/exit/rollback. AOT updates publish a new signed executable generation for restart; optional VM updates use signed compatible WBC transactional activation, never patch the running binary. No Linux installer is requested. CWANG=1 is reserved for arbitrary user-supplied external C ABI/dynamic FFI/non-official third-party providers. Existing maintainer-only prototype/release Python
helpers are tracked for reproducibility and must be migrated to Wang when
the required capabilities exist (or compiler-internal Rust bootstrap where
appropriate); the AGENTS Wang-only tooling convention is unchanged. No
Python, PowerShell, SDK or C compiler is required by the delivered stock
user-program linker.


| Configuration | Native provider during transition |
|---|---|
| `CWANG=0`, `--target linux` (x86-64 musl) | In-process stock ELF template linker. Fixed ET_EXEC, no PIE/ASLR. |
| `CWANG=0`, `--target windows` or windows-gnu x64 | Existing stock PE linker; external C compiler overrides do not opt in. |
| `CWANG=0`, Apple arm64 | In-process compiler-owned Mach-O template/fixup/signature linker; initial experimental scope, OS libSystem only. |
| `CWANG=0`, other targets | Explicit unsupported before external tool discovery or output; no fallback. |
| `CWANG=1` | Explicit permission for existing hosted/toolchain/external C route. Stock Win64 may remain self-linked unless its specific hosted override is requested. |
| unset | Exact same policy as explicit `CWANG=0`; unimplemented paths fail closed, no implicit hosted fallback. |

Values other than exactly `0` or `1` are refused for native delivery.
`wang targets --json` reports mode and provider without launching or probing an
external driver; stock unsupported is a configuration result, not a tested
platform. Explicit stock mode does not read/use CC/TARGET_CC/WANG_AOT_CC or
Zig alternatives. No third-party C/Lib/Ptr.Resolve/Ptr.Call compilation or
source-VM execution in explicit stock mode; pure pointer memory and registered
host callbacks remain separate capabilities. The first compiler-owned official secure provider is now available for stock Linux x64 musl (experimental fixed ELF, see latest receipt below). The separate historical operator-supplied archive route requires hosted explicit permission and is not the official default. Other target secure providers remain explicit gaps. Unresolved stock symbols refuse
rather than silently link another provider. The official TLS/H2/H3/QUIC
providers must be shipped compiler-owned per target with license, ABI, size
and content hashes and actual native acceptance; no user archive selection. Wang VM/WBC build and schema paths remain
ordinary pure Wang; the appended native plugin host, arbitrary native package lifecycle hooks,
and Win64 generation session/publication remain separately restricted. The opt-in
ordinary Win64 native object/closed scalar leaf cache now binds the exact CWANG
mode and compiler-owned runtime closure (see [native object cache](native-object-cache.md));
its production store remains Windows-host-only and actual physical stock-cache
qualification is still pending. Historical cache keys do not authorize a hit.

```sh
CWANG=0 wang build-bin examples/Hello.wang --target linux -o build/stock-linux
CWANG=0 wang targets --json
# Explicit hosted route when a target requires external tools:
CWANG=1 wang build-bin examples/Hello.wang --target macos -o build/hosted-mac
```

## Linux x64 asset and linker

The tracked [release receipt](../crates/wang-aot/assets/runtime-x64-linux-musl.release.json)
binds the explicit release-time Zig0.14.1 compiler, musl startup/libc,
compiler-rt and rust-lld/LLVM binary identities; the asset is 577,808 bytes and
the exact SHA-256 begins `9d5d3ab5`. Only musl and compiler-rt archive members
were extracted (286 and 1 respectively); no external linker executable or SDK
is shipped in or invoked by the CLI. The 28 local C/assembly source inputs
are checked at compiler build time against a complete recursive
quoted-include manifest and asset/notice/receipt hashes; the embedded
validation result and runtime template hash are checked again at stock link. Any stale/missing/incompatible
input refuses this stock route; ordinary VM/WBC operation remains available.
The exact [third-party notices](../crates/wang-aot/assets/stock-linux-NOTICES.txt)
are stored in the source/release asset and carried in each linked read-only
ELF segment.

For maintainers only, [build-aot-linux-stock.py](../scripts/build-aot-linux-stock.py)
takes explicit absolute existing release tools/archives/licenses and a new
output directory; it does not discover or download a target toolchain. Its
two links must produce identical bytes. To recreate the pinned asset use
the exact release inputs in the receipt; do not reinterpret a new toolchain's
successful build as reproduction. The script uses the selected Zig's own
musl CRT/libc/compiler-rt, not an installed target environment.

Cranelift emits the ordinary x86-64 relocatable object. The checked in-tree
writer uses the existing ELF object parser, bounded text/read-only/data slots,
an explicit supported relocation set (PC32/PLT32/GOTPCREL), exact checked
symbol ranges, non-overlapping relocation sites, overflow refusals, separate
page-level RX/R/RW mappings, NX stack and original static musl startup/TLS.
The fixed virtual layout and absent PIE/ASLR are an initial feasibility
security limitation. It does not support arbitrary third-party ELF objects,
ELF relocations, dynamic loaders, plugins, or general target/processor ABI.
No dynamic loader or DT_NEEDED, no external build subprocess, and no installed
C tools at build time are different claims; all must be verified separately.
Apple arm64 has a separate scoped stock prototype below; no claim of the complete target/toolchain/runtime coverage.

## Verification scope

The receipts below first established explicit stock0 and Apple experimental support; the subsequent exact default-unset receipt is recorded at the end.

Actual final Wang 1.0.10 CLI SHA-256
`ce3e6a5e5100dbfdc3eb2b5c66ce060cea13f1bd27431954cff15a98b64b31f2`:

- Independent clean-host build harness 7/7: three Linux x64 ELF and three
  stock Win64 PE outputs plus external TLS adapter refusal. Fresh HOME/cache,
  poisoned CC/clang/zig/curl/tar and absolute override paths; the per-child
  Mac sandbox denied network, arbitrary absolute exec and original user
  cache access. Zero guard invocations and zero sampled build children.
  All six artifacts were byte-identical to the previous exact integrated
  compiler `00463a9a` outputs. That earlier exact Linux artifact cohort
  was run 3/3 in Kiri (Docker server Linux/aarch64, kernel 6.18-kiri,
  cached linux/amd64 Ubuntu image, guest x64 ABI, 1 CPU/128MiB,
  network-none and per-case empty PATH/fresh HOME): Hello, real loopback TCP
  occupied/accept/binary/FIN/stale/rebind, OS entropy. This is actual guest
  functionality, not physical x86-64 throughput. Win64 PE imports inspected
  as expected system-only DLLs; new physical Win64 run not performed.
- Linux artifact SHA-256: Hello
  `dc973baa12d9dd38dbed234376d36dc70557401b5c8521674b3487de620ef8d3`
  (524,433 B), TCP
  `10d22420042b7ce3927ad9385473a8d9747617e0ea4cace1c4c8de507ebd9df7`
  (533,212 B), entropy
  `ae199d74873d4dfe855964741eabae2ac31447e00e0bc6f89eaa62017b49fa`
  (528,878 B). PT_INTERP absent, DT_NEEDED zero, NX stack, no writable
  executable load; in-tree unit validates page-separated load permissions.
- `cargo test --offline --locked -j1 -p wang-aot --lib elf_stock::tests`:
  2/2 actual checked Cranelift object, deterministic link, notice embedding,
  malformed/overlapping/unsupported relocation and truncated/WX/overlapping
  template refusals. The final CLI-only change did not alter these AOT/core
  paths or the asset. Exact compiled build-script SHA
  `fcae29feff628f201c976ca7475747ab071e9b398e285f0ab204ad1f50571c66`
  independently emitted valid marker and explicit refusal on copied scratch
  stale include, inert asset bit change, and altered notice. Repository
  runtime asset never changed during this negative check.
- [Policy smoke](../scripts/verify-cwang-policy.py) 18/18 on final CLI:
  source VM pure pointer allocation/store/load/free; explicit0 external
  Ptr/Lib denied before resolution; native Linux and Win64 dynamic-pointer
  refusal before output; hooks, generation session/publication, invalid
  mode and unimplemented Mac native target rejected before output/hook;
  ordinary stock `wang build` succeeds; WBC build-lib lifecycle still runs
  configured Wang hooks (not a complete archive claim). Explicit1 source
  VM Ptr/Lib and actual Mac hosted benign OS getpid FFI succeed, with
  three real logged Clang driver invocations. No private user cache changed.
- Independent optional backend control on prior exact integrated compiler
  `00463a9a`: stock0 Mongo SCRAM pure TCP+crypto+BSON 2/2 independent
  protocol peer modes; explicit0 external TLS blocked before output;
  explicit1 external statically linked Mongo TLS actually passed against
  isolated Mongo7 server and independent trust peer. These are separate
  scoped backend receipts, not complete network production proof.

### Historical initial Apple arm64 stock prototype

Exact public source `f9141c3461002a5f1f6a4e245fe933f5b0485180`,
compiler `037f6ff89647373cc6090660c3b673995d71405ddccaf30f8168ab1c83b58864`,
asset `37ff281585e9a382f86ddda10a45fb548451cf52104c0a3182ce6081fdecf23d`.
At that stage the provider was `in-tree-macho-experimental` with a compiler-owned
fixed-slot template, bounded checked object relocations/import fixups and internal
ad-hoc signature, PIE declaration and only OS libSystem. No redistribution
of proprietary SDK stubs; the maintainer release input is separate from
user program linking. Actual Mac arm64 macOS 27.3 empty-PATH/fresh-HOME
Hello, TCP and OS entropy 3/3, exact executable hashes 1d7d26c3 / 5341fe8b /
21397ff7; independent deny arbitrary exec/network/user-cache harness 3/3,
zero guards or sampled descendants; independent codesign strict 3/3
(validation tool not a user build dependency); AOT targeted2/2, native
test1/1. macOS12 minimum declaration is not an actual macOS12 execution
receipt. This is not final official protocol provider or complete Apple
ABI coverage. The earlier Linux-only compiler's Mac-unsupported negative
remains historical and not current behavior.

### Default unset equals stock0

Exact grouped Wang 1.0.10 compiler
`f53016a392856729590194a02263f88c58ca3fbe30e0b8d2163335134beb3e18`
independent no-external-exec/network/cache fresh-home harness: 20/20
(18 stock builds: Hello/TCP/entropy × Windows/Linux/Apple × unset/explicit0;
two official TLS-provider refusals). All nine pairs are byte-identical
across unset and explicit0; all six Linux/Apple binaries are also
byte-identical to the prior actually executed cohorts above, and Windows
three match prior structure-only binaries. No duplicate execution is
claimed. Zero external-tool guard attempts or sampled build children.
Missing official TLS/H2/H3/QUIC provider explicitly refuses before output
without fallback; official stock provider bundling is required, not
optional hosted permission.

The existing [policy verifier](../scripts/verify-cwang-policy.py) passed
21/21 on that exact compiler (unset and explicit0 pure pointer and
external-FFI negative, ordinary stock build, native hooks/generation
refusals, pure WBC lifecycle unchanged, explicit1 separate actual
external Mac C control with three logged driver calls). Both existing ELF
and Mach-O targeted AOT suites 2/2 each in the same grouped build.
`targets --json` reports every row cwang0 when unset.

Default validation migration: ten existing PowerShell wrappers parse,
Kiri shell parses, all five GitHub workflows pass Wang static Actions
check; no cloud runs were launched. Four actual safe early refusals
(missing cached Kiri image, hosted control missing opt-in, hosted control
with zero mode, guest shell missing explicit0) occurred before any Docker
or external tool access. Kiri defaults to exact preexisting local image
and registry volume, network-none, no image build/pull/fetch. Stable
refuses experimental fixed ET_EXEC. Windows Stable uses existing committed
assets and stock mode, no consumer runtime regeneration/automatic SDK
discovery; host ABI maintainer fixtures remain separate. Full desktop
release has a stock provider qualification gate on all five existing
targets; missing/experimental providers are blockers. These are static
and targeted validation results, not a full Stable run.

The current fixed ET_EXEC lane deliberately does **not** claim production
PIE/ASLR, every native Wang runtime path, physical Linux x64/Windows hardware,
or completed desktop production capability. The next milestones are qualified Apple ABI/runtime coverage, Apple/Windows bundled official
TLS/H2/H3/QUIC providers, stock Win generation/session mode provenance, and native Linux
static-PIE (or another verified ASLR-capable linker design).


## Official Linux x64 secure stock provider (verified experimental)

The ordinary 577,808-byte stock template remains unchanged. Exact compiler-emitted typed TLS/H2/H3 operations select the separate [secure asset receipt](../crates/wang-aot/assets/runtime-x64-linux-secure-musl.release.json), never an environment-supplied archive or external linker. The unified [maintainer release runtime](../crates/wang-secure-stock-runtime/) has one pinned Rustls/H2/Quinn/H3 dependency graph (87 package lock, each exact registry version/checksum already present in the existing transport locks), one Rust allocator/unwind graph, and the existing checked C shims. The initial 7,801,000-byte static template SHA-256 `2a18bba9522be465740e1537cbc68ac313151cd7ce5f075e6517a1131f075f00` was produced by the offline [release renderer](../scripts/build-aot-linux-secure-stock.py) with explicit cached Rust1.100.1, Zig0.14.1, LLD23.1.5, target CRT/libc/compiler-rt/unwind records. Repeat link was byte-identical. Compiler build validates source coverage, asset, ABI and notice digests with no host discovery. The target asset contains no private maintainer home/build paths (source, registry, build and toolchain path remapped). The first candidate's sysroot-path scan failed and was corrected before this asset; no earlier binary is shipped.

The exact [legal notice bundle](../crates/wang-aot/assets/stock-linux-secure-NOTICES.txt), SHA-256 `6225e843e3731b6d3de45527d7396a19fa77ba4a96ce0bffe0c3e9dea4b41baf`, is incorporated into the standalone secure executable's read-only segment; 60 resolved registry package notice sets include nested ring/BoringSSL/fiat licenses, Rust target library/toolchain copyrights and ordinary Zig/musl notices. File bytes are retained, deduplicated only on exact content hash. The initial [physical dispatcher table](../crates/wang-aot/src/secure_stock_abi.txt), SHA-256 `93836f1c89dd766b5bdfa875d55eb09175950a7decde603941ba7a7747f9be6b`, independently matched all eight original C shim signatures and actual AOT import declaration widths/arity. Only exact official imports select the provider, and the linker resolves only ordinary runtime exports plus those eight dispatchers; arbitrary same-prefix and raw `proof_feed` symbol forgery reject. Metadata-only ABI-fingerprint refresh binds all source/lock hashes and exact unchanged asset/notice bytes, preserves previous manifest/renderer lineage in release receipt, and does not claim a second archive compilation. Final source manifest SHA `f2d7c21c0dbb18a14ad60b7b7d048cb18334d575586f6b27c4069496b601f052`.

Actual direct `CWANG=0` Wang compiler SHA `6fdfb5f27f0ba849518a9791eb18ed4c4bda66aaf3972310fc38e95a01b63d41` after signature guard: three targeted AOT tests (exact dispatch/raw symbol denial, width/arity, mismatched signature fingerprint) passed. Independent macOS clean build sandbox denied network/arbitrary external exec/original user tool/cache access, poisoned operator archive paths and CC overrides, zero invoked tool guards and zero sampled build children. Exact public proxysss-wang source `82f0c8de62ad8b07ddbc0452246a47a1e17be1da` produced 5/5 static x64 ELF artifacts, final bit-identical to immediately preceding actual runtime gate compiler `2d636f80a6e14828cda58fc3a7c2a3969fafdee011d8b35389d59b47abb70acf`: plain gateway 808,896 bytes/no secure notice (`1620df61`), H1 TLS 7,547,589 (`959044e9`), H2 TLS 7,529,476 (`092b72c7`), H3 7,513,471 (`4cc210ec`), H3 peer 7,490,316 (`9f937ee8`). No PT_INTERP/DT_NEEDED/W+X load, explicit NX GNU_STACK. Raw `Ptr.Resolve` rejected before output and Apple/Windows TLS targets refused (3/3 negatives). No redundant runtime rerun after exact byte equality.

Actual independent bounded Kiri network-none Linux amd64 guest on ARM64-backed host (not native physical x64 claim), 1CPU/384MiB, exact cached image, synthetic private keys created only inside disposable guest, container cleaned: H1 independent Go TLS1.3/HTTP1.1 verified SNI/ALPN/trust, wrong CA/name refused with zero unauthorized origin requests, exact 32KiB binary duplex and recovery (two authenticated origin requests); H2 independent Go one client/one origin TCP, held upload independent fast stream, exact 256KiB duplex, request/response trailers, authority isolation, cancellation/reset surviving stream, wrong CA/name/H1/no ALPN/plaintext refused with one origin attempt and no application bytes/replay; H3 same mature stack scoped QUIC lifecycle/drain, 32KiB active/trailer complete alongside idle, no new stream/admission, forced cancellation/deadline and stale/dangling markers refused. This does not claim independent H3 interoperability, physical x64 speed, TLS/QUIC throughput, secure provider parity on Apple/Windows, or production PIE/ASLR. No external user C toolchain, archive, or SDK is required for this stock path.

Scoped checkout attributes preserve byte-exact runtime sources/manifests/notices and binary assets; actual tiny `core.autocrlf=true` fixture retained six exact payload/source/lock/script bytes. Inherited root LICENSE is canonicalized only from CRLF to LF for provider validation; any other content change is refused. No live checkout mass renormalization.

## Official bounded Ed25519 stock extension

The initial eight-dispatcher secure asset above is now superseded by the
nine-dispatcher compiler-owned asset in [bounded Ed25519](ed25519.md).
Exact asset SHA10f9c3021be7491e8eeecd908b272d8ab8609a7b1382477e32d82392b3b9ed32
(7,800,720 bytes) adds `wang_crypto_verify_ed25519 3 i64 i64`, owned checked
byte carriers only, typed WBC810 and no arbitrary raw provider import.
Same pinned Ring0.17.14 already in graph; notice bundle unchanged. Ordinary
stock template unchanged. Actual Linux x64 guest Ed25519, desktop VM/WBC,
and final unsupported modes refusal documented separately. No native
Apple/Windows or installer trust/activation claim. Adjacent official secure
provider H1/H2 independent actual and H3 minimal recovery passed on the
new asset; see exact final comparison below.

Final compiler SHA
`afc6a807544132929773d7fa833d85f7eeda60d5c6c9f2a47e264657f1d12e8b`:
independent clean direct stock0 builds 8/8 (five ELF plus three prior
unsupported guards), zero external executable/network fallback. The five
artifacts are byte-identical to the immediately preceding actual cohort
from compiler39457c36: plain `1620df61ed666f987d213e7a1daab17bc5a3ac7f047d7c072c829385de797615`,
H1 `cdcbcb2c8689bd9d2625c9167eb9af8f6497d6cce889bed4a3251fb7536501d9`,
H2 `4c970dffa93a5b0b99fe1a29e04cf32fe32eccb30b3a1820f09f0e3a1e73aa10`,
H3 `1e6d8e18f2f030efc437154349f5882fbb44df1b9eecfa46f06e6a29c458f2b2` and
H3 peer `9980e874a35ab27334aa86adad91a25c5570f1eeffbed2cc2ad0c43c784e6314`. Actual bounded Kiri amd64 guest on
AArch64 server passed independent Go H1 TLS trust/name/SNI/ALPN/32KiB
duplex/recovery and H2 ALPN/256KiB duplex/held-fast/authority/reset/trailers/
no replay (bad CA/name/ALPN/plaintext zero app bytes); H3 same-stack
one real request/response recovery only on this asset. Full earlier H3
lifecycle/drain receipt belongs to the initial asset. No duplicate execution
after exact byte equality, no physical x64 throughput/production claim.


## Apple arm64 scalable stock0 provider

The existing `in-tree-macho-experimental` provider now replaces the former fixed 64KiB per-section template (no fallback). The current [arm64 release receipt](../crates/wang-aot/assets/runtime-arm64-macos.release.json) has exact asset SHA-256 `2a63b578d1415d696f40f45d2058e5182b98f1c159987597b9892b2eda5c2da5`, source manifest `0b02731f46721bcf74b9adeaf35e201a9d788f164fa1f12cc4ec5e341038ec66`, renderer `441864e222a207223691b6323fd58a78c3bc25b566a58923a37a9ba8bf423b43`, unchanged exact notice `43330e2385dfeb2b0eb9056889ffee7346dedfa6a990b813ee94857452b11b32`. Maintainer-only Apple clang21.0.0 explicit chained-fixup deployment target macOS12 (declaration, not physical version12 proof); explicit CWANG=0 Apple ARM64 requests below macOS 12 (or explicitly versioned Darwin kernel below 21) now fail with `E_APPLE_STOCK_DEPLOYMENT` before output rather than silently emitting macOS12; `wang targets --json` exposes this exact minimum declaration, not physical minimum-version approval. The writer rejects forged debug/common/anchor imports, non-instruction branch targets and one-past logical text targets before image publication; repeat link byte-identical, only OS libSystem import, no redistributed proprietary SDK stubs or private maintainer paths.

Three separate RX/RO/RW user segments start as 16KiB physical placeholder pages at fixed image-relative sparse virtual gaps (4MiB maximum each), with explicit following LinkEdit gap. The template is only 296,752 bytes versus prior 461,808, not a larger fixed padded image. The in-process writer measures actual object sections and notice, grows page-rounded file extents only as needed, checks disjoint file/VM segment ranges/protections, exact load-command kinds and LinkEdit bounds, no dyld fixups in user/LinkEdit segments, valid runtime entry branch, checked BR26 executable targets and paired local GOT page/offset relaxation. Reject unsupported relocations, malformed object/asset/over-capacity before publication. Check original ad-hoc CodeDirectory pages, update exact file/LinkEdit offsets and reconstruct all SHA256 page hashes/CodeDirectory lengths internally; keep runtime __TEXT executable metadata fixed and verify final signature again. No host codesign, linker or SDK use in user build. Still bounded 4MiB per section and existing supported Cranelift relocation subset; not general native objects/absolute-pointer/unwind or complete Apple provider parity.

Actual compiler `4cbf3d6fc4c6be2be0097baa5301ec66750ab8fe5ea922af9f2a20d4e21d5295`: focused AOT3/3 (genuine >80KiB Cranelift section deterministic output and rejection, executable metadata checks); independent clean Mac build sandbox denied arbitrary external exec/network/original caches, zero guard invocations/sample children, Hello/TCP/entropy3/3 and genuine 81,922-byte source literal1/1. Each basic standalone physical arm64 macOS27.3 artifact is 296,752 bytes (72 signed pages; exact hashes a5c08f70 / 91f7f854 / d1c674ae), large literal 379,312B SHA `94c5dbffa091298f3154392629e150cef054342c3595339e2e29c9314fc39151` (92 signed pages, actual user RO96KiB, RX/RW16KiB), all PIE, only OS libSystem, no W+X/NX stack, exact notices and independent `codesign --verify --strict` after linking. Physical actual empty-PATH/fresh-HOME all four outputs correct and targeted native `@Test` arithmetic1/1.

Independent isolated scalable layout feasibility previously exercised actual ASLR two different runtime image slides with fixed relative RX4MiB, genuine Cranelift Noto A/CJK glyph source object (actual text48,076 bytes; dynamic signed result322KiB and exact glyph digests/advance), and explicitly synthetic padding of genuine TCP object across all three sections to final693,040B, exact TCP behavior and RO sentinel. Six malformed fixture rejections (signature hash, W+X, entry, user dyld fixup, unsupported relocation, >4MiB capacity) emitted no output. First too-large virtual spacing caused maintainer ld compact-unwind 24-bit limit and was corrected with scoped 4MiB gaps before release; no false success claimed.

Previously failed real pure application capacity gates now pass on the exact frozen scalable compiler: OpenSpine installed updater [public receipt](https://github.com/neko233-com/wang-gui/blob/fa77fcb8a0524e02698d8486526ca7b7db1cec3d/updater/README.md), exact source-file SHA `905a12d8ffe21aab1510241549682b9b740ff2e271d7a95301c759b983bfacfb`, v3 dependency lock SHA `9733bb682f87c640c71d9ab7287f7dba02a2a60a8b720774a1e35cb935fe5073` (GUI `a2cf06607acd40e45d482858a822c458a0b07142`, installer `cb3653704d43c15dfbd3b08244ef902e03239963`), native5/5 clean HOME/PATH empty, 419KiB Mach-O SHA `7a2712c80ff7657f3308a3aadcfb3c72add9328fed8866f1e2239edaf0beffdd`, exact same draw/hit/dialog/action digests as VM. Independent installer CLI source `e56a8b5`, native read-only synthetic gate20/20 including shell sibling path spaces, input hashes unchanged, arm64 Mach-O `d25a7b4ef4b7c1481c836e479340cdbf5efdc096da6bc7a2265042a862d5629f`. No actual install, OS GUI/GPU, stock secure protocol provider, earlier macOS hardware, or formal all-platform signoff claimed.

Apple arm64 initial [typed stock0 Metal offscreen surface](gui-stock-surface.md)
now has actual Wang native GPU readback, checked owner/generation/packet ABI,
separate exact bundled GUI profile and clean environment execution proof.
VM/WBC explicit Unsupported and physical/visible GUI, Windows/Linux, texture
atlas and physical/visible GUI remain separate acceptance gates. The later combined GUI+secure profile is scoped below.


### Bounded high-relocation applications

The Apple stock writer now bounds relocations by actual aligned user
instructions, not an arbitrary 65,536-record cutoff: at most one unique
32-bit relocation per four bytes of admitted text and at most
(4 MiB - 16 entry bytes) / 4 = 1,048,572 records. The existing 16 MiB
raw object/file-range limit, 4 MiB per user section, symbol limits, exact
BR26 and paired GOT relocation forms, duplicate/overlap/out-of-section
rejection, segment protection and internal signature checks are unchanged.
A fallibly reserved compact sorted table (24 bytes per entry on the
64-bit compiler) bounds relocation lookup storage to under 24 MiB;
template relocation admission remains 65,536. No additional relocation or
host-tool fallback is introduced.

Exact grouped compiler
`09803fa81da7b752a2cfe614bfb803eafa09d39b3b8a08ba068ea1d35592686e`:
focused relocation budget and real Cranelift/signature tests 2/2.
The previous actual cutoff fixture (32,763 SHA calls: 65,535
relocations) accepted while 32,764 refused before publication. The latter
now builds with explicit CWANG=0, empty PATH, fresh HOME, no plugins:
actual object 918,432 bytes, text 393,256 bytes, exactly 65,537
relocations, object SHA
`077ee843d6280dbdc4b93fe327ec5588bac7e33d1b97ec4bab93c36b54c1c20d`.
Signed native output SHA
`3ca732ea63ba74219dae3549f6f3d4f72fcbedfa2d5b6aa9cc955807a8919319`
passed independent strict codesign verification and actual physical Mac
execution; final SHA chain matches independent oracle
`883b5b0c1b1af98c8425cbacf84a09d65683911d626eb439ea6d0370d170ff02`.

The real combined typed OpenSpine Dev application on that exact compiler
also builds and runs: object 1,932,448 bytes, text 836,524 bytes, 68,726
relocations, object SHA
`a278b0494302ac8f636735493bb3cb7826e474ace259894f4d942f5c5a9bade0`,
native SHA
`5c264ae63dccceff4b2111b148dd88da83ca77e07ec1069f614999842d6a201c`.
Release remained 60,383 relocations and the previous native executable
bytes unchanged. Both actual private project sessions passed PNG/GUID
reviewed rename, undo/redo, new-only save, scrub and verified BMP with
seven negative cases per build; old fixture unchanged. This demonstrates
the bounded real application shape, not arbitrary object support or
all-platform production qualification.

## Official Apple arm64 secure stock provider (verified experimental)

The separate compiler-owned secure profile now supports the nine exact typed
TLS/H2/H3/QUIC/Ed25519 dispatchers on Apple arm64 with `CWANG=0`. The ordinary
Mach-O profile and the Metal GUI profile remain separate. Reachable exact
compiler-emitted symbol imports select the profile deterministically;
unknown dispatcher names and raw private provider symbols are rejected.
Only ordinary runtime exports plus the canonical typed secure ABI are
admitted from the secure asset. In this original separate-profile receipt,
mixed GUI+secure requests explicitly refused before output; a later reviewed
combined provider now has its own scoped gate below. No user
archive, external FFI, tool download, external process/linker/SDK or hosted
fallback is used. The existing bounded sparse 4MiB-per-user-section writer
internally validates and regenerates the ad-hoc CodeDirectory; secure and
ordinary profiles import only OS `/usr/lib/libSystem.B.dylib` (PIE, NX stack,
no W+X). Apple minimum macOS12 is a declaration, actual physical macOS27.3.

[Exact release metadata](../crates/wang-aot/assets/runtime-arm64-macos-secure.release.json):
asset SHA256 `940b81abdf9e11d2b45e7c97f9680eac8a9780168610affca52611b6fdec6ab1`
(5,235,608B), 50 source inputs manifest
`6aa5a57e8deb391f3faa8f1d5cfc8e6008a1f581ef370f934fdb5a63a7c5fea7`,
canonical nine-dispatcher physical signature fingerprint
`be2cf2edbde1b813b0d84f0db4b1c95ceb62f4d094a8f8e040f41b9dd79810ad`,
exact 59 registry package notice sets plus target Rust/base notices
SHA256 `30f71f4f3264c470f8d383d38129a367d6324dd81f1b6714af7af9b520140a58`
embedded in signed read-only bytes. Maintainer-only locked offline Rust/Apple
clang build, repeat link byte-identical; source/build paths remapped and
checked absent; no redistributed proprietary SDK stubs. Final asset and
source/notice receipts are target-bound; cross-host hash inputs use LF, exact
binary/notice bytes remain unconverted. First remap attempt missed lexical
vs canonical own scratch aliases; corrected final asset passed path scan.

Exact compiler SHA256
`13d2b4c4cded37d5eb0b22e5f315c7496b8c3f7ef8d158d824357cf8a46dfec4`:
focused AOT1/1 (deterministic secure/ordinary profile, signature and notice,
unknown/private imports, hosted and mixed GUI+secure rejection). Independent
clean stock0 build sandbox denied network and arbitrary external exec/original
cache access, fresh HOME, poisoned CC/operator archive overrides, zero guard
invocations and sampled child processes. Eight scoped build cases passed
(six signed Mach-O outputs, two early negatives), exact `codesign --verify
--strict` independently after build; user build does not invoke codesign.

| Artifact | Exact SHA256 | Bytes | Signed pages |
| --- | --- | ---: | ---: |
| Ed25519 vectors/bounds | `de8e1f9ba294de59fb4072b4c2e72df6039a5eb5339666aabbd8a9f5c0502691` | 7,101,472 | 1721 |
| Ordinary (no secure notice/profile) | `223ae46259c30660d1774637bc21fbfbed61f0d9ab7fbe24fc8d1a57023e79ca` | 296,752 | 72 |
| H1 | `28a8c8585edba2ff2d2296901306fe3fd4eb2f127ac02354c03b868539809756` | 7,184,032 | 1741 |
| H2 | `16291a7affce32873d3c0ef36a479ebfe72e6eefcef4fe220e803d6f7726bb0e` | 7,151,008 | 1733 |
| H3 | `f7383fa8945f914ab7023a1152bc840accb7a4203d3c213cfef6d223160d1d1a` | 7,151,008 | 1733 |
| H3 peer | `9bd9b7d0bb5c11705026b23691695df1334d7c155d91cd4c070574b14147783c` | 7,117,984 | 1725 |

Exact stock0 native physical Mac execution: Ed25519 RFC8032 two vectors,
wrong/tampered signatures and bounds, and plain stdout passed with empty
PATH/fresh HOME. Gateway source pinned `proxysss-wang` public
`49303547edaef094683b4feb87c970457342b3be`: H1 independent Go TLS1.3
SNI/ALPN/trust, wrong CA/name 502 before application request, exact 32KiB
binary duplex and recovery (two authorized origin requests); H2 independent
Go one TCP each side, held/fast independent stream, exact 256KiB duplex,
request/response trailers, authority/header policy, cancellation/reset +
surviving stream, wrong CA/name/H1/no ALPN/plaintext refused without app
bytes/replay. H3 same mature stack bounded drain: active 32KiB/trailer,
idle/no-new-stream/new admission denied, forced active cancellation,
stale/dangling marker; actual final fixture exit0 and owned child/scratch
cleanup. The independent peers use synthetic local-loopback TLS identities;
Mac fixture changes only paths inside owned working directory and Bash3
empty-array trap cleanup. Initial H3 missing script, then lexical `/tmp`
path and old Bash cleanup failed as fixture issues; exact artifacts unchanged,
only affected H3 final rerun. No independent H3 interoperability, new
throughput claim, then-unavailable mixed GUI+secure profile, physical Windows provider,
production release parity or comprehensive all-platform signoff claimed.


## Official Windows x64 Ed-only stock0 provider

The [exact Windows Ed25519 compatibility receipt](ed25519.md#official-windows-x64-stock0-ed-only-profile-compatibility-verified)
records the dedicated prelinked PE profile and actual generated native-test
2/2 Wine amd64 guest on ARM64 Kiri. Ordinary stock PE remains unchanged;
Linux/Apple secure providers and Windows MSI stay separate. Final stock0/unset
clean build uses no external tool or network; mixed MSI/Ed, Windows TLS/H2/H3
and explicit1 Ed are rejected before output. Physical Windows remains pending;
this is not full stock0 or signed release qualification.

## Official combined Apple arm64 GUI + secure stock0 provider

The fourth Apple profile is selected only when reachable compiler-emitted
imports include both exact GUI and exact secure dispatcher sets. Ordinary,
GUI-only and secure-only select their original byte-identical release
templates (`2a63b578`, `de99d4b3`, `940b81ab`); no silent selection or
fallback. Combined symbol authority is ordinary exported definitions + four
GUI and nine secure typed physical signatures. Unknown/forged/private
symbols fail, and any ABI/source change invalidates the combined release
until regenerated. The compiler asset build validator verifies the exact
source union, both ABI fingerprints, exact concatenated notices, import
declaration and actual exact defined symbol set; the bounded Mach-O writer
checks the final embedded asset digest, profile, global export set, W^X,
original signature and internally regenerates final page hashes.

[Exact maintainer release metadata](../crates/wang-aot/assets/runtime-arm64-macos-gui-secure.release.json):
asset SHA256
`4755a8ffb345b4e2ea77d3a6a759baa2fc7854c60079e5dc8bf3794b5c94045f`
(4,324,208 bytes, smaller than the separate secure template with the explicit
export list and stripped internal symbol table), 59 exact source inputs
manifest `cf4deb3ed366b0d8d98aa66fffbdb52ef09ffbc27b10e60e5ca78b43316da9e1`,
canonical combined sorted 13-signature ABI fingerprint
`5e416b094a2471456410533202a99260e23053cfb72ae82d36901af97fb4eb9a`,
exact 270 ordinary +13 typed 283 defined global names fingerprint
`3eee29bbccf1ec9ea6dab8015bdea9bf0494326744259d3d10f7b84f904b4931`,
same exact secure + GUI redistribution notices 1,855,517B SHA
`611d7331305270eba8f3823f9818609eaa90c0035277aa5ba0bfcbc107c07b4c`.
Both contributing canonical ABI table fingerprints and both release/source
closures are also checked. The exact five OS-only direct imports are
Foundation, Metal, libSystem, CoreFoundation and libobjc. This is a
maintainer-only locked offline Rust/Apple clang+SDK build, repeat-link
byte-identical, canonical path remap, no proprietary SDK stub redistribution
or user C compiler, SDK, Rust toolchain, archive, dynamic user dependency,
codesign process or network acquisition. Exact cross-host hash-tracked GUI
Objective-C/ABI/renderer inputs pinned LF; no root-wide renormalization.
Maximum section/relocation scope remains the existing bounded PIE writer.

Initial isolated link passed signatures/imports but verifier rejected extra
mature internal H2/H3 global names. Corrected maintainer explicit export list
passed, no raw globals admitted. Actual isolated synthetic mixed typed Ed
RFC/invalid/bounds and offscreen 24×16 Metal readback in the same process
signed image `9b8a978ab165da0027052c1c83bd1a3d13647d651ba00aa1a313f7c2bafb5d12`.
Adjacent genuine prior Wang H1 object linked to the same asset with isolated
maintainer writer then independent Go TLS smoke passed; neither is counted
as ordinary compiler selection until the following actual integrated gate.

**Integrated physical Mac stock0:** final exact compiler
`7d2766141bcb6353d5dfadce1af2f548d116951f08c81c26c629f91aa5345831`,
focused AOT1/1 (deterministic ordinary/secure/mixed, exact signature and
notice, profile/unknown/raw symbol denial). Independent clean native build
sandbox refused network, arbitrary external exec and original user caches;
fresh HOME, poisoned tool/CC/archives, zero guard invocations or sampled
children; four cases passed (mixed signed executable; Linux and Windows
mixed GUI explicitly unsupported before output; arbitrary Ptr.Resolve
refused before output). Same native Apple artifact signed PIE/W^X/NX and
five exact OS imports, 6,289,136 bytes / 1,524 signed page hashes verified
independently and `codesign --verify --strict` only after build.
Exact mixed Wang source-file SHA
`02f926b8761e6719ac064e27494aec21f57b397a9a5676ed92aa3eb2105b1482`,
source strict 6 modules/87 functions/4 structs/ownership0; composed from
the exact existing native GUI pixel/owner/cap fixture and Ed25519 tests at
core `495e8e7f` and fixed H1 gateway source at proxy `49303547` (rename
the two original mains, call Ed+GUI before gateway, report fixture success
to stderr so unchanged ready protocol remains stdout). Actual Mach-O SHA
`1c04f640438d36d671a42a4c1fc4034921bee09aa3f6e19031a30331c9c68cc0`.
Four independent real Wang startup processes each passed both exact RFC8032
vectors, wrong/key/message/tamper/length bounds, real offscreen Metal RGBA8
pixel/owner/generation/frame mutation/cap/stale behavior exact digest
`d899dea30337bc611d1092c62833d274946ce17348b97884e28d57ec2ce6491d`,
then independent Go TLS1.3 SNI/ALPN/trust, 32KiB binary duplex, wrong CA
and name refused before application bytes, exact two authorized origin
requests and recovery. Local synthetic fixture only, all owned key scratch
removed. No visible UI, texture atlas, public service, installer update or
activation, independent H3 interoperability, combined H2/H3 native runtime
qualification, Windows GUI/provider or production/all-platform claim.

Actual Apple typed GPU texture v2 follow-up: [native receipt](gui-stock-surface.md#actual-v2-immutable-texture-follow-up),
explicit texture upload/close, generation/custody, Q8/Q16 UV, nearest and
premultiplied-linear actual tiny texture readback, exact regenerated GUI and
combined secure profile (285 exports) plus Reader WBC IDs retained. Ordinary
and secure-only assets unchanged; actual combined RFC8032+GPU v2 same
process. No full window/IME/material v3/OpenSpine or all platforms claim.

## Windows x64 D3D12/WARP stock0 surface-v1 provider (scoped crosslink)

The dedicated AMD64 PE provider is selected only by checked typed
`Sys.GuiSurfaceOpen/GuiSubmitFrame/GuiReadback/GuiSurfaceClose` imports.
Backend 2 explicitly requests hardware D3D12; backend 4 explicitly requests
the DXGI WARP software adapter. Neither falls back to the other. This is
offscreen WGDL/v1 (integer rectangle/triangle, half-open scissor, straight
source-over, opaque clear and tightly packed top-left RGBA8 readback), not a
window/present/input/text/texture implementation. Windows texture v2,
mixed GUI/secure/MSI profiles and non-console/staged/typed native publication
are explicitly unsupported before output; ordinary stock PE and lean Ed25519
profiles are unchanged. VM/WBC still refuse the physical GUI surface.

Limits: four process surfaces, 2,097,152 pixels per surface and 8,388,608
aggregate pixels, 4,096 commands/196,640 packet bytes, 8 MiB readback. The
provider validates the complete WGDL packet before any submit, uses a
nonreused generation and owner-thread token rather than a reusable thread
ID, and bounds the device fence wait. Failed pending GPU work remains
quarantined in the capacity limit until safe release; no stale frame is
returned. No raw Wang pointers, arbitrary DLL resolution or runtime shader
compiler.

Release asset `runtime-x64-windows-d3d12.exe` is 61,952 bytes, SHA-256
`c99cd6ef1c61a84e9433acbb4bffcd8ffce84700da13dab7e5e7f86fff464172`.
The source manifest binds 39 exact canonical inputs, 20 named runtime
exports and 56 exact named Windows OS imports, including DXGI/D3D12 and
BCrypt; no D3DCompile or proprietary SDK stubs. The fixed Wang-owned
HLSL and exact VS/PS/root-signature bytes are tracked with individual
SHA-256 and the compiler validates the source closure and shader arrays.
Wang MIT, exact Zig 0.14.1 and MinGW CRT notices accompany the asset and
linked image. Maintainer-only release builds used Zig 0.14.1 GNU x64
Windows COFF, LLD static linking, per-function/data section dead-strip,
`--dynamicbase --nxcompat`, and the audited exact runtime translation units,
`D3d12Slots.S`, named map and fixed D3D12 C adapter. The linker first
reserved four 4 MiB virtual sections; canonicalization removed the zero
raw tails to 4 KiB seeds, retained their RVAs, repacked raw file offsets
on 512-byte boundaries, preserved runtime import/IAT/unwind/TLS/base-reloc
records, zeroed COFF timestamp/checksum and recomputed code/initialized
data totals. Two raw release links canonicalized to byte-identical
templates. These are release inputs, never a consumer toolchain requirement.

Unlike the previous fixed 64 KiB Ed-only writer, the new profile admits
up to 4 MiB per RX/RO/RW/relocation virtual reservation and materializes
only actual bounded payload, not its full reservation. Runtime RVAs,
named imports, unwind/TLS/IAT and original DIR64 fixups remain exact;
the generated COFF uses the existing strict AMD64 relocation set and
rejects out-of-range, overlapping or crossing-page absolute targets.
This is not unlimited/general runtime linking: additional unexported
runtime symbols and unsupported relocations fail explicitly; Ed-only
scaling and larger installer application closure remain separate work.

**Physical OS feasibility, not integrated typed-runtime signoff:** on
Windows x64 build 26300.10075, an independently bounded maintainer D3D12
probe rendered 16x16 RGBA on an actual NVIDIA GeForce RTX 5070 Ti
(10de:2c05, hardware flags 0) and separately the DXGI WARP Microsoft
Basic Render Driver (1414:008c, software flags 2). The clear and clipped
rectangle probe passed on both; the fixed shader rectangle+triangle
straight-alpha/scissor probe independently matched all 256 pixels exactly
on both (clear 163, rectangle 42, triangle 29, overlap 22, maximum channel
delta 0, alpha 255 at every pixel, row pitch 256, fence 1). No fallback
occurred. This used the installed OS API in an isolated maintainer
diagnostic and generated the exact bundled shader bytecode; it does not
prove that the current typed Wang PE has run physically. Physical
typed runtime, GPU lifecycle stress, texture/text, native windows,
performance, and production release qualification remain open.

Final exact compiler SHA-256
`2574e48de603dd4fda95a8ba49db9922d2d9322a3d7fb1df4acb31c7370b9af5`
passed strict checked-source ownership and targeted AOT native crosslink
with fresh HOME, absent PATH, poisoned compiler overrides, denied network,
absolute child execution and pre-existing user compiler caches. The hardware
fixture PE was 53,962 bytes SHA `de3c6b856632cf7dfcf31f2d33b5b7f0db6f09fd52aafe0c4aed4a1d4eac3b26`;
the separate explicit WARP variant was 53,962 bytes SHA
`46bd670dbd2901bbd74fc18eb325ebda6da95e07c80630586b9eb1e1d18e1b29`.
A real typed surface program with an 80 KiB source string emitted a
134,346-byte PE SHA
`66c7d77496bcb6b1a7f968a62a9ce7b2a1a88d9fe7042a86ed79c451e0b0a4ec`
(ordinary genuine AMD64 COFF RO section ≥81,920 bytes). Repeated native
object links were byte-identical; the focused AOT test and the existing
Ed-only adjacent AOT test passed. Unknown typed dispatcher/altered template
and Windows texture/mixed Ed+GUI cases refused; the latter two created no
output path. A larger historical Metal fixture remains outside this exact
profile's admitted runtime/relocation subset (unexported hex/cancellation
and a generated cross-page absolute relocation); no safety guard was
relaxed to pass it. All three new Windows images are crosslink/structure
evidence only, not actual typed Windows execution.

### Official Apple stock0 font-only profile (scoped)

[Exact typed font provider](font-stock-provider.md): compiler-owned verified
FreeType2.15.0/HarfBuzz15.2.0 with only OS libc++/libSystem, explicit
bounded held upload/digest/face/shape/hinted grayscale, actual native two
licensed fonts and synthetic CFF, TTC direct native engine. No user SDK,
compiler or archives; ordinary stock image unchanged. Font+Metal/secure,
Windows/Linux font, full custom GUI frame/atlas and complex Unicode fallback
remain separate gates. VM/WBC explicit Unsupported.

### Consolidated Windows D3D12 v1/v2 immutable texture profile

The earlier 20-export v1-only receipt above is historical. The current
dedicated stock0 Windows x64 offscreen profile also admits the existing
two typed `Sys.GuiTextureUpload/GuiTextureClose` operations (same checked
ABI, no new user FFI). Backend 2 is hardware D3D12 and backend 4 is explicit
WARP; neither falls back. Existing v1 geometry remains unchanged. WGDL/v2
has the exact 32-byte header, 96-byte records, Q8 screen position / Q16
normalized UV, mixed solid and textured triangles, half-open clips, nearest
and transparent-color-safe premultiplied-linear reconstruction, RGB tint and
opacity with source-over once on a linear RGBA8 target. The provider validates
all record shapes and all exact owner/parent/generation texture handles
before mutating a frame.

Texture limits: 16 live immutable textures per surface, at most 2,097,152
pixels / 8 MiB per upload, 8,388,608 texture pixels per surface and
16,777,216 across the process. Reserve capacity before allocation; fixed
shader-visible descriptor heap per surface; private caller-byte copy to a
bounded upload resource (≤9 MiB staging per in-flight surface), copy and
resource-state transition, actual completion fence before publication and
staging release. Failed pending work stays quarantined under the existing
capacity and owner slot until completion/device removal; lost device does
not claim a stale current frame. Close exact texture once; stale/foreign
handles and invalid whole frames refuse. No runtime D3DCompile, user shader,
SDK, external C toolchain, arbitrary pointer, window, or visible UI. No
Windows GUI+font/secure/MSI mixed profile or native texture performance
qualification claimed.

Current compiler-owned template 74,752 bytes SHA-256
`04156e98a79cd48f00ec63b1d7c05b1dec5ca0cb7dabbd6237a0867547aba1fa`,
two canonical release links byte-identical. The 28 exact runtime map
exports add six measured class/loop/Result helper calls (`wang_cancel_check`,
`wang_obj_get/new/set/set_type`, `wang_result_new`) and the two typed
texture calls, not a blanket runtime export. Named OS imports 58 (the
class runtime adds only QueryPerformanceCounter/Frequency; no new texture
DLL). The 41-file exact canonical source closure binds both verified fixed
shader families; runtime 67 DIR64 preserved. Previous genuine v1 HW/WARP,
class and ≥80 KiB object links are deterministic under this expanded asset.
The initial measured class-source SHA `17d00ca9d7d7094db6bf71ec006c20f54a68eb537242bc7a8cde2bcbde06affd`
emitted genuine COFF6425B with 96 relocations and precisely the six missing
known imports above. No historical fake successful claim for that old
v1-only class refusal.

Independent **physical OS** texture feasibility on Windows x64 build
26300: RTX 5070 Ti hardware and separately WARP software (no fallback),
2×2 straight RGBA red/green/half-alpha blue/transparent yellow, real private
GPU upload (256-byte row pitch), texture sampling and render/readback
fence1, 16×16 target. Across all 256 RGBA pixels against an independent
CPU oracle: hardware max channel delta1, WARP delta0, alpha255 on all
pixels; nearest, premultiplied-linear (no transparent-color bleed), tint,
opacity, UV flip and clip all exercised. Exact maintainer source SHA
`8fb2dce609f29cbc916f100cab13391871bbbc7efdbdf47dce761a295202cbfd`.
Texture shader source and tested/reproduced fixed DXBC: VS1280B
`7676b527187e3fe5cad4a21a6ddc98322571622e54905d8621866afcda40fe65`,
PS2452B `0995815f4124ee184e48011af53ab2655f929c81ee9c7eef300ac77725b2c478`,
root132B `52bac488ec7f3100d2bf7468728809f34e5baf8cd923a00a6252204713a0e94f`.
Maintainer-only generation with installed OS APIs; shipped compiler checks
all individual shader bytes/digests. The extracted exact v1/v2 parser
passed positive mixed shape and 17 malformed shape/bounds cases under
address/undefined sanitizers. These are scoped evidence, not physical
execution of the typed Wang PE.

Final compiler SHA-256
`560774f2fb72f8b40086d1186a298f17f53d6ebe956636aab79fecdd902bd4d2`
strict checked ownership and clean stock0 Windows crossbuilds with fresh
HOME, absent PATH, poisoned C overrides, denied absolute child execution,
network and user compiler caches: HW
`7eab4422f271e07a5090ca3d1f8073c3d8732e7d6777312bb11afc75c08e8e23`,
WARP `122c72c2a93d687500eed263d23e370297b64b2aa9ed8b8e5cd8adf1e4c3db16`,
class `0f55d67723127d4b7b234dc960210627ec300d785842df07ee2d5a09f2ff9c55`,
typed v2 both explicit adapter calls (72,906B)
`8fe3552d5bec41fb7d89cdcfd77f70e52f175de7bc137fa1300cbb74393f400f`
(repeat byte-identical), 80 KiB large fixture
`0c4ed7f9b35c245d959e6d0cb640f9ed2ec4d57488d1e5e82a39569a136a249d`.
The typed v2 fixture checks immutable caller upload, nearest/linear pixel
expectations, cross-surface and stale texture, malformed packet, last-frame
readback and explicit closes; these checks are compiled, not executed on
Windows in this receipt. Existing ordinary Hello remains byte-identical
`914035a43133c0d08befe12bf65c4f4dc6bdfd981ee8a0df4a60da0d2b896c84`.
Mixed Windows GUI+Ed, Linux texture and explicit hosted Win texture refused
before output; focused AOT object/asset/tamper D3D12 and adjacent Ed tests
both passed. See [scalable Ed-only installer preview](ed25519.md#scalable-windows-ed-only-profile-and-real-installer-preview)
for the separate exact Windows compatibility-execution evidence.

### Consolidated native runtime refresh: Linux and Windows stock profiles

One frozen common runtime source includes incremental SHA256, scoped
TCP listener close/using, the separate macOS cooperating writer and
Windows MSI authoring request changes. Linux/Windows release assets were
regenerated from exact cached release tools, not metadata-only refresh:
Linux ordinary ELF 578,392B SHA `467d1e856beae4c866b062ef721eeb4ae04dfcc8026d96a9be4f527e513c4e94`
(30 exact source files), Linux secure ELF 7,804,632B SHA
`30fd3327afec414ee140a7ffcac48bc84f19997b0cd9f22668373dad671f3b18`
(53 exact source files, offline locked Rust release 28.64s, newly rendered
secure archive SHA `c31d489605bf4f636e5ccd22b2d6b942d14b71015008e84c95134d8e670eba73`).
Both repeated links were identical; exact licenses/notices remain
byte-identical. Linux fixed ET_EXEC remains experimental; production
PIE/ASLR is a separate qualification.
Windows Ed template 436,736B SHA
`c2593d5d1100eb3c3b961acb15da8831e63f9d4fc9d4fee96b7cba9a65225984`
(40 exact source files) and D3D12 template 74,752B SHA
`e5a46e7b23012702d892c2294902c479b720be7ddf9a1ed5e9337ce6532ed52c`
(43 exact source files) repeated byte-identical with unchanged exact
named OS imports and notices. Ordinary Windows Types COFF SHA
`c5afb926ed175a4baad45d1d6c0d4e17f52d42111931c97fcfbba7fd6a09e8b3`
has exact source marker `wang_types_input_v1_3632b2eb96a49943dd3130093c5c89ffeeca6517057a1f0f1f606033345bb3f5`.
Unaffected ordinary FS, Log and Sync assets remain unchanged.

Exact compiler SHA `b0b70e536c15cfb93a9718e68f0fd65470ee0edc696f9b744ae5f0246e9d0c5e`
strict ownership and six stock0 clean Linux/Windows crossbuilds with
fresh HOME, absent PATH, poisoned compiler overrides, no external child
execution/network and denied pre-existing user compiler caches.
Linux actual cached amd64 guest on AArch64 Kiri, isolated network
namespace with loopback, 1 CPU/256 MiB, fresh HOME and absent PATH:
bounded incremental SHA vectors/caps `3f89af9cafd1ead0ba69611e430059d42b6b6797ebcb0ff7b8f99dfc58085660`,
130 scoped TCP listener rebind/close/accepted-stream cases
`702fb70d0a48f98c6a57a3f7bae16f3d31a01391ad3d06d8cb52c506005ab399`,
and mixed streaming SHA + RFC8032 Ed actual secure profile
`51bdf094269608a5e766c171e72405fe198a4cd5d6695031f2c2785f3cf6f4d1`
all passed. Exact three executable hashes and the one-byte owned asset
hash matched before and after; container removed. Windows crosslink-only
counterparts SHA `2384e441ee1073e222c4588edd8914f6ef38a83fa94b15d63741da644dfc0ddb`,
listener `c6f77889a3d0c4f3502a5264a7f8dbc247f60d120a15f393ebbb88b5cce3fd5b`,
mixed Ed `cea2978b9880e06b6382edaa46d192a6a9a76e60a0fd1df871834a4e67c38221`.
The same three exact Windows PEs also passed one scoped runtime
compatibility group in the cached Wine 6 amd64 guest on AArch64 Kiri
(network-none, 1 CPU/512 MiB, fresh prefix): all three exit0, SHA stream
PASS, listener-ok (including scoped rebind and accepted stream), SHA + Ed
stock PASS. All three original PE hashes and the one-byte fixture hash
matched before and after; guest wrapper exit0 and container removed.
First-prefix Wine initialization diagnostics only. This is compatibility
execution, not physical Windows or full all-platform production
qualification. Optional provider combinations remain explicit, not a
fallback.

### Windows x64 CPU window and frozen desktop providers

The compiler bundles one checked freestanding COFF companion for typed CPU
windows, selected only by the nine window imports. The ordinary Wang runtime
supplies startup and containers. The PE linker resolves dllimport references
through IAT slots and direct calls through jump thunks, with one import per
symbol. The old fixed PE template and Zig/MinGW carrier are retired. To
regenerate the object as a maintainer on Windows use
`pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -CpuWindowOnly`.
The two compiler runs must match. Asset validation checks the source list,
SHA-256, AMD64 COFF, typed exports and exact OS dependencies. User builds
perform no SDK or C compiler invocation. The provider uses Windows 10 DPI
APIs. Show policy 0 is a non-activating probe. Policy 1 accepts input.

Release candidate 48f7864c (Wang 1.1.0) passed the four native
[window fixtures](../tests/fixtures/GuiCpuWindow/README.md), including
normal close and readback, and the nine VM/WBC unsupported checks. The
OpenSpine workspace probe validated three 1920 by 1200 owned-client frames.
CPU is distinct from WARP and hardware D3D12. Combined secure and GPU
profiles, other visible desktop hosts and physical IME remain unqualified.

Language metadata comes from the compiler, while the 17 existing packaged
providers retain their original source and image hashes. The stock Linux
ARM64 secure image additionally validates both RELRO constructor pointers,
order and relocations before and after layout. The secure-dispatch probe
ran on Windows x64 and linked for Linux x64/ARM64 and Apple ARM64. These
checks alone do not validate a network handshake.

### Win64 secure profile interoperability

The unchanged WinSecure v1 image admits only its verified exports. Native
codegen handles unsigned string ordering and indexed list removal within
the checked WangStr and WangSeq layouts. Reading an owned byte buffer on
this profile goes through the existing Win32 file dispatcher and its
capability-checked op 7, then decodes the ephemeral hexadecimal payload.
It incurs transient hex storage. Ordinary Win64 still uses its direct
buffer shortcut. Raw TLS endpoint validation now consumes bounded decimal
IPv4 fields in one pass. Atomic byte replacement reuses the existing
length-aware op 11 on desktop stock POSIX targets. New-only writes keep
the distinct op 83.

With explicit CWANG=0, local CLI 4676c082 passed the following checks.

- Windows x64 `SecureRuntimeMix.wang` with bytes 00 ff 80 2a, repeated
  reads, ordered UTF-8 comparison and list removals. Missing input failed.
- `TlsRaw.test.wang` passed 3/3 in each of VM, WBC and native. The native
  facade passed six local TLS 1.3 peer modes, including truncated transport
  and untrusted CA. The detached peer socket is closed via socket.close.
- Native TLS ALPN H2 ran both directions with an independent Go peer,
  256 KiB streams, trailers, reset and wrong-ALPN rejection. The native
  QUIC/H3 pair used two local Wang processes with 256 KiB, concurrent held
  and fast streams, trailers and cancellation. This is same-stack H3.
- `TlsStaticProbe.wang` ran on Windows x64 and Linux x64 (Kiri WSL).
  `AtomicByteAtlasPublication.wang` ran on Linux x64, replacing a seeded
  file with the exact 86-byte PNG, checking zero bytes and write revocation.
  Linux ARM64 and Apple ARM64 byte-publication evidence is link-only.

### Window controls and Windows ARM64 unwind

Win64 stock0 adds three typed calls to the nine window operations above.
`Sys.GuiWindowResize(handle, width, height)` uses int32 logical dimensions and
returns a checked boolean result. Re-read WGW1 for the new physical extent.
`Sys.GuiWindowSetIcon(handle, ico)` accepts at most 1 MiB of owned ICO bytes
with bounded uncompressed DIB entries and AND masks. PNG icon entries fail.
`Sys.GuiWindowAppDirectory(handle)` returns UTF-8 directory bytes as a hint,
granting no file access. All handles are signed int64. Source VM and WBC
return Unsupported. Portable entries may share unused window functions.
A reachable window still fails on non-Win64 native targets.

Win64 CLI 66e22bc9 ran the native controls test with synthetic 4 and 32 bit
icons, the OpenSpine icon, an executable in a Unicode directory, invalid
offsets, resize/epoch checks and stale handles. VM and WBC refused all 12.
The focused Rust suite passed 25 tests. Windows ARM64 cross-linking now
uses paired physical callee saves, verified fixed allocation up to 2048
bytes including all frame areas, explicit extended epilogue counts and
producer-identified terminal pools and traps. The pinned Cranelift change
pairs registers before layout and tracks constant islands. PE verification
still binds exact bytes. Hello, combined provider introspection and the
OpenSpine CLI linked. Windows ARM64 execution, arbitrary frames, FP save
groups, PAC, probes and the visible window remain unqualified.

### Win64 isolated Dev sessions

`Sys.FsReadPrivateSessionToken()` returns `Result<bytes,string>`. On Windows
x64 stock0 this operation takes no path argument. It uses the current
sandbox root, requires read and traversal, opens the components relative to
held parents, checks the local NTFS volume and rejects reparse points.
The session root, data, cache and tmp require the current owner and a
protected single-owner inheritable full-control DACL. The exact token file
must have one link and a matching file DACL. The native helper checks
identity and protections before and after the bounded read. Callers must
clear returned bytes and keep all session material out of argv and logs.
The VM and WBC return Unsupported. Other native targets do not admit this
call. There is no implicit POSIX permission or ReFS fallback.

For maintainer rebuilds use the existing runtime builder with
`-PrivateSessionOnly`, then `-TypesOnly`. The private COFF is linked only
for the typed entry. The build validates source and image hashes, the
exact named OS imports and the independent Windows types marker.

The Windows x64 1.1.0 candidate with SHA-256
`ae93d92511651fd0e8b92f70a6c50f68e979d2995ab99c2a7dd0cc2d4f92cf4a`
passed the synthetic private session gate. An absent file, bad alphabet,
short token, hard link and extra ACE all failed. A conforming session and
the same session after unlinking the extra name passed. ReFS rejected the
session. The workspace check with locked offline dependencies and the
focused 25-test AOT group passed. This is local candidate evidence only.

### ARM64 PE relocation working set

The 0.2.0 OpenSpine CLI object has 131,155 COFF relocation records,
exceeding the former 131,072-record limit. The stock writer now checks
a 16 MiB relocation-vector budget before allocation. Both halves of page
pairs count. A monotonically increasing end offset in sorted section order
replaces the byte-address set. Overlap, alignment, page-pair adjacency,
target authority and PE size checks still apply. The focused 25 tests and
`cargo check --workspace --all-targets --locked --offline` passed. Compiler
ED5A710D linked the ARM64 PE with an exception directory, without ARM64
execution evidence.

### Apple arm64 visible CPU window

The stock linker selects an AppKit CPU window template for the twelve typed
imports in `gui_cpu_window_abi.txt`. It rejects mixed GPU, secure, MSI and font
provider imports and raw window symbols. Ordinary programs do not acquire
AppKit imports. This profile uses the software text renderer in Wang programs.
The bounded WGW1, WGIE and WGCP/1 packets share the Windows interface.
One main-thread window, a maximum of 4096 per axis and 8,388,608 pixels, one
drawable pixel per logical point, opaque RGBA tiles, committed-frame readback
and explicit owner close are supported. A resize invalidates pending uploads
and advances the epoch. Command maps to the editor control modifier. ICO
replacement returns Unsupported. Retina backing resolution, multi-window
support and physical input certification remain open.

Apple also accepts WGCP/2 for an editor-managed text focus. Offset 28 of
the same 96-byte header packs logical x, y and owner in 12, 12 and 8 bits
respectively, least significant field first. Zero disables interpretation.
Nonzero anchors require a nonzero owner and an in-bounds point. Publish
the anchor with the completed frame, including a zero-dirty-tile update.
WGCP/1 continues to require a zero reserved word and allows unmanaged input.

Apple WGCP/3 uses the same packet length and low 24 bits. Bits 24–25
identify the focused owner (1–3), bits 26–31 give the visible insertion
bar height (1–63 logical points). Zero disables input. Reject nonzero
words missing either field or extending below the view. Commit position
and height only on successful presentation. A height-only update keeps
marked text. Window moves, changes of screen or backing properties and
returning focus invalidate the cached screen coordinates. The rectangle
uses the end of the UTF-16 marked selection and current window transform.
Earlier clients keep their WGCP/1 and WGCP/2 interpretation.

NSTextInputClient exposes only the active marked span. The client maps
UTF-16 selected ranges to WGIE kind 8 with UTF-8 byte start and length in
A/B. Kind 7 commits text and kind 9 drops preedit. Each text payload is
bounded to 1024 bytes. Click, focus loss, resize and owner changes cancel
composition. Managed input consumes composition keys before editor shortcuts.
The editor retains ownership of document selection, history and validation.
Surrounding-document replacement and reconversion are unsupported.

For an arm64 maintainer refresh, use the ordinary Apple stock source closure
and the same virtual slot layout as the Metal maintainer build. Concatenate
runtime.c and log_runtime.c with a separating LF. Append an LF and
`#include "GuiCpuWindowRuntime.inc"` to the runtime_types.c translation unit.
Compile those units with Apple clang for arm64, macOS minimum 12.0, -O2
-DNDEBUG. Compile GuiAppleWindowProvider.m with the same flags plus
-fobjc-arc -fvisibility=hidden. Link slots, base, types and window objects
in that order followed by Foundation, AppKit and CoreGraphics, using the
Metal release linker's fixup chains and RX/RO/RW/LINKEDIT segment addresses.
Name the executable runtime-arm64-macos-window before signing. Require two
byte-identical links, strict codesign verification, exactly the typed exports,
the system import allowlist in macho_stock.rs, source SHA256 closure and the
image hash. No Apple SDK or developer tool is invoked by a customer build.

The scoped linker suite exercises deterministic selection, profile mismatch,
mixed-provider refusal and code signature bounds. The OpenSpine desktop-check
consumer exercises paint, tile readback, resize, second paint and teardown on
macOS arm64. This evidence is scoped to the stock CPU window.
