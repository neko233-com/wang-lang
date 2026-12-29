# 交叉编译与发行产物 [implemented]

> 目标：同一份 Rust 源码，在 CI 上稳定产出 Windows / macOS / Linux 的可直接运行二进制；Linux 不依赖 glibc。
> 事实入口：`.github/workflows/release.yml`、`.cargo/config.toml`、`rust-toolchain.toml`、`scripts/install.ps1`、`scripts/install.sh`。

## 1. 发布矩阵

Wang 发行五个桌面目标。macOS 仅支持 Apple Silicon（ARM64）。历史版本的下载清单按原始发布记录保留。

| 平台 | Rust target | 产物 | 运行时依赖 |
|---|---|---|---|
| Linux x86_64 | `x86_64-unknown-linux-musl` | `wang-<ver>-x86_64-unknown-linux-musl.tar.gz` | 无（静态自包含） |
| Linux arm64 | `aarch64-unknown-linux-musl` | `wang-<ver>-aarch64-unknown-linux-musl.tar.gz` | 无（静态自包含） |
| Windows x64 | `x86_64-pc-windows-msvc` | `wang-<ver>-x86_64-pc-windows-msvc.msi` | 系统 CRT |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `wang-<ver>-aarch64-pc-windows-msvc.msi` | 系统 CRT；v0.1.1 起纳入矩阵 |
| macOS arm64 | `aarch64-apple-darwin` | `wang-<ver>-aarch64-apple-darwin.tar.gz` | 系统 libc |

打包原则是原生跨平台、默认自包含、不依赖目标系统环境：游戏后端机器、容器基础镜像、老旧发行版的库版本不可控，Linux 默认产物必须静态链接，不依赖 glibc 等系统库。**musl 只是当前实现 Linux 静态自包含的内部细节，不是用户要选择的语言变体、单独目标或发行门槛。** `--target linux` / `--target linux-arm64` 默认就是静态自包含目标；普通构建、文档和发布资产不应把 `musl` 当作 flavor。Rust musl target 仅出现在编译器自身的构建配置中。

发布矩阵中的 Rust target 三元组是当前编译器构建标识；用户命令使用平台短名（如 `--target linux`）。新版本对外资产命名与安装器应逐步统一到平台短名，见 [PLAN](../PLAN.md)。

## 2. 本机交叉检查

Windows 开发机可以先做类型检查，不产出 Linux 二进制：

```powershell
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo check -p wang-cli --target x86_64-unknown-linux-musl
cargo check -p wang-cli --target aarch64-unknown-linux-musl
```

真正链接 Linux 产物推荐在 Linux / WSL / Docker 中：

```bash
cargo build --release -p wang-cli --target x86_64-unknown-linux-musl
file target/x86_64-unknown-linux-musl/release/wang   # statically linked / static-pie linked
```

arm64 Linux 用 [`cross`](https://github.com/cross-rs/cross)：

```bash
cargo install cross --locked
cross build --release -p wang-cli --target aarch64-unknown-linux-musl
```

CI 的 `release.yml` 已使用 `cross` 构建两个 musl target；本地不要求装 Docker。

## 3. 体积记录

- 记录各目标最终 CLI 的实际字节数，供版本间比较。发布流程不设固定的 CLI 体积上限。
- 安装器脚本本身不引入 HTTP / TLS / 异步运行时依赖；升级与下载交给 shell / PowerShell 脚本。语言内置 `ws` 为支持 `wss://` 使用 tungstenite + rustls(ring)，相关代码计入运行时体积。
- 内嵌 `wang_wasm.wasm` 的字节数也计入 CLI。比较时需注明目标架构和是否已移除调试符号。
- Windows 可用 `(Get-Item target\release\wang.exe).Length` 读取字节数，Unix 可用 `wc -c < target/release/wang`。异常增长需要在 PR 说明。

## 4. 静态链接验证

CI 对 Linux 产物执行：

```bash
file dist/wang
```

`file` 应包含 `statically linked` 或 `static-pie linked`。不满足即失败，禁止用 glibc 产物代替。

## 5. 资产命名与安装器契约

- 命名固定为 `wang-<version>-<target>.msi`（Windows）或 `.tar.gz`（Unix）。
- Windows MSI 由 WiX v5 依据 `deploy/wang.msi.wxs` 生成，x64 与 ARM64 各一个；安装到 `C:\Languages\wang` 并追加系统 PATH。`install.ps1` 使用同一默认路径，用 `msiexec /a` 管理性解包到版本目录，保留 `-List` / `-Use` 回滚。
- Release 同时上传 `install.ps1`、`install.sh`、`SHA256SUMS`、`LICENSE`。
- 安装器按 target 选择资产，校验 `SHA256SUMS`，安装到 `versions/v<version>/` 后切换 `current`。
- 旧版本目录永不自动删除；`-Use` / `--use` 即回滚。

## 6. CI 与发布纪律

- `.github/workflows/release.yml` 由 tag `v*` 或手动 `workflow_dispatch` 触发。
- 工作流只创建 **draft release**。五个目标全部构建成功并校验 `SHA256SUMS` 后才允许人工发布。历史版本 `v0.1.0` 的五个目标中没有 Windows ARM64，该架构从 `v0.1.1` 起纳入矩阵。
- 任一平台失败即整体失败；不得只发布可用平台。
- 发布前必须完成 `AGENTS.md` 的完整 checklist，尤其是三平台安装脚本实跑与官网下载验证。
- 已发布版本的资产不允许覆盖；回滚通过安装器切旧版本或撤回 release 后重打 tag。

## 7. Wang 程序的 AOT 交叉编译

前六节是"编译器本体"的发布矩阵；这里是"用户写的 `.wang` 程序"如何出其它平台的可执行文件。

### 7.1 原生程序交叉构建

| 通道 | 命令 | 中间产物 | 链接 |
|---|---|---|---|
| Cranelift（默认） | `wang build-bin --target <t>` / `wang build --target <t>` | Cranelift 目标 `.obj`/`.o` + 目标运行时 | Win64 x64 自链接；显式 `CWANG=0` Linux x64 musl 受限实验性内置 ELF 链接器，Apple arm64 实验性自链接；未设变量也为 stock0，其他目标未完成即拒绝，需显式1才选择外部 hosted 工具（详见 [CWANG](cwang.md)）。 |

`--target linux` 为 stock0 实验性固定静态 ELF；`linux-arm64` 映射 musl，但当前 stock0 未实现，明确拒绝。下面的 glibc/musl hosted 参数与动态 FFI 是历史或显式 `CWANG=1` 外部工具路径，不是默认。

Windows x64（`x86_64-pc-windows-msvc` 与 `x86_64-pc-windows-gnu`，短名 `windows` / `windows-gnu`）在任意宿主上都是零外部工具链目标：Cranelift 产物 + 内嵌的 4 个 freestanding Win64 COFF 运行时对象（`runtime-{fs,types,sync,log}-x64-windows.obj`）由仓库内自研 PE 链接器直接落成 `.exe`，不调用 `cl.exe`/`link.exe`/`clang`。macOS ARM64 与 Linux x86_64 宿主交叉构建均已在 `crates/wang-cli/tests/cross_windows.rs` 实跑结构断言（PE32+ 头/子系统/节/导入表/重定位/无 overlay、COFF 符号与重定位、WHM1 嵌入、逐字节可重复），并在 Windows 真机（NEKO233/POKO）实跑 7 个交叉 PE（Hello console/app、GUI、SIMD Sum/MinMax/Tail、Net Result/Exchange）均 EXIT=0；clang 最新生成的运行时资产又在 Windows 真机复跑 Hello/Net/NetResult/SIMD Sum/MinMax 5 例 EXIT=0，导入表无 `__chkstk`/`strtol` 幻影导入；Windows junction（`capability_junction_escape` 1 passed）、`install.ps1` 隔离安装/回滚与 Windows-only hosted Rust 测试在 Windows 真机通过；Kiri Windows（Wine）已实跑全量 `wang test . --strict -q -j 4` 与 symlink 越界拒绝探针。默认即为纯 AOT（不嵌入插件宿主），无需再手动加 `--no-plugins`；显式 `--plugins` 才会要求插件宿主；链接静态导入 `kernel32`（网络符号按调用裁剪），产物不依赖 MinGW 运行时 DLL。

运行时对象由 `scripts/build-aot-runtime-cross.sh` 在 macOS/Linux 用 clang 交叉生成：`chkstk.gnu.s` 经 clang 汇编写入 `__chkstk/_chkstk`，再由既有 `scripts/merge_chkstk.py` 合并进 fs 对象；TimeDateStamp 清零，macOS 重跑逐字节一致。当前入库资产由该脚本生成：fs `f1017541002c1025ace76a76fc462d3340f481689377ee4296c9e716249d425a`、types `14c82630cf5abf43047251ff75a4cb0c0766bfa3ff56adddce0d6da2908a409a`、sync `1674fc55fe1af3957236a1165853b44ad4fe8bd93fcbec4f571ab483ab407381`、log `a97132323b0d9cc260ba6a909fa592ed327aa0c1530ac93aaea845b7691caf37`。

交叉打包（BlackEngine 消费布局）：`scripts/package-windows-cross.sh examples/Hello.wang build/windows-cross [windows-gnu]` 生成 `bin/Hello.exe`、`.obj`、`.whm`、`wang.pack.json`、`wanglib/Hello.wanglib`（`wanglib/1`，target-neutral；TypeDef/exports 源路径归一化为相对 project root 的 `/` 逻辑路径，不含宿主绝对路径，macOS/Linux 同源逐字节一致，golden SHA256 `2fbb6fe697a18f8c9d151df06f24af2f81194b202f7c984c6f58ddf6b89b1b91`）、sidecar 与 `windows-cross.json`、`SHA256SUMS`，可用 `sha256sum -c SHA256SUMS` 校验。

### 7.2 目标短名

`wang targets` 使用编译器同一注册表输出短名、别名和三元组。`--json` 输出 `wang-targets/1`：选用的工具链和环境变量名只是配置，不运行任何编译器或 SDK，也不输出变量值。

```
wang targets --json
wang build-bin examples/Hello.wang --target linux --no-plugins -o build/linux
wang build-bin examples/Hello.wang --target windows --no-plugins -o build/windows
wang build-bin examples/Hello.wang --target x86_64-pc-windows-gnu --no-plugins -o build/windows-gnu
wang build examples/Hello.wang --target windows --mode app --no-plugins -o build/app
wang build examples/Hello.wang --mode lib --target windows -o build/lib
```

短名：`windows` / `windows-gnu` / `windows-arm64` / `linux` / `linux-arm64` / `macos` / `android` / `android-x64` / `ios`，也可直接写完整三元组（`x86_64-pc-windows-msvc`、`x86_64-pc-windows-gnu`）；可解析不代表该目标受支持或已验证。`linux` / `linux-arm64` 默认映射到静态自包含目标，无需额外选择 musl 变体。当前原生目录只列 Windows、macOS、Linux、iOS、Android。游戏主机保留，不提供目标、SDK 或验证；Wasm 是独立实验后端。`wang build --target windows` 默认 CUI 控制台子系统，`--mode app` 生成 Windows GUI 子系统 PE。`wang build --mode lib --target <windows|windows-gnu>` 产出 `wanglib/1`（little-endian target-neutral）及 sidecar 的 `native_target` / `target_layout`，供 BlackEngine 跨宿主打包；`--format` 选择已移除，`build-lib --target` 仍是部署标签而非 native 目标。

### 7.3 零预装工具链交叉与指定交叉 C 编译器

Win64 MSVC/GNU 跨宿主默认不读 `TARGET_CC`，使用内嵌运行时对象与 in-tree PE 链接器（零外部工具链）；跨宿主继续自链接；Windows 本机只有显式 `CWANG=1` 和 `WANG_AOT_CC` 才选择托管诊断，该路径在私有 DACL stage 验证前明确拒绝；stock0 忽略该 override。

Windows ARM64 stock0 尚未实现。历史/显式1 hosted 纯 AOT 交叉控制可在 `CWANG=1` 下运行 `wang build-bin examples/MatchSnapshot.wang --target windows-arm64 --no-plugins -o build/snapshot-win-arm64`。Cranelift 使用 Windows ARM64 MSVC 目标，直接写入 COFF 的页基址和低位偏移重定位。显式 `TARGET_CC` / `CC_aarch64_pc_windows_msvc` 优先。缺少指定驱动时，复用下述 Zig 引导器，以 `aarch64-windows-gnu` 编译宿主 C 运行时并静态链接工具链支持库，最终 PE 依赖 Windows 系统库和系统 CRT。原生 Windows 发布的 CLI 仍由 MSVC 构建。

仅供显式 `CWANG=1` hosted 控制：Linux 交叉目标（`--target linux` 静态 musl、`linux-arm64`、`x86_64-unknown-linux-gnu` 等）历史上提供自动交叉 C 工具引导（不是无依赖 stock0）：`TARGET_CC` / `CC_<triple>` 均未设置时，Wang 按顺序解析 `zig cc`：环境变量 `WANG_ZIG`/`ZIG` → PATH 上的 `zig` → `~/.wang/tools/zig/` 下缓存的 Zig 0.14.1 → 自动下载官方 Zig 0.14.1（硬编码 SHA-256 校验，系统 `tar` 解包，缓存复用；`WANG_ZIG_AUTO_DOWNLOAD=0` 关闭联网下载；`WANG_ZIG_BASE_URL` 可指向自建镜像目录或直链 tarball URL 以加速下载；自动下载使用系统自带 `curl` 与 `tar`：支持 Range 且包体 ≥4 MB 时默认 16 路并发分块下载（逐块长度校验 + 合并后 SHA-256 强校验，任一失败回退单连接），并在 Windows 下为子进程设 `CREATE_NO_WINDOW` 避免弹控制台）。gnu 交叉目标在自动 `zig cc` 模式下显式传 `-target <arch>-linux-gnu.2.39`，保证 glibc 最低基线为 **Ubuntu 24.04 LTS（glibc 2.39）**，产物为动态 glibc（需目标宿主有 `/lib64/ld-linux-x86-64.so.2`）；该模式追加 `-Wl,-z,norelro`，因为 Zig/Lld 会把 `.bss` 放到 RELRO 之后的独立零文件长度 `PT_LOAD`，Rosetta 会以 `bss_size overflow` 拒绝加载。`--target linux`（musl）产物始终静态自包含，可在任意 Linux 发行版运行。

仅在 CWANG=1 下显式指定交叉 C 编译器的查找顺序：非空 `TARGET_CC` → 非空 `CC_<规范三元组，非字母数字换成 _>` → 自动 `zig cc`（Linux）→ 命令 `cc`。`CC` 用于相应本机宿主路径，不是交叉路径的环境变量。

```powershell
# 显式 hosted 外部 C 控制（非默认）：
$env:CWANG = '1'
# 可选全局覆盖（优先于下面的目标专用设置）：
# $env:TARGET_CC = "C:\llvm\bin\clang.exe"
$env:CC_aarch64_linux_android = "$env:ANDROID_NDK\...\aarch64-linux-android21-clang.cmd"
# iOS 用可执行的 clang 包装器，内含 xcrun --sdk iphoneos clang。
```

编译器为 clang 族（路径含 `clang`，或 macOS 默认的 `cc` 包装器）时自动补 `--target=<三元组>`；gcc 交叉工具链（如 `x86_64-linux-musl-gcc`）不需要额外参数。链接参数按目标自动追加：Linux musl 目标始终 `-static -no-pie -Wl,--gc-sections -lm -ldl -lpthread`；glibc Linux 目标默认同样 `-static`，仅当程序引用 `wang_ptr_resolve`/`wang_ffi_resolve` 或启用插件/嵌入宿主时省略 `-static` 动态链接 glibc（此类产物依赖目标机动态加载器与 libc.so.6，交叉 gnu GUI 已验证）；Android `-no-pie`；Windows 交叉 `-static -lkernel32 -lws2_32`。以上为 hosted1 路径：macOS hosted 目标必须在搭载 Darwin SDK 的 macOS 宿主上链接，clang 默认架构标志由 `--target=<三元组>` 推断。

其他交叉目标（`android`、`ios`）需要已安装的对应交叉工具链；宿主默认 `cc` 是本机编译器时，交叉链接会在目标文件格式/重定位阶段失败。按上面的 `TARGET_CC` / `CC_<triple>` 指定交叉编译器包装器，否则该方向只保证 Cranelift 目标文件可发射，不承诺链接出可执行文件。

默认构建即纯 AOT（无插件宿主），交叉无需额外 flag；显式 `--plugins` 与 `--target` 交叉同传会被拒绝（跨架构不复用宿主插件 ABI，不静默降级）。

### 7.4 交叉目标的运行时边界（不得写成已支持）

- Cranelift 的 TCP/UDP 已在 Windows x64 Winsock 与 Kiri Linux x86_64 上实跑；后者使用 hosted C 运行时、pthread 与静态 libc。macOS ARM64 已在本机实跑 `verify-aot.ps1`（27 samples / 32 workers 通过）与 Kiri Wine 交叉验证的 Windows x86_64 PE。不得推断 Android/iOS 或 WebSocket/TLS 支持。
- Linux 纯计算 CLI 与默认 musl 产物静态自包含，`file` 应为 `statically linked` 或 `static-pie linked`；需要 `dlopen`（`Ptr.Resolve`、libcurl、X11/GL）的 glibc 产物按上条例外动态链接 libc 属预期行为，验证 `file` 含 `ld-linux` 解释器且目标机可直接运行不崩溃。当前真正 stock0 覆盖 Win64 x64 普通 PE、Linux x64 实验性静态 ELF 与 Apple arm64 实验性 Mach-O；历史自动 Zig 是显式1 hosted 控制而非 stock。Android/iOS 与其他桌面目标的 stock 路径尚待实施，默认拒绝。
- `ws.*` 在 Cranelift 上不支持；不要把解释器的 WebSocket 结果算作原生通过。
- Win64 跨宿主产物已做结构级/可加载结构验证（`cross_windows`：PE/COFF、导入表、重定位、符号、SHA256、逐字节可重复、SIMD `shufps/addss`、symlink 导入 `CreateSymbolicLinkW`）；并在 Windows 真机实跑 7 个交叉 PE（Hello console/app、GUI、SIMD Sum/MinMax/Tail、Net Result/Exchange）EXIT=0，Windows junction（`capability_junction_escape` 1 passed）与 `install.ps1` 隔离安装/回滚、Windows-only hosted Rust 测试均通过；Kiri Windows（Wine）已实跑全量测试与越界拒绝探针。
- `https://` / `wss://` 在原生后端显式拒绝，错误文本含 `not available in the AOT backend yet`。
- 交叉产物不含宿主插件、不含 profiler 插桩。
- `Task.Launch` / `Task.LaunchScoped` / `Task.LaunchDetached` 等任务入口的 trampoline（`wang_task_thunk_N`）由 Cranelift 在同一目标文件内直接发射为本地符号，不再生成每程序 C 胶水；旧的把 thunk C 文本拼进 runtime 翻译单元、导致自研链接器出现未解析导入 `wang_task_thunk_N` 的路径已移除。resumable task 的 `wang_resume_thunk_N` 同理在模块内发射。

### 7.5 常见报错

- `cannot find cross C compiler 'cc'`：非 Linux 目标没配 `TARGET_CC`/`CC_<triple>`，或 Linux 自动 `zig` 下载失败；提示会带实际查找的变量名或下载错误原因。
- `cross builds cannot embed host plugins`：不要给 `--target` 交叉构建加 `--plugins`（默认纯 AOT 不会报此错）。
- `AOT cannot build this program for the requested target: <原因>`：特性或运行时在目标平台缺失。

