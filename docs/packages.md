# 包与依赖管理

> 源码依据：`crates/wang-core/src/manifest.rs`（清单 / 锁文件 / 缓存解析）、`loader.rs`（包导入装载）、`crates/wang-cli/src/main.rs`（`new` / `add` / `get` / `clean`）。
> 语言语法见 [`./language-reference.md`](./language-reference.md)；标准库见 [`./stdlib.md`](./stdlib.md)。内置官方包与外部官方库清单、消费方式见 [`./libraries.md`](./libraries.md)。规格见 [`../openspec/specs/package-registry-git/spec.md`](../openspec/specs/package-registry-git/spec.md)。

官方库（datetime / cron / cli / redis / cache / mysql）不是 submodule，也不是主仓库源码；它们各自是独立 Git 仓库，消费时按本文的 `git + tag` 或 `path` 依赖写法引入。

多项目工作区（`wang.project.toml`）、构建生命周期钩子与 `--template` 模板见 [`./project.md`](./project.md)。

如需可存储的已检查公共符号身份，参见 [稳定符号 V1](./stable-symbols.md)；普通包解析、归档和运行时仍使用各自的内部键。

## 1. `wang.toml` 清单

每个包根目录放一个 `wang.toml`，分 `[package]` 与 `[dependencies]` 两段。

直接指定源文件时，入口始终是该文件，但包配置来自它最近的祖先清单（含所在目录）。例如在包根执行 `wang check src/tools/probe.wang`，或者进入 `src/tools` 后执行 `wang check probe.wang`，都会从同一个包根解析 `path` 依赖、验证 `wang.lock` 和检查模块权限。若 `src/wang.toml` 损坏，两者都会报告该清单，不跳过它使用更外层配置。直接给目录仍按指定目录查找工程。

### 1.1 `[package]` 字段

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|---|---|---|---|---|
| `name` | string | 是 | 无 | 包名 |
| `stable_id` | string | 否 | 无 | 稳定符号查询的显式 namespace；不影响普通包解析 |
| `version` | string | 否 | `"0.1.0"` | 版本字符串；[本地成员版本约束](#22-校验本地工作区成员的版本)要求目标显式填写 |
| `entry` | string | 否 | `"src/main.wang"` | 入口文件相对包根的路径；库包指向 `src/lib.wang` |
| `description` | string | 否 | `""` | 描述文本 |
| `authors` | string 数组 | 否 | `[]` | 作者列表 |

示例：

```toml
[package]
name = "mygame"
version = "0.1.0"
entry = "src/main.wang"
description = "demo game"
authors = ["Neko"]

[dependencies]
```

### 1.2 `[build]` 生命周期钩子

`wang.toml` 可选 `[build]` 段，声明由解释器在构建 / 测试 / 打包前后执行的 Wang 脚本（不支持外部 shell 命令）：

```toml
[build]
before = "scripts/before.wang"
after = "scripts/after.wang"
on_fail = "scripts/on_fail.wang"
```

| 字段 | 说明 |
|---|---|
| `before` | 主操作前执行；失败即中止 |
| `after` | 主操作成功后执行；失败按操作失败处理 |
| `on_fail` | 主操作失败后执行；失败不覆盖原始错误 |

钩子脚本 `fn main()` 返回非零整数或运行时报错即失败，退出码透传。挂载点：`build`、`test`、`build-bin`、`build-lib`；`check` 不挂钩子。完整语义见 [`./project.md`](./project.md) §2。

### 1.3 `[dependencies]` 的常用形态

下表是旧式 `git` / `tag` / `branch` / `path` 写法。旧式 `path` 优先于 `git`，解析时走 `canonicalize`。`git_package` 和 `local_package` 各有独立写法，不与旧式字段混用。

| 形态 | 写法 | 说明 |
|---|---|---|
| git + tag | `utils = { git = "https://github.com/neko233-com/utils", tag = "v0.2.0" }` | 固定标签，最常用 |
| git + require | `utils = { git = "https://github.com/neko233-com/utils", require = "^1.2.0" }` | 自动选择满足稳定版本区间的最高标签（`X.Y.Z` 或 `vX.Y.Z`），不能与 `tag`/`branch`/`path`/成员或工作区选择器并用 |
| git + branch | `netkit = { git = "https://github.com/neko233-com/netkit", branch = "main" }` | 跟踪分支头 |
| git 无 tag/branch | `raw = { git = "https://github.com/neko233-com/raw" }` | 取仓库默认分支头 |
| 本地路径 | `shared = { path = "../shared" }` | 本地目录，经 canonicalize 解析 |

```toml
[dependencies]
utils  = { git = "https://github.com/neko233-com/utils", tag = "v0.2.0" }
versioned = { git = "https://github.com/neko233-com/versioned", require = "^1.2.0" }
netkit = { git = "https://github.com/neko233-com/netkit", branch = "main" }
raw    = { git = "https://github.com/neko233-com/raw" }
shared = { path = "../shared" }
```

> CLI `wang add` 当前暴露 `--git` / `--tag` / `--path` / `--project`，没有 `--branch`；branch 依赖需手写进 `wang.toml`。

### 1.4 同一 Git 仓库的已安装子包

仓库根拥有 `wang.toml` 时仍可直接作为包。带自己 `wang.toml` 的子包使用显式的 `git_package` 配置，`subdir` 只能用仓库内精确的相对路径：

```toml
[dependencies]
root_api = { git = "https://example.org/studio/game", branch = "main" }
render = { git_package = { origin = "https://example.org/studio/game", branch = "main", subdir = "libs/render" } }
input  = { git_package = { origin = "https://example.org/studio/game", branch = "main", subdir = "libs/input" } }
```

每个子包读自己的 `[package].entry`、声明的依赖和绑定的锁。相同仓库和命名引用可以共享一份精确 checkout，但不会把仓库根清单、其他包源码或本地路径当成子包。必须在 `branch`、`tag`、`require` 中三选一，没有默认 HEAD。根项目显式声明子包后，该依赖图中的 Git 引用都必须已安装并且是命名引用；锁定后不自动取得或切换 checkout。该已安装 Git 图目前不混用 `path` 依赖；普通本地工作区仍可独立使用本地 `path`。源码导入前先验证图中所有声明的包；即使还没有按名字导入某个子包，也不能用文件相对路径跨入它。

已安装图的所有者重叠检查使用规范原生路径 component 前缀树：每个实际前缀保留一个子树 pin 摘要（空、唯一精确 pin 或混合），只比较当前路径的祖先与子树摘要，不再逐一遍历所有旧所有者。pin 仍是同一实际 checkout、完整 commit 和严格位；精确重名、祖先/子孙包、父包入口被子包遮盖仍执行原有拒绝规则和诊断顺序。路径按平台原生 component 比较，不做大小写折叠、字符串前缀猜测或 Git URL 重命名。节点及组件字节计数检查溢出、分配失败返回诊断，原有 4,096 所有者/16,384 声明边/64 活跃深度的已安装图安全范围保持不变；这不是任意大型项目或整个依赖求解器的容量承诺。

专项实测（macOS arm64，CWANG=0，分组 CLI SHA-256 `616b2be56a96a984b0030d12a108f9f30ce8451371cd9a71d641bc66603c0e2b`）：前缀树单元 2/2，含 4,096 个**虚拟路径**仅 4,099 节点、40,971 个逻辑组件字节以及 256×64 次旧规则差分；独立本地 `file://` 极小 Git monorepo 夹具 1/1，父子同 pin 输出 `30`，两种声明顺序的入口遮盖均保留原先各自诊断，旧锁和唯一已安装 checkout 不变。不生成大型仓库，未宣称实际全图速度、内存占用或其他平台执行通过。

Windows、macOS 与 Linux 上的首次安装可以显式选择一个当前包直接声明的 `git_package`，并提供该命名引用应指向的完整提交 ID。例如 `wang get . --install render --commit <完整提交 ID>`。这个入口也支持没有根 `wang.toml` 的仓库，只要求实际选中的子包各自有清单。同一仓库和命名引用下的其他子包可以使用这份 checkout；不同仓库或引用需要已有精确锁来选择可用快照，或显式传入下述多个已声明直接依赖的 alias/commit 对。单对命令只取得这一个引用；实际提交不符、依赖图不完整或应用清单发生改变时，不替换已有锁。安装不会前移已经锁定的提交，也不接受默认 HEAD。当前可用的获取入口仅接收普通 HTTPS 地址或显式允许的本机文件来源，不承诺交互式私库认证、全图自动首次安装或网络传输配额。

**显式历史分支快照（`--reachable`）。** 仅限已声明直接命名 branch（含 v3 成员图中的根 Git 别名），对 tag/require 仍严格匹配命名版本，默认 `--install --commit` 仍只取得当前命名引用精确提交（或已有批准快照）。若调用方明确需要旧锁对应的历史提交，可使用 `wang get . --install render --commit <完整提交 ID> --reachable`。Git 仅获取清单中同一受准 origin 与 named branch，初始 depth=1，不匹配时最多按 32、128、512 深度加深，校验取得的命名分支 tip 不变且请求对象为其真实祖先；不会直接从任意 SHA 获取对象。历史深度不是对象数量、磁盘或传输字节配额。若不可达或完整证明超出 512 深度，则分别拒绝；获取期间命名分支发生变化也拒绝。历史缓存单独保存已取得命名引用 raw 对象与 detached 精确提交，离线读重新验证祖先关系，拒绝 grafts/替换对象及变更的证明。已有锁绝不自动前移，根/子包同 origin/同 selector 仍必须选择同一精确快照，失败不替换锁或发布部分 checkout。

For a cold cache that needs an older pinned commit, explicitly use `--reachable` on the authorized named branch. Fetches are depth-bounded (32/128/512 after the tip), not byte- or disk-budgeted; the requested full commit must be proven an actual ancestor of the unchanged acquired tip. Tags and semantic-version selectors remain exact, ordinary locked `get/check/run` remain offline, and no arbitrary commit fetch, automatic repin or same-source conflict bypass is introduced. Prefer an immutable reviewed tag or already admitted snapshot for deeper history.

**Explicit cold mixed root/member graph.** A v3 application with a Git member may declare the member and its independently pinned external repository root as direct aliases, then pass 1–32 ordered `--install ALIAS --commit FULL_ID` pairs in one command. For example:

```toml
[dependencies]
jobs = { git_package = { origin = "https://github.com/neko233-com/wang-jobs", branch = "main", subdir = "redis" } }
redis = { git = "https://github.com/neko233-com/wang-redis", branch = "main" }
```

```sh
wang get . --install jobs --commit <reviewed-jobs-commit> --install redis --commit <reviewed-redis-commit> --reachable
```

Use `--reachable` only when all supplied aliases explicitly name a branch; omit it for exact current ref/tag installs. A root alias requires exactly one named tag or branch. A root-only legacy graph keeps existing `get` behavior until it explicitly installs reviewed exact sources into v3; see the root-only section below. Aliases must be distinct and declared; multiple requested aliases of the same origin must select the same ref and commit. All local declarations are validated, each reviewed snapshot prepared, the complete graph checked against declaring/application locks before publication, then verified again against actual immutable installed checkouts before a single atomic v3 lock publication. A failed acquisition/graph validation does not replace the application lock; complete immutable snapshots already published if a later publication/lock fails are reusable, never delete a concurrent cache generation. No implicit transitive network acquisition, no arbitrary SHA/ref drift. Ordinary and explicit cached reads remain offline with no live transport permission or origin directory requirement; new file acquisition still requires explicit file transport and exact source custody, HTTPS trust is unchanged.

中文：含 Git 子包的 v3 应用可一次显式传入 1–32 个已声明直接依赖 alias/commit 对，包括独立仓库根包与成员包。仅分支可用 `--reachable`；同源请求必须同引用同提交，声明/精确旧锁冲突拒绝。全部准备并验证依赖图后一次原子写锁，失败不替换锁。不隐式联网取得未声明的传递依赖，也不自动更新旧锁。已安装精确快照可在断网或本机源目录移动后继续复用，新获取仍严格校验传输和本机源路径。根包独立旧式应用在显式安装 v3 前流程不变；详见下节。


验证（Mac arm64，2026-12-29）：本地真实 TLS Git smart-HTTP 小型夹具证明冷缓存旧提交成功、默认 tip-exact 拒绝、根/子包同快照 v3 锁、离线运行、锁前移拒绝、raw ref/历史模式/graft 篡改拒绝、非祖先和 512 深度上限拒绝、tag 模式提前拒绝及失败不发布快照。较长 Git RPC 的 gzip 压缩由夹具有界解压，不涉及运行时行为改变。另在独立空缓存真实公开仓库安装 HTTP/HTTPS `76aa1faa26665c7aea378f7d384d2caf575b30d1` 及已非 main tip 的 AI/adapter `62e987c5c91697237c8efd83281ca649464bc96d`，四条锁记录 SHA-256 `c388e806894f24cc830c935edc9c2aa2cefcd43643d914e967377e0f45b456bf` 离线 strict check 与纯入参拒绝运行前后一致，900 KiB 自有缓存清除。未发起 AI 服务商请求，不代表 Windows/Linux 或任意网络规模验证。

若已有旧式根包流程准备好的精确 checkout，也可以直接使用同一个 `WANG_HOME`，无需重新安装。在应用里运行：

```sh
wang get .
wang check .
wang run .
```

第一个命令在完整验证后写子包路径和实际提交到锁 v3；仅旧格式的根包工程仍写 v2。普通读取与新图的 get 不联网、不尝试 checkout、不改缓存；需要不同提交时由独立准备流程提供精确 checkout，不在应用中用 `--update`。普通命令不自动首次安装，也不支持监听或构建用的配置快照、已安装归档来源复验或稳定 Git 符号标识，不自动进行整个传递图的版本求解或创建工作区。新版配置不同时声明旧 `git/path/tag/branch` 字段，避免旧工具误把子包读成根包。

**同仓库多个子包的稳定版本区间。** `git_package.require` 使用与根 Git 依赖相同的稳定语义版本规则，不能和该子包的 `tag/branch` 同时声明：

```toml
[dependencies]
render = { git_package = { origin = "https://example.org/studio/game", require = "^1.0.0", subdir = "libs/render" } }
input  = { git_package = { origin = "https://example.org/studio/game", require = "~1.2.0", subdir = "libs/input" } }
```

第一次显式 `wang get . --install render --commit <完整提交 ID>` 时，若同一精确 origin 的直接区间依赖都没有锁，查询该仓库稳定标签一次，选择满足全部直接区间（含同 origin 的根包区间依赖）的最高版本。例如已有 v1.2.3 和 v1.5.0 时上述两个范围选 v1.2.3，而非分别取各自的最高标签。只允许该标签实际指向给定完整提交 ID；成功后两个子包共享一个精确安装 checkout，但锁 v3 分别保存别名、subdir、tag 与 commit。已有锁是权威输入：所有同组已锁依赖须一致、满足新声明且匹配请求 commit；否则明确拒绝，不自动前移/改写锁。普通读/取也在访问 checkout 前拒绝同一声明包内精确 origin 的区间依赖锁中不同 tag/commit（即使各自满足范围）；显式 tag/branch 的非区间依赖不被强行并入该组。重复安装已存在的同组快照可离线完成。`get/run/check` 在已安装成员图中只复用锁和现存快照，没有锁不会偷偷查询远端（包括该已安装成员图内的根 Git 区间依赖；它们同样须有锁或显式安装正在持有的兼容快照）。传递依赖仅允许同一已选快照的兼容标签或独立已锁快照，不实施任意传递图的远程自动安装/回溯求解。

真实小样本入口：`cargo test --locked -j 1 -p wang-cli --test git_https_fixture https_monorepo_required_ranges_share_highest_compatible_exact_checkout`；包含错误 commit、无锁普通请求不联网、无共同版本、锁冲突、一次安装两独立子包和离线共享 checkout。此阶段仍须主动提供精确 commit，不自动无锁首次安装所有仓库或推进既有成员锁。


## 2. 装载规则：导入的是依赖包自己的 entry

`import 包名;` 时，loader 解析出依赖包根，再读取**依赖包自己 `wang.toml` 的 `package.entry`**，装载该文件作为包模块（`loader.rs` 的 `load_module` → `dep_manifest.entry_path`）。

推论：

- **库包必须把 `entry` 指到导出文件**，通常是 `src/lib.wang`；否则导入方会落到可执行入口、拿不到库函数。
- `wang new --lib` 已按此约定生成：`entry = "src/lib.wang"`，骨架内容是 `pub fn answer() -> int { return 42; }`，可直接 `check`。
- 应用包默认 `entry = "src/main.wang"`。

跨模块调用：

```wang
import utils;

fn main() {
    Io.Println(utils.answer());
}
```

未在 `[dependencies]` 声明的包名导入报错：`` package `x` is not declared in wang.toml [dependencies] ``。

### 2.1 同一 Git 仓库里的内部应用和库

一个仓库可以放多个 Wang 包，不用为每个内部库建远程仓库、打标签或单独安装。每个目录保留自己的 `wang.toml`，应用用 `path` 声明直接依赖；依赖的路径相对**声明这条依赖的包**解析。库可以再声明另一个同仓库的库。将整个仓库检出到另一台机器后，关系不需要改。

[最小示例](../tests/fixtures/internal-package-workspace)使用三个显式工作区成员：`apps/demo` 依赖 `libs/workbench`，后者再依赖 `libs/tuning`。从示例工作区根运行：

```text
wang check --all --profile offline
wang run apps/demo --profile offline
wang build-bin apps/demo --profile offline --no-plugins -o native
```

源码运行和 Windows x64 独立原生程序预期都打印 `42`。这里的 `offline` 是示例自定义的模块权限配置名，不是命令的网络开关。离线来自整个图只声明了 `path` 依赖，不调用 Git 或读取用户的 Git 凭据，也不生成 Git 锁。工作区的同名 profile 在各成员的清单里独立定义；应用在运行或构建自己的依赖图时，应用选中的 profile 要允许实际用到的传递包。已被另一个包导入、出现在成员清单里或加入允许列表，都不等于应用声明了对它的直接依赖。

`path` 使用当前工作树源码（包括未提交更改），不锁定单独版本。同仓库的复现靠仓库自己的提交。路径必须指到库的实际包目录，不能只指到有上层清单的 `src/`；引入包请用 `import 包名;`，不要用跨包的源码文件导入替代依赖声明。普通 `path` 是对已信任本机路径的声明；工作区成员清单不是普通 CLI 的文件系统沙箱，也不承诺拦住所有包外路径或重解析点。需要从远程仓库直接选择其中某个子目录包时，不要把这个本机 `path` 写法当作远程包选择器。

当前 PascalCase 迁移的限定证据（Mac arm64，编译器 SHA-256
`f01e7e2e9dde28981d1f7188a37dbe696f19d0f062085160ce83bcd09e58e457`）：
本地三成员 `check --all --ownership --profile offline` 全部通过，显式
`apps/demo` 源码运行实际输出 `42`；restricted profile 仍拒绝传递
`Tuning`。同一轮独立五成员 diamond 的 Shared 改动计划只覆盖 Shared、
Apps/B、Bridge、Apps/A，Independent 不受影响。独立本地 Git 合成库已安装的
两个同源子目录精确锁定同一 commit，关闭外部 Git transport 后实际检查与运行
输出 42；另一个 tag range 输出 14；冲突 pin 被拒绝且锁不变。
这些是当前源码/依赖图结果，不是新 strict-retirement 编译器或 native 性能验收。

历史纯内部 C11 selfhost 示例（已退役，仅为历史证据）只为测试 fixture 显式补足自身 Binary 导入的
`package:Binary`、List、Simd 执行所需权限：default/small 严格检查
6 模块/54 函数/4 结构，源运行输出 42，quiet 仍拒绝 Io，isolated 仍拒绝 Local。
未改变生产策略。旧 optional external cache/guava 示例的历史源仍有旧绑定语法，
未冒充当前通过；外部库迁移需另行验证；旧 Windows 自举脚本不再是当前门禁。

### 2.2 校验本地工作区成员的版本

沿用上面的三成员工作区。在 `libs/workbench/wang.toml` 的 `[dependencies]` 中，把原 `Tuning` 项替换为：

```toml
Tuning = { local_package = { path = "../tuning", require = "^1.2.0" } }
```

在 `libs/tuning/wang.toml` 已有的 `[package]` 中显式写入 `version = "1.3.0"`。`path` 相对声明这条依赖的包，只能指向此工作区已声明的成员。`^1.2.0` 接受这个 `1.3.0`，拒绝 `2.0.0`；缺省版本不能代替填写。只接受稳定的规范 `大版本.小版本.补丁`，不接受预发布或构建元数据。该依赖项不能再写旧式 `path`、`git`、`tag`、`branch` 或 `git_package`。

从工作区根运行：

```text
wang workspace-plan . --profile offline
wang run . --workspace-member=apps/demo --profile=offline
```

第一个命令核对声明的成员图，第二个显式选择应用，预期打印 `42`。它们只核对当前本地成员，不扫描其他版本、不下载、不写锁。改用普通 `wang run apps/demo` 或 `wang get apps/demo` 不会自动启用这种依赖。

### 2.3 检查受影响的声明入口（Windows x64/MSVC）

从可信的本地工作区根执行；`wang.project.toml` 须显式设 `recursive = false` 并列出成员。`--changed` 可重复指定，路径须是当前存在、大小写准确的工作区相对文件。

```text
wang check . --affected --changed shared/src/lib.wang
```

命令基于一次观察的声明依赖图，按拓扑顺序检查变更成员和声明的消费者，并复核实际读取的输入。JSON 区分 `checked`（通过）、`failed`（首个失败）、`unselected`（未选中）和 `not_attempted`（选中但未尝试）；遇到首个成员失败即停止，返回 1。

报告根 `wang.project.toml` 或成员 `wang.toml` 变更时，选中所有声明入口。锁或任务文件变更、已删除的输入会被拒绝；否则本可成功的检查，若没有读取某个报告的源码也拒绝。`may_skip_unlisted` 和 `production_full_gate` 始终为 `false`：不得据此跳过发布验证。命令不生成构建产物，不证明模块级代码生成或缓存复用。

### 2.4 Read-only exact Git closure inventory

```text
wang get . --install Parent --commit <full-commit-id> --closure-plan
```

This opt-in command requires an explicit package root directory and 1–32 ordered, distinct direct alias/commit pairs. Existing named exact lock rows can supply the remaining declared edges. A version requirement is accepted only with an existing compatible exact named tag row. Conflicting pins, unlocked descendants, local/path owners and unnamed selectors are refused, not resolved by fetching. The legacy direct install and ordinary get commands retain their existing behavior.

The bounded JSON `wang-git-closure-plan/1` inventory records exact source tuples, package member coordinates, declaring edges and pin origins, and the root manifest and lock digests. Missing snapshots are a known frontier: `complete=false` does not describe dependencies hidden behind that frontier. Installed snapshots are checked locally against their exact named identity and regular tracked metadata; no fallback to legacy cache slots. This command does not acquire sources, create cache directories, write locks, execute package code, or grant transport authority. It is an inventory, not a successful install or a build/validation receipt. Cold recursive acquisition and mixed local/Git owners remain separate work.

### 2.5 单一本地声明者的精确已安装依赖（B1）

普通文件系统源码项目可以在**无根锁**的 path-only 应用中，通过一个显式相对路径别名（例如 `BridgeFixture = { path = "../bridge" }`）使用独立本地包。该声明者必须与应用及公共 Git 缓存目录物理分离，具有自己的真实 v3 `wang.lock` 与完整、精确的已安装 Git 图。声明者的锁才授权其 Git 边；外层应用不会合成锁、继承 Git 传输权限、读取旧式缓存槽或隐式获取依赖。Git 包内仍拒绝 path 依赖，拒绝重定向、跨所有者文件输入、缺失精确快照、循环和冲突的提交/引用。

This narrow path-only consumer uses the ordinary checked filesystem loader and one full, prevalidated exact owner graph. Within an admitted relative local path, a present lock is bounded and parsed before mode selection: an invalid, oversized or redirected lock refuses rather than falling back; an absent lock or a valid v1/v2 lock retains ordinary local behavior. Multiple local root aliases, a root lock, direct mixed Git roots, nested path owners inside the exact Git graph, workspace/session/watch or local-only `package-graph` expansion are not part of this scope. Provision exact installed snapshots in the declaring package, then use ordinary `wang check . --ownership` and supported execution modes from the local application. Outer `wang get` is not a mixed installer or lock writer; run the installation command inside the owner. The read-only closure inventory above is not cold recursive acquisition.

## 3. `wang.lock`

### 3.1 结构

`wang get` 递归解析全部依赖（含传递依赖）。只有实际使用 Git 的依赖图才在包根写出 `wang.lock`（TOML）；纯 path 图不创建、改写或删除根锁。普通根 Git 工程新写 v2，显式已安装子包图写 v3。以下 v1 示例仅用于识别旧锁：

```toml
version = 1

[[packages]]
name = "utils"
git = "https://github.com/neko233-com/utils"
tag = "v0.2.0"
commit = "a1b2c3d4e5f6..."

[[packages]]
name = "netkit"
git = "https://github.com/neko233-com/netkit"
tag = "main" # version 1 的锁把分支名也写入 tag
commit = "..."
```

- `version`：示例中的旧格式版本。现行锁应由 `wang get` 生成；v1 的可读范围与迁移见 §5。
- 每条记录：`name`、可选 `git`、可选 `tag`（branch 依赖记在 `tag` 字段位置）、可选 `commit`。
- `commit` 通过在缓存副本执行 `git rev-parse --verify HEAD^{commit}` 核对，作为本次解析的固定锚点。

### 3.2 生成时机与锁定语义

- `wang get [PATH]`：递归解析依赖；只有实际使用 Git 的图才写根 `wang.lock`。
- `wang get --update [PATH]`：对 Git 依赖从 `origin` 精确获取声明的 `refs/tags/<tag>`、`refs/heads/<branch>` 或未指定引用时的远端 `HEAD`。同时声明时标签优先。新克隆与已有缓存都使用本次获取并解析出的完整提交号，检出后核对 `HEAD` 再生成锁记录；不拿本地同名分支或旧检出代替远端结果。
- `require = "^1.2.0"` 的 Git 依赖按稳定语义版本区间选版：无锁或 `--update` 时经受准传输执行隔离 `git ls-remote --tags --refs`，只考虑合法稳定 `X.Y.Z` / `vX.Y.Z` 标签（忽略非语义标签），选择满足区间的最高版本并写入普通 `selector = "tag"` 锁行；无匹配报 `E_GIT_VERSION_NO_MATCH`，同版本多标签拼写报 `E_GIT_VERSION_AMBIGUOUS`，声明组合或区间非法报 `E_GIT_VERSION_REQUIREMENT`。已有满足区间的锁时普通 `get`/`check`/`run` 离线复用锁定标签与提交，不查询远端；锁标签不再满足当前区间时以 `E_GIT_VERSION_REQUIREMENT` 拒绝，需显式更新。传递依赖的重叠区间收敛到同一标签；不同区间选出不同标签时沿用既有同名同来源锁冲突链显式拒绝，不静默升降级。
- 普通 `wang get` 已存在 lock 时：保留 lock 里钉住的 `commit`，不随 tag / 分支漂移；解析阶段先按 lock commit 检出，重写 lock 时沿用旧 rev。
- 已存在但损坏、不可读或版本不受支持的锁文件会拒绝构建和 get。即使本地 path 依赖没有下级依赖，`get` 和 `get --update` 也检查其自己的锁；失败不会改写根锁。源码 watch 会观察根工程与已导入依赖的锁文件，包括原来不存在的路径。
- 普通解析在本地能观察到引用漂移时告警 `[wang] lock: ... moved; keeping pinned commit ...`，仍以锁为准。分支或默认分支需要显式更新才会前进；同名已锁标签改指的处理见 §5。
- `wang run` / `wang check` 装载工程时按需解析依赖；锁文件由 `get` 步骤落盘。

**如何处理重复锁记录。** 同一个依赖名和完全相同的 Git 地址只能选中一条 `[[packages]]` 记录。即使两个版本号不同、提交相同或其中一条缺少提交，装载、源码监听、`get` 和 `get --update` 都会在访问该依赖缓存前报告 `ambiguous wang.lock entries for dependency ...`，不会按文件顺序选第一条或覆盖原锁。对照清单和已知可用的锁核对来源、版本与提交，只保留正确的一条；若两个传递依赖都需要同名同来源的不同版本，先统一版本或使用不同依赖名，当前格式不能按父包区分。不同名称或不同来源不会仅因另一半键相同而冲突。本地 `path` 覆盖不选用也不生成被覆盖的 Git 信息。

**传递依赖的锁。** 例如应用通过两个本地库共同使用同一 Git 库，普通解析按依赖名和完全相同的 Git 来源，分别选取应用根锁和声明该依赖的库自己的锁。只有一方固定提交时按该提交解析；两方都固定时必须一致。缺少匹配记录可以首次固定；已选中的 Git 记录若缺提交、不是完整的 40 或 64 位小写十六进制提交号，必须先根据已知版本修复，而不是猜当前缓存。没有选中的旧记录不会仅因提交字段不完整而阻断解析。

一次解析不会在已经读取同一 Git 缓存后再换版本。两条路线要求不一致时明确失败；同一库的相同键只记一行，不同依赖名使用相同检出也分别记录。即使应用此前没有锁，各个库自己的锁也不能相互覆盖。

升级分支时，先在声明依赖的库中确认并更新其独立锁，再在应用执行显式更新。应用只在本次取得的准确提交与这些独立锁一致时才会换到新版本，不代写下级项目锁。同名标签改指仍按 §5 拒绝。应用会在所有包的清单和锁（含 Git 叶包）通过校验、根锁可以完整编码后才写根锁。解析失败不改原锁，并回滚本次 `--update` 已改动的缓存检出、`wang.selector-tip` 戳记和本次新建的缓存目录（已取回对象可留存于 `.git`；仍不保证并发隔离、系统写入失败或断电恢复）。

### 3.3 为什么提交 lock

- 同一台机器、同一份源码在不同时间解析时，分支头或无 tag 依赖可能漂移；lock 记录解析时刻的 `commit`，让构建可复现。
- 协作 / CI 环境按 lock 固定到同一提交，避免“我这边能跑”。

> `wang new` 生成的 `.gitignore` 默认不忽略 `wang.lock`；应用与库都应提交 lock，保证依赖 commit 可复现。若项目确实不需要锁定，可显式把 `/wang.lock` 加入 `.gitignore`，并在发布说明中标注。

## 4. 包缓存目录

### 4.1 位置

- 环境变量 `WANG_HOME` 优先；未设置时取 `%USERPROFILE%\.wang`（Unix 回退 `$HOME/.wang`）。
- 旧式根依赖使用 `<WANG_HOME>/pkg/<仓库标识>-<tag|branch|head>`；命名引用的受检缓存使用 `selector-v2-<digest>`。显式子包按 §1.4 选择仓库内路径与完整提交，不回退到仓库根。
- 仓库标识由 URL 去掉 `https://` / `http://` / `ssh://` 与尾部 `.git`，再把 `/ : \ @` 替换为 `-`；无 tag/branch 时后缀为 `-head`。

### 4.2 克隆行为

- 旧根包获取流程执行浅克隆：`git clone --depth 1 --template= --no-recurse-submodules`，带 tag/branch 时追加 `--branch <ref>`。浅克隆限制历史深度，不限制下载或磁盘用量；显式子包首装见 §1.4。
- 获取、显式更新与锁定提交补齐统一隔离 Git 全局/系统配置与仓库定位变量，禁用 hooks/fsmonitor、终端提示、重定向与 lazy fetch，并清除 `GIT_SSL_NO_VERIFY`/askpass 环境。传输策略显式设置 `GIT_ALLOW_PROTOCOL`：`https://` 默认允许，`file://` 仅在进程策略显式允许 `file` 时允许；其他协议、策略排除的 HTTPS 或未获准的本地 `file://` 在启动 Git 前以 `E_GIT_TRANSPORT` 拒绝。缓存已存在的离线复用不受该准入影响。
- 真实 TLS 传输本地夹具（`wang-cli/tests/git_https_fixture.rs`）：私有 CA 签发 `127.0.0.1` 服务端证书，经 loopback 上 `git upload-pack --stateless-rpc` 验证空缓存首次 HTTPS 安装（含显式端口的受准 HTTPS origin）、缺少 CA 与继承 `GIT_SSL_NO_VERIFY` 时证书校验拒绝、受信 CA 安装后离线运行、`--update` 前进、传递依赖 `require` 选版/更新、锁定后离线 `get`/`run`/`check` 与子包 `--install --commit` 首装/离线复用（Unix held-directory 无替换发布，Windows 同一契约）。夹具证明 TLS 准入/证书校验、smart-HTTP 路径与 `require` 选版真实 HTTPS 行为；不代表公网可用性或私有源凭据认证。
- 普通解析优先复用已有 `.git` 缓存；缺少指定提交时可能需要获取。显式 `--update` 总是要求来源可读。
- `path` 依赖不进缓存，直接 canonicalize 本地路径。

### 4.3 离线复用与清理

- 离线环境：先备好所需缓存和锁定提交，使用普通 `wang get` 或直接装载；离线还原不是显式更新。
- 清理：`wang clean` 只删工程内的 `build/` 与 `dist/`，**不碰包缓存**；要清缓存需手动删除 `<WANG_HOME>/pkg/` 下对应目录。

只读盘点共享包缓存：

```sh
wang cache inspect --json
wang cache inspect --json --max-slots 128 --max-nodes 50000
```

输出单个 `wang-cache-inspect/1` JSON。使用实际配置的 `WANG_HOME/pkg`，列出普通顶层缓存目录及 `installed-v1` 下各独立 generation；类型仅按目录名识别，不代表已校验 Git checkout。逐文件只读元数据，`logical_bytes_seen` 是已观察的逻辑长度总和（硬链接按目录项重复计数，稀疏文件按逻辑长度），**不是磁盘真实占用/释放估算**。不读取内容、不访问 URL、不启动 Git、不修改或删除任何文件。默认最多 256 条目、100000 个已检查目录项；允许 1–4096/1–1000000，目录深度上限 64。达限时 `truncated=true`，链接、reparse point、非普通文件、Unix 跨设备目录、深度及 I/O 跳过均计数；任何跳过、溢出或截断令 `complete=false`。正常缺失缓存返回空盘点，不创建目录；直接重定向的 pkg 根明确拒绝。盘点用于安静的本机私有缓存，不是抵御恶意并发路径替换的沙箱；截断的部分观察不保证目录迭代顺序。所有路径仅供查看，`safe_to_delete=null`，不知道其他项目是否仍引用同一快照，不推荐自动删缓存。


## 5. 版本策略与 tag 漂移

- 解析时读取工程根 `wang.lock`：对 `git` 依赖，若 lock 中记录了同名、同 URL 的 `commit`，必须把缓存 checkout 到该 commit 才允许编译。
- 缓存当前 HEAD 与 pin 不一致时，先查本地提交对象，缺少时才尝试获取，再 `git checkout --detach <commit>`；拿不到该 commit 直接报错，不静默使用 tag 新指向。
- 同名已锁 tag 被移动：`wang get --update` 比较标签最终指向的提交（含附注标签），与同名、同地址、同引用的锁记录不符就拒绝。要升级到新标签，修改 `wang.toml` 的 `tag` 后执行 `wang get --update`；不要删除整个锁。`require` 依赖在区间内出现更高标签时，显式 `--update` 选新标签并写锁；旧锁标签仍满足区间时普通解析保持离线钉住旧标签。版本 1 的锁不区分同名分支和标签；切换到同名标签时也按这条规则处理。
- 单个直接 Git 依赖按顺序更新时，引用非法、来源缺失、解析不出的提交、上述标签冲突或检出校验失败会在写锁前退出，原锁字节不变。多依赖显式更新发现任一清单/锁/图校验失败或根锁发布失败时，本轮此前改动的缓存检出恢复为更新前提交、`wang.selector-tip` 恢复旧值、新建缓存目录被移除；已取回对象可留存，这不是并发更新、系统写入失败或断电保护。
- lock 只记录已解析依赖。实际使用 Git 的图在锁缺失时解析 Git 依赖并生成根锁；已存在而不可读、损坏或版本不受支持的锁并不等同于缺失。

### Lock v2 and named cache migration

New Git lock records carry selector = "head", "tag", or "branch". The
existing tag field holds the name of either named selector. If both tag
and branch are declared, the tag still takes precedence. Named cache
slots use selector-v2-<digest>, keyed by origin, selector kind and name;
a same-named tag and branch no longer share a checkout.

V1 empty, path and default-HEAD locks remain readable. A v1 named pin
does not establish its selector kind. Upgrade with wang get --update in
the package that owns the lock. Application updates cannot rewrite
declaring-package locks. Old named cache directories stay untouched
and are never used as typed slots. Explicit update needs the trusted
origin; offline queries do not create or migrate a typed checkout.
With an installed typed slot, normal resolution restores the exact
locally installed named commit without fetching. A fresh application
lock can reuse the previously admitted detached tip of a warm slot. Its
marker is bookkeeping in a trusted private cache, not a signature,
publisher proof or cross-process lock. These named-slot protections
do not change the legacy default-HEAD acquisition and cache behavior.

## 6. 匿名包与单文件模式

无 `wang.toml` 时按以下顺序识别工程（`manifest.rs` 的 `Project::discover`）：

1. 传入路径是**文件**：走单文件模式，包根取文件所在目录，包名取文件 stem，入口即该文件。
2. 传入路径是**目录**：
   - 有 `wang.toml`：按清单装载；
   - 无 `wang.toml` 但存在 `src/main.wang`：匿名包，入口 `src/main.wang`；
   - 无 `wang.toml` 但存在 `main.wang`：匿名包，入口 `main.wang`；
   - 都没有：报错 `<root> is not a Wang package: missing wang.toml or src/main.wang`。

单文件示例：

```text
wang run examples/Hello.wang
wang check examples/Hello.wang
```

文件入参会从所在目录向上查找最近的 `wang.toml`；命中则继承该包清单的 `[dependencies]`（入口仍为被调用文件本身），便于 `tests/*.test.wang` 这类嵌套文件解析 sibling / path 依赖；找不到 `wang.toml` 时才退回匿名合成清单。

## 7. 命令实操

### 7.1 `wang new [PATH] [--lib] [--template default|plugin]`

创建新包骨架（目录必须不存在或为空）：

```text
wang new mygame
wang new mylib --lib
wang new myplugin --template plugin
```

预期输出：

```text
created package at <path>
created library at <path>
created plugin at <path>
```

生成内容：

- 应用包：`wang.toml`、`src/Main.wang`、`.gitignore`；
- 库包：`wang.toml`（`entry = "src/Lib.wang"`）、`src/Lib.wang`、`.gitignore`；
- `plugin` 模板：`wang.project.toml`、`wang.toml`、`src/Main.wang`、`src/Plugin.wang`、`tests/Main.test.wang`、钩子脚本；生成后 `wang test` 与 `wang run` 直接可用。测试文件后缀固定为 `*.test.wang`。

### 7.2 `wang add NAME`

在显式本地消费工程的 `wang.toml` 中结构化写入一条 `[dependencies]`。新 alias 必须是非保留 PascalCase 标识符；Git URL、tag 和路径保持原样，不做 case-fold 或远程解析。只允许 `--git` 或 `--path` 二选一，`--tag` 仅用于 Git。

```text
# git + tag
wang add Utils --git https://github.com/neko233-com/utils --tag v0.2.0

# 本地路径
wang add Shared --path ../shared

# 指定工程目录（默认当前目录）
wang add Utils --git https://github.com/neko233-com/utils --tag v0.2.0 --project ./mygame
```

已有完全相同声明时输出 `already present dependency`，不改写；同名不同声明及大小写碰撞则拒绝。保留现有 TOML 注释与其他值；验证新文档后使用同目录临时文件和原清单身份/字节检查一次发布。只更新清单，绝不自动下载或改写 `wang.lock`；后续明确执行 `wang get`。 这条普通 Git/本地依赖命令不提供签名离线模块激活授权；签名离线模块采用唯一的内部 V6 绑定契约和 range/2 规划契约：消费工程每个 owner 的 alias 为精确 PascalCase；仅在本 owner 内拒绝可移植大小写碰撞，不做大小写归一化查找。发行 route（origin/subdir/module/version）、release transcript/content pin 保持独立，旧签名材料原字节不变。旧 V5 锁和 range/1 请求、已认证旧 V1 发布清单均拒绝，不自动迁移、降级或重解释旧签名。range/2 需求摘要与预览响应使用明确新域/版本，release snapshot 仍绑定同一精确 release transcript 域。Windows `module export-range` 源码仅接受 V2 规划清单，不赋予导入/激活授权；当前验证范围为核心逻辑编码/解码、精确摘要及共享依赖图求解，未验证 Windows 实际持有模块树路线，未开放新的 CLI 激活或签名多模块工作区执行。

### 7.3 `wang get [PATH]`

递归解析并下载依赖，写 `wang.lock`：

```text
wang get
wang get ./mygame
wang get --update   # 刷新到当前 tag/branch tip 后重写 lock
```

预期输出：

```text
resolved 2 package(s)
  <缓存或依赖根路径>
  <缓存或依赖根路径>
```

### 7.4 `wang clean [PATH]`

删除工程内构建产物目录 `build/`、`dist/`（不删包缓存）：

```text
wang clean
```

存在对应目录时输出 `removed <path>/build` / `removed <path>/dist`；不存在则跳过。

### 7.5 其他相关命令

| 命令 | 作用 | 状态（截至 2026-12-06 21:25 构建实测） |
|---|---|---|
| `wang run [PATH] [-w] [-- args...]` | 解释执行；`-w` 进程内热重载；`--` 后参数进入 `Os.Args()`；可直接运行 `.wanglib` 归档 | `[implemented]` |
| `wang check [PATH] [--all]` | 只做解析 + 类型检查，打印 module/function/struct 计数；`--all` 遍历工作区成员并汇总 | `[implemented]` |
| `wang build-bin [PATH]` | 默认 Cranelift AOT；`--backend native\|vm` 选后端；`--vm` 为 `--backend vm` 别名；`--no-plugins`、`--target <triple>` | `[implemented: core subset]`；见 §8.2 |
| `wang build-lib [PATH]` | 打包 `.wanglib`（WBC `wanglib/1` 容器 `WANGWBC1`，运行时 `wbc/1`） | `[implemented]`；探测 `target\debug\wang.exe build-lib examples\hotpatch -o build\hotpatch.wanglib`，见 §8.4 |
| `wang build [PATH] [--all]` | 默认 `--target native` 强制 Cranelift，`--all` 遍历工作区成员并汇总 | native `[partial]`；wasm `[experimental]`，见 §8 |
| `wang test [PATH] [FILTER] [--all]` | 收集 `@Test` 函数，按 `-j/--jobs` 并发执行；`--all` 遍历工作区成员并汇总 | `[implemented]`（基础）；探测 `target\debug\wang.exe test examples\tests.wang -j 2` |
| `wang task [NAME]` | 读取根目录 `wang.tasks.toml`，支持依赖与 `{{vars}}` 展开 | `[implemented]`（基础）；探测 `target\debug\wang.exe task --list` |

> 仓库根目录当前不是包（无 `wang.toml`、无 `src/main.wang`），对根目录跑 `wang check .` 会失败；检查请直接给文件路径。

### 7.6 导出离线选版输入（Windows x64 MSVC）

在模块根的 `wang.toml` 写明包名、精确稳定版本和入口，再声明规划元数据：

```toml
[package]
name = "my-module"
version = "1.2.3"
entry = "Main.wang"

[package.metadata.wang_resolve]
version = 1
```

`wang module export-range ROOT` 检查一个无 import 的同步标量源码入口，把原始清单和源码封装成仅供规划的 `WANGTR01`。二进制只写入非终端 stdout，内容 ID 写入 stderr。例如在 `cmd.exe` 中：

```bat
wang module export-range .\MyModule > .\MyModule-preview.wangtr
```

**重定向请用新文件名。** `>` 由 shell 处理，即使命令失败也可能先清空已有文件。用保留原始字节的重定向方式，并检查退出码；失败留下的空包或不完整输出不能用。

导出不读取账户审批或共享库，不联网、不安装、不启用、不写锁。规划元数据不等于普通运行时依赖，现有普通离线叶子激活会拒绝这种包。此命令也不自动选版或证明发布来源。

### 7.7 打包普通离线模块（Windows x64 MSVC）

`wang module export ROOT` 将普通 `wang.toml` 与其唯一的无导入源入口打包为 `WANGTR01`。清单显式写出包名、稳定版本和入口，不包含规划元数据或依赖。打包前检查入口；当前只接受普通标量函数签名的叶模块，不是整个项目或工作区的打包器。

在 `cmd.exe` 中重定向到一个新文件：

```bat
wang module export .\MyModule > .\MyModule.wangtr
```

二进制帧写入非终端 stdout，内容 ID 写入 stderr。内容 ID 不是发布来源、签名或使用许可。该命令不查询也不修改账户策略或共享库，不安装、不启用、不联网、不写项目锁。重定向由 shell 处理，失败时可能留下空文件或不完整文件；检查退出码后再使用结果。

接收方拿到普通离线包后，可在 Windows x64/MSVC 上只读核对其内容：

```bat
wang module verify "C:\Received\MyModule.wangtr" --content-id "<trusted-separate-id>"
```

把占位符替换成从独立可信渠道取得的内容 ID（64 个小写十六进制字符），不要采信待核对的包自己提供的值。它是规范索引的 SHA-256，不是整个包文件的 SHA-256。命令只接受本机普通文件的绝对路径，核对 `WANGTR01` 索引和实际成员字节；成功输出 `verified <content-id>`。不接受选版规划包，不检查 Wang 源码语义，不证明来源、签名或授权，也不解包、不写共享库、不安装、不启用依赖。

## 8. 构建与交付形态

> 原生构建见 [Cranelift](aot-cranelift.md)，WBC `.wanglib` 容器见 [wanglib-packaging](../openspec/specs/wanglib-packaging/spec.md)。旧源码导出与旧源码归档调用方请先读[迁移说明](aot.md#consumers)。

### 8.1 三种交付形态

| 形态 | 说明 | 状态 |
|---|---|---|
| Cranelift AOT（`build-bin`，默认） | `CheckedProject` → Cranelift IR → 目标文件 → C 运行时 → 平台链接；启动不解析源码，不启动 VM | `[implemented: core subset]` |
| VM 自包含包（`build-bin --backend vm`） | 复制 Wang 运行时，把完整 `WANGWBC1` 可执行镜像和 `WANGBIN\x01` trailer 追加到文件尾；启动时由 WBC 运行时装载执行；不完整 lowering 构建期拒绝 | `[implemented]` |
| `.wanglib` WBC 容器 | **`WANGWBC1`（`wanglib/1`，`wbc/1`）WBC 字节码 + 元数据**；运行期由 WBC 运行时/宿主解码、整代替换与导出调用；不是源码归档、不是原生静态库 | `[implemented]`（打包 + 装载；全语言 lowering 缺口见 [wbc-full-runtime-target](wbc-full-runtime-target.md)） |

`build` 的原生应用从 `main` 编译可达函数，不启动 VM 解释源码；不支持的特性会构建期报错。`build-bin` 可以显式选用 VM 自包含包。

### 8.2 Cranelift AOT（`build-bin`）

```text
wang build-bin examples/Hello.wang -o build\bin
build\bin\Hello.exe
```

插件引导能力取决于目标运行时；嵌入宿主字节不等于支持热替换，详见 [Cranelift 插件说明](aot-cranelift.md)。不需要插件时显式禁用：

```text
wang build-bin examples/Hello.wang -o build\gateway --no-plugins
```

显式 VM 包：

```text
wang build-bin examples/Tour.wang -o build\vm --vm
```

后端选择 `--backend native|vm`，默认严格原生。任何原生构建错误都以非零退出，不生成 VM 包。VM 必须显式选择，详见 [工程约定](project.md#4-build-bin-后端选择-implemented-core-subset)。

交叉编译（Win64 x64 可零目标工具链；其他目标当前设置 `TARGET_CC`，零工具链覆盖见 [PLAN](../PLAN.md)）：

```powershell
$env:TARGET_CC = 'x86_64-linux-musl-gcc'
wang build-bin examples/Hello.wang --backend native -o build/linux --target linux --no-plugins
```

实现与支持子集见 [`./aot-cranelift.md`](./aot-cranelift.md)。旧 `<out>/.wang-aot/` 项目输出运行时目标与 receipt 不再读写；普通 Unix hosted 每次以 held 私有 stage fresh C 编译，用户程序每次发射目标；已验证的单命令 native-test 进程内复用独立。Windows 宿主外部 C 路径在 owner-only DACL 验证前拒绝，默认 Win64 自链接不变。

VM 包的 trailer 格式为：payload + 8 字节小端 payload 长度 + 16 字节 magic。magic 为 `WANGBIN\x01`（9 字节）后补 7 个零字节，总计 16 字节。原生程序不使用该格式。

### 8.3 本机应用（`build`）

```powershell
wang build examples/Hello.wang --no-plugins -o build/hello
wang build examples/Hello.wang --target native --mode app --no-plugins -o build/app
```

两条命令都只用 Cranelift，不会回退到 VM 包。检查 `wang.pack.json` 的 `target` 为 `bin-aot`，并实际运行产物，逐项核对解释器输出与退出码。

### 8.4 `.wanglib` 打包、装载与热更语义

`.wanglib` 是 WBC `wanglib/1` 容器（`WANGWBC1`，运行时 `wbc/1`）；`--format` 选择已移除。

要按命名模块策略检查并降低，使用 `wang build . --mode lib --profile server -o build/app.wanglib`。这里的 `server` 是 `wang.toml` 中定义的 profile 名。打包与 `wang check . --profile server` 使用同一策略；`WANGWBC1` 容器以 section 9 `required_capabilities` 记录所需模块根与 `Ffi` / `NativePointer`，以 section 10 策略快照记录排序 allow 与排序裁剪 deny（显式空 profile 通过 `profiles.default` 保留），受限 VM 与 Embed 在安装前按宿主 `allowed_modules` / `allow_ffi` / `allow_native_pointer` 与归档内 profile 策略校验；容器与 sidecar 记录所选 profile 名（section 11 / `module_profile`）、静态路径清单（section 12 / `static_paths`）并在归档策略拒绝时给出 profile 名诊断；`wang-host` 路径式 C ABI 的 `wang_host_run_with_modules` / `wang_host_run_watch_with_modules` 与 C 会话 ABI `wang_host_session_create_with_modules` 提供模块 allow-list 预安装准入，未传名单的默认入口保持不限制（见 [module-gating](../openspec/specs/module-gating/spec.md) M7）。未知 profile 或禁用模块会使打包失败，不会生成新归档或更新旁边的 `.pack.json`；原有文件不会自动撤销。省略 `--profile` 或直接调用 `wang build-lib` 仍使用默认策略。

打包 / 装载命令对（WBC 路径）：

```text
target\debug\wang.exe build-lib examples\hotpatch -o build\hotpatch.wanglib
```

`build-lib` stdout 首行为 `wanglib (wanglib/1 WBC program container, WANGWBC1; runtime wbc/1): wrote ...` 与 lowered/aot-only/skipped 统计，并写 `hotpatch.pack.json`（`archive_format=1`、`archive=wanglib/1`、`runtime=wbc/1`、`target=wanglib-server`）。`build-lib` 产出 WBC 库归档（不导出 `main`）；需要 CLI 执行的 WBC 可执行包使用 `build-bin --backend vm`，含 `main` 的 WBC 可执行归档运行输出 `server room-42 generation=1`。旧 `WANGLIB\x01` 源码归档与 `--format` 选择已移除，旧魔数在装载前被拒绝。

热更语义：

- 热更时**整代 WBC 模块替换**：容器校验通过后以严格递增 generation 改绑方法槽，新代导出完全接管；旧代仅归档供在途帧退出前完成旧调用。
- 热更**不做** C# partial 式局部替换；同名类型不在同一代共存。兼容 `hot var` 按 `(module, name)` 与精确 `RegType` 复制旧值；WBC 路径不执行源码 VM 的字段级 schema 迁移。
- 装载 / 替换被拒绝时保留旧代、热状态与旧方法表，诊断形如 `[wanglib] WBC reload rejected: <原因>` 或 `[wang] WBC hot-swap rejected: <诊断>`，旧代码继续运行，不进入半新半旧状态。
- 签名下载更新走 `wang_core::hybrid::update`（Ed25519 封套 + 严格 WBC/目标/ABI/防回滚 admission；feature `publisher-archives`，生产信任提供者/受保护会话已落地；本机/模拟器/Kiri 验收即可，物理设备另计）。
- 异步状态不跨越模块版本边界（见 [`../openspec/specs/async-await/spec.md`](../openspec/specs/async-await/spec.md)）。

### 8.5 构建入口命令

| 命令 | 形态 | 状态 |
|---|---|---|
| `wang build-bin` | 默认或 `--backend native` 严格使用 Cranelift，失败不回退；自包含解释器包显式选 `--backend vm` 或 `--vm`。旧 `--backend auto` 被拒绝 | `[implemented: core subset]` |
| `wang build-lib` | `.wanglib` WBC 容器（`WANGWBC1` / `wanglib/1` / `wbc/1`；旧 source archive 与 `--format` 已移除） | `[implemented]`（server 可含 lowering 缺口；android/ios 要求完整 WBC） |
| `wang build` | `native` 为默认，强制 Cranelift；`wasm` 生成浏览器包 | native `[partial]`；wasm `[experimental]` |

### 归档与原生产物的版本

源清单的 package.version 保存在 `.pack.json` / `wang.pack.json` sidecar 的 `package_version` 中，`compiler_version` 记录工具链版本；`WANGWBC1` 容器本身不携带包名/版本/源码归档 JSON 头，WyABI/target 校验独立于这些版本字段，版本元数据不等于签名。旧 `WANGLIB\x01/\x02` 源码归档的 `version` 字段与读取兼容已随格式移除。

源码与归档都允许最多 64 个正在装载的嵌套模块（含入口）。已装载的循环回引和兄弟模块不会额外累计层数；超过上限的源码在打包前诊断。

## 私有 Git HTTPS 凭据（显式本机文件）

仓库清单、锁文件只允许无凭据的 HTTPS origin；不要把用户、密码、token 或查询参数写进 Git URL。默认仍拒绝交互式凭据，也不会继承系统/全局 Git 配置、credential helper、askpass 或任意 Git 配置注入。需要企业私有仓库时，仅在执行包获取/显式更新的 Wang 进程中传入 `WANG_GIT_HTTPS_AUTH_FILE`，指向当前用户拥有的本机普通文件。当前支持 macOS/Linux（Unix），Windows 因尚未实现 ACL 所有权验证，设置该变量执行 HTTPS 获取会明确拒绝；无凭据的公开 HTTPS 与已有锁的离线使用不受影响。

文件为 UTF-8，按两行一组写入 **完整、精确的 HTTPS 仓库根地址** 与 **Authorization 值**。允许多个不同源，最多 64 组、总计 64 KiB，每个值最多 4096 字节；禁止重复源、查询、片段、URL 凭据、换行注入和模糊前缀，不支持主机级共享授权。仅允许普通 ASCII 主机名（可含端口）及路径段。示意（以下值只是占位符，非实际凭据）：

```text
https://git.example.invalid/team/first.git
Bearer REPLACE_WITH_REPO_ACCESS_TOKEN
https://git.example.invalid/team/second.git
Basic REPLACE_WITH_BASE64_USERNAME_COLON_TOKEN
```

在 Unix 先以仅用户可读写的 0600 权限创建文件，再用可信编辑器/秘密管理器写入；不得纳入源码/Git、传给 Agent 或打印。文件最后一段路径不能是符号链接。显式获取时将变量设置为该文件路径（不是凭据值）：

```sh
WANG_GIT_HTTPS_AUTH_FILE="$HOME/.config/wang/private-repos.auth" wang get . --update
```

每次 HTTPS 网络操作仅给与声明 origin **字节完全相同**的那一组凭据；Git 子进程通过隔离环境接收该仓库范围的 HTTP header，允许其 smart-HTTP 路径，不写进命令行、本地 Git 配置、manifest 或 lock，不打开 Git trace，不允许重定向。子模块递归获取仍禁止；传递依赖须各有匹配的授权组，不会继承父模块凭据。错误仅报告固定提示；认证失败不前移已锁定的 commit，已安装且锁定的依赖仍可离线用。此机制不替代 Git 服务端权限、证书验证、凭据轮换或密码管理器；仅向已经获准的私有源使用最小范围的读取 token。

验收入口：`cargo test --locked -j 1 -p wang-cli --test git_https_fixture`。macOS 真实 loopback TLS/smart-HTTP 使用合成 Basic 凭据验证首次安装、tag 选版、子包精确提交、拒绝更新并保留旧锁、同主机不同路径隔离、跨源重定向拒绝及缓存配置不含凭据。Windows 的凭据文件 ACL 与真实企业服务端另行验收；不等于公网连通或 OAuth/SSO 支持。

### Explicit root-only v3 opt-in

A standalone Git repository root is also an exact package source. A root-only application may author a named direct dependency and explicitly acquire its reviewed complete commit:

```toml
[dependencies]
redis = { git = "https://github.com/neko233-com/wang-redis", branch = "main" }
```

```sh
wang get . --install redis --commit <reviewed-full-commit> --reachable
```

Omit `--reachable` for a current named branch/tag exact source. One explicit valid tag or branch is required; default HEAD, ambiguous tag+branch, root range selection and path selectors are not admitted by this exact install entry. Existing root v2 lock pins constrain explicit migration: only the same pins are admitted, never advance silently. Before explicit install, ordinary v2 behavior remains (cold named root uses deliberate `get --update`, existing pinned reads offline). Successful explicit install writes v3, including root-only rows with no subdir. Ordinary loader uses the actual captured v3 lock to select installed-only source proof; `get`, `check`, `run` and explicit cached re-install remain offline; `get --update` refuses, and plain `get` never downgrades v3. Exact v3 is ordinary filesystem projects only, not a fallback into other editor/script/workspace resolution modes. Existing exact snapshots still require source provenance and installed cache custody; only real acquisition requires network/file origin access. Multiple reviewed direct root/member pairs obey the same bounded explicit graph contract; no implicit transitive fetch, root range selection via this entry, private authentication or version drift.

中文：仓库根包可直接显式安装精确提交，`--reachable` 仅历史命名分支。旧 v2 锁只能在保持原提交的前提下迁移；未显式安装前旧 v2 流程保持（冷缓存命名根依赖明确 `get --update`）。根包 v3 锁不包含 subdir 也保持 v3，普通 get/check/run 与已有精确快照复用均离线，拒绝 --update 静默前移；不通过其他脚本/编辑模式降级绕过精确锁。未声明传递来源绝不自动联网。

Actual Mac arm64 root-only HTTPS fixture1/1 (legacy v2 cold update/exact offline and same-pin explicit migration, historical root, invalid/default/dual selector no requests, unreachable, v3 offline repeat/rollback/update refusal) plus adjacent mixed HTTPS1/1 and cached moved local file1/1. Frozen compiler SHA256 `c9920faadccf02bb16526f75d3e7483bac4bf053b89dbb042debaea0174c9652`. Independent empty public root-only consumer acquired exact historical Wang Redis `8aa4e73820b9cfb1367a938899bd4b433b62c43a`; v3 root lock SHA256 `6f039d81f8b7ce1ce16962fc1774ba0f0da5e5e79093cac05eed95916765cb0b` unchanged with transport disabled `get`, strict owner check (3 modules/158 functions/27 structs), VM and native AOT consumer, and rejected `--update`. No external Redis service needed for this package-acquisition proof. Owned cache/app/output removed. No all-platform signoff.

### Explicit mixed graph acceptance receipt

Mac arm64 exact targeted `git_https_fixture` tests 3/3: cold two local HTTPS repositories with a historical root and current member, wrong/unreachable/conflicting pins and undeclared/duplicate aliases, offline re-install and lock identity; cached explicit file-origin reinstall after moving its source and disabling transport (actual old-vs-initial-preflight red, fixed); prior bounded 512-depth historical proof/mutation guard. Final compiler SHA256 `0cf58e4e6eaface4b2efcdf5170d82c671f40d6db3d50ecd458b576900914248` also verified fresh separate public application/cache with Wang jobs Redis member `e6f7a6f77324f8c33e2cec25bd002d240b1d9d77` and its independently declared historical Redis root `47ee104c1d51f4fd50249f9159a7f01f062367e6` using two explicit `--reachable` pairs. v3 exact lock SHA256 `d747927336d1cc04a387840283dd35dba451395aa6f02ce311dbb60f36ba5cc1`; offline with Git transport disabled strict ownership (4 modules/140 functions/25 structs), native AOT, VM/native actual disposable Redis8.0.2 ACL concurrent lease lifecycle passed. Owned cache/app/process removed. No implicit dependency acquisition, private remote authentication, root-only v3 migration, all-platform acceptance or graph-wide automatic version solver claim.

### Installed v3 application test entry (Wang 1.0.10)

Ordinary checked `wang test` now admits a selected real in-package `.wang` test file (including nested directories) into the application's exact installed Git owner graph. The enclosing application's captured v3 lock and declared graph/edges remain authoritative, including root-only v3 and root/member/transitive dependencies. The test entry is mapped lexically under the admitted application root without canonicalizing away a redirected file; outside/symlink entries, crossing ownership by filename, undeclared imports, invalid locks and missing installed snapshots still fail closed. Normal standalone `check/run <file>`, script, watch, editor/session and explicit local-workspace member scopes are not relaxed. No fetching or lock rewriting on test execution.

Actual Mac arm64 compiler SHA256 `b0f1664c7dc80e63d75d9bc056843f7ec85a7c25c75868f59c0381fcb2a8baed`: local HTTPS exact mixed and historical root-only v3 fixtures plus adjacent reachable-branch fixture 3/3; nested installed test with relative helper, VM, native, WBC, list JSON and executed VM JSON, rejected ordinary direct-file check, symlink/outside import, undeclared dependency, tampered lock; no Git requests during offline checks, lock unchanged. Separate fresh public ORM child applications acquired exact root/member `9d2da5374b0fdc409d0eb9b0e285247a8ea58494` and historical driver roots PG01ce1b73/MySQL524e6747, then disabled Git transport: real `wang test --list --json` each three cases, actual VM/native3/3 each on nested test file, exact lock SHA256 PG `3f2b2b81138a892d69d8c0418ccee5980aeb32bfd5cd1e5a0ce095537c23dd8f`, MySQL `89b658117103c5e7998848cfe92b53df7dae496a5790bb9a46b3563b6f3f9aea`, unchanged. Owned scratch removed. These execute deterministic in-memory DB protocol fixtures, not a live DB or all-platform test guarantee.

普通已安装 Git v3 应用的 `wang test` 现在支持真实包内嵌套测试文件，共用原应用精确锁及验证后的所有权边；不放宽直接单文件 check/run、脚本、watch 或显式本地成员作用域。拒绝链接/越界及跨包文件导入、未声明依赖和篡改锁，测试执行不联网或重写锁。上述真实 HTTPS 与两个独立公开子包冷安装测试证明特定 Mac arm64 受影响入口，不是全平台或真实数据库验收。

### Additional filesystem entries with installed v3 packages

A regular in-package `.wang` file such as `src/EditorMain.wang` can be selected
by check, run and build-bin. The nearest real manifest supplies the same
offline lock, canonical root and exact package owners. The selected relative
path must contain only normal in-root components. File redirection, undeclared
imports, scripts and workspace/session shortcuts get no additional authority.
Use the test runner to select `.test.wang` files.


### Explicit recursive exact Git closure (Linux)

The existing direct `wang get . --install Alias --commit FULL` remains
direct-only. The opt-in closure apply path requires a fresh read-only
inventory and a separate caller-owned transport policy:

```sh
wang get . --install Parent --commit FULL --closure-plan > closure-plan.json
# Review the exact plan, then author closure-policy.json with its raw SHA-256
# and an explicit tuple for every missing source you authorize.
wang get . --install Parent --commit FULL --closure \
  --closure-plan-file closure-plan.json --closure-policy closure-policy.json
```

Both input filenames must be ordinary direct children of the application.
Plan bytes must match the current canonical pretty JSON inventory (LF or
CRLF, optional final LF); the policy commits the exact **raw** plan bytes.
Canonical pretty output including its final LF is limited to 4 MiB; the
apply reader allows up to 8 MiB for exact CRLF expansion. A generated v3
lock exceeding the 1 MiB metadata-reader limit is refused before any
immutable generation is published.
The policy uses format `wang-git-closure-policy/1` and fields:

```json
{
  "format": "wang-git-closure-policy/1",
  "plan_sha256": "<64 lowercase hex digits of the exact plan file>",
  "limits": {
    "sources": 2,
    "stage_bytes": 16777216,
    "file_bytes": 2097152,
    "seconds": 30
  },
  "sources": [
    {
      "origin": "https://example.invalid/owner/repo",
      "selector": "tag",
      "reference": "v1.0.0",
      "commit": "<full lowercase commit ID>",
      "reachable": false
    }
  ]
}
```

A source not yet visible in a cold frontier requires its own exact tuple
before acquisition; a parent never authorizes a discovered origin. Review
the declaring committed lock using your chosen source workflow. Missing or
conflicting tuples, unpinned descendants, moved tags and unauthorized
historical branch pins fail closed. `reachable: true` is a named branch
only and uses the existing 512-history bound; for requested branch roots
it must agree with the explicit `--reachable` plan. Exact cached snapshots
can be revalidated without transport authority. No arbitrary commit fetch,
credential or proxy inheritance, redirects, implicit refresh, or legacy
slot fallback in this new acquisition path.

Current supervisor is Linux-only: standard system Git, default system
trust, 1..32 acquired sources, 512 supervised commands, 1 MiB..1 GiB
observed aggregate stage bytes, 1 KiB..256 MiB hard per-file limit, 1..300s
supervised deadline, 65,536 stage files/directories. Tree metadata is
bounded before checkout. This is not a physical disk quota, OS sandbox,
hard end-to-end deadline, or guarantee for process groups that escape.
Local named identity reads retain their existing offline behavior. No
Windows/macOS cold acquisition claim.

The discovered graph is independently checked against prepared-only
sources and the canonical v3 lock before any immutable generation is
published, then checked again on published paths before the existing
atomic lock replacement with guarded application/plan/policy readsets.
Both graph passes separately limit manifest/lock metadata to 1 MiB per
file and 32 MiB aggregate, and check the actual selected entry blob/live
bytes within the policy's logical per-file and aggregate stage byte
limits, including reused cached entries.
A later failure may leave complete reusable snapshots but never writes a
partial graph lock or deletes another writer's snapshot. Concurrent edits
are checked at the existing publication boundaries; no new cross-process
locking guarantee. Ordinary offline loading and old updater behavior
remain unchanged.


### One exact local owner with independent ordinary leaves

The ordinary checked filesystem loader additionally admits a path-only
application with no root lock, 2..16 declared direct canonical relative
local owners, exactly one genuine complete v3 Git lock in one declaring
owner, and remaining independent ordinary leaves with no lock and no
declared dependencies (even if unused). One local-owner exact v3 loading
and its existing receipt are unchanged. Multi-path applications with no
observed valid v3 owner retain their ordinary local loader.

Every selected local owner must be physically disjoint from the
application, configured cache, all other local owners, and exact Git
package roots. No duplicate paths/overlapping roots, redirected path
prefixes, present leaf lock or dependency declaration, cross-owner file
import, or ambiguous source identity. Every selected local manifest and
lock presence/digest is checked before source loading and after checked
result. Existing bounded 1 MiB local metadata inputs and exact installed
Git graph validation apply; local owner count limits total probe input.
The exact declaring owner's lock authorizes its own immutable Git
dependencies only; the ordinary leaves receive no inherited lock or
remote authority. No acquisition, root lock creation, or legacy-cache
fallback inside the selected mode.

The checked loader receipt for this scope is
`mixed-exact-local-owner-plus-leaves/1`: existing exact declaring owner
and Git edge fields, plus `local_leaf_owners` containing the local alias,
canonical root, manifest SHA-256 and explicit absent-lock fact of every
ordinary leaf. The earlier one-owner `mixed-exact-local-owner/1` receipt
is unchanged. More than one v3 declaring owner, nested local owner graphs,
direct root Git/path mixtures, versioned workspace edges, session/watch
and stable-symbol modes are not part of this scope.
