## MODIFIED Requirements

### Requirement: R4-manifest — `wang.pack.json` 元数据 [implemented]

`main.rs::write_pack_manifest` MUST 用 `serde_json` 写入 UTF-8 清单，含 `format = "wang-pack/1"`、`package`、`mode`、`target`、`source_files`、`entry_module`。清单只用于构建追溯，不得作为运行时授权或安全边界。

#### Scenario: 追溯不同产物
- **WHEN** 构建完成并写入清单
- **THEN** 文件名和目标字段必须对应实际产物。
- `build`、wasm、`build-bin` MUST 在输出目录写 `wang.pack.json`。target 分别为 `bin-aot`、`wasm`、`bin`（VM）或 `bin-aot`（Cranelift）。
- `.wanglib` 构建 MUST 在归档旁写 `<stem>.pack.json`，包含 `mode="lib"`、`target="wanglib-<target>"`、`archive_format=1`、`archive="wanglib/1"`、`runtime="wbc/1"`、`image.sha256`/`bytes`、lowering `stats` 与 `execution` contract；原生目标另记 `native_target` / `target_layout="wanglib/1-little-endian-target-neutral"`。

#### Scenario: R4-manifest 场景
- **Given** 一次 server native 构建，**When** 读取 `wang.pack.json`，**Then** `"mode": "server"`、`"target": "bin-aot"`。
- **Given** 一次 `--target android` 的 lib 构建，**When** 读取 `<stem>.pack.json`，**Then** `"target": "wanglib-android"`。

#### Scenario: 原生保留证据
- **WHEN** Cranelift 成功构建或在同一目录随后改用 VM 成功构建
- **THEN** 仅前者 MUST 包含 `retention.format = "wang-retention/1"`，其他产物不得沿用旧报告。此增量已写待验。
