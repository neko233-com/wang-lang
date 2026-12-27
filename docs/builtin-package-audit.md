# 34 个内置标准库逐项审计（2026-12-27）

本表逐项核对 `libraries/libraries.json` 的 `builtin_packages`（34 项）、`crates/wang-core/src/builtin_packages.rs` 嵌入注册表、Wang 源码、直接测试文件与文档页。所有包状态为 `implemented`，无 `partial`；源码均为 Wang（`crates/wang-core/stdlib/*.wang`），不新增宿主原语或外部依赖声明。

本次在 macOS arm64 逐包执行清单指定的 34 个直接测试文件。下表各列为通过数，VM、Cranelift native 和 WBC **各 350 个用例通过，零失败、零跳过**。可按表中的路径复跑单包，也可一次运行清单。

```powershell
$packages = (Get-Content libraries/libraries.json -Raw | ConvertFrom-Json).builtin_packages
foreach ($package in $packages) {
    ./target/debug/wang test $package.tests --strict -q -j 4
    if ($LASTEXITCODE) { throw $package.name }
    ./target/debug/wang test $package.tests --native --strict -q -j 4
    if ($LASTEXITCODE) { throw $package.name }
}
cargo test -p wang-core -j 2 --test wbc_builtin_suites -- --nocapture
```

| 内置包 | Wang 源码 | 直接测试 | VM | native | WBC | 文档 |
|---|---|---|---:|---:|---:|---|
| `baseenc` | `crates/wang-core/stdlib/BaseEnc.wang` | `crates/wang-core/stdlib/tests/BaseEnc.test.wang` | 13 | 13 | 13 | [baseenc.md](./baseenc.md) |
| `jsonwire` | `crates/wang-core/stdlib/JsonWire.wang` | `crates/wang-core/stdlib/tests/JsonWire.test.wang` | 12 | 12 | 12 | [jsonwire.md](./jsonwire.md) |
| `csvbytes` | `crates/wang-core/stdlib/CsvBytes.wang` | `crates/wang-core/stdlib/tests/CsvBytes.test.wang` | 3 | 3 | 3 | [csvbytes.md](./csvbytes.md) |
| `png_compressed` | `crates/wang-core/stdlib/PngCompressed.wang` | `crates/wang-core/stdlib/tests/PngCompressed.test.wang` | 3 | 3 | 3 | [png-compressed.md](./png-compressed.md) |
| `ticktrace` | `crates/wang-core/stdlib/TickTrace.wang` | `crates/wang-core/stdlib/tests/TickTrace.test.wang` | 1 | 1 | 1 | [ticktrace.md](./ticktrace.md) |
| `zlib` | `crates/wang-core/stdlib/Zlib.wang` | `crates/wang-core/stdlib/tests/Zlib.test.wang` | 3 | 3 | 3 | [zlib.md](./zlib.md) |
| `checksum` | `crates/wang-core/stdlib/Checksum.wang` | `crates/wang-core/stdlib/tests/Checksum.test.wang` | 6 | 6 | 6 | [checksum.md](./checksum.md) |
| `utf8` | `crates/wang-core/stdlib/Utf8.wang` | `crates/wang-core/stdlib/tests/Utf8.test.wang` | 10 | 10 | 10 | [utf8.md](./utf8.md) |
| `uri` | `crates/wang-core/stdlib/Uri.wang` | `crates/wang-core/stdlib/tests/Uri.test.wang` | 5 | 5 | 5 | [uri.md](./uri.md) |
| `csvstream` | `crates/wang-core/stdlib/CsvStream.wang` | `crates/wang-core/stdlib/tests/CsvStream.test.wang` | 15 | 15 | 15 | [csvstream.md](./csvstream.md) |
| `heap` | `crates/wang-core/stdlib/Heap.wang` | `crates/wang-core/stdlib/tests/Heap.test.wang` | 6 | 6 | 6 | [heap.md](./heap.md) |
| `timer` | `crates/wang-core/stdlib/Timer.wang` | `crates/wang-core/stdlib/tests/Timer.test.wang` | 6 | 6 | 6 | [timer.md](./timer.md) |
| `flags` | `crates/wang-core/stdlib/Flags.wang` | `crates/wang-core/stdlib/tests/Flags.test.wang` | 6 | 6 | 6 | [flags.md](./flags.md) |
| `yamlconfig` | `crates/wang-core/stdlib/YamlConfig.wang` | `crates/wang-core/stdlib/tests/YamlConfig.test.wang` | 18 | 18 | 18 | [yamlconfig.md](./yamlconfig.md) |
| `decimal` | `crates/wang-core/stdlib/Decimal.wang` | `crates/wang-core/stdlib/tests/Decimal.test.wang` | 5 | 5 | 5 | [decimal.md](./decimal.md) |
| `bigint` | `crates/wang-core/stdlib/BigInt.wang` | `crates/wang-core/stdlib/tests/BigInt.test.wang` | 6 | 6 | 6 | [bigint.md](./bigint.md) |
| `soa` | `crates/wang-core/stdlib/Soa.wang` | `crates/wang-core/stdlib/tests/Soa.test.wang` | 16 | 16 | 16 | [soa.md](./soa.md) |
| `soa_float` | `crates/wang-core/stdlib/SoaFloat.wang` | `crates/wang-core/stdlib/tests/SoaFloat.test.wang` | 4 | 4 | 4 | [soa-float.md](./soa-float.md) |
| `binary` | `crates/wang-core/stdlib/Binary.wang` | `crates/wang-core/stdlib/tests/Binary.test.wang` | 22 | 22 | 22 | [binary.md](./binary.md) |
| `binary_float` | `crates/wang-core/stdlib/BinaryFloat.wang` | `crates/wang-core/stdlib/tests/BinaryFloat.test.wang` | 8 | 8 | 8 | [binary-float.md](./binary-float.md) |
| `framing` | `crates/wang-core/stdlib/Framing.wang` | `crates/wang-core/stdlib/tests/Framing.test.wang` | 14 | 14 | 14 | [framing.md](./framing.md) |
| `datetime` | `crates/wang-core/stdlib/DateTime.wang` | `crates/wang-core/stdlib/tests/DateTime.test.wang` | 19 | 19 | 19 | [datetime.md](./datetime.md) |
| `cron` | `crates/wang-core/stdlib/Cron.wang` | `crates/wang-core/stdlib/tests/Cron.test.wang` | 13 | 13 | 13 | [cron.md](./cron.md) |
| `cli` | `crates/wang-core/stdlib/Cli.wang` | `crates/wang-core/stdlib/tests/Cli.test.wang` | 17 | 17 | 17 | [cli.md](./cli.md) |
| `stopwatch` | `crates/wang-core/stdlib/Stopwatch.wang` | `crates/wang-core/stdlib/tests/Stopwatch.test.wang` | 9 | 9 | 9 | [stopwatch.md](./stopwatch.md) |
| `fs` | `crates/wang-core/stdlib/Fs.wang` | `crates/wang-core/stdlib/tests/Fs.test.wang` | 22 | 22 | 22 | [fs.md](./fs.md) |
| `io` | `crates/wang-core/stdlib/Io.wang` | `crates/wang-core/stdlib/tests/Io.test.wang` | 12 | 12 | 12 | [io.md](./io.md) |
| `os` | `crates/wang-core/stdlib/Os.wang` | `crates/wang-core/stdlib/tests/Os.test.wang` | 12 | 12 | 12 | [os.md](./os.md) |
| `sync` | `crates/wang-core/stdlib/Sync.wang` | `crates/wang-core/stdlib/tests/Sync.test.wang` | 11 | 11 | 11 | [sync.md](./sync.md) |
| `server` | `crates/wang-core/stdlib/Server.wang` | `crates/wang-core/stdlib/tests/Server.test.wang` | 10 | 10 | 10 | [server.md](./server.md) |
| `png` | `crates/wang-core/stdlib/Png.wang` | `crates/wang-core/stdlib/tests/Png.test.wang` | 8 | 8 | 8 | [png.md](./png.md) |
| `minstd` | `crates/wang-core/stdlib/MinStd.wang` | `crates/wang-core/stdlib/tests/MinStd.test.wang` | 10 | 10 | 10 | [minstd.md](./minstd.md) |
| `hit2d` | `crates/wang-core/stdlib/Hit2D.wang` | `crates/wang-core/stdlib/tests/Hit2D.test.wang` | 12 | 12 | 12 | [hit2d.md](./hit2d.md) |
| `wav` | `crates/wang-core/stdlib/Wav.wang` | `crates/wang-core/stdlib/tests/Wav.test.wang` | 13 | 13 | 13 | [wav.md](./wav.md) |

## 边界与证据说明

- [WBC 回归](../crates/wang-core/tests/wbc_builtin_suites.rs)从 `CheckedProject` 发现 `@Test`，只在测试夹具内导出入口。每包经 `build_wbc_executable`、`require_strict_wbc`、`load_hybrid_module`、`call_hybrid_export` 实际执行，每个直接用例使用独立实例。清单与嵌入注册表失配、空套件、未完成 lowering 或断言失败都会使门禁失败。
- 复现并修复了五个包的差异。二进制整数与 SoA 覆盖负数转无符号、窄位回绕和宽字面量，压缩 PNG 覆盖常量子表达式先按原宽度折叠再提升，文件流覆盖 8 MiB 读写与循环条件方法调用，浮点二进制覆盖数字 NaN 规范化和原始字节不变。[独立边界夹具](../tests/WbcNumericGuards.test.wang)另含 3 个用例，覆盖类与接口条件短路、符号零及算术边界，单独计数。
- 此前 `wang test crates/wang-core/stdlib/tests --strict -q -j 4` 的目录基线为 VM 4326 通过、1 跳过，增加 `--native` 为 4326 通过、0 不支持。该目录含上表直接测试及其他共享回归，共 67 个文件。
- 平台屏蔽/桥接矩阵见 [platform-capabilities.md](platform-capabilities.md)；模块/宿主策略拒绝路径由 `capability_*`、`host_policy_admission` 与归档能力准入回归覆盖。
- 本表是逐项审计证据索引，不把单平台/单后端结果外推为未执行的平台验证。

## WBC 扩展验收

日常命令还会运行 `Ownership.test.wang`、`OwnershipArc.test.wang` 和两份独立边界夹具。发布候选需要覆盖整个标准库测试目录，可在单次命令里开启全量模式。

```powershell
pwsh -NoProfile -Command '$env:WANG_WBC_STDLIB_FULL="1"; cargo test -p wang-core -j 2 --test wbc_builtin_suites -- --nocapture'
```

2026-12-27 的 macOS arm64 结果为 **65 个文件、4321 个用例通过**，其中 350 个为表内直接用例，3971 个为补充用例。无全局变量的生成向量可在同一文件内复用已验证的镜像，每个向量使用独立调用帧。其他用例逐例重建实例。目录外的数值与所有权夹具各 3 个用例，未加到目录总数。

`Ptr.test.wang` 和 `PtrCall.test.wang` 涉及原生裸指针和 DLL 间接调用，严格 WBC 构建以 `E_WBC_INCOMPLETE` 拒绝这两个文件。两者覆盖本机 5 个可运行测试和 1 个 Windows 专项。拒绝文件与执行通过数分开记录，禁止用 VM 或 AOT 替代其 WBC 结果。
