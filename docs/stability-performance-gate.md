# 长稳与性能门禁证据（2026-12-27 候选）

候选基线：`37589d1f`（macOS 27.3 arm64，Apple M4 / 10 logical / 24 GB，rustc 1.100.1，`wang 1.0.5`）。
本页只记录本轮实际执行的命令与结果；没有执行的目标/项目在末尾明确列为待补。

## 1. 变异输入与确定性回放

| 项 | 命令 | 结果 |
|---|---|---|
| 解析/检查/格式化/JSON 变异输入 | `pwsh -NoProfile -File ./scripts/verify-input-robustness.ps1` | `mutation_campaign` 1/1；`seed=0x5eed1214 rounds=100000 source/check/format/json input<1KiB deadline=5s elapsed=10.57s`；采样工作集 8.80 MiB（限额 512 MiB，墙钟 10.9s / 600s） |
| `@Deterministic` 固定输入逐帧回放 | `cargo test -p wang-core --test deterministic_frame_replay --test deterministic_replay_summary --test deterministic_host_clock --offline` | frame replay 1/1；summary 3/3（10,000 帧两次运行逐帧与最终摘要一致，首分歧定位）；host clock 1/1 |

## 2. 并发、取消与热更回滚

| 项 | 命令 | 结果 |
|---|---|---|
| 双实例并发、背压、取消与授权隔离 | `cargo test -p wang-core --test concurrency_stability --offline -- --nocapture` | 1/1；`VM lanes=2 rounds=100 ordered events=1600 elapsed=1.2359s` |
| 热更事务与失败回滚（含队列污染/字段冲突注入） | `cargo test -p wang-core --test hot_transactions --offline` | 6/6；`thousand_swaps_keep_serving_after_schema_and_initializer_failures` 通过（同一 VM 1,000 次交替换装与失败重试） |
| WBC 非阻塞任务取消/休眠帧/退出排空 | `cargo test -p wang-cli --test wbc_resumable_frames --test resumable_task_parity --offline` | 已在阶段提交验证（4/4、27/27 VM/native/WBC stdout+stderr 对拍） |

## 3. 服务长稳与吞吐（回环）

| 项 | 命令 | 结果 |
|---|---|---|
| 200 连接保持 30s | `pwsh -NoProfile -File ./scripts/server_load.ps1 -Stability -Connections 200 -DurationSec 30` | `connected=200/200 drops=0 errors=0 peak-rss=28.73MB held=30s` |
| 50 连接 × 20 次请求吞吐 | `pwsh -NoProfile -File ./scripts/server_load.ps1 -Connections 50 -PerConn 20` | `qps=25742 p50=335us p99=1096us rss=24.89MB samples=1000 errors=0 elapsed=0.04s` |

脚本已改为跨平台路径/临时日志清理（macOS/Linux/Windows），服务进程为目标 VM 解释器回环回声服务 `examples/ServerLoadTarget.wang`。

## 4. WBC / VM / native 性能与产物

详见 [benchmarks.md](benchmarks.md) 新增的 2026-12-27 小节。摘要（同源 `ComputeInt.wang`，2,000,000 次 int64 递推，5 次中位数）：

| 路径 | 内部耗时中位数 | 峰值 RSS | 启动中位数（Hello） | 产物字节 |
|---|---:|---:|---:|---:|
| 源码 VM | 524 ms | 8.98 MB | 4.4 ms | CLI 22,563,152 |
| WBC 可执行 | 45 ms | 6.59 MB | 4.2 ms | 22,565,895 |
| Native AOT | 5 ms | 1.41 MB | 2.2 ms | 228,168 |

三条路径输出相同 `sum=-957708482148625247`。WBC 比源码 VM 快约 11.6×，native 比 WBC 快约 9×。
**AOT 命中率仍未签收**：section 7 native slab 编解码与 fallback 表已存在，但构建期 native slab 打包/命中接线尚未完成，本页不编造命中率数字。

## 5. 跨平台与全量套件

- 本机 macOS arm64：`pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch` 6/6（commit 基线日志见 `build/fast-check/`），含格式、`cargo check/test --workspace --all-targets`、stdlib/tests/examples 严格 VM 套件。
- iOS Simulator（`aarch64-apple-ios-sim`，iPhone 17 Pro / iOS 26.1 booted）：`pwsh -NoProfile -File ./scripts/verify-ios-simulator.ps1` 通过（`iOS_SIMULATOR_WBC_OK`；`IOSSIMULATOR` LC_BUILD_VERSION、`build-lib ios` 严格移动拒收 exit 1、WBC bundle/archive/CLI script=42、退出码 7 传播、无 main 拒收、`WBC loop` ms=[55,54,53] 对 host=[58,54,53]、payload=2519 bytes sha256 `31f71493...`；日志 `build/local-ci/ios-simulator/793b725c.log`，候选提交 `793b725c`）。
- Android Emulator（`aarch64-linux-android`，`wang-debug-android` AVD，Android 15 / sdk 35，`sdk_gphone64_arm64`）：`pwsh -NoProfile -File ./scripts/verify-android-emulator.ps1` 通过（`ANDROID_EMULATOR_WBC_OK`；ELF AArch64 预检、`build-lib android` 严格移动拒收 exit 1、WBC bundle/archive/CLI script=42、退出码 7 传播、无 main 拒收、`WBC loop` ms=[129,269,121] 对 host=[76,72,100]、payload=2519 bytes sha256 `31f71493...`；脚本自启并停止 headless emulator-5554；日志 `build/local-ci/android/emulator-793b725c.log`，候选提交 `793b725c`）。
- Android APK/JNI（`aarch64-linux-android`，`wang-debug-android` AVD / Android 15 sdk 35）：`pwsh -NoProfile -File ./scripts/verify-android-apk.ps1` 与 `verify-android-jni.ps1` 通过（`ANDROID_APK_JNI_OK`、`ANDROID_EMULATOR_JNI_OK`；debug 签名 APK `53920561` bytes sha256 `e098de75...`、`com.neko233.wang.jniproof` `arm64-v8a`；Activity 运行 WBC app rc=0 `hello wang, total = 10`、退出码 7 传播、legacy `WANGLIB\x01` 拒绝 rc=2、无 main 库拒绝 rc=3；JNI `wangHostAbiVersion`=1、`wangHostRun` app/exit/protection 全通过、拒绝 rc=2/3；日志 `build/local-ci/android/{apk,jni}-793b725c.log`，候选提交 `793b725c`）。
- 交叉结构产物：`cargo test -p wang-cli --test cross_windows --test cross_posix --test cross_linux_zig --offline` 5/5（Win64 PE/COFF/wanglib 结构/逐字节可重复、macOS 原生与 x64 构建执行、默认纯 AOT Linux musl/gnu zig 交叉及 glibc 2.39 符号版本）。
- Linux x86_64 musl（Kiri，隔离无外网容器）：首次暴露 Alpine musl 无 `renameat2` 导出导致链接失败，已改 `syscall(SYS_renameat2)`；随后 Stable 在 `wbc_net` 的 `Net.HttpFetch` 偶发 `MISSING`，根因是测试 `HttpOrigin` 把 `EINTR` 当连接结束，修复后隔离容器 40/40 轮 `wbc_net` 全绿（`build/local-ci/kiri/wbc_net_eintr_40x.log`）。最终冻结候选的 `verify-kiri.ps1 -Scope Stable` 结果待回填。
- Windows x64、macOS x64、Linux arm64 的最终候选矩阵与产物/签名证据仍按发布门禁单独复验；上述单平台结果不冒充其他平台已通过。

## 6. 剩余门禁边界

- 长稳 72 小时级别服务运行、跨进程断电恢复和物理设备/商店签名不在本轮本地证据范围（按协议本机/Kiri/模拟器可复现证据即可满足 1.0.0 门禁；更长期 soak 可作为发布后加固）。
- WBC native slab 热点命中构建接线、AOT profiler/OTel 仍为待补项；移动端 iOS Simulator / Android Emulator+APK+JNI 已在 `793b725c` 通过，最终冻结候选需复跑。
