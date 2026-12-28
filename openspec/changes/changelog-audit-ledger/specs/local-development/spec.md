## MODIFIED Requirements

### Requirement: Change and audit records
行为、兼容性、发布或验证相关的改动 MUST 同步更新 `CHANGELOG.md`、`docs/change-records.md`、对应规格/文档/测试，并记录实际执行的命令、结果、平台范围与未覆盖项。原生只读 `wang changelog [--version VERSION] [--all] [--json]` MUST 从内嵌 `CHANGELOG.md` 暴露 `wang-changelog/1`；不得把旧提交、单平台或未执行结果写成当前门禁通过。

#### Scenario: Current version changelog is queryable
- **WHEN** 在任意目录执行 `wang changelog --json`
- **THEN** stdout 为单份 `wang-changelog/1`，`current_version` 等于 `Cargo.toml` workspace 版本，且 `releases` 包含当前版本的 `date` 与分节条目

#### Scenario: Unknown changelog version is rejected
- **WHEN** 执行 `wang changelog --version 9.9.9`
- **THEN** 退出码非 0、stdout 为空、stderr 指明未知版本，不产生部分 JSON
