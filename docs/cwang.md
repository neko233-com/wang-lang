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
and old Win64 persistent incremental cache/generation session/publication
are not admitted in this initial explicit stock mode (generation provenance
is not mode-keyed; old files remain untouched).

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

### Apple arm64 stock prototype

Exact public source `f9141c3461002a5f1f6a4e245fe933f5b0485180`,
compiler `037f6ff89647373cc6090660c3b673995d71405ddccaf30f8168ab1c83b58864`,
asset `37ff281585e9a382f86ddda10a45fb548451cf52104c0a3182ce6081fdecf23d`.
Current provider is `in-tree-macho-experimental` with a compiler-owned
template, bounded checked object relocations/import fixups and internal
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
