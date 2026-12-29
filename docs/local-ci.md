# 本机 CI 与稳定主线

## 在推送前检查 GitHub Actions

在仓库根目录运行 `wang actions check`。可传单个工作流或目录，例如 `wang actions check .github/workflows/release.yml --json`。目录只读取顶层的普通 `.yml`、`.yaml` 文件，每个文件最多 1 MiB。输出 `wang-actions-check/1` 按文件给出静态依赖顺序或错误，失败返回非零。检查覆盖事件入口、作业、显式依赖与循环、可复用工作流调用形式、步骤的 run/uses 互斥及重复步骤 ID。检查不执行 YAML 中的代码，不访问 GitHub，不计算矩阵、表达式、权限、缓存或远程 Action 的可用性。需要完整语法检查时可另用 actionlint。

仅在受信的 Wang 源码检出中运行 `wang actions kiri --scope smoke` 或 `wang actions kiri --scope stable --jobs 4`。此命令通过 PowerShell 7.5 调用本仓 `scripts/verify-kiri.ps1`，固定当前 HEAD 和 kiri 上下文。运行前确保脚本可信、Docker 能连接 Kiri，本地已有要验证的提交及精确已缓存维护者镜像 ID（`$env:WANG_KIRI_STOCK_IMAGE='sha256:...'`）和离线 Cargo registry volume。失败直接返回非零，不触发云端重试。这里执行的是 Wang 的 Linux 门禁，不能模拟托管的 Windows、macOS 或发布作业。

## 独立的规格审计

开发、Stable 和 Deep 均可在没有 OpenSpec 的环境运行。修复先复现并补回归，公开接口变化同时更新相关使用文档。需要评审复杂变更时可使用 OpenSpec，单独检查对应条目，见[专项手册](developer-gates.md)。历史提案不会阻断编译和运行时测试。

## 共用开发机

Windows 默认 Cargo 与 Rust 测试使用单并发，Wang 套件使用 2 个任务。用 PowerShell 7 的无窗口子进程依次启动构建，避免多个构建争用同一 CLI 和磁盘。Kiri 使用 `wang actions kiri --scope stable --jobs 1` 时，验证容器上限为 1 个 CPU 和 4 GiB 内存。

## 稳定验收

当前先在 Foshan 完成 Windows x64 语言和宿主功能。功能或重构还没全部落地时，只跑受影响的局部测试组，不跑整仓脚本；下面的命令是最终验收入口。Windows 签收后再启动 Kiri Linux/Windows x86_64（自包含静态打包）、macOS 与移动平台验证。Kiri 容器验证视为对应目标平台真机验证，不再以物理设备/硬件真机作为必要条件。GitHub Actions 不承担日常验证。

```powershell
$env:CWANG = '0'
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 6 -Stable
# Windows 功能与重构全部完成后，按最终签收需要启用深门禁。
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 6 -Stable -Deep
# Windows 功能完成后才开始跨平台阶段。
pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Commit HEAD -Scope Stable -Jobs 4 -ImageId 'sha256:EXACT_LOCAL_ID'
```

先提交本地工作并确认干净工作树。Windows 从 MSVC 工作树构建与验证，稳定默认门禁显式 CWANG=0，运行自链接（包括拒绝外部工具 override）、可恢复任务、真实 .NET 热更和跨进程 C 记录；维护者 SDK/C ABI 夹具不构成用户端工具链依赖。可选 CWANG=1 hosted 控制独立且不计默认。成功收据写入 Windows 用例清单目录。常规 Windows 稳定门禁只比对一轮 VM 与一轮原生用例；`-Deep` 才追加串行及重复回归。Kiri 从 Git 归档读取源码和脚本，不读取未提交改动、不挂载工作树或 Docker socket。默认验证自始 `network none`，只使用明确的已缓存固定 Rust 1.100.1 musl 维护者镜像 ID 和已有锁定 Cargo registry volume，不构建/拉取镜像或 fetch；缺失即拒绝。维护者另行准备镜像和依赖不计用户端工具链证明。容器仍可运行回环测试及本地 Git 归档来源核验；实验性固定 ET_EXEC 仅 Smoke，不允许 Stable。

`Stable` 包含指定 Rust 工具包用例、静态 ELF 检查、原生/VM 基线字节对照、严格测试和逐个用例身份核验。日志与只在验证成功后写入的 `wang-local-ci/1` 结果位于 `build/local-ci/kiri/`。以退出码及 exact SHA 为准：缺文件、失败、native 不支持和非预期漏例一律阻止晋级。`-Scope Smoke` 只供迭代，不出稳定证据。`-Context` 可选择已授权的 Linux x86_64 Docker 上下文，默认是 Kiri。没有真实 Mac 时，不把 Linux 结果算作 macOS 证据。

## Windows 候选与 Cargo 并发

`verify-main.ps1 -Stable -Deep -CargoJobs 2 -Jobs 5` 是完整 Windows 阶段入口；无需在同一候选上先跑一遍没有 `-Deep` 的相同阶段。`-CargoJobs`（默认 2，范围 1–8）约束 Cargo 构建并发，`-Jobs` 独立控制 Wang 测试并发；两者都不是 Windows 进程生命周期的保证。正式运行仍应使用隔离工作树、独立目标目录和有界的 Windows Job。

`-Stable` 使用候选已提交的运行库，在首个 Cargo 阶段前及结束后按候选 Git Blob 核对磁盘上的受跟踪 Windows FS 对象，不在默认门禁重建运行时。在第一个 Cargo 阶段前，确认 HEAD 未变且没有受跟踪改动。如生成了不同的 Windows FS 目标对象，应先在单独工作树核验编译与对象，按正常流程提交新的候选，再运行门禁；不能把改变过输入的这次运行记为验收通过。这个检查不替代正式的发布双产物、MSI 或安装/回滚验收。

定向验证计划（不运行整仓门禁）：静态解析脚本，断言 CWANG0、运行库与受跟踪文件检查都在首个 Cargo 调用前；核对四个直接 Cargo 调用的 `-j`，以及 Deep 子脚本继承、退出时恢复的 `CARGO_BUILD_JOBS`。后续可在临时工作树中用单独夹具覆盖相同 Blob、对象字节不同和其他受跟踪文件变更三种情形；后两者必须在首个 Cargo 标记前停止，不接触真实候选或 MSI。
