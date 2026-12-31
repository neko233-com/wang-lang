# Wang 语言设计与代码规范

> 本文是 [AGENTS.md](../AGENTS.md) 的强制开发规范：约束设计和新代码，不是另一个语言语法规格。语法事实以 [language-core](../openspec/specs/language-core/spec.md)、[语言参考](language-reference.md) 与实际检查器为准；状态以 [PLAN](../PLAN.md) 的受证范围为准。若三者冲突，记录差异、复现、修正，不自行选择较宽松的一份。规范要求不等于所有后端已实现，任何例外必须由负责人明确批准并注明范围。

## 1. 不变量与反设计漂移

- **模块是类型声明边界。** `class`、`struct`、`interface`、`enum` 只放模块顶层；禁止在类、结构、接口、函数、匿名函数或局部块中再定义类型。相关类型使用同一模块的顶层声明，或拆分文件后显式 import。对象包含另一个已声明类型的字段、泛型类型实参和组合不是嵌套类型声明，不应误禁。不得改动 AST、解析、checker、反射、名称解析或其他后端以偷偷引入内部类、局部类型、匿名类型或名称折叠。精准解析诊断及各后端证据由对应规格和测试维护。
- **一种明确语义，不引入平行语法。** 不因为其他语言有某功能就照搬；不为绕过 checker 增加隐式转换、同义关键字、旧拼写别名、反射逃生口或 unchecked 分支。已有合法语法和公开 ABI 不是可随意删除的旧垃圾。只有明确变更契约才能移除旧设计，且同步 checker、执行链路、CLI、文档、编辑器、迁移及测试。新增功能必须有不可接受的反例。
- **class 与 struct 语义不同。** `class` 是对象/引用类型，字段和方法归属对象；`struct` 是值结构，按明确的受证布局、值复制及只读字段边界使用。不能把二者说成同义关键字，不能把引用类包装成所谓无分配值。一般值布局、泛型、跨任务和 FFI 的准入范围看[语言参考](language-reference.md) 和 [foundation](foundation.md)。优先组合而不是隐式继承、隐藏转换或依赖全局状态。
- **概念单一，模块职责内聚。** 类型、函数、字段各归其位；命名解释职责；先读现有内建、官方库及 capability，不重复实现同一机制。对已有能力缺口走受检主路径修复，不能把工作绕到另一套解释器、旧归档、系统脚本或业务私有工具中。

```wang
class PlayerStats {
    Health: int32;
}

class Player {
    Stats: PlayerStats;
}

struct GridPoint {
    X: int32;
    Y: int32;
}
```

反例（设计禁止）：`class Player { class Stats {} }`、`fn main() { class Local {} }`。应提取顶层类型，并保留其模块名义身份；不能用反射字符串或私有编译器扩展模拟内部类。

### 1.1 模块身份、类型命名空间与语义搜索（2026-12-30）

Wang 源码没有 Java / C# 等 `package` / namespace 声明，文件模块就是此处的名义类型边界；`wang.toml`、依赖 key、Git origin/subdir/version/commit 和 lock 仍是项目构建/发行及来源归属元数据，不是在源码类型之前再拼一个包名。一个文件可有多个相关顶层类型，但同一模块的 `class` / `struct` / `interface` / `enum` 共用一个精确、区分大小写的类型声明命名空间，不得重复。跨文件模块同名类型是正常组合；通过明确 import PascalCase qualifier 访问，不能按首个匹配、文件缓存顺序、同布局、大小写折叠或全局短名唯一性猜测类型。跨模块可见性仍由相应规则检查，不因限定名绕过 private。

实际形态（两个独立模块文件各有 `pub class Cell { Value:int32; }`）：

```wang
import "West.wang" as West;
import "East.wang" as East;
fn main() {
    const west = new West.Cell { Value: 1 };
    const east = new East.Cell { Value: 2 };
    AssertEq(west.Value + east.Value, 3);
}
```

`West.Cell` 与 `East.Cell` 是不同声明；不允许把前者作为后者直接返回、赋值或通过反射/擦除伪造身份。同一文件 `class Cell {...} struct Cell {...}` 属冲突，另一个文件的 `Cell` 不冲突。Java 式 `package Cells;` 不是 Wang 语法，不应该因 IDE 补全或 Agent 习惯而添加。普通标识符拼写规则和工具清单不因本条增加关键字。

- 人和 Agent 用已检查的 `wang symbols PATH --json`、`wang layout PATH --type <qualified-name> --json`、`wang stable-symbols PATH --json`、精确 file/UTF-8 offset 的 `wang refactor context/find-usages/rename/rename-patch` 等（具体支持范围见[Agent CLI](agent-cli.md)）。`wang-symbols/1` 提供 module id→file 和每个声明的 qualified_name / symbol_id / type_id / byte span；这类 `m1::Cell` 是本次 checked graph 的键，不是跨构建持久 ID。显式 `[package].stable_id` 和 `@WangSymbol` 的 `wsym1:` 来源包括 namespace/version/锁定 Git origin+commit、module relative path、声明 kind、显式 ID 与 owner；显示名、源码缓存编号、偏移或布局不直接构成该身份。名称和位置用于查找、报告和核验快照，不能代替稳定身份；不要向没有受检显式 ID 的声明伪造持久 ID，跨版本/来源/文件变化需按真实规则重新查询。
- 语义查找目标：按短名列出所有精确候选，提供模块/文件/声明种类/公开性/来源身份与原始 UTF-8 byte span，排序确定、限额与遗漏计数显式；同名歧义不擅自挑一个。重复类型诊断目标为稳定 code，后声明的精确位置 + 先声明位置/类型，顺序与 checker 收集阶段无关，避免重复级联。类型不匹配必须显示区别实际声明者；重构先生成带 snapshot 的 checked plan，精确检查目标/引用/同模块跨种类冲突与导入遮蔽后才允许受授权变更，过期/不完整/歧义拒绝。大工程按 [PLAN §2.4.1a](../PLAN.md) 的持久增量模块索引演进，不把当前局部函数/查询当作任意跨包-泛型-方法的完成品。
- **实际现状（Mac arm64，`CWANG=0` compiler `616b2be56a96a984b0030d12a108f9f30ce8451371cd9a71d641bc66603c0e2b`）**：同模块 class/struct、class/enum、interface/class、interface/enum、class/class 五组拒绝，`package Cells;` 语法拒绝；两个模块的 `Cell` 严格检查通过、源 VM exit0，跨模块错误返回拒绝，`wang symbols` 返回不同 m1/m2 类型与符号键。同一显式 package stable namespace + 两文件同 `@WangSymbol(id="cell")` 得到不同 `wsym1:`，同一 package ID、不同模块路径。此候选重复类型诊断仍 code:null 且 class/enum 存在两条重复诊断/指向较早声明，跨模块 mismatch 文本仍显示同名 `Cell`；精确双位置、诊断码及人/Agent 搜索改进须独立实际证明，不因拒绝已存在而标为完成。

## 2. 命名、可见性与源文件

| 对象 | 约定 | 示例 |
|---|---|---|
| 类型、公开函数、公开方法、公开字段、公开模块 API | PascalCase，词义明确 | `PlayerStats`、`ReadWindow`、`CurrentHealth` |
| 模块私有函数 / 方法 | 与当前 checker 大小写可见性相容，使用清晰小写名；不要通过改首字母泄露权限 | `read_window`、`validate_frame` |
| 私有字段、参数、局部变量 | 清晰一致，避免含糊缩写；不改变已有可见性 | `currentHealth`、`windowSize`、`isReady` |
| 注解名 | 每个点分段 PascalCase | `@Test`、`@App.JsonName` |
| 一方源码文件 | PascalCase；策略可用下划线分隔 PascalCase 段 | `DemoController.wang`、`ConditionHandler_Distance.wang`、`DemoController.test.wang` |
| 源码可见包名、模块名、依赖 key 与 import 别名 | 一方源码必须 PascalCase；清晰、唯一且精确区分大小写 | `import TimerWheel;`、`import "DemoController.wang" as DemoController;` |
| 新逻辑 `[package].name` | PascalCase（在与发行坐标/签名身份明确分离的 schema 中）；历史发行名称按精确迁移处理 | `TimerWheelConsumer` |
| 外部 Git 仓库名（repository slug） | 不要求 PascalCase；Wang 生态可使用且推荐 lower kebab-case（不强制） | `wang-pc-installer`、`wang-gui` |

- 这是新代码约定，除明确语法约束之外不把命名规则伪装成编译器错误。当前大小写会决定函数/方法等可见性，`pub` 是明确公开声明，`main` 是固定入口；不能为了 PascalCase 将原私有成员公开。私有字段与私有类型按当前明确语法，不以命名代替访问检查。统一私有 API 命名若需要新的语言可见性规则，单独提出并验证，不能默默更改。
- 使用完整、有语义的名称。布尔值以 `is`、`has`、`can` 等说明判断；集合用合适复数；避免 `Mgr`、`Cfg`、`tmp2`、`Err` 等不必要缩写。协议/API 已定义的标准标识（如 `SHA256`、`HTTP`、`Id`）和外部固定名称按真实契约，不机械改名。
- 注解精确区分大小写；每段首字母大写，其余字母或数字，不使用下划线。参数键按现行契约，如 `type = json`。业务自定义注解不能暗示已有框架行为。
- **包/模块/alias 是源码可见身份，不是远程仓库名。** `[dependencies]` 的 key 即 `import PackageName;` 查找键；文件导入缺省别名是精确 file stem，非 PascalCase stem 必须显式 `as PackageName`（迁移后文件名亦须满足命名规范）。`import PackageName as AliasName` 两者均为 PascalCase；不要仅改调用方大小写或依赖 key 而漏改锁。正常加载只接受内建 canonical import；已明确列出的旧拼写报 `E_LEGACY_MODULE_NAME`，只有显式受检本地 alias 迁移工具可解析旧源码身份以规划、审查与精确改写，不能作为运行时兼容或通用大小写折叠。保留惯用语言 intrinsic `Io`、`Fs`、`Os`，本体同领域标准库 canonical 名称分别用 `IoStreams`、`FileSystem`、`OperatingSystem`，避免遮蔽 intrinsic；新增 `TimerWheel` 为编译器内嵌库，外部独立 Git 依赖如需与之并用可声明为 `ExternalTimerWheel`，不能让 builtin 静默吞掉已声明依赖。
- 外部 Git 仓库名独立于源码可见命名规则，允许 lower kebab-case；上述 PascalCase 类型、公开 API、注解、文件、模块、依赖 key、import alias 不变。保持现有 Git URL/subdir/tag/commit、锁、签名及精确大小写，不因推荐仓库 slug 风格而重命名仓库或批量迁移。
- **迁移不可改变供应链身份。** 保留 Git 仓库 URL、subdir、commit、tag、版本选择、声明依赖边、授权和精确源归属；`package.stable_id`、签名清单或 route 的现有 module identity、目录路径、固定发行名不因源 alias 改名而自动变化。`wang.lock` v2/v3 的依赖键/别名须明确随声明迁移，核对旧/新同一精确来源和提交、离线重建、大小写冲突/重复别名拒绝，不手改缓存/签名或自动更新版本。现有 portable signed route schema (`manifest/portable_release.rs::portable_name`) 仅准入 lowercase ASCII；将此类历史名称改成 PascalCase 要另做版本化语义/签名身份迁移，并有正负向证据，不以绕过 predicate 或重新签名冒充兼容。普通项目当前 parser/loader 接受合法标识符而非强制 PascalCase；规范是强制一方代码要求，全面迁移/解析诊断待对应实施与真实验收，旧文档示例不是新代码规范。
- **实际普通导入证据**：Mac arm64 精确编译器 `6165a514bd27dbc907f671c20e32ec9cc05030620c1259cf13078f889384b24a`，`CWANG=0`，相对源码 `import "TimerWheel.wang" as TimerWheel;` 与显式 local-path `[dependencies] TimerWheel={path="Wheel"}`/`import TimerWheel;` 各严格检查通过，后者实际源 VM exit0；依赖包历史 `[package].name="wang-timerwheel"` 不变，错误大小写 `import timerwheel;` 明确拒绝未声明。此证据不表示新 canonical builtin 全量或 portable signed 迁移已实施。
- 文件路径按精确大小写解析。重命名需同步清单、import、反射/生成代码引用和 Linux 区分大小写；不自动折叠文件名。保留工具固定文件（`wang.toml`、`wang.lock`、`wang.project.toml`）和后缀（`.test.wang`、`.script.wang`），保留外部固定入口与老夹具的明确契约；不据风格批量改动不相关文件。
- 新源代码、注释、诊断英文优先；API 参考由同一编译器声明清单生成 EN/简体中文，如 [API 生成规范](api/README.md)。翻译不是独立签名来源；未审阅语义保留 structural-only。

## 3. 基础语法与清晰控制流

- 不可变绑定用 `const`（可运行时初始化），确需重新绑定才用 `var`；不使用已移除的 `let`、`val`。`hot var` 只用于确有热更保存契约的可变全局，不把它作为普通共享变量。
- `if`、`else if`、`while` 的完整条件必须有外层圆括号；缺失由编译器报 `E_CONDITION_PARENS`。不要靠格式化器猜测优先级、重排或改变短路求值。
- 数值用内建完整名称（`int`、`int8`、`int16`、`int32`、`int64`、`uint`、`uint8`、`uint16`、`uint32`、`uint64`、`byte`、`rune`、`float`、`float32`、`float64`），不写 `i32` / `u64` / `f32` 等旧短名。明确边界位宽、溢出、转换、字符串单位（UTF-8 bytes 与 Unicode scalar）和值/引用区别，不隐式截断。
- 支持半开区间 `for index in 0..items.Len()`，也支持受检序列的 `for value in items` 与 `for index, value in items`。序列一次求值、确定初始长度、按下标顺序读取、绑定不可变；不要外推到字符串、Map、Queue 或任意迭代协议。具体支持类型和变更边界见[语言参考 §循环](language-reference.md)。
- `new T { Field: value, ... }` 初始化条目用逗号；类型字段声明用 `;`。方法通过隐式 `self`，不要写显式接收者参数。正常模块代码明确写 `;`；脚本可省略规则另见 [Wang Script](script.md)，不扩大到任意位置。

```wang
pub fn SumPositive(values: List<int32>) -> int32 {
    var total: int32 = 0;
    for value in values {
        if (value > 0) {
            total += value;
        }
    }
    return total;
}
```

## 4. 错误、资源、并发与内存

- 可恢复失败统一 `Result<T,E>`、`Result.Ok`、`Result.Error` 和受支持的 `?` / `Result.Try`；旧内建 `Result.Err` 明确移除（`E_RESULT_ERR_REMOVED`）。不把业务自定义同名枚举变体误改。不引入源码级 `try/catch/finally` 或异常吞掉错误；`Panic` / `Assert` 是不可恢复 trap。任何 `Result` / `Option` 组合必须依据当前受证载荷及后端，不假定任意嵌套、动态擦除、跨任务支持。
- 资源/内存必须无 tracing GC、无 stop-the-world、无隐藏生命周期：明确所有权、借用边界、`rc` / `arc` / `weak`、`arena`、显式释放。受检 `using const` 仅用于当前注册的确切资源取得/借用/清理协议，所有权不得复制、逃逸、违规手工关闭或跨代重用。取消和出错保持一次终止与一次释放，拒绝悬垂、重放、重复释放、伪造句柄或旧代际。不要用裸整数/地址冒充所有权；不扩展未受证的指针、任意资源 Dispose 或不可恢复 trap 展开。
- 协程设计必须真正挂起：有界可复用 OS worker、ready queue、timer/cancel、非阻塞 I/O reactor、背压分开；逻辑排队与实际 in-flight 不等于线程数。普通同步 Task、阻塞 Model/Tool/HTTP 或 CPU 适配器只能明确有界，不得伪装 `async/await`。所有跨任务数据与资源须有精确来源、转移/借用/取消/回收契约，不能通过克隆、全局表、每次恢复创建线程或阻塞等待逃避线性所有权。测试真实 peer 重叠、队列上限、公平性、超时/取消竞态、线程与内存峰值、释放。见 [PLAN](../PLAN.md) 及 [受检资源/异步参考](language-reference.md)，已接受子集不等于完整 M:N。
- 热更只有受检 AOT + WBC（`WANGWBC1` / `wanglib/1` / `wbc/1`）一条生产格式。共享 CheckedProject/HIR、ABI/布局、精确代际与 safepoint；不添加旧源码归档、不偷换旧布局、不给未知二进制 unchecked 通行。发布及热更前验证签名/权限/兼容及失败回滚，不修改正在加载的 AOT 文件。见 [hot-reload](hot-reload.md) 与 AGENTS §0.1。

## 5. 模块、依赖、构建与产物

- 官方与业务 Wang 代码默认 `CWANG=0`，无用户 C/C++ 编译器、linker、SDK、外部 archive、第三方原生库或偷偷 fallback。官方 TLS/H2/H3/QUIC、GUI、OS ABI 都走随编译器校验的 provider；不支持须明确拒绝。`CWANG=1` 仅用户显式选择的外部 C ABI/provider；现有历史过渡证据不算 stock0。允许已配置 Git 用于明确锁定源码获取与归属验证，不是代码编译器依赖；不自动安装 Git，不重写缓存。详见 [CWANG](cwang.md) 和 AGENTS §0。
- 依赖优先 Wang 自带/官方已实现能力。Git 依赖按明确 URL、包/子目录、commit 和 `wang.lock` 固定，更新有目标、验证与回滚；不要假定 tag/branch 永不变，不能绕过归属校验。避免引入 npm、Python、Go、Rust 等作为普通 Wang 应用编译/执行前提。特殊宿主（如官方编辑器 TypeScript 插件）或维护者构建编译器资产有独立明确的依赖/许可/固定版本与验收范围，禁止污染普通用户的工具链。详见 [packages](packages.md)。
- 发布只包含经验证的运行产物、必需依赖/许可及用户需要的元数据；开发调试日志、调试监听器、未批准源码/符号或临时文件不默认进入 Release。按实际编译器支持选项验证，不发明 `--release`/`--strip` 等参数；必需 runtime 诊断/布局元数据不可误删。开发调试与发布路径隔离，发布不得依赖 debug 或 agent 本地状态。精确记录 backend、目标、编译器、锁和产物哈希；link-only 不是执行验收，不能隐式改模式。

## 6. 可读性、格式与 Agent 接口

- 4 空格、运算符两侧空格、逗号后空格、顶层项空一行；imports 置顶，注解紧贴目标，一行只做一件事。复杂表达式先给清楚名字再插值。方法封装相关字段，复杂业务拆职责清晰的模块；优先提前返回/继续循环而非深层嵌套。
- `wang format .` / `wang format . --check` 为标准格式化入口，不缩写 `fmt`。格式化前后必须保持合法解析，不改变名称、文本内容、表达式、import 或运行语义；只处理任务范围，不批量改写他人文件。字符串、raw string、嵌套块注释、换行和脚本 shebang 详见[语言参考](language-reference.md)。
- Agent CLI 优先 `wang capabilities --json` 及 `wang check|layout|symbols|ir <file> --json` 的真实接口，检查 format/ok/退出码/稳定诊断代码/源字节跨度。诊断应说明问题及可执行修复，不靠模糊异常文本、隐藏回退或从 IR 视图推断执行。业务 Agent 工具同样优先有界的结构化输入/输出、稳定语义身份、幂等/显式 dry-run、可拒绝/取消，不开放任意 eval、未授权写入或秘密日志。用户可读名称优先，机器身份独立于文件路径/行号。
- 避免反复解析同一 JSON、滥用全局变量、无必要复制造成分配、将数组字面量当追加列表、每帧分配热点对象、在低层库偷偷执行网络/文件/进程副作用；测量后优化，不能用理论吞吐替代实际。可读性优于少写几行。

## 7. 新增语法、公共语义或 ABI 的准入门禁

每次变更前必须明确一项短契约，复用现有规范、测试和实现入口；不把这张表变成另一套审批工具或要求安装额外依赖。内部无语义优化不需新语法提案，但仍保留行为证据。

| 检查 | 必要结果 |
|---|---|
| 目的与范围 | 用户明确需求、现有能力为何不足、替代设计、明确不做什么；不因 Agent 自己方便添加语法。 |
| 规格与拒绝 | 同一规范写目标合法形态、名义/类型/所有权/求值/效果/边界；先用最小正例、边界、可失败负例与稳定诊断复现；明确 unsupported。 |
| 跨执行路径 | parser / checker / typed HIR、VM、WBC encode/load/verify/runtime、native AOT/Hybrid 受影响部分一致；拒绝伪造归档与越权；未完成后端准确标 partial，不用 generic host call、解释器、hosted1 偷换成功。 |
| ABI/所有权/资源 | 审核布局/调用约定/版本、代际及跨模块身份；新增资源上限、取消/失败/cleanup/回滚；反例覆盖旧代、错 owner、越界和恶意输入。 |
| 迁移与工具 | 必要时按明确契约删除旧拼写/入口、迁移全部受影响消费者；formatter、symbols/IR、编辑器、诊断、文档、API EN/ZH 和 AGENTS 同步，不能恢复已删除别名。 |
| 验收与交付 | 先受影响的最小 fixture/定向测试，默认显式 CWANG=0；冻结同一候选后全面验收。真运行区分 crosslink、guest、Wine、物理目标；记录精确提交、编译器、命令、通过/失败及未支持。按 AGENTS 约定正常分阶段提交，不覆盖他人工作。 |

**禁止例子**：通过删除验证器检查让非法归档加载；让未使用方法绕过 strict WBC 完整性；以 public 改名公开私有成员；用线程池每任务阻塞声称协程；以宿主 archive1 或静默回退证明 official stock0；未实际验证便把计划改成 `[implemented]`；只改 docs 或示例而不迁移明确需改变的编译器、ABI、消费者或测试。遇到矛盾，暂停对应变更，定位准确根因并形成可复现证据，不在其他地方打掩护。

### 7.1 CLI contract smoke (maintainer-only)

Run `pwsh -NoProfile -File ./scripts/verify-language-norms.ps1 -Wang <exact-compiler> -Sha256 <sha256>` to verify the public `wang check --json` boundary with explicit `CWANG=0`. It writes only 11 tiny synthetic cases in a unique temporary directory, verifies the exact compiler digest, process exits, `wang-check/1`, diagnostic token byte intervals and structured error status, then emits `wang-language-norms/1`. This is a PowerShell 7.4+ maintainer gate, not a shipped compiler/runtime dependency or broad conformance test.

Actual compiler SHA-256 `787709ff78119a803cf9f60dbcd56abcf314b6665b4b6de2973acab2fc79ce50` (macOS arm64): 11/11, nine explicit rejects and two checked positives. Four rows (nested declarations, `if`, `while`, built-in `Result.Err`) have stable codes; five (``, `let`, `val`, immutable reassignment, external private method) currently return null diagnostic code and prove exact message and location only. Null-to-stable-code migration must update the fixture deliberately. **Follow-up actual** compiler `286b2568e9837d3766715da2d1a9071a1aa927de1b814fcd240b52eb22fe1ec8`: same 11/11, all nine rejection rows now carry stable codes with unchanged source token spans; new `E_ANNOTATION_RENAMED`, `E_ANNOTATION_CASE`, `E_LEGACY_BINDING`, `E_IMMUTABLE_BINDING`, `E_PRIVATE_METHOD` plus registered `E_NESTED_TYPE_DECLARATION`, actual `wang explain <CODE>` 6/6 registered JSON and remediation. Core canonical declaration checks 7/7, explain registry 4/4. Not a claim of universal diagnostics coverage or a new visibility/identifier rule. The checker does not enforce every repository style/publication policy; native provider, actual execution, resource bounds, release debug isolation and full cross-backend behavior need their separate real gates.

## 8. 权威参考

- [语言核心规格](../openspec/specs/language-core/spec.md)、[语言参考](language-reference.md)、[基础契约](foundation.md)
- [标准库](stdlib.md)、[包与锁文件](packages.md)、[热更](hot-reload.md)、[CWANG](cwang.md)
- [Agent CLI](agent-cli.md)、[开发门禁](developer-gates.md)、[PLAN](../PLAN.md)、[AGENTS](../AGENTS.md)
