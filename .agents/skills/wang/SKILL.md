---
name: wang
description: Develop, inspect, refactor and verify Wang language code and embedded standard-library packages using exact CLI declarations, ownership checks, locked dependencies and focused local tests.
---

# Wang development

- Record `wang version`; inspect `wang capabilities --json` for actual backend/contract boundaries. A declaration or release tag does not imply production support.
- Choose a package using [the builtin guide](references/Builtins.md), then `wang api-reference --json --package <name>`. For project APIs use `wang symbols <path> --json`, `wang package-graph <path> --json` and exact source. Verify `wang <command> --help` instead of guessing commands.
- For project-facing bilingual HTML/JSON use the [external checked API adapter](../../../docs/api/external.md) with explicit reviewed local package roots (including child packages), exact compiler and separate curated metadata. For installed typed Git child packages that require a v3 lock owner, use the explicit `--lock-owner --locked-alias --cache-root` checked projection with exact provenance, not direct child guessing. Outputs remain ignored/local; missing metadata is structural-only, and inventory does not certify runtime/platform support.
- `site/docs/api/search.json` contains IDs, signatures, source and bilingual anchors. `semanticMetadata=false` is structural only; true can include internal-use warnings. Read current package contract/source. api-reference does not inventory every host primitive.
- Prefer verified builtins; otherwise use the explicit external repository skill and locked dependency ([external library policy](../../../docs/library-agent-skills.md)). Preserve locks and shared package cache; do not guess APIs.
- For an explicitly authorized historical Git package branch commit, `wang get . --install <alias> --commit <full-id> --reachable` proves bounded named-branch ancestry (max depth 512) before installing the exact snapshot. Default installs and tags remain tip-exact; keep same-repository root/subdir pins coherent and ordinary reads offline. Never fetch arbitrary SHA, repin silently or use `--reachable` for tag/range. For a cold v3 member graph needing a separate root dependency, declare both direct named aliases and repeat ordered `--install ALIAS --commit FULL_ID` pairs (max32) in one command; same-origin must agree. Complete graph is verified before one lock publication; existing snapshots remain offline. No implicit transitive fetching. Root-only named Git aliases can explicitly install into v3 using the same ordered pin pairs; legacy v2 ordinary behavior remains until explicit same-pin opt-in. Actual v3 lock drives offline proof, plain get preserves v3 and --update refuses.
- Syntax: `const` immutable, `var` mutable, `@Test` and annotations PascalCase, business filenames/types `DemoController.wang`, full names (`Result.Error`), parentheses on if/while. Match exact existing builtin/import spellings, do not mechanically rename public contracts. See `docs/language-reference.md`, `docs/naming-pascalcase.md`, `docs/ownership-model.md`, `docs/packages.md`.
- For module-private PascalCase value types, use contextual `private struct Coord`; unmodified PascalCase remains public. Certified private scalar POD trees (including nested child records) support checked synchronous by-value calls within 32 bytes; no public/FFI/erased/task or owning layout claim. See `docs/private-wide-pod.md`.
- `wang check <entry> --ownership` explicitly checks strict ownership; `wang test --strict` instead rejects empty/unsupported tests. Do not disable ownership or let borrowed aliases escape. The prior 34 implemented embedded packages passed explicit strict import; 35 packages are now registered including optional partial tlsraw (pure policy and adapter compile only); `soa` raw operations use scoped exclusive `var bytes` and caller-owned storage rather than retired persistent wrapping; do not silently clone large buffers.

- Collections use PascalCase methods. List/Array InsertRange(index, ReadOnlyList), RemoveRange(index,count), GetRange(index,count), LastIndexOf(value) use checked bounds and explicit supported element layouts; GetRange is a detached shallow/retained-value list, not a deep clone. Map conditional updates, Set bulk/order and Queue eager fallback are scoped to the documented ordinary types. See `docs/stdlib.md` §12; do not guess nested/owned coverage or lazy fallback.

## Incremental validation

- Default developer/test/release verification must explicitly set `CWANG=0` (PowerShell: `$env:CWANG = '0'`; POSIX: `CWANG=0 wang ...`). Unset also selects stock0; never use the historical hosted fallback, discover/install external C compilers/linkers/SDK/Zig or switch to `CWANG=1` to pass default cases. Unsupported stock targets or legacy hosted fixtures are real failures to fix; report provider/actual execution separately. Every official/first-party package, including optional TLS, HTTP/2, HTTP/3, QUIC, crypto and GUI, must ultimately work under stock0 with verified compiler-owned target providers. GUI should be self-drawn Wang controls/layout/text/style with consistent behavior; use only low-level OS window/input/IME/GPU surface ABI, not user-installed GUI frameworks. Current operator-supplied official protocol archives are only a temporary stock gap, not an exemption. Only arbitrary user-supplied external C ABI/dynamic FFI/non-official providers require an explicitly selected `CWANG=1` control and never count toward stock acceptance. Maintainer-only compiler/asset/host ABI tooling is not a Wang user-program prerequisite. See [CWANG](../../../docs/cwang.md).
- Windows MSI typed authoring is a stock0 Win64 candidate only: `Sys.MsiAuthoringDatabase(bytes,string)` produces no installation actions; VM/WBC explicitly Unsupported, Wine actual ACL custody red. Do not weaken ACL, claim usable MSI, or run installation; see [bounded evidence](../../../docs/msi-stock-provider.md).

- Inspect `wang test <path> --list-groups` or `wang test <path> --list --json`, then run affected file/filter only: `wang test <file> --strict -j 1`, then `wang test <file> --strict --native -j 1` where relevant. Reuse compiler/cache and one shared build lane.
- Ordinary real filesystem tests inside an exact installed Git v3 application use its existing locked root/member/transitive graph: `wang test tests/nested --strict -j 1`, native/WBC/list/result JSON share the selected entry scope. Keep Git disabled after explicit acquisition; no lock rewrite, symlink/outside or undeclared import bypass. Direct standalone `check/run <file>`, script/watch/session and explicit local workspace scopes are unchanged.
- Mac arm64 local development: `wang build-lib . --session --out NewCandidateRoot` accepts bounded LF frames `{"format":"wang-wbc-build-session/1","op":"check"}` / `build` / `quit`. Exact local source/manifest/lock and strict ownership, complete WBC only, atomic fresh generation pair, no activation or old generation overwrite. No declared deps/hooks or persistent cache; root-local marked hot/record classes and existing checked graph/typed collection/WNGR2 metadata require consumed package stable_id and complete provenance; Linux/Windows new session explicitly unsupported pending separate host gate. See [protocol](../../../docs/query-diagnostics.md).
- Run actual selected WBC: `wang test <file> [FILTER] --wbc --strict --result-json -j 1`; same checked case IDs as VM result JSON, complete WBC only and no fallback, explicit unsupported, per-case isolation/timeout. Also use actual archive/native executable fixtures in `crates/wang-cli/tests/cli_tools.rs`. Separate VM, WBC, native, host/platform receipts; link success is not execution.
- Synchronization is host-scoped; use explicit checked atomics and bounded waits. `sync.once()` requires begin's winning lease and explicit complete or fail; only Completed publishes success. For claim-only behavior use `sync.once_claim()` with try_claim/is_claimed, which does not publish initialization. For networking use `framing.inspect_window` when caller owns bytes, bounded decoder for fragmented delivery.
- For repeated bounded pages of one admitted file object use `fs.open_byte_reader`, `fs.byte_reader_size`, `fs.read_byte_reader_range` and `fs.close_byte_reader` (64 held handles, 1 MiB/page; close all paths; root replacement invalidates; not an immutable content snapshot). For one-off large asset pages prefer checked `fs.read_byte_range(path, offset:int64, max_bytes:int64)` (1 MiB raw window, recoverable `Result<bytes,string>`, independent held file per call; not snapshot). Use opt-in `read_byte_buf_limited_large` only for whole encoded assets ≤8 MiB; temporary hex/JSON amplifies memory. Do not bypass limits with unbounded reads.
- Prefer checked `Net.TryUdpBind(string) -> Result<int64,string>` with exact numeric IPv4 and port0 allowed. Stable full errors InvalidAddress/AddressInUse/AddressUnavailable/PermissionDenied/IoError; no DNS/IPv6 or silent fallback. On success explicitly set nonblocking and close; failed bind has no handle. Legacy UdpBind may trap. Actual Mac VM/WBC/native and later Linux x64 native adjacent gate; Win link-only. See [service I/O](../../../docs/service-io.md).
- Prefer `Net.TryTcpListen(string) -> Result<int64,string>` for recoverable
  listener startup; same exact numeric IPv4/port0 and full errors as UDP.
  Unix reuse-address only, Windows exclusive-address before bind, no reuse
  hijack, no phantom handle, default blocking; explicitly set nonblocking
  and close. Legacy TcpListen may trap. Native85/WBC801 checked Net capability.
  Actual Mac VM/WBC/native and Linux x64 native; Win64 PE link/imports only,
  no physical Windows proof. See service I/O; no DNS or implicit fallback.
- Bound input/output/work/retained state using tiny samples. Clean only owned scratch/processes, not other Wang instances. Prefer local/approved Kiri/Docker, no GitHub Actions cost or full regression by default. Full gate after features complete. Verify exact staged paths/authorized stable pushes; no implicit publish permission.

## Maintain

Regenerate/validate guide: `pwsh -NoProfile -File scripts/build-builtin-agent-index.ps1 -Wang <compiler>` and `-Check`. Update reviewed profile only with real source/ABI evidence. English instructions stay concise; authoritative bilingual behavior is the API reference. External repositories maintain `.agents/skills/<repo>/SKILL.md`.

- Native Linux x64 GNU/musl or Apple arm64 optional `Net.TcpReadyCreate/Set/Wait/Close`
  persistent epoll/kqueue owner: exact owned output capacity*16 compact records,
  READ1/WRITE2/HUP4/ERROR8/INVALID16, max16 owners×256 slots, explicit socket
  and owner close, no stale FD reuse or silent poll fallback. VM/WBC/Intel Mac/Win
  unsupported. Actual Linux musl and Mac native Wang/C lifetime proof,
  earlier Linux GNU actual receipt;
  not scheduler or gateway throughput. See [service I/O](../../../docs/service-io.md).

- Private credential files: `Sys.FsByteReaderValidatePrivate` and
  `Sys.FsReadPrivateByteReader` use the same checked held descriptor,
  current grant, effective UID/owner-read/no group/world/special bits,
  fail-closed detected ACL query, single owned maximum16KiB read with
  before/after size/mode and EOF sentinel. Wipe caller-owned bytes after
  handoff, always close handle; no path-stat fallback, immutable snapshot
  or all-memory/Windows ACL claim. Actual Mac VM/WBC/native and Linux
  x64 static guest synthetic ACL/foreign UID. See [filesystem](../../../docs/fs.md).

- Security entropy: use `Crypto.SecureRandomBytes(count:int64)` (1–65536,
  `Result<bytes,string>`, no partial/weak fallback) for fresh secrets/nonces.
  Do not use Random/Math.Random or legacy Uuid for keys, tokens, salt.
  Checked Mac VM/WBC/native and actual Linux x64 native; Win64 link-only,
  unsupported targets refuse. See [secure-random](../../../docs/secure-random.md),
  always check Result, never log secret bytes.

- Signature verification: `Crypto.VerifyEd25519(publicKey:bytes,message:bytes,signature:bytes)`
  returns `Result<bool,string>` (32-byte key, 64-byte signature, message≤1MiB,
  empty allowed; wrong signature is Ok(false), bad sizes are Error). Use only
  trusted pinned publisher keys and exact domain-separated signed bytes;
  valid signature alone is not installer or update authority. Actual desktop
  VM/WBC, Linux musl and physical Apple arm64 stock0 native, plus bounded Windows x64 Ed-only stock0 PE actual Wine guest compatibility (physical Win pending).
  See [Ed25519](../../../docs/ed25519.md).

- Apple arm64 official stock0 profile selection: ordinary, GUI-only, secure-only
  and combined GUI+secure are exact distinct assets, selected by reachable
  typed dispatcher imports, never user archive/SDK nor fallback. The combined
  profile accepts exactly four GUI + nine secure typed signatures and 270
  ordinary globals; any ABI/source change invalidates the corresponding
  release until regenerated. Actual mixed real Wang four startups verified
  Ed25519 RFC/bounds, Metal 24×16 GPU readback/owner/caps and independent Go
  TLS1.3 H1 32KiB/trust/recovery; combined H2/H3 runtime, visible UI/texture,
  production and other target acceptance remain separate. See [exact receipt](../../../docs/cwang.md#official-combined-apple-arm64-gui--secure-stock0-provider).

- Stock0 official font-only Apple arm64 `Sys.FontFaceBegin/Append/Finish/Abort/Close/Info/Shape/Raster`: exact authorized raw SHA256 + face, held sequential ≤1MiB owned chunks, WFI1/WFS1/WFM1 typed records, explicit physical quarter ppem/phase/hint, no system font/archives. See `docs/font-stock-provider.md`. Actual two licensed TTFs + own synthetic CFF native, direct TTC; VM/WBC Unsupported, mixed/other targets fail closed. Complex fallback and renderer atlas generation remain separate.
