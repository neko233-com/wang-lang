## MODIFIED Requirements

### Requirement: R2-cli-entry — `build-bin` / `build-lib` / `build` 命令关系 [implemented]

构建可执行程序时，`build` 与 `build-bin` 默认 MUST 使用 Cranelift；原生失败必须非零退出，不得回退到 VM。只有 `build-bin --backend vm` 或 `build-bin --vm` 显式选择内嵌 WBC 执行器。`build-lib` 与 `build --mode lib` 产出 WBC 容器，不是源码归档，也不是原生库。

#### Scenario: 默认及显式原生程序
- **WHEN** 分别执行 `wang build examples/Hello.wang` 和 `wang build-bin examples/Hello.wang --backend native`
- **THEN** 成功时各自的 `wang.pack.json` 记录 `target=bin-aot`；原生工具链或代码生成失败不产生 VM 包。

#### Scenario: 显式 VM 包
- **WHEN** 执行 `wang build-bin examples/Hello.wang --backend vm -o out`
- **THEN** 无须原生工具链即可生成自包含程序，清单记录 `target=bin`，包内嵌 `WANGWBC1` 负载并运行输出 `hello wang, total = 10`。

#### Scenario: WBC 容器
- **WHEN** 执行 `wang build-lib pkg -o out/app.wanglib`
- **THEN** 在 `out/app.wanglib` 产出 `WANGWBC1` 容器，首个 8 字节为 `WANGWBC1`，可由 `Lib2Image::decode` 解码并带 target 元数据。

#### Scenario: 命令发现
- **WHEN** 执行 `wang --help`
- **THEN** 子命令列表包含 `run / check / build-bin / build-lib / build / test / task / new / get / add / clean / version`。

#### Scenario: 拒绝已退役入口和冲突的后端参数
- **WHEN** 请求 `build-cpp`、`build --emit-cpp`、`build-bin --backend auto`、已移除的 `--format`，或将 `--vm` 与任何 `--backend` 合用
- **THEN** 命令非零退出，不生成构建产物；旧名称不是兼容别名。

**R2-cli-entry 约束与验证依据**

- 依据：`main.rs::Command`（`BuildBin`、`BuildLib`、`Build`）、`cmd_build_bin_inner`、`cmd_build_inner`、`cmd_build_lib` / `cmd_build_lib_lib2`；`build-profiles` R2/R3 与 `native-source-export-retirement`。
- 约束 1：`build-bin` 只接受 `native` 和 `vm` 两个后端名。仅显式 VM 模式会在运行时副本尾部追加 WBC 归档，默认复制当前运行的 `wang`，可用 `--runtime <PATH>` 指定运行时。原生模式拒绝该参数，VM 包拒绝 `--target`。产物 MUST 在仓库外独立运行，不依赖源码目录。
- 约束 2：`build --target native` 是默认目标。仅显式 `build --target wasm` 或 `build --target web` 走实验性 `wasm_bundle`，产出 `index.html`、`wang_wasm.wasm` 与 `bundle.json`。
- 约束 3：`build-lib` 默认输出 `build/<name>.wanglib`；`-o` 给目录时按包名补全扩展名，给 `.wanglib` 文件时直接采用。`build --mode lib` 使用默认目标或显式原生目标时写入 `ArchiveTarget::Server` 容器，并把所选 native target 记入 sidecar 的 `native_target` / `target_layout`；拒绝 `wasm` 目标与未知目标。
- 约束 4：`build-bin --mode lib` MUST 显式失败并提示 `build-lib`。Windows x64 MSVC 本机原生构建默认或 `--mode server` 链接控制台子系统，`--mode app` 链接 GUI 子系统；两者不改变 Wang 入口，也不附加窗口宿主。
- 约束 5：`build-lib --target` 只接受 `server` / `android` / `ios`（大小写不敏感，`ArchiveTarget::parse_library_option`）；未知值、`app` 与编译三元组一律拒绝。`android` / `ios` 构建在写出文件前调用 `ExecutionContract::for_wbc_build(...).require_strict_wbc()`，不完整 lowering 无任何输出。
