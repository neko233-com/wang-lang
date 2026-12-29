# Checked external package API references / 外部包 API 参考

The existing Wang-native [reference renderer](README.md) can render independent local public packages without changing their repository, modifying dependency locks, installing dependencies or executing application code. The Python 3.11+ adapter invokes the reviewed Wang compiler's `wang symbols . --json` for each explicitly selected package entry and supplies the existing inventory/metadata schema to `Render.script.wang`. The renderer itself remains Wang.

Example from the Wang repository root (all paths explicitly select local public projects; child packages are independent inputs):

```powershell
python3 -B scripts/build-external-api-reference.py --wang target/debug/wang --profile public-example --project ../wang-http --project ../wang-http/https --project ../wang-redis --project ../wang-gui --project ../wang-gui/dev --metadata docs/api/ExternalExampleMetadata.json
python3 -B scripts/build-external-api-reference.py --wang target/debug/wang --profile public-example --project ../wang-http --project ../wang-http/https --project ../wang-redis --project ../wang-gui --project ../wang-gui/dev --metadata docs/api/ExternalExampleMetadata.json --check
python3 -B scripts/verify-external-api-reference.py
```

On Windows pass the reviewed `wang.exe` path, and use `python` or `py -3` if appropriate. `--project` selects a directory containing a manifest with explicit name/version/entry; repeat up to 16 times (including child packages). Use no metadata flag for an entirely structural preview, or provide your own separate reviewed [metadata](Metadata.schema.json). The included example metadata applies to the five-package example only, not every selection. Unknown/duplicate/incomplete metadata fails closed instead of inventing translations.

Open the ignored local `build/external-api-reference/<profile>/index.html`; query `search.json` by exact ID/name and `semanticMetadata`. The five persistent files are the existing renderer's four outputs plus exact local `inventory.json`. `--check` regenerates in temporary staging, compares persistent outputs without modifying them, then cleans the owned staging directory. No absolute host paths, timestamps, transient module IDs, initializer values, private credential handling or upload/deploy command. Never commit a generated profile or use private project names/source without separate authorization.

## Exact scope and identity

- Checked **entry declarations** only, not transitive modules, fields, host primitives, synthesized symbols, or globals/initializers. Global omission count is reported even when the declaration is visible. Compiler source spans supply exact function headers and nominal type declaration heads; a qualified member function is labeled method, without claiming dispatch kind. Exports follow explicit modifiers/capitalized names; capitalized implementation helpers are structural by default, not promises of supported business APIs.
- Identity is `package::kind:name` (owner-qualified member name); kind distinguishes an actual same-name function/class, such as HTTP Multipart. A duplicate same-kind identity/overload fails pending a reviewed ID extension. Anchor is the full SHA-256 digest of exact ID. Source paths are package-prefixed local relative paths, and spans are UTF-8 byte offsets in those files.
- Explicit package directory/entry only. Manifest entry traversal, symlink/reparse, changed source/manifest during checking, unsupported checked kinds, duplicate package names and oversized input fail closed. Bound: 16 projects, 64 KiB manifest, 1 MiB entry, 4 MiB checked-symbol response per project, 4096 combined declarations and 1 MiB renderer input; compiler query timeout 60 seconds, rendering timeout 120 seconds. No network installation/update is performed by the adapter.
- Curated semantics validated separately against exact IDs; unknown records rejected and missing records clearly structural-only. Neither generated references nor successful checked symbols establishes platform execution, production status or translation completion.

## Local validation receipt

Exact frozen Wang 1.0.9 compiler SHA-256 `87b2e873fc9286d167cb3f1a491cc26bb6ae216989e3d7207ea7af3a5199e656`. Actual three public repositories and their optional independent child entries: `wang-http`, `wang-http-https`, `wang-redis`, `wang-gui`, `wang-gui-dev`. Existing native renderer produced 677 exact declarations, 11 curated bilingual descriptions, 666 structural-only, one global omitted. All 677 exact HTML anchors in each locale and JSON source/signature/metadata/links verified; reversed package input order byte-identical Check. Inventory SHA-256 `17fa7cc2c4b93507038009745654ba0997f0b94411e7e58dc7b45c5baafbcfb0`, JSON `7724aceeab537321af12e7cf91f553fc43e0fd9ca6918eb3c86eba8ded737f4b`, EN `1d5fdd3acb96c771396b389513f3761cb9161443198f2a1229b070b9e3937c7d`, ZH `e003a8329a995188c0c8491407869d2206280e233dbc18e3a4b1f42adb370551`. No full API translation or runtime/transport/platform acceptance claim. Do not use these example counts as evergreen ecosystem totals.

## 中文

通过显式本地工程路径调用已审核 Wang 编译器的 `symbols`，复用 Wang 原生双语 HTML 渲染器生成真实签名与 JSON 索引。根包与子包分别选择；不修改依赖库工作区、锁文件、不安装依赖或执行应用。输出留在已忽略的 `build/external-api-reference/<profile>/`，不自动发布或提交。检查模式在自有临时目录重新生成，逐字节对照后清理。

范围仅限已检查入口公共声明，不包含字段、传递模块、宿主原语、合成符号或全局初始化内容。稳定 ID 包含包名、声明种类及名称，避免例如 HTTP Multipart 类与同名函数冲突；双语锚点以精确 ID 的 SHA-256 计算。审阅双语语义独立维护，未知、重复、不完整记录拒绝；未翻译项明确只展示结构。结构清单、文档生成成功均不代表实际平台或生产验收。
