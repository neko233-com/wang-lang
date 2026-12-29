# API reference generator | API 参考生成器

The compiler emits the source-declared public API inventory of its embedded standard library:

```powershell
wang api-reference --json
wang api-reference --package Checksum --json
```

For independent pinned libraries, use the [checked external-library API reference adapter](external.md); external package coverage is recorded separately from embedded stdlib.

The renderer is written in Wang. Run locally from the repository root with a compiler implementing the current syntax:

```powershell
# Render the complete source-declared stdlib inventory, with missing semantic prose explicitly marked.
pwsh -NoProfile -File ./scripts/build-site.ps1 -DocsOnly
pwsh -NoProfile -File ./scripts/build-api-reference.ps1 -Preview -Check
# Read-only translation gap report, sorted by stable ID.
pwsh -NoProfile -File ./scripts/build-api-reference.ps1 -Audit
# Strict reference build/check, fails until every declaration has curated bilingual metadata.
pwsh -NoProfile -File ./scripts/build-api-reference.ps1
pwsh -NoProfile -File ./scripts/build-api-reference.ps1 -Check
# Small complete fixture for renderer regression tests, use a separate output directory.
pwsh -NoProfile -File ./scripts/build-api-reference.ps1 -Inventory docs/api/Inventory.json -Output site/docs/api-fixture
```

Use `-Wang` to select a local compiler, `-Package` to select a builtin package, or `-Inventory` to supply a versioned snapshot. The default is the current compiler inventory, not the fixture. These commands do not deploy, build Wasm, execute examples, or start CI. The reference builder writes only the four documented output files to the requested output directory; check mode compares exact bytes without writing.

## Input contract (version 1)

Machine-readable schemas: [Inventory.schema.json](Inventory.schema.json) and [Metadata.schema.json](Metadata.schema.json). The renderer rejects whitespace-only required strings and duplicate IDs. Strict mode also rejects missing, incomplete, or extra translation records.

- Inventory JSON: `format=wang-api-inventory/1`, `version`, `coverage` (`fixture`, `stdlib`, or `compiler`), `entries` array. Each entry has nonempty `id`, `name`, `kind`, `signature`, `source` strings. Compiler entries include half-open UTF-8 byte spans. The implemented `stdlib` scope covers source-declared items of the registered embedded packages, not host primitives, generated/synthesized symbols, or external packages. Compiler ownership of IDs and signatures is independent of prose; anchor IDs use package::Owner.Member(parameter-types) and include type arity/modes, not transient module indices or source offsets.
- Metadata JSON: `format=wang-api-metadata/1`, `entries` array with ID and nonempty `summary`, `details` in both `en` and `zh-CN`. Curated data must have a verified source meaning; do not copy a signature into prose and count it as semantic translation.
- Preview mode includes all source declarations and generates localized structural labels for uncurated entries, clearly marked as missing semantic documentation. Audit reports all missing, incomplete, and extra IDs; preview coverage does not imply complete semantic documentation. Strict mode cross-checks exact inventory/translation correspondence.
- New identifiers, source comments and diagnostics use English-first style; preserve intentional Chinese examples, localization data, and Unicode fixtures. Linguist acceptance requires upstream grammar, license, and genuine adoption evidence, not particular source-comment languages.

## Output

`site/docs/api/index.html` links to both locales; `en/index.html` and `zh-CN/index.html` have package navigation, compiler-derived signatures, source byte spans and identical SHA-256 API permalinks. `search.json` includes stable order, signatures, both locale fields, semantic metadata status, locale-specific links and an exact translation coverage report. All HTML data are escaped and all files are UTF-8.

## 中文说明

`-DocsOnly` 在本机重新生成双语 HTML 和 JSON 搜索索引，不构建 Wasm、不发布站点。默认清单从编译器内嵌的标准库源码提取公共声明，不包含宿主原语、合成符号及外部仓库。预览模式对未补全语义说明的 API 明确标注，仅展示真实签名和本地化结构说明；`-Audit` 输出待补全 ID，严格构建与检查会拒绝缺失、重复或多余的元数据。不要将结构化页面数量冒充人工双语语义说明数量，也不要将 GitHub Linguist 提交冒充已被 GitHub 收录。

## Canonical module preview receipt (2026-12-30)

Wang 1.0.10 exact naming compiler SHA256 `4068185b00be7e56c1feab80af39c1cd830d1541219e9e5edf509dff0a72ad0c`, explicit `CWANG=0`: 36 unique canonical PascalCase embedded packages, 1,358 source-declared public API rows, 884 reviewed bilingual records and 474 structural-only rows. All 35 previous exact spellings yield byte-identical canonical package inventories; 7 wrong-case/reserved/unregistered probes fail. 868 previously reviewed bilingual records are unchanged apart from canonical package IDs; 16 new TimerWheel records were reviewed. Six TlsRaw helpers made private by the security-scoped `8925c54` change were retired from public metadata (`ClosedPipe`, `Pipe.Feed`, `Pipe.Flush`, `Pipe.SendCipher`, `Pipe.Wait`, `Pipe.Within`); do not expose them again. Audit has zero extra or incomplete metadata; the 474 missing semantic rows remain deliberately marked structural. Generated builtin guide 36/36 matches its exact source and profile anchors. Preview and check-preview compare all four output files byte-for-byte; all 1,358 English and 1,358 Chinese article anchors resolve to the exact SHA-256 API IDs. Local repository receipt, not live deployment or whole-platform acceptance.

当前 36 个 PascalCase 内嵌模块（旧精确拼写仅兼容查找同一个身份，不做大小写折叠），1,358 条真实公开声明，884 条已审阅双语说明、474 条仅结构。早期 874 条说明中，868 条保留原语义内容，6 条已改为私有的 TLS 辅助接口移出公共文档；新增 16 条 TimerWheel。双语页面及 JSON 搜索索引四文件可重复生成，本机核对全部锚点；不代表网站已部署或跨平台完整验证。

## Historical local preview receipt (2026-12-29)

The compiler-generated merged Wang 1.0.10 snapshot indexes 1,274 declarations across 35 registered builtins (34 previously implemented plus one optional partial tlsraw). Of these, 874 have curated bilingual descriptions (690 behavior notes and 184 explicit internal-state/handle warnings); 400 remain structural. This generation adds 37 entries: two private held-reader APIs, all 12 os and all 23 server declarations (35 behavior notes, two internal RPC handle/header warnings). Exact descriptor ACL/owner/mode and bounded private read/wipe scope, host environment/cwd/time/process limitations, and length-prefixed RPC admission, closed-state/failure and explicit no-replay scope. This generation adds all 67 baseenc and 14 binary_float declarations (48 behavior notes and 33 internal-state warnings): exact canonical raw ASCII alphabets/padding, transactional stream windows, sticky errors, absolute/stream positions, independent wire/input/output budgets, and IEEE endian fields/half ties-to-even/NaN and recoverable window mutation. Previous generation adds all 74 previously structural png, png_compressed, zlib and checksum declarations plus one new fs raw binary exclusive publication wrapper (41 behavior notes and 34 internal-state warnings): exact RGBA8 bounds and PNG subsets, stored/compressed DEFLATE separation, detached IDAT and output semantics, algorithm work budgets versus process memory, stable failure and CRC state boundaries. Previous generation adds all 50 cli declarations (46 behavior notes and four internal-state warnings): ANSI/OSC8 terminal escape construction, explicit trusted-text limitations, scalar length versus display width, progress/spinner strings and table separator encoding. Previous generation adds all 48 UTF-8 previously structural declarations (36 behavior and 12 internal-state warnings), plus four verified held binary reader methods (same descriptor, raw pages, size, revoke/root invalidation and close). Previous generation completes all fs, io and jsonwire entries (155 added records: 128 behavior and 27 internal warnings), including exact path/permission/handle/EOF/lock scope, blocking async_* compatibility aliases, UTF-8 byte-relative token/escape and bounded no-partial encoding semantics, and the separately verified Win64 same-parent held rename 086617a9 (other backends refuse). Previous generation adds all 55 binary and 32 flags declarations (66 behavior notes and 21 internal-state warnings), covering checked fixed/variable-width wire fields, overlap/strided copying, bounded matchers and explicit argv policy. All 43 tlsraw entries are curated, including 23 internal helpers/state warnings and deadline hardening; pure syntax/adapter compilation is not live transport or platform acceptance. Previous generation curates all 62 sync and 37 framing declarations, covering actual mutex/atomic/condition/barrier semantics, completion-aware Once and explicit OnceClaim, length-prefix window/fragment delivery, stable errors, and internal handle/parser-state warnings. Prior generation added the opt-in 8 MiB bounded asset read and direct 1 MiB raw file-range APIs (plus curated semantics for the legacy 1 MiB API). The temporary DecodeBoundedByteRead helper is private and absent. Previous generation added 16 GUID manifest/index declarations (15 intended behaviors and one internal sorted-ordinal warning) and 10 scoped SoA raw-buffer functions, and removes the retired escaping alias `soa::wrap_int32(Int32Layout,bytes)`. Earlier ASCII case-consistent paths, PCM16 summaries, BigInt, CSV, Cron, DateTime, heap, timer, URI, Decimal, YAML, file-watch and log-page notes remain intact. Internal implementation fields/helpers visible by the language's PascalCase export rule are not stable usage contracts. Host primitives, including opt-in native TLS, are not included in the source inventory. The local `-Preview` and `-Preview -Check` commands produced byte-identical output and all 1,274 English and 1,274 Chinese anchors resolved to the exact stable IDs. Exact generation compiler SHA-256 ceb6cbd04b3e764bc32041e6459ea4fe8f52a338f63c446ff24e36f31e618d21; this is a repository-generation receipt, not proof of live website deployment.
