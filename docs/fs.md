# fs — 沙箱化跨平台文件系统

> Windows x64 原生 `fs.write_byte_buf` / `fs.read_byte_buf` 通过含 NUL 和无效 UTF-8 的二进制往返；Windows 使用共享模式独占锁，POSIX 使用 `flock` 跨进程独占锁；Web 通过宿主 VFS 桥接或按 profile 屏蔽。

`fs` 是内置官方包，`import fs;` 不需要 `wang.toml` 依赖。所有路径先规范化，再校验是否落在沙箱根内；越界操作在触碰磁盘前返回错误信封，不改动任何文件。

底层原语是 `sys.*`（`crates/wang-core/src/builtins.rs`），Wang 层 API 在 `crates/wang-core/stdlib/Fs.wang`。

## 沙箱模型

- **沙箱根**：默认进程 cwd；解释器与 POSIX 原生运行时在 `WANG_SANDBOX` 非空时使用它，Windows x64 自链接程序不读该变量。解释器在首次访问时固定规范根，避免将 Windows 短目录名当作另一个目录；UNC 共享路径保留双反斜杠前缀。
- **规范化**：剥离 Windows `\\?\` 扩展前缀；词法折叠 `.` / `..`；绝对路径（盘符、UNC、`/`）单独判定。
- **containment 校验**：
  - 词法规范化后的路径必须位于沙箱根之下，否则 `SandboxViolation`。
  - 已存在路径解析 realpath（canonicalize）后二次校验；symlink 指向根外同样判 `SandboxViolation`。
  - 解释器和 Linux hosted native 拒绝通过符号链接祖先读写，即使链接目标在根内、写入的文件尚不存在。读写也拒绝链接叶子；`lstat` 可查看链接本身，递归遍历不进入链接目录。临时文件名前缀不允许路径分隔符。
  - Linux hosted native 固定根目录描述符，通过 `openat` 与 `O_NOFOLLOW` 逐层访问；原子写使用同目录独占暂存、同步和重命名。解释器按路径检查，不能保证与其他进程并发替换目录时的隔离。文件 API 不隔离子进程。
- **大小写**：文件查找遵循实际卷的行为。默认 Windows 测试目录不区分、Linux 区分；macOS 两种卷都支持。用不同大小写路径的读写结果确认是否指向同一文件，不自行折叠路径。
- **宿主 VFS 注入**：Rust 宿主可重写 `Host::sys_fs_bridge(op, args)` 在进入本机沙箱前拦截全部 `Sys.Fs*` 操作并返回完整 JSON 信封（用于 Unity/团结引擎、Web 或其他引擎 VFS）；未实现该钩子时走本机文件系统（受沙箱约束）。Wasm 运行时使用内存虚拟 FS，可按 [平台能力矩阵](platform-capabilities.md) 通过宿主桥接或 profile 屏蔽。

### Windows x64 自链接程序的路径文本

`fs.root()` 首次从 `GetCurrentDirectoryW` 取得普通盘符绝对目录，按 UTF-8 固定。读取失败返回 `IoError`；根类型不支持或超限返回 `InvalidPath`，不会猜测成空串或盘根。`os.set_cwd` 只改进程目录，不移动已固定的根。`fs.join` 生成词法路径，不代表授权。`fs.normalize`、元数据、目录枚举、临时项和切换目录使用宽字符路径。错误信封不把主机窄字符字节当作 Wang 文本。

普通路径的内部缓冲区为 1,024 字节（含终止符；词法写入普通末段另保留一个字节），宿主可能更早拒绝。不能含 NUL。临时前缀不得含分隔符、控制字符或 Windows 文件名非法字符；拼出完整名字后再独占新建，同名不覆盖。当前不支持 UNC 或设备路径作为自链接程序的初始根。

**看到文件名不等于能按此名字读写内容。** 整文件读写、流、锁、原子存档及部分目录操作仍调用窄文件 API。路径无法在当前文件 API 代码页逐字无损往返，或多字节字符内部含分隔符字节时，结果信封报告 `InvalidPath`，不尝试替代名。递归删除的旧内部遍历不在此次保证内。详见[路径验收范围](../openspec/changes/require-utf8-win64-fs-paths/validation.md)。

## 能力令牌（capability）

默认授予 `read` + `write` + `traverse`；`delete` 默认撤销。

| 令牌 | 守卫的操作 |
|---|---|
| `read` | 读文本 / 读字节 / 打开 reader / `stat` / `exists` / 复制来源 |
| `write` | 写文本 / 写字节 / 追加 / 原子写 / 打开 writer / 建目录 / 复制目标 / 重命名 / 建 symlink |
| `delete` | `remove` / `remove_all` |
| `traverse` | `walk` 列目录 |

`fs.grant(cap)` / `fs.revoke(cap)` 接受 `read` / `write` / `delete` / `traverse` / `all`。未授权操作返回 `PermissionDenied`，且不改动文件。

在 VM 和 Windows x64 自链接程序中，`fs.copy(from, to)` 先检查来源的 `read`，再检查目标的 `write`。未授权时不解析路径、不改动文件。对不含 NUL 的普通路径，`Sys.FsCopy` 的错误信封在 `path` 中保留首个未授权参数的原路径；两项都缺失时先报来源。两项都授予后仍须通过各自的路径检查。`fs.rename` 保留原来的写权限规则。

## 错误分类

`fs` 包调用的 `Sys.Fs*` 原语返回 JSON 信封：

```json
{ "ok": false, "kind": "SandboxViolation", "message": "...", "path": "...", "value": null }
```

| `kind` | 触发条件 |
|---|---|
| `NotFound` | 目标不存在 |
| `PermissionDenied` | 能力令牌未授予，或宿主拒绝 |
| `AlreadyExists` | 目标已存在（如重复 `mkdir`） |
| `InvalidPath` | 空路径、非法 hex 负载、句柄类型不符等 |
| `SandboxViolation` | 路径词法或 realpath 逃出沙箱根 |
| `IoError` | 其它底层 IO 错误 |
| `Unsupported` | 当前运行时（如 Wasm）不提供该能力 |

包内 panic 风格函数在失败时抛出 `[kind] message: path` 形式的运行时错误；需要代码判定时调用 `*_result` 变体读取信封。

## API

### 路径

| 函数 | 签名 | 说明 |
|---|---|---|
| `normalize` | `(path: string) -> string` | 规范化为沙箱内绝对路径 |
| `join` | `(a: string, b: string) -> string` | 相对路径从沙箱根开始按顺序拼接，绝对路径替换前缀；折叠点段。只做词法组合，不替代访问时的沙箱校验 |
| `is_absolute` | `(path: string) -> bool` | 是否绝对路径（平台语义） |
| `root` | `() -> string` | 当前沙箱根 |

### 相对资源键（纯词法）

用 `fs.virtual_path(path)` 整理资源清单，或用 `fs.resolve_virtual(base, child)` 把子键放到逻辑目录下。两者都返回 `VirtualPath { ok: bool, code: string, value: string }`；成功时 `code` 为空，失败时 `value` 为空，不抛出路径错误，也不访问磁盘、进程目录或环境。

```wang
import fs;

fn main() {
    const icon = fs.resolve_virtual("pack//.", "old/../茶.png");
    Assert(icon.ok);
    AssertEq(icon.value, "pack/茶.png");
    AssertEq(fs.resolve_virtual("pack", "../other").code, "parent_escape");
}
```

- 正反斜杠均分段。去除重复分隔符、末尾分隔符及单点段，双点只消去当前参数中的上一段。根键为 `.`。基目录与子键分别检查，子键不能退到基目录之上。
- 保留大小写和 Unicode 原文，不做百分号解码。传入已经完成业务解码的键，不能对结果再解码后直接用作路径。显示键不同不保证宿主实际区分它们。
- 每个原始参数和拼接后的规范键分别限 **4096 个 UTF-8 字节**，不是宿主文件名上限。先检查基目录再检查子键；每个参数依次判断空串、长度、根前缀、从左到右的分段错误，最后核对拼接长度。非法段不能被后续双点抵消。

| 错误码 | 含义 |
|---|---|
| `empty_path`、`path_too_long` | 空输入或超出字节限额 |
| `rooted_path`、`parent_escape` | 首字符为任一分隔符（含 UNC、设备路径），或双点越过当前参数的根 |
| `invalid_name` | 段包含 ASCII C0、DEL、冒号（含盘符和数据流）、双引号、星号、尖括号、问号、竖线，或以 ASCII 点、空格结尾 |
| `reserved_name` | 首个点前去除尾随 ASCII 空格后，不分 ASCII 大小写命中 CON、PRN、AUX、NUL、CONIN$、CONOUT$，或 COM / LPT 加单个 1–9、¹、²、³ |

**不是沙箱检查。** 这两个函数只生成逻辑键，不查询文件是否存在、不解析符号链接，不授权访问，也不替代 `fs.normalize` 或实际文件操作的校验。

### 读写

| 函数 | 签名 | 说明 |
|---|---|---|
| `read_text` | `(path: string) -> string` | 整文件读为 UTF-8 字符串 |
| `read_text_result` | `(path: string) -> json` | 读文本，返回错误信封 |
| `read_bytes` | `(path: string) -> string` | 整文件读为小写 hex 字符串（旧 hex 通路，保留兼容） |
| `read_byte_buf` | `(path: string) -> byte[]` | 整文件读为原始字节序列，不经 hex / UTF-8 有损转换 |
| `read_byte_buf_limited` | `(path: string, max_bytes: int64) -> BoundedByteRead` | 默认 1 MiB 显式限额；失败返回空缓冲区 |
| `read_byte_buf_limited_large` | `(path: string, max_bytes: int64) -> BoundedByteRead` | 显式选择最高 8 MiB 资产读取；不扩大默认上限 |
| `read_byte_range` | `(path: string, offset: int64, max_bytes: int64) -> Result<bytes,string>` | 64 位偏移，独立原始字节窗口最多 1 MiB，无 hex/JSON 成功载体 |
| `write_text` | `(path: string, text: string) -> void` | 覆盖写文本 |
| `write_bytes` | `(path: string, hex: string) -> void` | 覆盖写 hex 解码后的字节（旧 hex 通路，保留兼容） |
| `write_byte_buf` | `(path: string, data: byte[]) -> void` | 覆盖写原始字节序列 |
| `write_byte_buf_atomic` | `(path: string, data: byte[]) -> void` | 在同目录暂存并刷新，提交时完整替换二进制文件 |
| `append_text` | `(path: string, text: string) -> void` | 追加文本 |
| `write_text_atomic` | `(path: string, text: string) -> void` | 在同目录独占暂存，写全并刷新后再替换目标 |

**Windows x64 自链接程序。** 在现有权限和路径检查通过后，此操作会在根内补建缺失的父目录。目标文件名后追加 `.tmp-00` 至 `.tmp-0f`，逐个尝试独占新建；16 个普通文件均已占用时返回 `AlreadyExists`，不会截断旧目标或旁文件。沿用当前 Windows 文件 API 的代码页与路径上限；路径必须能够无损转换且有空间容纳后缀。文本按 UTF-8 字节写入，空串会清空旧内容，正文中的 NUL 不结束写入。

`Sys.FsWriteTextAtomic` 返回错误信封；`fs.write_text_atomic` 遇错抛出运行时错误。按同一暂存句柄改名成功才算提交。提交前写入、刷新或改名失败时，旧目标不变，只尝试通过该句柄清理暂存，不回滚已建父目录。清理本身失败时首个错误类别不变，`staging cleanup uncertain` 表示可能残留暂存文件。若收到 `[IoError] atomic replacement committed; close failed`，替换已发生，请先核对实际存档，勿直接重试。以上不保证掉电恢复或并发改动路径时的安全。见[定向验收范围](../openspec/changes/commit-win64-atomic-text/validation.md)。

有界读取返回 `BoundedByteRead`（`ok: bool`、`kind: string`、`path: string`、`data: bytes`）。桌面 Windows VM/Win64 MSVC、macOS/Linux VM 与支持的桌面原生后端沿用相同契约；其他目标显式拒绝。它先查读权限，再检查预算；对有效路径还须有遍历权限。同一打开的普通文件最多读取预算内字节，并用最多一个额外字节区分恰好 EOF 和超限。超限返回 `LimitExceeded`，超出 0–1,048,576 的参数返回 `InvalidLimit`；失败没有部分数据。Win64 使用宽字符路径；不提供文件快照或网络文件系统保证。原来的 `read_byte_buf` 不受影响。

`fs.read_byte_buf_limited_large(path, max_bytes)` 是独立 opt-in 入口（`Sys.FsReadHexLimitedLarge`，native op 76），允许 0–8,388,608 字节。旧默认入口仍拒绝大于 1,048,576 的参数。使用同一安全持有的普通文件、路径/遍历/读权限检查、超额单字节探测；拒绝符号链接、目录、越界或权限不足，不输出部分数据。临时 hex/JSON 载体会产生额外内存（hex 本体至多输入两倍，另有信封和解码缓冲）；这不是流式 API、文件快照或 TB 资产支持，较大的项目应另用受证流式分片。读取增长按实际已读数据而非声明的最大预算。

Explicit desktop asset read: `fs.read_byte_buf_limited_large("atlas.png", 8388608)`. Existing 1 MiB API is unchanged. The same checked held regular file, sandbox traversal, capabilities and exact-EOF check apply, with no partial result. Temporary hex/JSON and decoded buffers amplify memory; use only for bounded encoded assets, not large-file streaming. Mac actual strict consumer/VM/native test with 1,048,593 physical bytes and sparse 8,388,609 logical bytes passed; tests reject legacy expansion, excess, symlinks, missing files, directories, traversal and capability violations. Core reader/checker 4/4. The sparse fixture uses a 1 MiB+1 read budget; it does not claim an actual 8 MiB payload benchmark. Linux x64 static native same fixture passed cached Ubuntu 24.04 Kiri (network-none, 1 CPU, 256 MiB, 20s limit); ELF SHA-256 `9c08776a53329e9b461c886f02b09a759dc805ecd36db538d177d94b625c7679`, compiler SHA-256 `546a9c5a0192a0744d10e1406d94ca2b725a31470b21178aa0e72239a69e60d1`. Win64 new-entry scoped native execution subsequently passed after Types COFF refresh (receipt below); Linux VM remains pending; WBC does not silently use the source primitive.


`Sys.FsWriteByteBufAtomic` 与 `fs.write_byte_buf_atomic` 复用同一个文件提交点、写权限和路径检查，但只接受自有 `bytes`，不接收视图或原始指针。按显式长度原样写入，含 NUL 或高位字节也不会转换，空缓冲会提交为零长度文件。拒绝写入不会截断旧内容；沿用上文暂存、提交后错误及并发/掉电范围限制。以上先验收普通 VM 与 Windows x64 默认自链接。

### 流式

| 类型 / 函数 | 说明 |
|---|---|
| `open_reader(path) -> Reader` | 打开只读流 |
| `open_writer(path) -> Writer` | 打开截断写流 |
| `open_append(path) -> Writer` | 打开追加写流 |
| `Reader.read_chunk(max: int64) -> string` | 请求大小限制为 1 至 1,048,576 字节，非正数按 1 字节请求；`is_eof()` 标记流结束 |
| `Reader.close() -> void` | 关闭 reader |
| `Writer.write_chunk(data: string) -> int64` | 写一块，返回字节数 |
| `Writer.close() -> void` | 关闭 writer |

**句柄的有效期。** `fs` 和 `io` 指向同一批流。别名共享游标，任一别名关闭后，其余别名不能继续使用；再打开相同路径也不会恢复旧句柄。不要保存、计算句柄值，或把它当成操作系统句柄。错误类别的释放（例如对流解锁）和重复关闭不起作用。对关闭的流或锁读写、定位，对读流写空串，对写流或追加流读取，均由 `Sys.Fs*` 返回 `InvalidPath`。

Windows x64 自链接程序中，读流、写流、追加流和锁共用 64 个槽。按顺序使用时，槽满或正整数标识耗尽会在打开前返回 `IoError`，不会因此创建或截断文件。关闭可腾出槽位，失败的系统打开也不占槽；这不是 VM 的并存上限。见[定向用例](../crates/wang-cli/tests/win64_fs_handles.rs)。不保证多线程并发访问此表。

### 元数据

| 函数 | 签名 | 说明 |
|---|---|---|
| `stat` | `(path: string, follow: bool) -> json` | 元数据；`follow=true` 解析 symlink |
| `lstat` | `(path: string) -> json` | 不跟随 symlink，报告链接本身 |
| `exists` | `(path: string) -> bool` | 路径是否存在 |

`stat` / `lstat` 值字段：`size`（`int64`）、`is_file`、`is_dir`、`is_symlink`、`modified`（epoch 毫秒 `int64`）、`permissions`（Unix mode 位；Windows 映射为 `0o444` / `0o644`）。

### 目录与条目

| 函数 | 签名 | 说明 |
|---|---|---|
| `mkdir` | `(path: string) -> void` | 建单级目录 |
| `mkdir_all` | `(path: string) -> void` | 递归建目录 |
| `remove` | `(path: string) -> void` | 删除文件、空目录或链接本身 |
| `remove_all` | `(path: string) -> void` | 即使授权删除，也拒绝沙箱根及其别名；只对根内真实子目录递归；链接叶子仅删除链接本身，不遍历目标 |
| `rename` | `(from: string, to: string) -> void` | 重命名 / 覆盖目标 |
| `copy` | `(from: string, to: string) -> void` | 复制文件 |
| `walk` | `(path: string) -> List<string>` | 递归列出相对路径，目录内按名排序 |
| `temp_dir` | `(prefix: string) -> string` | 在沙箱 `.wang-tmp` 下建唯一目录 |
| `create_temp` | `(prefix: string) -> string` | 在沙箱 `.wang-tmp` 下建唯一空文件 |
| `symlink` | `(target: string, link: string) -> void` | 建 symlink；目标校验仍受沙箱约束 |

**清单顺序。** `fs.walk("assets")` 不列出根本身。每层兄弟名按 UTF-8 字节区分大小写排序，先列目录和它的全部子项，再列下一个兄弟。例如 `a`、`a/child`、`a/next`、`a.txt`、`b`，不是把所有拼接路径一起按字节排。空目录成功返回空表；不存在的目录由 `Sys.FsWalk` 返回 `NotFound`。要自行处理错误请直接检查该信封，`fs.walk` 遇错会抛出运行时错误。

Windows x64 自链接程序从已检查的 UTF-8 根转换为宽字符路径。对该根下普通、静止的目录，枚举的合法 Unicode 子名按原文输出，不合并组合字符，不进入目录重解析点。能列出某个子名，不表示其它文件操作一定能按该名字打开它。Win64 清单上限为 1,048,576 项、相对名合计 64 MiB（UTF-8，含分隔符，不含终止符）；超出返回 `IoError`。内部路径最多 1,024 个 UTF-16 代码单元（含终止符和查询所需的通配后缀），超出或子名转换失败返回 `InvalidPath`；系统可能更早拒绝。出错不交付部分清单。不是并发快照，不改变删除逻辑。[定向验收范围](../openspec/changes/enumerate-win64-walk-components/validation.md)。

### 锁

| 函数 | 签名 | 说明 |
|---|---|---|
| `lock_exclusive` | `(path: string) -> int64` | 独占锁句柄 |
| `unlock` | `(handle: int64) -> void` | 释放锁 |

**Windows local lock files.** Use a dedicated companion file for a settings or asset update. `lock_exclusive` opens or creates a plain local file without changing any existing bytes, and returns without waiting. An incompatible open returns `AlreadyExists` (the original input path remains in the `Sys.FsLockExclusive` error envelope). A lease excludes other writers, rename and deletion of that lock file while the token is held; share-compatible readers are allowed. `unlock` closes the token only and leaves the file on disk so another writer can acquire the same name. Do not try to remove a lock file as part of release. The lock does not protect an unrelated asset unless all writers use the same companion.

The existing write grant, sandbox checks and native path projection still apply. This contract covers an ordinary local file in a stable sandbox directory, not device, stream, UNC or redirected paths, directory-rename races, or byte-range locking.

**POSIX 跨进程锁。** Linux/macOS 的 `lock_exclusive` 打开/创建伴随锁文件（不截断已有内容）并用 `flock(LOCK_EX | LOCK_NB)` 建立 open-file-description 独占租约；第二个进程或第二句柄冲突返回 `AlreadyExists`，`unlock`/关闭释放租约且保留锁文件。它同样只保护共用同一伴随文件的写入者，不是字节范围锁或跨宿主 VFS 的锁协议（Web/引擎由宿主桥接或 profile 屏蔽）。VM 与 native AOT 的同进程/跨进程场景由 `crates/wang-cli/tests/fs_cross_process_lock.rs` 与 `Fs.test.wang` 覆盖。

## 能力矩阵（解释器，其他后端另列）

| 能力 | Windows | Linux | macOS | 沙箱语义 |
|---|---|---|---|---|
| 路径规范化 / 拼接 / 绝对判定 | ✅ | ✅ | ✅ | 词法 containment；剥离 `\\?\` |
| 读文本 / 读字节 | ✅ | ✅ | ✅ | 读令牌；realpath 二次校验 |
| 写文本 / 写字节 / 追加 | ✅ | ✅ | ✅ | 写令牌；目标祖先链校验 |
| 原子写（临时文件 + rename） | ✅ | ✅ | ✅ | rename 覆盖已存在目标；临时文件同目录 |
| 流式 reader / writer | ✅ | ✅ | ✅ | 句柄进程内登记；关闭即释放 |
| `stat` / `lstat` / `exists` | ✅ | ✅ | ✅ | 默认 lstat 语义；跟随需显式 `follow: true` |
| 建目录 / 递归建目录 | ✅ | ✅ | ✅ | 写令牌 |
| 删除 / 递归删除 | ✅ | ✅ | ✅ | 删令牌（默认撤销） |
| 重命名 / 复制 | ✅ | ✅ | ✅ | 写令牌；两端均过 containment |
| `walk` 递归遍历 | ✅ | ✅ | ✅ | 遍历令牌；只列沙箱内条目 |
| 临时目录 / 临时文件 | ✅ | ✅ | ✅ | 落在沙箱 `.wang-tmp` 下 |
| symlink 创建 / 识别 | ✅ | ✅ | ✅ | 不跟随；跟随解析逃逸判 `SandboxViolation` |
| 独占锁 | ✅ | ✅ | ✅ | Windows 共享模式锁；Linux/macOS `flock` 跨进程独占；Web 通过宿主桥接/屏蔽 |
| 宿主 VFS 注入 | ✅ | ✅ | ✅ | Rust 宿主 `Host::sys_fs_bridge`；Wasm 内存 VFS/宿主桥接；未注入默认本机沙箱 |
| Wasm 运行时 | bridged/masked | bridged/masked | bridged/masked | 内存 VFS / 宿主桥接；不支持操作返回 `Unsupported` 或按 profile 屏蔽 |

## 示例

```wang
import fs;

fn main() {
    fs.write_text("notes.txt", "hello wang");
    const text = fs.read_text("notes.txt");
    Io.Println(text);

    const entries = fs.walk(".");
    var i: int64 = 0;
    while (i < entries.len()) {
        Io.Println(entries.get(i as int32));
        i += 1;
    }
}
```

## Windows x64 原生 AOT：包缓存与子进程

`import fs;` 里的 `fs.exists(path)` 与内置函数 `Fs.Exists(path)` 不同。前者通过 `Sys.FsExists` 使用上述沙箱和读权限；后者与解释器的 `Path::exists` 一样，直接按进程路径检查文件和目录，返回布尔值，不解包 JSON。原生实现使用 UTF-16 路径，遇到重解析点时跟随目标；缺失、不可访问或含 NUL 的路径返回 `false`。不要用后者进行权限判断。

`import os;` 的 `os.exec(program, argv, cwd)` 调用 `Sys.Exec`，返回 `{code, stdout, stderr}`，不是文件操作信封。原生 AOT 用 `CreateProcessW` 启动受信任的可执行文件，不拼接 shell 脚本。空工作目录表示继承；参数按 Windows CRT 规则转义，可包含空参数、空格、引号与尾随反斜线。子进程标准输入接 NUL，标准输出和错误分别读入 UTF-8 字符串；非零退出码照实返回。启动失败时 `code = -1` 且 `stderr` 含诊断，具体措辞可能不同于解释器。

这个原生分支不支持直接执行 `.bat` / `.cmd`，拒绝内嵌 NUL 和过长命令行。每条输出流限制为 16 MiB；超限继续排空管道，最终显式返回 `-1`，不将截断数据当作成功。没有超时机制。子进程和 `Fs.Exists` 不受 `fs` 能力令牌约束，仅适合可信本地工具。此处不承诺其他平台或 Wasm 行为。

Windows x64 的 [子进程回归](../crates/wang-cli/tests/windows_child_console.rs) 在 VM 和默认 Cranelift PE 中调用同一段 `os.exec`，启动仓库自带的 x64 控制台子程序。测试核对子程序没有可见控制台窗口（允许系统创建的后台控制台句柄）、标准输入为 NUL、输出和错误各有管道，以及参数、工作目录和非零退出码。它不是对桌面是否闪过窗口、Wang GUI 或 BlackEngine 启动的观察。

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\Fs.test.wang -j 4
.\target\debug\wang.exe test tests\NativeFs.test.wang -j 1
.\target\debug\wang.exe test tests\NativeFs.test.wang --native -j 1
```

## 多个解释器 VM 的权限生命周期

每次新建原生解释器根 VM 时独立创建 read、write、traverse 三项默认授权，delete 关闭。热重载保持授权。该 VM 的任务与协程在自己的调度器内共享这一组令牌，任何一方授权或撤销对同组后续调用生效；并行测试和其他根 VM 互不修改授权。未知令牌不产生部分修改。

此处只隔离令牌，不把同一进程中的 VM 当成隔离不可信代码的安全边界。文件句柄注册表、根路径配置、咨询锁和进程环境并未随令牌拆分；不影响独立 AOT 游戏进程或 Wasm。用 `cargo test -p wang-core --test fs_grants` 复验。

## 文件接口的验收范围

- [sandbox_fs.rs](../crates/wang-cli/tests/sandbox_fs.rs) 在临时根目录分别运行源码和归档，核对文件内容、权限错误、路径越界、链接和临时文件清理；另以原生程序检查递归删除沙箱根时不触及子文件。Windows 缺乏创建链接权限时，未执行分支不算通过。
- [cli_tools.rs](../crates/wang-cli/tests/cli_tools.rs) 的 `build_defaults_and_explicit_native_produce_cranelift_apps` 对照 VM、归档和 Cranelift：同目录原子替换、切换工作目录后仍从固定根读取、撤销读取权限、拒绝越界、标准流及退出码。新增检查待集中验收。
- 不要由源码和归档通过推断原生沙箱等价。[POSIX 运行时](../crates/wang-aot/src/posix_fs.inc) 读取 `WANG_SANDBOX`；[Windows x64 自链接运行时](../crates/wang-aot/src/runtime_types.c) 使用 `GetCurrentDirectoryW` 固定首次访问时的工作目录。后者不使用这个环境变量，非 ASCII 路径及错误细节要单独验证。

## 命令行参数

`os.args()` 不含可执行文件名。以下 PowerShell 7 示例要求两次都输出 `argv ok`，覆盖带空格的参数和空参数：

```powershell
wang run tests/NativeArgs.wang -- 3306 'a b' ''
wang build tests/NativeArgs.wang --no-plugins -o build/args
$exe = if ($IsWindows) { './build/args/native_args.exe' } else { './build/args/native_args' }
& $exe 3306 'a b' ''
```

### Exclusive publication

`Sys.FsWriteTextNewAtomic(path, text)` returns the same recoverable JSON envelope as other Sys file operations; `fs.write_text_new_atomic_result` exposes it directly. It stages and flushes the UTF-8 text in a sibling file before an exclusive commit. An existing destination cannot be replaced: racing publishers have at most one winner, and an ordinary existing file returns `AlreadyExists`. On filesystems without the required exclusive operation, publication fails rather than falling back to overwrite. The existing sandbox and write capability gates apply. The destination is complete when published, but directory durability across power loss and concurrent hostile changes to ancestor directories are not guaranteed. As with other atomic writes, a crash or cleanup failure can leave a staging file; the caller must not assume a failed cleanup means a published destination can be erased. Verified on macOS source VM, WBC archive, and native; other target execution requires separate validation.

#### Linux x64 static verification (2026-12-29)

- Implementation: `f01a2e3831a0dc51ea2b4bb965885cabc49b4324`. Frozen Mac CLI from the same validation build had SHA-256 `e352591f8db1dfe4f93ec059d84585f9fe27b625133b5abc6d0309e1d9071bd7`.
- Executed real static ELF x86-64 compiled by `wang build-bin Main.wang --target linux --backend native --no-plugins -o out`; the tested ELF SHA-256 was `93a7d8afd7373a66a62611d062e892a39cad2e71e41a06507f91aa2d4c628e39`.
- Ran with existing cached `ubuntu:24.04` amd64 in Kiri (`--platform linux/amd64 --network none --memory 128m --cpus 1 --pull never`). No GitHub Actions or new image downloads; the first cached Alpine image was arm64 and could not be used.
- Fixture calls `Sys.FsWriteTextNewAtomic` with two CLI arguments, returning `winner` if the JSON envelope is successful, otherwise its error kind (equivalent to the checked-in `atomic_new_text_publish_never_replaces_destination` test's Wang source). In the container, two processes concurrently created the same file with distinct texts; exactly one succeeded and the other returned `AlreadyExists`. A third publish could not change the winner's exact bytes. Existing and dangling symlinks returned `SandboxViolation`, with alias targets unchanged and no missing referent created. Root destination returned `InvalidPath`. No staging files remained; the isolated scratch directory and container were removed.
- Linux x64 native execution passed; this does not establish Linux VM, other Linux filesystems, Windows execution, or resilience against hostile concurrent ancestor replacement or power loss.

### Exclusive raw byte publication

`Sys.FsWriteByteBufNewAtomic(path, data)` and `fs.write_byte_buf_new_atomic_result(path, data)` return a recoverable JSON result. The checked path is a string and the payload is a concrete owned bytes value (including a bytes literal). There is no UTF-8 validation, hexadecimal envelope, or overwrite fallback. A payload over 8 MiB (8,388,608 bytes) is rejected with `InvalidLimit` before stage creation or parent-directory creation. An empty payload is a valid empty file. Stage creation and publication use the same no-replace primitive as exclusive text publication: POSIX native uses a held parent descriptor and linkat, Windows native uses CREATE_NEW followed by the held stage handle's no-replace rename, and VM/WBC reuse the existing sandbox-checked exclusive hard-link commit. Existing files, directories, redirects, revoked permissions, and unsupported filesystem operations are refused; two contenders can publish no more than one complete destination. The exact original bytes and existing destination are unchanged on replacement refusal. Missing parents may be created after limit checks, and crash/cleanup errors may leave an owned stage as with the text API. No promise of directory power-loss durability, arbitrary filesystem snapshots, or protection against hostile concurrent ancestor replacement in the path-based VM/WBC implementation.

Ordinary native admission is Win64 MSVC, macOS arm64 and Linux x64 GNU/musl. WBC uses fixed operation 796 with exact string/bytes host carriers and declared Sys capability. No generic fallback and no old overwrite call's behavior change. Actual Mac arm64 Wang 1.0.10 (compiler SHA-256 `7866ae4d622d03709cd6bd9e8bd48910adbb2f0e8e8f006fbd7a86b84d1d3578`): `fs_binary_new_atomic` 2/2, covering source VM, emitted WBC archive and ordinary native with literal/empty/raw NUL and non-UTF8 bytes, denied capability, strict string/any/memview refusal, rooted destination, existing/dangling links, two racing publishers plus overwrite refusal, no stage files in successful tests, cap rejection before parent creation. Dedicated WBC forged capability/carrier guard 1/1. Fresh Types-only COFF SHA-256 `9cbd4343945e1cb1234e75658eccfe1341e2e855f5213020cbeaeb2239accaef`. Exact same-source native Win64 PE SHA-256 `a2ad1510d86564b31e5a71fcee76262bf344d94518509c7d79495d6ae447d18b` and static Linux x64 ELF SHA-256 `b1e2c5649f0420bf388fbb7d18be3f66454f2636fff5e1929cbddc34fbacb7e3` cross-linked successfully. Their target-host execution is a separate gate; Linux Kiri was occupied by independent work. No cross-platform execution claim from link-only artifacts.

## Opt-in ASCII case-consistent asset index

`index_virtual_files_ascii_case_consistent(base, members, max_files, max_input_bytes, max_key_bytes) -> VirtualFileIndex` shares the bounded lexical file-index traversal, but checks sibling component equality using only ASCII letter case folding. It requires one consistent normalized spelling for every directory and filename in the declared manifest, so `Art/Hero.png` and `Art/hero.png`, as well as `Art/a` and `art/b`, are refused instead of merging directories on a case-insensitive host. Differently cased file/directory prefix aliases are also refused. This is stricter than simply forbidding duplicate final files.

- On success keys retain exact normalized spelling, Unicode byte sequences, base prefix and input order. Nothing is lowercased in the returned manifest. The original `index_virtual_files` remains exact-case.
- A differing ASCII-case sibling returns `ascii_case_collision` with zero-based current record `at` and the earliest record that established the existing spelling as `other`. Exact-spelling duplicate filenames and file-prefix conflicts retain their existing codes. This fold comparison is performed in component order before descending; existing lexical path and byte/record limits precede trie insertion.
- Both APIs enforce the same existing maximum 4,096 files, 8 MiB input/key budget configuration and 65,536 component-node ceiling, with no partial keys on error. Strict mode retains one original spelling for each node and may allocate folded ASCII key strings; no exact RAM/time bound is promised. Tiny tests verify limits rather than allocating large game assets.
- This is lexical only: no actual filesystem, case-sensitive volume detection, Unicode normalization/folding, DOS short-name alias resolution, sandbox authorization or complete host-equivalence guarantee. Distinct non-ASCII spellings remain distinct. Use separately appropriate host validation for publication.

Focused Mac arm64 acceptance: embedded virtual path/index VM/native each passed 13/13 including alias order and legacy exact-case behavior. Actual CLI source VM, executable WBC archive and native passed the scoped case-consistent manifest fixture. No actual host equivalence or other-platform claim.

## Bounded stable GUID asset lookup

`index_virtual_assets(base, members, guids, max_files, max_input_bytes, max_key_bytes) -> VirtualAssetIndex` indexes a caller-owned lexical manifest of resource paths and parallel stable IDs, using the strict ASCII case-consistent path index above. The lists must have identical lengths. Paths retain normalized original spelling and input order; IDs are normalized to 32 lowercase ASCII hex digits, accepting either 32-digit or exact 8-4-4-4-12 hyphenated spelling. The nil all-zero ID, malformed IDs and duplicate canonical IDs are refused. IDs are opaque nonzero 128-bit identifiers, not UUID version/variant, generation or cryptographic validation.

- A successful index stores independent read-only keys and GUIDs in input order and a sorted ordinal vector for binary search. Stable bottom-up merge sorting costs O(n log n) fixed-width lexical comparisons; lookup costs O(log n) such comparisons in the index. Comparison copies small fixed-width strings; this is not an O(1), whole-operation latency, memory or disk-index promise. The original input lists are not retained.
- `lookup_guid(raw) -> VirtualAssetLookup` accepts the same two GUID spellings, returns ok/code, original ordinal at, canonical guid and normalized key. Invalid input or unknown ID returns `invalid_guid` or `not_found`, with at=-1 and empty strings; failed/fabricated invalid index shapes refuse `invalid_index`. Use factory-created successful indices, not hand-built ordinal vectors.
- Factory failure returns no partial keys/IDs/ordinals. Count mismatch is `guid_count_mismatch` with global at/other=-1, then lexical path index validation (existing path/budget/owner codes), then GUID admission from left to right; duplicate aliases are reported with the earliest later occurrence and original first owner (zero-based at/other). The index does not read or modify files. Page max_files remains 4,096; original path input/key budget and component-node bounds still apply. GUID text is separately bounded to at most 36 bytes per admitted member, not included in the path byte budget.
- To track an asset rename, retain its GUID while constructing a new manifest with the new path. Lookup resolves the new path in the new index; the prior snapshot remains unchanged. No automatic file moves, GUID generation, sidecar write, cross-page uniqueness, Unicode host-equivalence or persistent database is performed. Larger projects can partition manifests, with cross-page ID uniqueness managed separately.

## 原始分页读取 / Raw paged reads

`fs.read_byte_range(path, offset, max_bytes)` / `Sys.FsReadByteRange` (native op 77) opens and validates one held regular file, then seeks to the requested signed 64-bit nonnegative byte offset and reads at most 0–1,048,576 bytes. The offset plus requested length must fit signed int64. It never reads the whole file, expands bytes as hex or carries successful bytes through JSON. A successful buffer is independent; a short or empty buffer means EOF was observed (a full-sized window does not prove more data exists). Zero-length still validates permissions, path and seek. Each invocation opens its own file; this is not atomic across calls, a file-version snapshot, or a reusable stream handle. For a continuously mutating file, callers must arrange an independent stable version. Existing owned Result extraction may copy the bounded window; no zero-copy promise.

```wang
const page = fs.read_byte_range("assets/atlas.bin", 1048576, 65536);
if (Result.IsOk(page)) {
    const data = Result.UnwrapOr(page, b"");
    // consume the raw bytes; data.Len() < 65536 observed EOF
} else {
    const kind = Result.ErrorOr(page, "IoError");
}
```

Stable full error kind names (no path or arbitrary OS message): `InvalidRange` (negative offset/length, over 1 MiB request or signed addition overflow), `NotFound`, `PermissionDenied`, `SandboxViolation`, `InvalidPath`, `IoError`, `Unsupported`. An I/O failure discards partial bytes. Reuses the held-file no-follow/regular-file and capability checks; unsupported targets reject rather than fall back to an unbounded read. Windows errors from the existing checked path helper are converted to these stable names; no successful JSON data.

适用于大资产按页读取，非整个游戏工程全量加载。偏移和长度必须为 int64；长度最多 1 MiB，不能出现负数或偏移加长度溢出。返回独立原始字节，错误不含任意系统消息或路径。短读表示观察到 EOF；不保证多次调用使用同一文件版本，也不声称通用零拷贝或 TB 工程性能已验证。

**Scoped runtime evidence.** Mac actual strict source, VM, WBC and native passed the same raw range fixture plus import-only strict WBC (no whole-image regression); sparse logical 4,294,967,307 bytes with 4,096 physical bytes on the tested filesystem (16 MiB logical sparse preflight before extension). Core checked reader/type gate 5/5 and exact WBC bridge malformed/host/required-capability gate 1/1; unknown opcode, wrong register/handle/descriptor/tag and omitted Sys declaration refuse, no source fallback. WBC fixed ID 652 has exact string/int64/int64 inputs and checked dual-owned Result layout; desktop host I/O is the same held-file range operation. Linux x64 static native same sparse fixture passed cached network-none Kiri with guest stat eight 512-byte blocks, one CPU/256 MiB; ELF SHA-256 `67a8235a2f5f682bebe9dd0a60866f1adc79720326a8be8814fe865cec93e875`. Win64 PE cross-link SHA-256 `1426644774243329dcc3f6b536fbffe3171c574a8896a6739af9e4843e67f04d` (link only), both native artifacts from compiler `a07d69617215e8ba6902e0a78f96b1e49d2690b4ef3b164448dd558963137a06` before bytecode-only correction; final Mac three-lane compiler SHA-256 `00aae01ec353ad9bf0728fdcaa2d81e0350b18163161b94c8034444933801a45`. Win64 scoped runtime subsequently passed after Types COFF refresh (receipt below); exact Linux WBC CLI remains pending; no whole-project storage/performance claim.

**Actual Win64 repair receipt (NEKO233, 2026-12-29).** Old cross-linked PEs failed both same-source probes (exit 1, assertion at fs.wang 444 / 432) because stale embedded Types COFF predated new ops. Current marker gate refuses such cross-host Win64 links; the TypesOnly regeneration is reproducible, SHA-256 `aa5e52870c04834f6ce291f5f76d9629881e0a3c1e7ae566b6ff3df02c726955`. The fresh compiler SHA-256 `ae49dbda4c1059c1a64f41abc2c43f89a841f27a5cda39fa698b3b376abad0a9`, source fixture commit `79351c3563a3ecc5c74a4827cea7a983e426b249`, linked and executed both exact Win64 PEs on the actual host: raw SHA-256 `2867ab69a3e18692b5929942238eaf1343d597bd642ebebb2181938570e94763`, exit 0 `raw range asset passed`; large SHA-256 `6dc0503eb96de986e6fc673350e0b24ff0e0410e317c0b3a1d02fb0c7d9e570a`, exit 0 `bounded asset read passed`; empty stderr both. Fixtures used 2,097,191 physical bytes total; the over-limit file was a 1.05 MiB synthetic stand-in, no multi-GiB sparse file or symlink test branch on Windows. Small offsets, exact/short/empty, overflow, missing/directory/escape, read/traverse permissions and old/new cap checks ran. All own transfer/local scratch removed; no system installation, admin, desktop or user repository changes. This is narrowly scoped Win64 native runtime evidence, not current Windows WBC CLI/VM/full regression or a >32-bit Windows-offset proof. See [cross-host stale marker guard](aot-cranelift.md#85-内置-windows-pe-与托管平台的实际边界).

## Held-source exclusive rename / 同目录独占改名

`fs.rename_new_atomic_result(from, to) -> json` / `Sys.FsRenameNewAtomic` (native operation 78) is intentionally separate from the overwriting `fs.rename`. The first supported scope is an existing single-link regular file on a local fixed NTFS volume in a **same-parent** Windows x64 default native build. It needs `write`, `delete` and `traverse` capabilities; `delete` is not implicitly granted. Both paths must be inside the same admitted sandbox. Directory ancestry is bounded to 64 held handles per path (including source), normalized UTF-16 paths to 4096 code units, with existing path-component rules. Existing aliases, symlink/reparse ancestors or source, offline source, regular-file identity failure, unavailable or occupied destination and missing parent fail closed; no parent directory is created and no path is deleted on refusal. Exact spelling is deliberately checked rather than assuming Windows case/alias equivalence. A case-only change is refused if the target resolves to an existing name.

The native implementation opens each directory component with no write/delete sharing, validates its normalized handle name and local file identity, holds the source with DELETE/read-attributes and no write/delete sharing, revalidates both ancestry chains and commits with the same source handle and a simple destination leaf using native `NtSetInformationFile(FileRenameInformation=10)` with NULL root and no replacement. The Win32 `FileRenameInfo` wrapper was rejected because its relative leaf can resolve through the process cwd. The exact loaded ntdll exports must exist. It does not use a copy/delete sequence or an overwriting name-based fallback. An existing destination is never replaced. Link count is checked on the source handle at admission and revalidation, but Windows permits a same-user hardlink creation while that handle is held. This is not an atomic no-alias-at-commit invariant; the operation still moves only the admitted source link, without reading, writing or overwriting aliases. If the project requires a stronger invariant, keep the operation disabled. A failed close following a successful rename is an explicit committed error; an unexpected pending completion that cannot be observed is reported uncertain. Recheck before retrying. The operation identifies the admitted file at this call, not an earlier plan's source-content digest or a persistent handle across API calls. It is not a directory move, cross-parent move, power-loss durability guarantee, or transaction with a project/asset manifest. Privileged filesystem changes, device/remote filesystems and arbitrary system-level namespace manipulation remain out of scope.

Cross-parent/volume moves are refused because the strict held-parent design cannot safely weaken write sharing for target directory opens; POSIX `renameat2(RENAME_NOREPLACE)` and macOS `renameatx_np(RENAME_EXCL)` protect the target name but do not condition the rename on a held source inode. Source VM, WBC and hosted POSIX native return `Unsupported` without a filesystem mutation; they do not emulate this operation with `fs.rename`, link/unlink or copying. Application GUID plans and durable manifest recovery are independent. For the underlying Windows ABI see [FILE_RENAME_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info) and [FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information).

Actual bounded proof: `crates/wang-cli/tests/fs_rename_new_atomic.rs` passed source VM, executed strict WBC and hosted macOS native `Unsupported` with exact original/occupied bytes unchanged. `scripts/verify-fs-rename-new-atomic.ps1` ran the actual cross-linked default Win64 PE on local NTFS: denied capability, occupied and same-name refusal, same-parent file-ID transfer, nested source-parent rename with a deliberately different process cwd (no cwd target), cross-parent refusal preserving file ID, multi-link/directory/junction source and target refusal, two separate competing-target and competing-source races passed; exact owned scratch cleaned. Compiler SHA-256 `d7db03dec328b256bb1a60fd5bfcbe4c1893bf5a8288b46ef862dfa3f72b2fcf`, refreshed Types COFF `3188c3f507cd958e9071d6e4ec676eafa0cdae1b35e3c8363542b300513d9344`, Win64 PE `19e190f559417c2ad9e57004785ef9e3d9e598bd78eb7838c05cdcb6f17ddd72`. A separate controlled OS test demonstrated that a new hardlink can be created while the source handle is held; no atomic alias-count guarantee is claimed. This is native execution of a cross-linked PE, not a Windows compiler-host rebuild or full filesystem production contract.

## Checked held raw reader / 持有文件描述符的有界原始读取

`fs.open_byte_reader(path) -> Result<int64,string>`, `fs.byte_reader_size(handle) -> Result<int64,string>`, `fs.read_byte_reader_range(handle, offset, length) -> Result<bytes,string>` and `fs.close_byte_reader(handle) -> Result<bool,string>` correspond to `Sys.FsOpenByteReader`, `Sys.FsByteReaderSize`, `Sys.FsReadByteReaderRange` and `Sys.FsCloseByteReader` (native ops 79–82, WBC IDs 792–795). Open admits a regular file through the existing checked, no-follow bounded-file opener and requires current read/traverse grants. Size/read recheck the current read grant; close remains available for cleanup. The process registry admits at most 64 simultaneous readers. Positive high tagged IDs are monotonic; no reuse, no conversion from legacy text-stream IDs, and they are not unforgeable security capabilities. Successful root replacement closes and invalidates all old IDs without resetting allocation. Invalid root validation leaves them intact; if a native close fails during root replacement, IDs are invalidated and root commit refused.

Each read uses the same held file descriptor, with explicit nonnegative signed int64 offset and length, checked addition, at most 1 MiB raw independent bytes, a short read indicating EOF, and no partial success on I/O failure. Seek/read and close are serialized; no cancellation mid-syscall. Size is the current size of that descriptor, not an immutable snapshot. Atomic replacement of the pathname leaves the previously held file object available where the OS supports it; external in-place mutation/truncation is visible. Applications that need immutable bytes must publish immutable versions, not overwrite live files. Existing Windows path opener limitations (including ancestry races) still apply. Unsupported targets reject, no unbounded or text/hex fallback.

```wang
const opened = fs.open_byte_reader("assets/patch.bin");
if (Result.IsOk(opened)) {
    const handle = Result.UnwrapOr(opened, 0 as int64);
    const page = fs.read_byte_reader_range(handle, 1048576, 65536);
    // Consume successful raw bytes, or handle the stable error kind.
    const closed = fs.close_byte_reader(handle);
}
```

Stable errors: `InvalidHandle`, `CapacityExceeded`, `InvalidRange`, `PermissionDenied`, `NotFound`, `SandboxViolation`, `InvalidPath`, `IoError`, `Unsupported`. No path or arbitrary OS messages in the typed Result. For all offsets/counts use int64 variables or representable literals. This is a bounded desktop storage primitive, not a TB performance claim, transaction, immutable version, or zero-copy API.

持有同一文件描述符读取多页，不会重新按路径打开。每进程最多 64 个打开句柄，单页最多 1 MiB；关闭后旧 ID 永久失效，不能与旧文本流句柄混用。读取及读取大小均检查当前读权限，撤销权限后仍可关闭，成功切换沙箱根目录会清空旧句柄。路径被原子替换后，旧句柄仍指向旧文件对象（依赖操作系统），但原地修改/截断会直接影响读取，非不可变文件版本或快照；需要版本稳定时由应用发布不可变文件。禁止把大文件按整文件载入内存。

**Scoped implementation receipt (2026-12-29).** Grouped compiler SHA-256 `c9920faadccf02bb16526f75d3e7483bac4bf053b89dbb042debaea0174c9652` includes held-reader source and unrelated resolver patch. Exact `tests/fixtures/HeldByteReaderProbe.wang` strict/VM/emitted WBC/native actual Mac passed binary, replacement/truncation, legacy/stale IDs, capacity and current grants/root invalidation. Strict width/type negatives 5/5, direct registry3/3, forged WBC opcode/capability/register/Result layout rejection1/1, no full regression. Mac native SHA `e04ddb942c053f95c2b9e1f0ab96adfc9b812c9f21e62c7b92b5fca7e14ab2fc`; emitted WBC executable SHA `821646c1bae844e4a7830d8321974a64b0d2cc522f3447e103cffebb6c3d9af6`. Win64 Types-only regenerated source marker `wang_types_input_v1_13d7acb208cb12bc413fa53cd022bcfc74da52799c869143e7cc3118ce6e9479`, COFF SHA `7f58e327e90455ab2125d1b716ac6421458c222e5dfc3974e28366f9715e9e3f`, PE SHA `944b37180ba928bf89bd53c48fcb303e030c8df3a6847c7ff2317e54b10819b7` (cross-link, actual host proof separate). Linux x64 statically linked ELF SHA `d42ce519e9dab3e53cbceaff008625e57095fbadbdeb0deecdd19d5d26387aa9`; execution deferred while independent Kiri CI saturated. Probe uses few bytes physically, high signed offset EOF seek rather than a giant file. No broader filesystem/platform acceptance.

**Actual Win64 held-reader receipt (NEKO233, 2026-12-29).** The exact PE SHA `944b37180ba928bf89bd53c48fcb303e030c8df3a6847c7ff2317e54b10819b7` from the above fresh Types/runtime/compiler was transferred and executed on the actual Windows x64 host, exit code 0, empty stderr, exact stdout `checked held reader binary/rename/truncate/stale/cap/legacy/current grants/root invalidation PASS`. A tiny temporary root with `child/inside.bin` exact ASCII `inside`; no optional dangling symlink was created on Windows (missing-path refusal still checked). The same source tests prior descriptor survives pathname rename/replacement, in-place truncation visible, stale/legacy/capacity and current grants/root invalidation. High offset EOF seek, no large file. Exact disposable test files/transfer removed; no host installation or system permission change. This is scoped Win64 native proof, not Windows VM/WBC or all filesystem guarantees.

### Checked lexical held reader

For a private synchronous helper returning a compatible Result, use `using const reader = Result.Try(Sys.FsOpenByteReader(path));`. Only direct `Sys.FsByteReaderSize(reader)` and `Sys.FsReadByteReaderRange(reader, offset, count)` borrows are admitted. The compiler closes the owner; do not manually close or expose it. This avoids leaking the 64 process slots on recoverable exits. See [checked lexical resource semantics and limits](language-reference.md#792-受检词法资源-using-const).

### Private held binary reader (bounded credential material)

`fs.validate_private_byte_reader(handle:int64) -> Result<bool,string>` /
`Sys.FsByteReaderValidatePrivate` checks the *same* currently live held
descriptor (no pathname stat/reopen), current read grant, regular file,
effective UID owner, owner-readable mode, no group/other bits and no
setuid/setgid/sticky bits. It conservatively rejects detected access ACLs:
Linux `system.posix_acl_access` xattr present, Apple extended ACL object
present. Only the platform's exact no-ACL response (ENODATA / ENOENT)
accepts absence; query unsupported is Unsupported, other failure is
recoverable/fail-closed. This is an exact local POSIX descriptor UID/mode
and named ACL-query contract, not a general filesystem/ACL security audit.
Windows ACL semantics are explicitly unsupported, not inferred from mode.
No path labels or key bytes in error strings.

`fs.read_private_byte_reader(handle:int64, maximum:int64) -> Result<bytes,string>` /
`Sys.FsReadPrivateByteReader` reads one nonempty complete file from offset0
with maximum1..16384, same descriptor pre/post checks above, size before/
after and one EOF sentinel. One owned size+1 allocation, direct read into
buffer, no payload stack/reallocation copy. If invalid maximum/empty:
InvalidRange; size exceeds maximum: LimitExceeded; observed short/extra
read or size change: FileChanged; invalid/stale ID: InvalidHandle; mode/
owner/ACL/current scope denial: PermissionDenied; unsupported or IO failure
stable full errors. Failed allocated read uses volatile wipe of the whole
temporary allocation before freeing/dropping. On success returned owner
contains only the exact file bytes; caller must explicitly overwrite
all bytes after handoff or error. The extra sentinel is zero. No claim of
all-memory/third-party TLS key zeroization, no immutable content snapshot
or detection of transient/same-size external writes between observations.
Close using existing held reader operation on all paths; root replacement
invalidates old IDs. Existing ordinary readers remain unchanged.

Native capability: Linux x64 GNU/musl and Apple arm64 via a separate
checked POSIX host symbol (no global syscall ID or Win Types asset changes).
Win/other native lowering rejects explicitly. Source VM and typed WBC use
the corresponding same-descriptor Rust implementation on those scoped
POSIX host targets; other hosts return Unsupported (not actual Windows
runtime evidence). Append-only WBC IDs798/799, exact signed int64 operands
and bool/owned-bytes Result layout, explicit Sys capability declaration,
no operation-string/erased fallback. No WebAssembly runtime claim.

中文：同一已打开的受检文件描述符上检查当前读取授权、实际所有者/euid、
owner 可读、无 group/world/特殊权限位、无检测到的扩展 ACL；不重新通过
路径查找密钥。私密读取上限16KiB且非空，单独 owned 缓冲区加一个 EOF
哨兵，前后权限和长度检查，失败擦除临时缓冲；成功由调用方在交给 TLS
后主动擦除。不声称不可变文件快照、所有内存都零化或完整 ACL/Windows
权限保障。Windows 原生明确不支持。

**Exact focused actual (2026-12-29):** Mac arm64 source VM1/1, strict
executable WBC1/1, native actual complete fixture with real synthetic
extended ACL despite ordinary mode bits; native and source VM separate
post-open chmod/growth actual both passed. Same native fixture on Kiri
Linux x64 static musl network-none 1CPU/128MiB with synthetic guest-only
UID65534 and real POSIX access ACL xattr (mode0600), complete and live
both passed. Exact positive owner mode0600/0400, special bits/group mode/
ACL/foreign UID (Linux), no-follow symlink, empty/size1..16KiB/limit,
binary exact and caller wipe, held pathname replacement, real mutable
content/truncate, stale/forged, current grant/root invalidation. Persistent
mode/growth changes observed after open; no deterministic in-read race
injection or same-size mutation detection claim. Win native compile
explicit unsupported. First Mac fixture native artifact basename typo
after VM/WBC success corrected only unexecuted native/live; all actual
final lanes passed, no duplicate VM/WBC run.

Compiler SHA256 `895a2d1d756af2bba35c6ec1a589e2892118e27ef78c41a3d250e9a0096516e1`
(grouped build also included disjoint WBC session source; not stock
release provenance). Fixture
`f4f602c5a39037af93ed1e0a994b7c56494ef90bb5c44237ced97fb2bad273d5`,
live fixture `bf6da14aeef85d644994753936916d2c6ea9b6370338f7be8f7d0fd41efb93e9`.
Mac main `c36987232c0bc261ccb2f79d40c1d6c9675e7051c69115e5d334128066662909`,
live `ee9484c812ae6c483e866f9eba832d22b43fbeadc902259ea03567b4d80b29ce`.
Linux main `a1f5223749276530e47e5c586e415e1b72b1eb707e2dd9af65725b201b39d440`,
live `268b345f0ee2f2a2aebc241f6cf6a779da8c7c4091f8c6e90eb2adec1a1835f9`,
ACL helper `6ce00ee20557aa992fa4e672ea41f0a24a7ae903ccf64ed458004a11a6bd87f0`.
See `tests/fixtures/private-byte-reader` for exact reproducible local and
guest-only fixture scripts; no user credential files or host chown.

Additional exact targeted WBC malformed-admission unit
`checked_private_held_reader_bridge_rejects_forged_capability_and_carriers`
executed 1/1 (592 filtered, 0.08s) in the grouped core test binary
`adcbf45d3c0d0684`: missing Sys capability, unknown forged opcode, stale
registry image preservation, wrong carrier/arity and Result layout all
rejected. No extra full regression.

### Linux x64 anonymous held-byte writer (new-only)

Explicit opt-in for large project asset finalization without a named staging
file or a whole-file allocation:

- `fs.open_new_byte_writer(path, total:int64) -> Result<int64,string>`:
  relative canonical path (no empty/dot/dotdot/control/backslash components,
  at most 17 components, 4095 UTF-8 bytes, per-component 255 bytes);
  existing directory, nonnegative exact total, at most 32 open writers.
- `fs.append_byte_writer(handle, offset, bytes) -> Result<int64,string>`:
  exact next offset, 1–1,048,576 bytes, checked signed int64 total and
  returned next offset. Any invalid/failed write consumes the handle; no retry
  or partial success. No large allocation until caller supplies windows.
- `fs.commit_byte_writer(handle) -> json`: consumes handle, exact total
  required, sync held file, verify current write/traverse grants and held
  root/ancestor identities, then one `linkat(AT_EMPTY_PATH)` from anonymous
  `O_TMPFILE` inode into held parent. Never replaces an existing leaf
  (including symlink), and never copies/deletes or falls back to pathname
  staging. Missing/denied/occupied or invalid state returns an error envelope.
  A successful envelope is a **receipt**, not an unconditional success:
  `value.committed`, `visibilityKnown`, `pathStable`, `durable`,
  `acceptedBytes` (exact nonnegative int64 decimal string), `warning`.
  Unknown visibility returns `committed=false, visibilityKnown=false`;
  successful link returns `committed=true, visibilityKnown=true` even if
  post-link identity/flush confirmation fails. Never retry or delete after
  unknown/committed. `pathStable` is the post-check observation, **not** a
  guarantee against concurrent same-owner rename after pre-check. Held parent
  cannot be renamed to a different inode by this operation, but the directory
  itself may move; publication can occur inside the held moved directory.
  `durable` means file+directory fsync acknowledged on recognized non-tmpfs
  storage, not verified power-loss or physical-media persistence. tmpfs
  always reports `durable=false`.
- `fs.abort_byte_writer(handle) -> Result<bool,string>`: closes anonymous
  uncommitted inode even after grant revocation. Root changes invalidate
  all writer handles without reuse. Write/commit grant rejection also consumes
  existing handle and does not publish. No background workers.

Scope: Linux x64 GNU/musl hosted local tmpfs/ext4/xfs/btrfs type admission,
actual FS must support anonymous link. Root and each root-relative held
ancestor must be effective UID-owned, owner rwx, no group/other write or
special bits or extended access/default POSIX ACL, no symlink or cross-device
hop; final parent must have no group/other permissions. System ancestors
outside authorized root are only no-follow traversed, not claimed caller-owned.
No remote/overlay/other FS fallback. Mac/Win return explicit Unsupported
(initial scope); Windows held rename remains separate. No unconditional
namespace-sandbox invariant under hostile same-user ancestry moves; callers
must keep their authorized private directory stable. No two-file application
metadata transaction, retry journal, post-link rollback, or named temp cleanup.

Scoped evidence: compiler 1.0.10 SHA256
`c2c478f36b688c67527d631694a0358ee41656d6d3d3e941f99ae9c191710292`,
strict fixture 2 modules/98 functions/9 structs; actual Linux x64 static native
ELF `46cdff3fbd0426fa6a38a93de5ab70373c69065573ca2f64ffe564bc73279a28`
and exact isolated Rust module ELF
`9296a91d0e72a43e3cab3dff92cb66cfe7b46367ce7669ca87f80d3a54f0eaf4`
both passed in Kiri ordinary UID65534, `CapEff=0`, no network, 8MiB disposable
tmpfs, tested tiny binary/zero bytes, occupied unchanged, incomplete/offset/
logical int64 max/oversize denial, cap32, revoked grants and abort, moved
parent/root invalidation. tmpfs receipts correctly no durability claim.
Mac actual VM/WBC/native Unsupported; Win64 cross-linked PE only (not
executed), runtime Types object regenerated. Linux native and isolated Rust
module are separate evidence; integrated Linux VM/WBC and ext4/xfs/btrfs,
real crash durability, Windows NTFS and sustained throughput not yet proven.
Reproduce Linux narrow gate with
`WANG_GATE_COMPILER=<reviewed-compiler> scripts/verify-held-byte-writer.sh`;
no GitHub Actions, no real files or giant payloads.
