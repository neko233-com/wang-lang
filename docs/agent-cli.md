# Agent 与人类共用的 CLI 契约

Wang CLI 默认输出面向人类可读；给 Agent/CI 的操作使用单份带 `format` 版本的 JSON，失败时非零退出且不输出半成品。不要从 IR 视图推断执行路径，不要把 `capabilities` 声明当作实机证据。

## 推荐查询顺序

| 目的 | 命令 | 输出格式 / 边界 |
|---|---|---|
| 版本与语言契约 | `wang version` / `wang capabilities --json` | `wang X.Y.Z` / `wang-capabilities/1`；不探测工具链 |
| 发布变化与审计 | `wang changelog` / `wang changelog --json` | 人类可读发布说明 / `wang-changelog/1`；可加 `--version VERSION` 或 `--all` |
| 检查且不执行 | `wang check PATH --json` | `wang-check/1`；诊断含稳定 `code`、UTF-8 `span` 与行列 |
| 布局与类型身份 | `wang layout PATH --type NAME --json` | `wang-layout/1`；类对象不暴露布局 |
| 符号与 CFG | `wang symbols PATH --json` / `wang stable-symbols PATH --json` / `wang ir PATH --json` | `wang-symbols/1` / `wang-stable-symbols/1` / `wang-ir/1`；`stable-symbols` 同时返回 `symbols`（`wsym1:`）、`schemas`（`wsch1:`）与字段（`wfld1:`），内部编号不是持久身份 |
| 诊断解释 | `wang explain CODE` | 注册码的严重度、摘要、修复建议；未注册码明确报告 |
| 单文档符号查询 | stdin + `wang editor --offset N [--rename NAME]` | UTF-16 偏移；只验证候选名，不写文件 |
| 编辑器 LSP | `wang lsp`（stdio JSON-RPC） | 单文档全量同步：initialize/shutdown/exit、didOpen/didChange/didClose、发布解析器诊断、definition、references、rename（局部）、hover、documentSymbol、formatting；不跨文件，不写源码 |
| 精确符号上下文 | `wang refactor context . --file Main.wang --at-byte 42` | `wang-refactor-context/1`；单次返回声明与受限直接调用源码、快照 ID、遗漏数量；不执行、不写入 |
| 批量精确上下文 | `wang refactor context-batch . --site Main.wang:42 --site Logic.wang:3` | `wang-refactor-context-batch/1`；共同快照、共享源码预算、失败不返回部分结果 |
| 语义重命名计划 | `wang refactor find-usages ...`、`rename ...`、`rename-patch ... --multi-file` | `wang-refactor-*/1`；先校验快照摘要，只读计划/补丁，不写源码 |
| 测试发现/结果 | `wang test PATH --list --json`、`wang test PATH --result-json`、`wang test PATH --wbc --strict --result-json` | 同一检查发现身份；实际 VM / WBC 独立执行结果 |
| 性能/分析 | `wang pprof PATH --json`、`wang analysis PATH --json` | `wang-pprof/1` / `wang-analysis/1`（解释器范围） |
| 包依赖原因 | `wang package-graph . --why-package vendor/Common --max-incoming 16 --json` | `wang-package-why/1`；精确包根、最短导入路径、限额入边；不执行或访问远端 |
| 包图/构建计划 | `wang package-graph PATH --json`、`wang build . --all --out dist --plan --profile local` | 只读检查，不执行钩子/Git/构建；计划输出 `wang-build-plan/1` |
| 热更/守护 | `wang run . --watch --error-format json` | stderr `wang-source-watch/1` 单行事件；批次提交协议见 `hot-reload.md` |

## 约定

- `wang explain CODE` 是已注册诊断码的只读说明表（不是所有可能错误的全集）；新增私库认证、版本冲突、缓存盘点、批量上下文和依赖路径拒绝的修复提示，未注册仍明确拒绝。
- 所有 `--json` 查询先核对 `format` 与退出码；诊断按 `file`、源码区间排序。错误与拒绝路径不会静默回退解释器或伪装成成功。
- 破坏性改动不保留兼容层：字段分隔符只用 `;`，类型名只用 Go 风格全称，旧 `WANGLIB` 归档明确拒绝。
- 变更与审计证据同时面向人类维护：用户读 [CHANGELOG.md](../CHANGELOG.md)，完整改革/变更/审核台账见 [change-records.md](change-records.md)。
- 本页是查询入口说明，不新增语言契约（`wang capabilities` 仍列出 24 项基础契约）；所有命令的具体输出字段以对应规格/测试为准。

## Agent symbol context / 精确符号上下文

```sh
wang refactor context . --file Main.wang --at-byte 42 --max-usages 16 --max-source-bytes 4096
```

Select a declaration or direct call by its UTF-8 byte offset. The one compact JSON frame reports an exact checked local symbol, snapshot SHA-256 and snapshot-specific symbol ID, declaration and caller excerpts with source SHA-256 and original byte ranges, total/omitted usage counts, and truncation flags. The default source-text budget is 4,096 UTF-8 bytes (range 128–32,768); at most 16 call excerpts (range 0–64), with each caller excerpt capped at 512 bytes. The budget counts decoded source text, not JSON escaping/metadata. `--max-usages 0` retrieves only the declaration. Reuse `--expect-snapshot` and the reported `snapshot_symbol_id` when invoking `refactor rename --expect-snapshot ... --expect-symbol ...`; a stale input or ambiguous unsupported target produces one refusal with `report:null` rather than partial results.

一次 CLI 查询获取已经检查的符号源码（不需要 Agent 逐个打开文件）。同一份不可变快照生成声明与调用点片段，返回文件哈希、原始字节区间及已省略调用数；超出范围或输入变动直接拒绝。只允许现有语义重构所证明的本地文件导入图：最多 64 个源码文件、合计 4 MiB（单文件 1 MiB），普通函数、最多 2,047 个经证明的直接调用。泛型、方法、动态引用、任意跨包图和持久化全工程索引不在此命令范围内；不把此快照身份冒充 `wsym1:` 持久 ID。

**Remaining AI-native roadmap:** persistent module/symbol indexes with measured incremental invalidation; cross-package and method/generic semantic context; bounded batch diagnostics with verifiable edit previews; affected-test planning across hosts; debugger/coverage evidence tied to source snapshots; shared CLI/LSP contracts. These are separate milestones, not implied by this initial local context lane.

### Batch checked context / 批量受检上下文

```sh
wang refactor context-batch . --site Main.wang:42 --site Logic.wang:3 --max-source-bytes 2048 --max-usages 4
```

Request 1–16 distinct ordinary functions by exact file and UTF-8 byte offset, in input order. The shared decoded source byte budget is divided equally among selections (at least 128 per selection, total at most 32768); the usage limit applies per symbol. The batch constructs exactly one checked graph and call-site map, reuses it for all selectors, and reopens/re-hashes the whole snapshot immediately before publishing. Each symbol still undergoes its own source-coverage and excerpt proof. An optional `--expect-snapshot` pins it from the start. A malformed selector, duplicate function, stale snapshot or unsupported symbol returns one refusal with `report:null` and a zero-based `failure_index` where applicable; a final whole-snapshot change has `failure_index:null`. No source is rewritten or executed. This eliminates repeated checker and call-map construction within one request, without a persistent cross-request cache or stale-cache risk. It does not add method/generic context or cross-package graphs. No elapsed-time performance claim.

按输入顺序查询 1–16 个不同的普通函数，所有结果同一受检快照，均分源码字节预算。任一选择无效、重复符号、快照过期或超限则整批拒绝，不返回部分结果。调用点限额按符号计算。一次请求只构建一份受检图与直接调用索引，每项独立验证覆盖/截取；返回前重新读取整个快照并比较哈希，若发生变化则拒绝全部结果（failure_index:null）。不执行、不改写源码，不引入跨请求持久缓存，不宣称耗时倍率。

### Exact module type lookup and import migration / 精确模块类型查找与导入迁移

```sh
wang refactor lookup-type . --name Bone
wang refactor lookup-type . --name Bone --module-file A.wang
wang refactor lookup-type . --name First.Bone --from Main.wang
wang refactor import-names . --file Main.wang --old logic --to Logic
```

These are read-only checked local-file graph queries. `lookup-type` returns `wang-refactor-module-types/1`: exact UTF-8 name/declaration ranges, source SHA-256, package-relative module file and snapshot SHA-256. The exact code-visible alias is resolved in the importing file; `First.Bone` cannot silently resolve through another module, a differently cased alias, or a guessed filename. An unqualified name shared by two modules returns both ordered choices, status `ambiguous` and exit 3. A unique result exits 0; unknown name exits 2; invalid input/check/stale snapshot exits 1. Explicit `@WangSymbol` exports carry the existing `wsym1:` identity (and package identity); unannotated types have null stable IDs, not invented durable identities. Reuse `--expect-snapshot`. Module moves alter path-bound identities; any migration of explicitly stable metadata must be deliberate.

`import-names` returns `wang-refactor-import-alias/1`, an exact reviewed edit plan for one exact local file-import alias or implicit file stem (the original quoted import path is preserved): checked ordinary qualified direct calls and actual nominal qualifier bindings (types, constructors, integral enum variants, implemented interfaces and module global read/write). It reports source/result hashes, original byte ranges, exact target module, checked call count and plan SHA-256. Local shadow bindings, comments, literal strings and resolved interpolation are handled by the parser/checker. The checker records only the selected module/alias on this opt-in path; actual bindings—not a spelling search—are compared before and after. `checked_call_count` retains its direct-call meaning; `checked_qualifier_count` reports all exact qualified sites. Unproved qualifier uses (including generic/annotation/dynamic contexts), collisions, unproved reflection-based contracts, missing imports and stale snapshots fail closed. No package/Git alias keys or locks are changed by this command, and no source is written. Git distribution identity, manifest dependency key, and code-visible source alias are distinct; broader migration must be separately reviewed.

本轮两个 CLI 都只读，适用于受限本地文件导入图；同名类型通过精确模块文件或者导入者的实际 PascalCase 别名查找，未标注稳定 ID 的类型不得伪装永久身份。导入改名先返回原始 UTF-8 范围、哈希与计划摘要；当前自动规划已检查的普通限定调用及明确解析的名义类型、构造、整数枚举、接口实现和模块全局引用，未证明的引用拒绝。不会批量修改 Git 仓库、清单或锁文件，也没有自动 apply。实际 stock `CWANG=0` 编译器 SHA-256 `bf10f793bfeafb4f28db3d052af9cb637e513c56f8fb3096b6a4f0e160fdfaac` 合成 CLI 核验通过，核心定向测试 3/3：别名计划三处编辑、两处已检查调用；同名模块类型返回两个不同且与 `stable-symbols` 完全一致的 wsym1，错误大小写、重复类型及过期快照拒绝。此证据不是全量源码迁移或全套发布验收。

### Compiler-embedded import preview and reviewed single-file apply / 内置导入迁移与审核后单文件应用

```sh
wang refactor import-builtin . --file Main.wang --old baseenc --to BaseEnc
wang refactor apply-import-names . --file Main.wang --old baseenc --to BaseEnc --builtin --expect-snapshot SNAPSHOT_SHA256 --expect-plan PLAN_SHA256
```

`import-builtin` is read-only (`wang-refactor-builtin-alias/1`). It admits a bounded local file graph with exact compiler-embedded package descriptors only; legacy and canonical names resolve to the same canonical module, source digest, version and `package:Name` capability. It plans the package spelling and PascalCase code-visible alias together, including a package-only spelling change when the explicit alias is already PascalCase. Checked ordinary qualified direct calls and the same actual nominal qualifier bindings are covered; unknown, unsupported generic/annotation/member/unproved reflection uses, namespace collisions, denied capabilities, external imports and ambiguous links refuse. The virtual `<wang-stdlib>/Name.wang` input is immutable evidence, never an edit destination. `import-names` now also admits this checked, bounded mixed local-file/exact-embedded graph, but its selected import and target must be ordinary local source files. `lookup-type` stays read-only and local-file-only. Neither refactor grants an external package capability or edits embedded source.

`apply-import-names` is an explicit mutation of exactly one reviewed source file. Supply the exact prior snapshot and plan SHA-256; `--builtin` selects the corresponding embedded preview. It refuses any dependency declaration or lock, stale plan/source, redirected/hardlinked file, unsupported metadata or nonmatching owner/group/mode. Prospective overlay checking **and strict ownership** must pass before publication. macOS/Linux use a same-directory held-path atomic exchange (where supported), retain the displaced original, recheck exact identities and bytes and all original graph inputs, and restore only verified owned contents on failure. The cooperating local-workspace scope is not a hostile filesystem CAS, multi-file transaction, or crash-durability guarantee. If exact rollback cannot be proved, the receipt reports `recovery-conflict` and the retained recovery filename; non-applied statuses exit nonzero. No permission changes, xattr setting or stripping: macOS permits only the naturally generated sole `com.apple.provenance` attribute with exact opaque matching bytes and length, refusing other xattrs, ACLs, special flags or mismatch. Windows returns unsupported until independently verified native replacement; Linux implementation is not an actual Linux execution receipt here.

实际 stock 0 冻结编译器 SHA-256 `2b378a96bdb55187de1cd4c200adfd2bfe37cbabcd9d3cb89c664c10a7420a12`，定向 core 8/8（内置预览 2、单文件应用 3、既有本地别名 2、模块类型查找 1）。Mac 两个新建合成包分别实际应用 `logic → Logic` 与 `baseenc → BaseEnc`，精确结果哈希、0640 mode、所有者/组、系统 provenance 字节保持，错误计划/过期输入拒绝、无残留 stage/lock；`IoStreams` 能力正确绑定，`Io` 原生名冲突、许可拒绝和已有 PascalCase alias 的仅包名改写已核验。此证据不代表 Windows/Linux 应用实跑或任何业务仓库的批量迁移；本轮未改动用户旧项目。 随后冻结编译器 SHA-256 `9516bf1a96b4c15cbf24dc138d3c8badedce913d186350ec5bb983459169fd6f` Mac 实际定向 CLI 两个新建合成包严格预检及审核后应用通过：本地同名类型跨模块、接口、类/struct 构造、cast、枚举、模块全局读写和词法遮蔽/字面量均保存，16 个精确限定引用（1 个普通调用）、17 处编辑；内置 CsvStream 类型及构造 2 个引用（0 调用）、3 处编辑。原始/结果 SHA 精确、无残留 stage/lock，正常编译未新增全局引用表分配。未执行业务仓库迁移。


The explicit migration tools accept an implicit local file stem and preserve the exact quoted path while adding a reviewed PascalCase alias. In a mixed local/embedded graph, each compiler-owned descriptor and capability remains bound to its exact canonical identity and input digest. Reflection still refuses unless every actual checked reflection call is precisely proven as a native `Reflect.TypeOf` of a local variable with checked `byte[]` type and the identical raw callee/argument slice and mapped exact spans in the prospective source: the runtime label is the fixed `byte[]`. This does not admit nominal, Any, dynamic, literal, annotation/name-query or other reflection contracts. The evidence is allocated only by the explicit refactor checker. No ordinary legacy-name admission rule has changed in this stage.

实际 Mac 冻结编译器 SHA-256 `f5377ddd656b20fad5993bbb7d9ddb8c2a462e13c81576277bd6975b880cc688`，受影响的 editor/refactor 定向测试 19/19。新建小型混合本地/内置模块包，实际 CLI 成功审核并应用隐式原路径别名及 BaseEnc 包名/限定引用各两处修改；原目标源文件及字面量、词法遮蔽和静态本地 byte[] 反射调用不变，严格检查及本次单次语义执行输出 SHA-256 `505a7c92dbbfad8b7569f56b2df4071b4efd6ef58ee0880f3f9ae5b063eb723c`。过期原始源码拒绝且不写；Any、IsType、名义类型及字节字面量反射四个边界均明确 E_REFACTOR_SCOPE 并保持原始字节。未执行外部仓库批量迁移或重复后端全矩阵，普通旧名称退役开关尚未启用。


The opt-in local qualifier capture also recognizes a successfully checked concrete specialized call: its exact template, generated target and length-delimited concrete canonical type identities must agree before and after. It separately proves the direct imported callback in a checked `Bytes.WithReadWindow` / `Bytes.WithWriteWindow` operation, not any first-class function value. An editor-generated entry proves its one factory call using the expander-produced item index and the actual numbered call ID and resolved host function; this synthesized binding is compared independently and is never an invented source-token edit. Other generated SDK callbacks, unproved annotations, symbolic/specialization or first-class uses still refuse. The ordinary compiler retains no global refactor evidence.

实际 Mac 冻结编译器 SHA-256 `b7c9c8a64b3e59d69c2d40139d49d520bb4056db38e4ac94c7d5b29cd414964b`，本轮 editor import-alias 定向核心 10/10，实际受影响的七个既有源码文件全部通过精确审核预览及应用，共 12 个计划：editor-entry/Main、两个 B04 泛型测试、F2ImportedWindow、DualBoundGenerics/Main、WidePodGeneric/East/West。first-class window callback 反例明确拒绝 E_REFACTOR_CHECK 且源字节不变。只核验实际受影响的主平台工具，不重复完整后端验证；普通旧名称退役规则尚未变更。此证据不代表任意泛型、生成引用或外部包的自动迁移。

### First-party checked canonical import migration / 编译器自有模块的受检迁移

The exact `2b378a96` tool reviewed 24 alias candidates across 17 isolated exact local copies of compiler-owned sources: 15 previews and 12 hash-bound one-file applies (123 checked direct calls, 135 edits), nine changed source copies with strict ownership zero. Only the reviewed target bytes were transferred to the nine tracked owners after every original hash matched: BinaryFloat, ByteMsg233, Framing, Soa, Wav, Zlib, Png (Binary only), PngCompressed (Binary/Zlib), Server. Seven typed/member occurrences refused `E_IMPORT_ALIAS_SCOPE`; Decimal/JsonWire/Uri previews refused stricter apply (`E_REFACTOR_OVERLAY`); the renderer's two script aliases refused `E_REFACTOR_GRAPH`. None were forced or rewritten. External Git repositories were untouched.

Exact integrated compiler `7db8b06f0b1b3c8213bbf9302e8fcb53071ff65d83579e2d7da0a105ca56db78`, Mac arm64 `CWANG=0`, eight canonical module imports strict ownership zero (11 modules, 249 functions, 36 structs), one affected test filter per module: source VM 8/8, WBC 8/8, native 8/8. API inventory remains 36 canonical modules/1,358 unique IDs; direct-call-only edits do not alter API declarations. Full unchanged test-file ownership checks are **not all green**: five pass, Framing has two borrowed-list writes, Wav two borrowed-list write/escape errors, Server four moved-old-owner uses. These helpers are separately tracked, not waived by the selected test receipts; historical exact pre-migration compiler was not retained for a full-file baseline.

The first generated ByteMsg output correctly migrated the embedded runtime import but exposed old `binary.*` emitter calls. The scoped generator fix changes only 59 qualifiers in emitted source fragments. Exact final compiler `22aff831b0db326aa894ad5b08bac246d0bb6a7ea06a0356c64f36c6a21f7fb8`, generator unit 1/1 and portable generated-wire integration 1/1: newly generated canonical `Codec.wang` SHA-256 `7b77f0a616758fd2684074f307d3554b9d8aa458efe5fd6cdd6c09066226804c`, strict ownership zero, source VM/WBC/Mac stock native each selected 1/1, pinned Go-compatible scalar bytes `08ac02`, truncated input refused. The historical Win-only integration ran zero tests on Mac, not part of this receipt. No all-module/all-platform migration or physical Win/native Linux proof.

### Explain a checked dependency / 查明包为何被引入

```sh
wang package-graph . --why-package vendor/Common --max-incoming 16 --json
```

Select the exact application-relative package root from the existing checked local graph (not the display name). Return one shortest import-hop route from the entry, with deterministic alias ordering on ties, module/package IDs, package-relative files, package name/version and consumed lock hash. Count all incoming declared package edges from other packages while retaining at most 0–64 entries (default 16) with omission counts; a route over 64 hops is explicitly refused. Unknown, ambiguous, unreachable or invalid roots refuse rather than approximate. The graph IDs are query-specific, not persistent identities. No extra source graph is loaded, no code executes, and no remote/package cache is acquired. This is the existing local graph lane, not a whole-repository/external-package semantic index; it cannot be combined with portable/declarations output.

精确按应用相对包根定位，不按同名展示名猜测。输出一条最短受检导入路径（并列按别名排序）、模块/包 ID、文件，以及所有声明入边数量与有限条目。不存在、歧义、不可达或超限均拒绝；不执行、不联网、不改源码或缓存，不把本次图编号当持久身份。

## Executed WBC test results / WBC 实际测试

`wang test PATH [FILTER] --wbc --strict --result-json -j 2` checks and discovers the same cases as VM `--result-json`, including module-distinct identical names. It builds one complete WBC archive per selected file, resolves exact checked module/method identities, and executes each runnable case in a fresh CLI child. The JSON scope is `executed-wbc-tests` and the schema stays `wang-tests-result/1`; compare `file + module + name`, not elapsed time. Program `main` and lifecycle hooks are not invoked, matching the existing VM result query. WBC initialization still occurs normally. No source or native carrier/fallback is allowed.

A whole-image `E_WBC_INCOMPLETE` is explicit `unsupported` for runnable selected cases (including when an unselected function blocks a complete image). Other build/verifier/load/runtime failures are failures, not unsupported. `--strict` rejects unsupported cases and zero executed cases; non-strict unsupported is never counted as passed. Files remain ordered by discovery and cases by name/module. Local test file/directory only; workspace member, `--all`, listing and native modes conflict. File-level workers are capped at 8; one WBC image is shared for the cases in each file. Per-case child timeout defaults to 60 seconds (override with `--wbc-timeout-ms`); stdout and stderr each cap at 1 MiB, exceeding the cap fails the case. Captured output is not a separate ordered cross-stream event log. JSON still retains all selected case records: choose affected subsets during development. Win64 uses the existing supervised Job capture; actual new runner evidence is macOS, Windows/Linux runner execution pending. The child is not a security sandbox for untrusted tests.

该命令只执行完整经验证的 WBC；不回退到源码解释器或原生代码。独立子进程隔离直接输出、全局变量和任务，使用相同文件/模块/测试函数身份，对同一候选做差分。原始指针等尚未支持构造如实报告 unsupported，不当通过；严格模式拒绝。仍需在最终冻结候选真实运行完整根测试语料并比较 VM/native/WBC，不能将局部通过当全量签收。
