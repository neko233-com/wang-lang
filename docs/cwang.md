# CWANG: compiler-owned native toolchains (staged)

The intended final policy is `CWANG=0` by default, comparable to Go's
`CGO_ENABLED=0`: ordinary Wang native delivery must not rely on an installed
C compiler, linker, SDK, Zig, Rust toolchain, third-party dynamic library or
tool download. Operating-system ABI calls are not external C adapters.
This change is a scoped, **experimental implementation**, not final all-platform
default or production security sign-off.

| Configuration | Native provider during transition |
|---|---|
| `CWANG=0`, `--target linux` (x86-64 musl) | In-process stock ELF template linker. Fixed ET_EXEC, no PIE/ASLR. |
| `CWANG=0`, `--target windows` or windows-gnu x64 | Existing stock PE linker; external C compiler overrides do not opt in. |
| `CWANG=0`, Apple arm64 and other targets | Explicit unsupported before external tool discovery or output; no fallback. |
| `CWANG=1` | Explicit permission for existing hosted/toolchain/external C route. Stock Win64 may remain self-linked unless its specific hosted override is requested. |
| unset | Temporary legacy compatibility: existing provider selection continues until the compiler-owned desktop routes are complete and qualified. Not the desired final default. |

Values other than exactly `0` or `1` are refused for native delivery.
`wang targets --json` reports mode and provider without launching or probing an
external driver; stock unsupported is a configuration result, not a tested
platform. Explicit stock mode does not read/use CC/TARGET_CC/WANG_AOT_CC or
Zig alternatives. No third-party C/Lib/Ptr.Resolve/Ptr.Call compilation or
source-VM execution in explicit stock mode; pure pointer memory and registered
host callbacks remain separate capabilities. Operator TLS/H2/H3 native archives
require hosted explicit permission; unresolved stock symbols refuse rather
than silently link another provider. Wang VM/WBC build and schema paths remain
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
This does not promise a fully independent Apple SDK/toolchain route yet.

## Verification scope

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

The current fixed ET_EXEC lane deliberately does **not** claim production
PIE/ASLR, every native Wang runtime path, physical Linux x64/Windows hardware,
or completed desktop default. The next milestones are compiler-owned Apple
arm64, stock Win generation/session mode provenance, and native Linux
static-PIE (or another verified ASLR-capable linker design).
