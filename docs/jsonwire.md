# jsonwire：受限 JSON 字节线格式扫描

`import JsonWire;` 是纯 Wang 的字节接口，用于网络/日志/配置边界上的有界 JSON 词法与整数窗口读取；它不构建 JSON DOM、不做重复键消解，也不替代标准 `Json` 值 API。依赖内置 `Utf8`。

## 接口

| API | 参数 | 结果/说明 |
|---|---|---|
| `JsonWire.scan_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_depth: int32, max_tokens: int32` | 返回 `Scan { ok, code, at, data, tokens }`；只扫描给定窗口，保留有序 `Token { kind, start, end }` 原始字节区间（`start/end` 相对窗口/数据） |
| `JsonWire.scan_unique_keys_window` | 扫描窗口参数同上，另有 `max_object_keys: int32` | 完整扫描后按每个对象的解码键检查重复和预算，成功仍返回保留原始字节/顺序的 `Scan` |
| `JsonWire.read_i64_window` | `data: bytes, offset: int32, length: int32` | 返回 `Integer { ok, code, value }`；只接受一个规范十进制 `int64`（可带 `-`/`+` 前后分隔检查由窗口决定），按精确数学值检查范围 |
| `JsonWire.read_u64_window` | `data: bytes, offset: int32, length: int32` | 返回 `UnsignedInteger { ok, code, value: uint64 }`；无符号十进制窗口，精确支持 0 至 18446744073709551615 |
| `JsonWire.decode_string_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_output: int32` | 返回 `DecodedString { ok, code, at, data }`；只接受恰好一个带引号 JSON 字符串并解码转义，输出为独立字节 |
| `JsonWire.quote_string_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_output: int32` | 返回 `EncodedJson { ok, code, at, data }`；输出 JSON 字符串转义后的独立字节 |
| `JsonWire.quote_string_into` | `var dst: bytes, offset: int32, capacity: int32, data: bytes, start: int32, length: int32, max_input: int32, max_output: int32` | 返回 `QuoteWrite { ok, code, at, written }`；目标独占、来源独立，失败保持目标不变 |
| `JsonWire.quote_string_in_place` | `var buffer: bytes, offset: int32, capacity: int32, start: int32, length: int32, max_input: int32, max_output: int32` | 对单一独占缓冲区内可能重叠的窗口执行编码；写前仅复制有界输入窗口一次，失败不修改缓冲 |
| `JsonWire.compact_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_depth: int32, max_tokens: int32, max_output: int32` | 返回 `EncodedJson`；只删除词法单元外的空白，保持数字、转义、键顺序和重复键原始拼写，不交付部分输出 |

## 边界与拒绝

- 所有扫描/解码都受输入窗口、深度、token 数和输出预算限制；失败返回 `ok: false` 与稳定 `code`/`at`，不返回部分有效数据。
- 唯一键模式独立于原始扫描：每个对象最多 0–4096 个键，由调用方设置；嵌套对象和数组中各对象的键集独立。按解码后的 UTF-8 字符串精确相等（不做大小写折叠或 Unicode 归一化），转义别名同样算重复。先检查完整 JSON 语法，再拒绝重复键（`duplicate_key`）或每对象键预算（`object_key_limit`），位置为第二次键或首个超预算键的引号字节索引，相对输入窗口。失败不返回部分 token 或缓冲区。
- 字符串解码严格校验 UTF-8、转义与代理对；非法控制字符、未配对代理项、无效转义、截断和尾随输入显式拒绝。
- `read_i64_window` 只接受规范整数拼写；`-9223372036854775808` 与 `9223372036854775807` 可还原，越界报 `integer_range`/`integer_width`，小数/指数/前导零/显式 `+` 报 `invalid_integer`。
- `read_u64_window` 保留超过 IEEE 754 及有符号 64 位范围的 ID；拒绝任何正负号、前导零、小数与指数。先验证全部有界数字字符，再检查数值范围；失败时 value 为 0，不返回截断值。
- 数字扫描保留原始 lexeme（包括大数、负零、指数写法）；不把数字转换为浮点。

## 示例

```wang
import JsonWire;

fn main() {
    const wire = b"{\"z\":184467440737095516160}";
    const scan = JsonWire.scan_window(wire, 0, wire.Len(), wire.Len(), 2, 8);
    Assert(scan.ok);
    AssertEq(scan.tokens.Get(1).kind, "key");
    const n = JsonWire.read_i64_window(b"x-42y", 1, 3);
    Assert(n.ok);
    AssertEq(n.value, -42);
    Io.Println("jsonwire ok");
}
```

回归：`crates/wang-core/stdlib/tests/JsonWire.test.wang`（VM 严格套件），覆盖顺序/重复键原文保留、深度/token/窗口上限、UTF-8/代理对拒绝与 int64 / uint64 边界。WBC/原生后端共用同一 Wang 源码与宿主原语。2026-12-29：内置包实际 VM 与 macOS native 各 16/16 通过（包括 uint64 与唯一键模式）；本轮未单独验证 WBC 或其他平台。

## Strict bounded log pages (NDJSON)

`scan_log_lines_window(data, offset, length, max_input, max_line_bytes, max_records, max_depth, max_tokens, max_object_keys) -> LogLineScan` indexes a caller-owned byte window containing complete JSON object log records. It performs no filesystem read, DOM conversion, timestamp guessing or float conversion. Each successful `LogLineRecord` contains its 1-based line, half-open byte span relative to the copied page (excluding the LF or CRLF terminator), and token count. The returned page is an independent byte snapshot, and the aggregate token count spans all records.

- Every record must end in LF or CRLF; bare CR inside a record, blank lines, non-object JSON, malformed JSON and a torn final record are refused. In particular, a final valid-looking object without its newline is still `unterminated_line`, not a published record.
- `max_input` bounds the whole window before copying. `max_line_bytes` bounds raw bytes before LF, including optional CR. `max_records` is 0–65,536, `max_depth` is 0–256 and `max_tokens` caps the sum of all record tokens. Each object's decoded-key limit is 0–4,096 and the scanner rejects escaped duplicate-key aliases by the same strict policy as `scan_unique_keys_window`.
- On refusal, `ok=false`, `code` identifies the error, `at` is the offending byte offset relative to the page (or -1 for invalid admission), and `line` is 1-based (0 for page-level admission). No partial data, records or token count are returned. Errors include `invalid_limit`, `invalid_window`, `input_limit`, `line_limit`, `record_limit`, `unterminated_line`, `empty_line`, `embedded_carriage_return`, `expected_object`, and the underlying strict JSON/duplicate/key/depth/token errors.
- Caller-controlled streaming must keep an unfinished trailing fragment separately and submit only complete newline-delimited pages; the scanner does not retain a partial tail or load a whole log file. It is a bounded record index, not evidence of durable logger flush or OS-level log delivery.

2026-12-29 scoped receipt: the embedded `JsonWire.test.wang` passed source VM and macOS native 18/18 each. A separate actual structured logger file consumer passed 1/1 in each mode using `fs.read_byte_buf_limited`; the CLI integration passed source VM, executable WBC archive and native with real JSON logger output, raw record indexing and torn final-line refusal. All fixtures were disposable and no real application logs were read. This does not establish logger filesystem durability or other platform execution.

### Exclusive writer ownership receipt

The corrected standard-library cohort (`CsvBytes`, `Decimal`, `JsonWire`,
`Uri`, `Utf8`) uses canonical imports and explicit ownership. The exact Stock0
Mac arm64 compiler `138392bb11927d9037cab651cb7a2bd99eb59f09dc63cb1fcfa288c863dd7c64`
checked all five complete test files with zero ownership errors and ran the
12 affected cases in source VM, WBC and native, 12/12 each.
`JsonWireAliasNegative.wang.txt` rejects duplicate destination/source owner
with `E_VAR_EXCLUSIVE`. The private measurement helper reuses the detached
receipt internally as a candidate count only (never a completed write);
its final equivalent local source ran 2/2 quote cases in all three lanes.
The final embedded stock0 compiler
`8acd3c126e81a8e58906d514225b50c7be0bf4cc15e28a9f90a7b71a03c42656`
checked the complete JsonWire test file with zero ownership errors, ran the
two affected source VM quote cases 2/2, retained the exact alias refusal,
and inventoried 36 built-ins / 1,359 declarations without a new helper type.
These are targeted receipts, not a broad cross-platform release gate.
