# Checked external package API references / 外部包 API 参考

The existing Wang-native [reference renderer](README.md) can render independent local public packages without changing their repository, modifying dependency locks, installing dependencies or executing application code. The Python 3.11+ adapter invokes the reviewed Wang compiler's `wang symbols . --json` for each explicitly selected package entry and supplies the existing inventory/metadata schema to `Render.script.wang`. The renderer itself remains Wang.

Example from the Wang repository root (all paths explicitly select local public projects; child packages are independent inputs):

```powershell
python3 -B scripts/build-external-api-reference.py --wang target/debug/wang --profile public-example --project ../wang-http --project ../wang-http/https --project ../wang-redis --project ../wang-gui --project ../wang-gui/dev --project ../wang-mysql --project ../wang-pg --project ../wang-jobs --project ../wang-jobs/redis --project ../wang-websocket --metadata docs/api/ExternalExampleMetadata.json
python3 -B scripts/build-external-api-reference.py --wang target/debug/wang --profile public-example --project ../wang-http --project ../wang-http/https --project ../wang-redis --project ../wang-gui --project ../wang-gui/dev --project ../wang-mysql --project ../wang-pg --project ../wang-jobs --project ../wang-jobs/redis --project ../wang-websocket --metadata docs/api/ExternalExampleMetadata.json --check
python3 -B scripts/verify-external-api-reference.py
```

On Windows pass the reviewed `wang.exe` path, and use `python` or `py -3` if appropriate. `--project` selects a directory containing a manifest with explicit name/version/entry; repeat up to 16 times (including child packages). Use no metadata flag for an entirely structural preview, or provide your own separate reviewed [metadata](Metadata.schema.json). The included example metadata applies to the explicit ten-package example, not arbitrary selections. The older five-package receipts below are historical. Unknown/duplicate/incomplete metadata fails closed instead of inventing translations.

Open the ignored local `build/external-api-reference/<profile>/index.html`; query `search.json` by exact ID/name and `semanticMetadata`. The five persistent files are the existing renderer's four outputs plus exact local `inventory.json`. `--check` regenerates in temporary staging, compares persistent outputs without modifying them, then cleans the owned staging directory. No absolute host paths, timestamps, transient module IDs, initializer values, private credential handling or upload/deploy command. Never commit a generated profile or use private project names/source without separate authorization.

## Exact scope and identity

- Checked **entry declarations** only, not transitive modules, fields, host primitives, synthesized symbols, or globals/initializers. Global omission count is reported even when the declaration is visible. Compiler source spans supply exact function headers and nominal type declaration heads; a qualified member function is labeled method, without claiming dispatch kind. Exports follow explicit modifiers/capitalized names; capitalized implementation helpers are structural by default, not promises of supported business APIs.
- Identity is `package::kind:name` (owner-qualified member name); kind distinguishes an actual same-name function/class, such as HTTP Multipart. A duplicate same-kind identity/overload fails pending a reviewed ID extension. Anchor is the full SHA-256 digest of exact ID. Source paths are package-prefixed local relative paths, and spans are UTF-8 byte offsets in those files.
- Explicit package directory/entry only. Manifest entry traversal, symlink/reparse, changed source/manifest during checking, unsupported checked kinds, duplicate package names and oversized input fail closed. Bound: 16 projects, 64 KiB manifest, 1 MiB entry, 4 MiB checked-symbol response per project, 4096 combined declarations and 1 MiB renderer input; compiler query timeout 60 seconds, rendering timeout 120 seconds. No network installation/update is performed by the adapter.
- Curated semantics validated separately against exact IDs; unknown records rejected and missing records clearly structural-only. Neither generated references nor successful checked symbols establishes platform execution, production status or translation completion.

## Local validation receipt

Exact frozen Wang 1.0.9 compiler SHA-256 `87b2e873fc9286d167cb3f1a491cc26bb6ae216989e3d7207ea7af3a5199e656`. Actual three public repositories and their optional independent child entries: `wang-http`, `wang-http-https`, `wang-redis`, `wang-gui`, `wang-gui-dev`. Existing native renderer produced 677 exact declarations, 11 curated bilingual descriptions, 666 structural-only, one global omitted. All 677 exact HTML anchors in each locale and JSON source/signature/metadata/links verified; reversed package input order byte-identical Check. Inventory SHA-256 `17fa7cc2c4b93507038009745654ba0997f0b94411e7e58dc7b45c5baafbcfb0`, JSON `7724aceeab537321af12e7cf91f553fc43e0fd9ca6918eb3c86eba8ded737f4b`, EN `1d5fdd3acb96c771396b389513f3761cb9161443198f2a1229b070b9e3937c7d`, ZH `e003a8329a995188c0c8491407869d2206280e233dbc18e3a4b1f42adb370551`. No full API translation or runtime/transport/platform acceptance claim. Do not use these example counts as evergreen ecosystem totals.

Exact public source identities for the example: HTTP `b1b89ca4fe805ac4a7ede1e0072dd90020861dc0` (root entry SHA-256 `749e78be477f0469998da143f02e095b9a9a6dce9ccdfe59ea437b4eeb19179d`; HTTPS entry `3019a88e3135745b6478f7df7c37d8011edfe1b0eb6797cd45dbc1d70d64e240`), Redis `dd32a954c108517200d5ebce28920c1b65295688` (entry `478947618950c723ed6fe149384a3c3f15c180b4608df6bec5b65111689eae1a`), GUI `096fc04d1c451821fc49aced9f8a5cd213b48b6b` (GUI `44baa3bf089a8f8b4e8c013b70d876e76af053c9b01a8131361a22ea84179e91`; Dev `f6396ddabd351fd56b487338a1d0cc9b1769538697d1064b80d3b7a9c2212c91`). No consumer checkout edits.

Current 1.0.10 verification (compiler SHA-256 `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df`): archived only the exact committed public entry source trees/manifests above into an owned temporary directory, no consumer modifications or compiler build. Added 49 individually reviewed declarations (60 curated / 677 total; 617 structural-only), covering HTTP framing/redirect/form, bounded Redis RESP2 pipeline/transaction/fixed jobs/ACL/session/quota/named fencing/idempotency/Streams and GUI large-model/Dev verified-render contracts. Entire checked inventory unchanged (SHA `17fa7cc2c4b93507038009745654ba0997f0b94411e7e58dc7b45c5baafbcfb0`); updated JSON `4971e906a56cee64a92ecff7906286d3f27b9b14a8cd977b19c68370ee7b2c44`, EN `8382a06268b596225f6a57a94fa87d0957220b77e02b762aacd49429777a9c28`, ZH `9653e3eee04e46f9accd90216dcc6d89576e74d77bfe7d97f4488f8c559a85d4`. Both 677-anchor locales and JSON validated, reverse-order byte-identical Check and four isolated adapter tests passed; temporary public source archives removed. These semantics reflect the reviewed source and existing scoped native receipts, not fresh runtime/transport verification.

Second 1.0.10 tranche: 50 further individually reviewed declarations, totaling 110 curated of 677 (567 structural-only). Updated HTTP public snapshot `69d24835449f46714ec5499bc4818ee0e750e8ac` (entry SHA-256 `0f10a35be82975248b7e8efab9acd74f3b8d1805e4c049dcba0ae80aec6cb7c3`, internal response policy `edfb76f59941eb2f15b7f7094881ef34bacb239a1b1b668dc8a78947ad4410da`, HTTPS entry unchanged); Redis and GUI exact prior sources unchanged. Curated current checked service response descriptor and request boundaries (fixed invalid response, bounded detached headers, bodyless statuses, trusted static/multipart paths), Redis typed result/failure interpretation and foundational native GUI lifecycle, clipped views, stable tree, timeline, splitter, owner-safe textures and straight alpha. Same shared pinned 1.0.10 compiler SHA `35f2e625b11b2976bb646ea1b2ea1d656bec898b7ce970b9dbd0c335d49573df`; only public committed source/manifest archives, no consumer checkout changes or compiler build. Updated inventory `f426ce89743073480df819533369f53d2179b9c70c3e76940be67d05dd289744`, JSON `3011a1b855d58f68a6ea87172d876bd3a5d251caca2917a1b083d791024570d2`, EN `54bfa76a1b6e0fcdecb9a9dd5d714b609d2db5bcd06d36fcc83db6109991151a`, ZH `93c7242e2e344d80e53cbbf44a28c0de3d892959cef74fcad392b69ed4ffac2b`. Both 677-anchor locales and JSON validated, reversed-order byte-identical Check passed, temporary archive cleaned. Prior HTTP 1.0.10 affected server test receipt (VM/native10/10 policy, service VM9/9) remains source provenance; reference generation is not new service or native GUI acceptance.

The expanded checked backend example adds exact public MySQL root, PostgreSQL root, in-memory Jobs/optional Redis child, and WebSocket root. The ten-package direct reference remains unchanged; the independent optional child profile below now resolves the earlier exact MySQL TLS direct-entry refusal using an explicit lock owner, not cache or manifest modification. Source selection: MySQL `464f9b69493947c60fa78052114ff968a860ad7e` (entry SHA-256 root `c4319d75afb42578df137243c462cdf4c5ff0420df6f28aba9cea1a5d07f5ed0`, TLS child `3fa1b87945ebe4977939883f8527413365ba663d1f0c9b27e75aed08a8bc5ed0`); PostgreSQL `9f36b405c00babf18e7a37e4bbeea5362b2c2b96` (entry `a36989061ddd61438a510c630c96ae05806f7cf98cbc1893d766e7deea1ea31f`); Jobs `e3a219259535f6e7bffcec3752cce96216c61b59` (root `61f7f01314b396f5abd01d7da3edf0b53e97bcb082dc157e18c9cbec356d6abc`, Redis child `737edba7f665a2bb8677ab10b17a4178c2f3deca1c5bedb857e6d70e01dac814`); WebSocket `f32dae55157c6f6e428bc43354f5646fec050c9f` (entry `4c30e859c0475eb3b7e028d0fa81667105ee7533c4e8c7a8c6073260d59456db`). PostgreSQL TLS unpublished work and MySQL uncommitted TLS changes are excluded. Metadata cites only committed public source behavior and previously scoped tests; explicitly label native Linux x64 MySQL TLS archives, local-only SCRAM or WebSocket transport, known/unknown outcome and no exactly-once claims.

Expanded backend reference verification, exact Wang 1.0.10 SHA-256 `433ffe0c37a1d43189145746bbfb9574059799c911e056273d65826657e774c3`: ten checked package entries, **1042 declarations / 159 curated / 883 structural-only**, one global omitted. Preserved all prior 110 records exactly and added 49 checked IDs; one separate MySQL TLS metadata entry remains source-reviewed but uncounted. Actual reverse-order byte-identical Check, all 1042 HTML anchors per locale and JSON signature/source/metadata/links validated. Inventory `92ea70da616978528566108a8ad64365fd0dba7eb2f97ee80d8b2d71a60089ac`, JSON `2597d780aa838e1402c677f827ddb4b2a8cfa793c35a2ea4cf64458220893890`, EN `520334163fcee643bfe11048bd04205db99cdc28b4f7f2fcfa9ab95d20f22a5b`, ZH `6eb97affc3c63812c46ac4bb3d8fd6b7d1d230707cb434073314f9c9dfbf0272`. No consumer checkout edits, renderer build or runtime/integration execution.

Optional MySQL TLS boundary: one explicit bounded cold public source acquisition into a private temporary WANG_HOME (`wang get . --install mysql_tls --commit 464f9b69493947c60fa78052114ff968a860ad7e --reachable`) resolved root and child at the same full commit, verified v3 lock SHA-256 `7fe59a2b19c7a47ba7db1ae09265da855f7e7ce29a9c148244e3d23a4ea69f0c`. Installed application strict check passed 5 modules / 212 functions / 35 structs, ownership OK. Direct separately selected child symbol inventory still refused in its non-lock-owning context. No lock bypass, manifest rewrite, shared cache writes, native build or database/TLS execution; exact private scratch/cache removed. At that stage the separate MySQL TLS metadata was pending; it has since been incorporated unchanged into the checked `ExternalLockedChildMetadata.json` profile below. The original existing native Linux x64 TLS proof remains scoped to its own upstream test receipt.

## Explicit lock-owner child projection / 显式锁所有者子包投影

When a typed Git child cannot independently check its manifest, use the actual lock-owning application, the exact named child alias, and its explicitly configured local WANG_HOME. The adapter never searches the cache, guesses package names, acquires dependencies, rewrites manifests or bypasses the compiler's locked source policy. It projects only the requested already-imported child entry (not its root package, app, or transitive declarations). It supports explicit HTTPS named branch/tag child locks in v3; range, path, legacy root alias, wrong or ambiguous selection and missing checked entry are refused. HTTPS origins with URL credentials/query/fragment are refused. Other transports and range selectors have not been admitted in this adapter.

For reproduction, create an owned temporary lock-owner application containing public declarations:

```toml
[package]
name = "api-lock-owner-fixture"
version = "0.1.0"
entry = "Main.wang"
[dependencies]
mysql = { git = "https://github.com/neko233-com/wang-mysql", branch = "main" }
mysql_tls = { git_package = { origin = "https://github.com/neko233-com/wang-mysql", branch = "main", subdir = "tls" } }
http = { git = "https://github.com/neko233-com/wang-http", branch = "main" }
http_https = { git_package = { origin = "https://github.com/neko233-com/wang-http", branch = "main", subdir = "https" } }
```

Main.wang must actually import all four declared packages (e.g. `import mysql;` etc., plus `fn main(){}`). The explicit public acquisition below is separate from the adapter; use a user-approved owned cache/environment, never modify another project's lock. With the reviewed compiler and environment selected, acquire the two named child snapshots:

```powershell
# In the temporary lock-owner app, with WANG_HOME set to its private cache:
& $w get . --install mysql_tls --commit 464f9b69493947c60fa78052114ff968a860ad7e --install http_https --commit 69d24835449f46714ec5499bc4818ee0e750e8ac --reachable
# Back in the Wang tools repository; use the exact owner/cache absolute paths:
python3 -B scripts/build-external-api-reference.py --wang $w --lock-owner <lock-owner-dir> --locked-alias mysql_tls --locked-alias http_https --cache-root <owner-WANG_HOME> --metadata docs/api/ExternalLockedChildMetadata.json --profile locked-children-example
python3 -B scripts/build-external-api-reference.py --wang $w --lock-owner <lock-owner-dir> --locked-alias mysql_tls --locked-alias http_https --cache-root <owner-WANG_HOME> --metadata docs/api/ExternalLockedChildMetadata.json --profile locked-children-example --check
```

Verify exact v3 lock origin/selector/commit/subdir against the owner's directly declared child. Two checked `wang symbols` scans from the owner must contain the specific child module; verify its exact installed repository path under configured cache, Git HEAD, origin, named full/raw ref, committed child manifest and entry bytes before extracting spans. Revalidate lock/manifest/source consistency between scans. No inferred package graph identity: `wang package-graph` currently rejects this typed graph with `E_GIT_PACKAGE_SCOPE`; the checked symbol module path and verified committed bytes provide the narrower source proof. The generated `inventory.json` contains `lockedProvenance` sorted by alias, exact package/origin/commit/subdir/named selector plus SHA-256 of owner lock, entry and child manifest; no absolute path. Keep it local, especially when using authorized private repositories. Direct root mode remains available; combined profiles may mix independently checked roots and explicit child aliases only when package identities are unique.

**Initial two-child 1.0.10 receipt:** exact compiler `433ffe0c37a1d43189145746bbfb9574059799c911e056273d65826657e774c3`, four-row same-repository public v3 lock `19d3779cd5d92b322302b88af6de240ac3043581679c1de6a0958f3ca4d180be`. The owner checked 473 symbols, then selected exact HTTP HTTPS and MySQL TLS child entries: 24 declarations, 2 curated / 22 structural-only, two globals omitted, 11 HTTP HTTPS and 13 MySQL TLS. All 24 per-locale anchors and reversed-alias byte-identical Check passed. Inventory `700642789e3a35cfcbcc706971e4eaeec18de167f9f43b23ba81855d40cb64ad`, JSON `1363b47ff1431e5359ab5a0df8941361578199d8e0bfaa995d919f568a5c0f67`, EN `a0c702e9da795c9ea999cb317f11233ba1846f36f7259af90490d543d69723c5`, ZH `7f3bb0cd365c96ffc477370903621ae242bf1ad92f65813b78499bc1eae20a6c`. Actual nonexistent alias and legacy root alias refusal, direct HTTP 87-entry inventory unchanged, and nine isolated adapter tests (including wrong alias/selector/origin/commit, changed source, stale lock). Owned temporary public cache/source cleaned; no consumer checkout, build, native TLS execution or user cache modification. Across both example profiles, 1055 unique checked declarations / 160 reviewed (HTTP HTTPS already counted in direct example), not an ecosystem-wide API coverage or production percentage.

## Jobs Redis child profile / Redis 作业子包

Use a separate temporary lock-owner application with these direct aliases:

```toml
[package]
name = "jobs-api-lock-owner-fixture"
version = "0.1.0"
entry = "Main.wang"
[dependencies]
jobs = { git = "https://github.com/neko233-com/wang-jobs", branch = "main" }
jobs_redis = { git_package = { origin = "https://github.com/neko233-com/wang-jobs", branch = "main", subdir = "redis" } }
redis = { git = "https://github.com/neko233-com/wang-redis", branch = "main" }
```

Import all three declared packages in Main.wang. The reviewed Jobs child declaring lock requires exact Redis `47ee104c1d51f4fd50249f9159a7f01f062367e6`; the newer independent Redis root in the direct profile is **not** the child's compatible lock. Actual attempted mixed acquisition with Redis `dd32a954c108517200d5ebce28920c1b65295688` refused conflicting pins; no declaring lock rewrites. A corrected broad four-origin cold fetch subsequently failed external Git acquisition, so use a small independent exact Jobs profile:

```powershell
# In the temporary lock-owning app with its own WANG_HOME:
& $w get . --install jobs_redis --commit e3a219259535f6e7bffcec3752cce96216c61b59 --install redis --commit 47ee104c1d51f4fd50249f9159a7f01f062367e6 --reachable
# Back in the Wang tools repository:
python3 -B scripts/build-external-api-reference.py --wang $w --lock-owner <jobs-owner-dir> --locked-alias jobs_redis --cache-root <jobs-owner-WANG_HOME> --metadata docs/api/ExternalLockedJobsMetadata.json --profile locked-jobs-example
python3 -B scripts/build-external-api-reference.py --wang $w --lock-owner <jobs-owner-dir> --locked-alias jobs_redis --cache-root <jobs-owner-WANG_HOME> --metadata docs/api/ExternalLockedJobsMetadata.json --profile locked-jobs-example --check
```

Actual focused v3 acquisition succeeded on exact compiler `7866ae4d622d03709cd6bd9e8bd48910adbb2f0e8e8f006fbd7a86b84d1d3578` (Wang 1.0.10), lock SHA-256 `726c21bcb6cddad0c46027d21f03508a4dc6a986cffb01b8bcd0694a62ce45fb`. 16 exact checked child declarations, 12 reviewed (8 existing function records retained verbatim, 2 new supported Store/Outcome types and 2 explicit internal-use warnings), 4 structural-only. Both locale anchors and byte-identical Check passed: inventory `bf9d0d867d5ad2a169ecf969b1c6bb92fed78e556e4995c6e29ab695c5d9fd4d`, JSON `a94e803e5da760613d1872c3338aca14058d972cf0ed590c3513bbe041841226`, EN `774767b34a1c16007488014c05362d2036d88b48531cd23836fb2d5d603690f4`, ZH `00aaf4076ac44053050d20523c7a00b6d5b7135135f6fe85e3712b7557000bc6`. Exact isolated public cache removed, no user cache/lock change, no native/runtime/Redis service execution.

**Updated TLS child descriptions:** retain the initial exact two-child checked inventory SHA `700642789e3a35cfcbcc706971e4eaeec18de167f9f43b23ba81855d40cb64ad` (checked source compiler 433ffe0c and exact v3 lock 19d3779c above). Rerender reviewed metadata with current exact Wang 1.0.10 compiler 7866ae4d, 24 unchanged declarations / 16 reviewed (2 supported entry functions plus 14 explicit internal-use transport warnings) / 8 structural-only. Verified both 24-anchor pages and byte-identical Check using the same frozen prior inventory, not a new TLS source scan or cold acquisition. New JSON `d5266c1efa01869428d3142bc4d7c821df846f3672f9fe87065ffdfc6484b7d5`, EN `df361fa06c65d46875aad02851917a535c25e1bea9e7e354ff9b03023805483f`, ZH `c205b277cbeb49b0da3cf99a3caee0db056d9b6892829650a3880593f2e3590d`. Internal capitalization visible to the compiler is not permission to construct or call private transport states.

## Router profile / 路由器 API 参考

The operation-only public `hrouter-wang` package has a separate reviewed profile, from exact public source `3d88b18bde7a9503ef76335ed6a76ae177939aa1`, entry SHA-256 `c4030ed95e1cf8320dc681cc94fbee174bdbf77b55fe729eb6cb046f5979adc0`. Direct entry only; the resource helper submodule is not part of this inventory. Generate with the reviewed compiler and explicit local source:

```powershell
python3 -B scripts/build-external-api-reference.py --wang $w --project ../hrouter-wang --metadata docs/api/ExternalRouterMetadata.json --profile router-example
python3 -B scripts/build-external-api-reference.py --wang $w --project ../hrouter-wang --metadata docs/api/ExternalRouterMetadata.json --profile router-example --check
```

Reviewed public routing semantics include opaque Router operations, prefix groups, registration-time chain snapshots, bounded indexed exact lookup and ranked dynamic matching, raw path parameter/authorization identity, sorted method miss and explicit fallback. Internal capitalized implementation helpers receive explicit non-stable-use warnings, not new public usage contracts. Optional child metadata likewise explains native-only transport ownership/framing helpers as internal implementation boundaries, and Jobs Redis typed outcomes and policy objects; do not construct private TLS transport states or bypass typed job operations. No runtime performance, TLS coverage, external service, or concurrent mutation claim.

Actual router source check and renderer on Wang 1.0.10 SHA `7866ae4d622d03709cd6bd9e8bd48910adbb2f0e8e8f006fbd7a86b84d1d3578`: 39 declarations / 24 reviewed (16 supported APIs/types, 8 internal-use warnings) / 15 structural-only; both 39-anchor locales and byte-identical Check. Inventory `a10778ce15fc61d3d297d3fde3424d531e2ac3166a787e79b081bc28a8f78067`, JSON `6760ce409ceed682535ef3d9d3dfbbc5dcf87aca297c047299987a8989af0731`, EN `5dec0a68da72ff62a85479194b9425aff3f2933425d9788777fb9a80134eab16`, ZH `bbbf3b9bf611a8b18e99aae3eaeb1e9922b4ff05a986bd4a1664cf06eed1c8c7`. Across four example profiles, 1,094 unique declarations, 202 reviewed (42 additional unique descriptions: 18 supported-facing and 24 explicit internal-use warnings), 892 structural-only. Shared IDs copied verbatim only across separate profiles, never duplicated inside one reference; no ecosystem-wide completion percentage.

## 中文

通过显式本地工程路径调用已审核 Wang 编译器的 `symbols`，复用 Wang 原生双语 HTML 渲染器生成真实签名与 JSON 索引。根包与子包分别选择；不修改依赖库工作区、锁文件、不安装依赖或执行应用。输出留在已忽略的 `build/external-api-reference/<profile>/`，不自动发布或提交。检查模式在自有临时目录重新生成，逐字节对照后清理。

范围仅限已检查入口公共声明，不包含字段、传递模块、宿主原语、合成符号或全局初始化内容。稳定 ID 包含包名、声明种类及名称，避免例如 HTTP Multipart 类与同名函数冲突；双语锚点以精确 ID 的 SHA-256 计算。审阅双语语义独立维护，未知、重复、不完整记录拒绝；未翻译项明确只展示结构。结构清单、文档生成成功均不代表实际平台或生产验收。
