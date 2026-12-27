# 34 个内置标准库逐项审计（2026-12-27）

本表逐项核对 `libraries/libraries.json` 的 `builtin_packages`（34 项）、`crates/wang-core/src/builtin_packages.rs` 嵌入注册表、Wang 源码、直接测试文件与文档页。所有包状态为 `implemented`，无 `partial`；源码均为 Wang（`crates/wang-core/stdlib/*.wang`），不新增宿主原语或外部依赖声明。

- 全量 VM：`wang test crates/wang-core/stdlib/tests --strict -q -j 4` → **4326 passed, 1 skipped, 0 failed**
- 全量 native：`wang test crates/wang-core/stdlib/tests --native --strict -q -j 4` → **4326 passed, 0 failed, 0 unsupported（67 files）**
- 逐包 VM 计数（2026-12-27，macOS arm64 本机）：

| 内置包 | Wang 源码 | 直接测试 | 逐包 VM 结果 | 文档 |
|---|---|---|---|---|
| `baseenc` | `crates/wang-core/stdlib/BaseEnc.wang` | `crates/wang-core/stdlib/tests/BaseEnc.test.wang` | 13 passed, 0 skipped, 0 failed | [baseenc.md](./baseenc.md) |
| `jsonwire` | `crates/wang-core/stdlib/JsonWire.wang` | `crates/wang-core/stdlib/tests/JsonWire.test.wang` | 12 passed, 0 skipped, 0 failed | [jsonwire.md](./jsonwire.md) |
| `csvbytes` | `crates/wang-core/stdlib/CsvBytes.wang` | `crates/wang-core/stdlib/tests/CsvBytes.test.wang` | 3 passed, 0 skipped, 0 failed | [csvbytes.md](./csvbytes.md) |
| `png_compressed` | `crates/wang-core/stdlib/PngCompressed.wang` | `crates/wang-core/stdlib/tests/PngCompressed.test.wang` | 3 passed, 0 skipped, 0 failed | [png-compressed.md](./png-compressed.md) |
| `ticktrace` | `crates/wang-core/stdlib/TickTrace.wang` | `crates/wang-core/stdlib/tests/TickTrace.test.wang` | 1 passed, 0 skipped, 0 failed | [ticktrace.md](./ticktrace.md) |
| `zlib` | `crates/wang-core/stdlib/Zlib.wang` | `crates/wang-core/stdlib/tests/Zlib.test.wang` | 3 passed, 0 skipped, 0 failed | [zlib.md](./zlib.md) |
| `checksum` | `crates/wang-core/stdlib/Checksum.wang` | `crates/wang-core/stdlib/tests/Checksum.test.wang` | 6 passed, 0 skipped, 0 failed | [checksum.md](./checksum.md) |
| `utf8` | `crates/wang-core/stdlib/Utf8.wang` | `crates/wang-core/stdlib/tests/Utf8.test.wang` | 10 passed, 0 skipped, 0 failed | [utf8.md](./utf8.md) |
| `uri` | `crates/wang-core/stdlib/Uri.wang` | `crates/wang-core/stdlib/tests/Uri.test.wang` | 5 passed, 0 skipped, 0 failed | [uri.md](./uri.md) |
| `csvstream` | `crates/wang-core/stdlib/CsvStream.wang` | `crates/wang-core/stdlib/tests/CsvStream.test.wang` | 15 passed, 0 skipped, 0 failed | [csvstream.md](./csvstream.md) |
| `heap` | `crates/wang-core/stdlib/Heap.wang` | `crates/wang-core/stdlib/tests/Heap.test.wang` | 6 passed, 0 skipped, 0 failed | [heap.md](./heap.md) |
| `timer` | `crates/wang-core/stdlib/Timer.wang` | `crates/wang-core/stdlib/tests/Timer.test.wang` | 6 passed, 0 skipped, 0 failed | [timer.md](./timer.md) |
| `flags` | `crates/wang-core/stdlib/Flags.wang` | `crates/wang-core/stdlib/tests/Flags.test.wang` | 6 passed, 0 skipped, 0 failed | [flags.md](./flags.md) |
| `yamlconfig` | `crates/wang-core/stdlib/YamlConfig.wang` | `crates/wang-core/stdlib/tests/YamlConfig.test.wang` | 18 passed, 0 skipped, 0 failed | [yamlconfig.md](./yamlconfig.md) |
| `decimal` | `crates/wang-core/stdlib/Decimal.wang` | `crates/wang-core/stdlib/tests/Decimal.test.wang` | 5 passed, 0 skipped, 0 failed | [decimal.md](./decimal.md) |
| `bigint` | `crates/wang-core/stdlib/BigInt.wang` | `crates/wang-core/stdlib/tests/BigInt.test.wang` | 6 passed, 0 skipped, 0 failed | [bigint.md](./bigint.md) |
| `soa` | `crates/wang-core/stdlib/Soa.wang` | `crates/wang-core/stdlib/tests/Soa.test.wang` | 16 passed, 0 skipped, 0 failed | [soa.md](./soa.md) |
| `soa_float` | `crates/wang-core/stdlib/SoaFloat.wang` | `crates/wang-core/stdlib/tests/SoaFloat.test.wang` | 4 passed, 0 skipped, 0 failed | [soa-float.md](./soa-float.md) |
| `binary` | `crates/wang-core/stdlib/Binary.wang` | `crates/wang-core/stdlib/tests/Binary.test.wang` | 22 passed, 0 skipped, 0 failed | [binary.md](./binary.md) |
| `binary_float` | `crates/wang-core/stdlib/BinaryFloat.wang` | `crates/wang-core/stdlib/tests/BinaryFloat.test.wang` | 8 passed, 0 skipped, 0 failed | [binary-float.md](./binary-float.md) |
| `framing` | `crates/wang-core/stdlib/Framing.wang` | `crates/wang-core/stdlib/tests/Framing.test.wang` | 14 passed, 0 skipped, 0 failed | [framing.md](./framing.md) |
| `datetime` | `crates/wang-core/stdlib/DateTime.wang` | `crates/wang-core/stdlib/tests/DateTime.test.wang` | 19 passed, 0 skipped, 0 failed | [datetime.md](./datetime.md) |
| `cron` | `crates/wang-core/stdlib/Cron.wang` | `crates/wang-core/stdlib/tests/Cron.test.wang` | 13 passed, 0 skipped, 0 failed | [cron.md](./cron.md) |
| `cli` | `crates/wang-core/stdlib/Cli.wang` | `crates/wang-core/stdlib/tests/Cli.test.wang` | 17 passed, 0 skipped, 0 failed | [cli.md](./cli.md) |
| `stopwatch` | `crates/wang-core/stdlib/Stopwatch.wang` | `crates/wang-core/stdlib/tests/Stopwatch.test.wang` | 9 passed, 0 skipped, 0 failed | [stopwatch.md](./stopwatch.md) |
| `fs` | `crates/wang-core/stdlib/Fs.wang` | `crates/wang-core/stdlib/tests/Fs.test.wang` | 22 passed, 0 skipped, 0 failed | [fs.md](./fs.md) |
| `io` | `crates/wang-core/stdlib/Io.wang` | `crates/wang-core/stdlib/tests/Io.test.wang` | 12 passed, 0 skipped, 0 failed | [io.md](./io.md) |
| `os` | `crates/wang-core/stdlib/Os.wang` | `crates/wang-core/stdlib/tests/Os.test.wang` | 12 passed, 0 skipped, 0 failed | [os.md](./os.md) |
| `sync` | `crates/wang-core/stdlib/Sync.wang` | `crates/wang-core/stdlib/tests/Sync.test.wang` | 11 passed, 0 skipped, 0 failed | [sync.md](./sync.md) |
| `server` | `crates/wang-core/stdlib/Server.wang` | `crates/wang-core/stdlib/tests/Server.test.wang` | 10 passed, 0 skipped, 0 failed | [server.md](./server.md) |
| `png` | `crates/wang-core/stdlib/Png.wang` | `crates/wang-core/stdlib/tests/Png.test.wang` | 8 passed, 0 skipped, 0 failed | [png.md](./png.md) |
| `minstd` | `crates/wang-core/stdlib/MinStd.wang` | `crates/wang-core/stdlib/tests/MinStd.test.wang` | 10 passed, 0 skipped, 0 failed | [minstd.md](./minstd.md) |
| `hit2d` | `crates/wang-core/stdlib/Hit2D.wang` | `crates/wang-core/stdlib/tests/Hit2D.test.wang` | 12 passed, 0 skipped, 0 failed | [hit2d.md](./hit2d.md) |
| `wav` | `crates/wang-core/stdlib/Wav.wang` | `crates/wang-core/stdlib/tests/Wav.test.wang` | 13 passed, 0 skipped, 0 failed | [wav.md](./wav.md) |

## 边界与证据说明

- 逐包 VM 计数来自上表测试文件的独立 `wang test <file> --strict -q`；全量 native 结果覆盖 `crates/wang-core/stdlib/tests` 全部 67 个测试文件（含上表 34 个直接测试及共享原生回归）。
- WBC：内置包源码经同一 `CheckedProject → 三后端` 路径；WBC 运行时相关原语（字符串/列表/JSON/YAML/字节/时间/网络/并发等）由 `crates/wang-cli/tests/wbc_*` 与 `wbc_examples_corpus` 对拍覆盖；纯 Wang 算法包共享同一 WBC 源码与已覆盖的标量/字符串/容器原语。
- 平台屏蔽/桥接矩阵见 [platform-capabilities.md](platform-capabilities.md)；模块/宿主策略拒绝路径由 `capability_*`、`host_policy_admission` 与归档能力准入回归覆盖。
- 本表是逐项审计证据索引，不把单平台/单后端结果外推为未执行的平台验证。
