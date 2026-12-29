# jsonwire：受限 JSON 字节线格式扫描

`import jsonwire;` 是纯 Wang 的字节接口，用于网络/日志/配置边界上的有界 JSON 词法与整数窗口读取；它不构建 JSON DOM、不做重复键消解，也不替代标准 `Json` 值 API。依赖内置 `utf8`。

## 接口

| API | 参数 | 结果/说明 |
|---|---|---|
| `jsonwire.scan_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_depth: int32, max_tokens: int32` | 返回 `Scan { ok, code, at, data, tokens }`；只扫描给定窗口，保留有序 `Token { kind, start, end }` 原始字节区间（`start/end` 相对窗口/数据） |
| `jsonwire.scan_unique_keys_window` | 扫描窗口参数同上，另有 `max_object_keys: int32` | 完整扫描后按每个对象的解码键检查重复和预算，成功仍返回保留原始字节/顺序的 `Scan` |
| `jsonwire.read_i64_window` | `data: bytes, offset: int32, length: int32` | 返回 `Integer { ok, code, value }`；只接受一个规范十进制 `int64`（可带 `-`/`+` 前后分隔检查由窗口决定），按精确数学值检查范围 |
| `jsonwire.read_u64_window` | `data: bytes, offset: int32, length: int32` | 返回 `UnsignedInteger { ok, code, value: uint64 }`；无符号十进制窗口，精确支持 0 至 18446744073709551615 |
| `jsonwire.decode_string_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_output: int32` | 返回 `DecodedString { ok, code, at, data }`；只接受恰好一个带引号 JSON 字符串并解码转义，输出为独立字节 |
| `jsonwire.quote_string_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_output: int32` | 返回 `EncodedJson { ok, code, at, data }`；输出 JSON 字符串转义后的独立字节 |
| `jsonwire.quote_string_into` | `dst: bytes, offset: int32, capacity: int32, data: bytes, start: int32, length: int32, max_input: int32, max_output: int32` | 返回 `QuoteWrite { ok, code, at, written }`；支持同缓冲区重叠窗口写入，失败保持目标不变 |
| `jsonwire.compact_window` | `data: bytes, offset: int32, length: int32, max_input: int32, max_depth: int32, max_tokens: int32, max_output: int32` | 返回 `EncodedJson`；只删除词法单元外的空白，保持数字、转义、键顺序和重复键原始拼写，不交付部分输出 |

## 边界与拒绝

- 所有扫描/解码都受输入窗口、深度、token 数和输出预算限制；失败返回 `ok: false` 与稳定 `code`/`at`，不返回部分有效数据。
- 唯一键模式独立于原始扫描：每个对象最多 0–4096 个键，由调用方设置；嵌套对象和数组中各对象的键集独立。按解码后的 UTF-8 字符串精确相等（不做大小写折叠或 Unicode 归一化），转义别名同样算重复。先检查完整 JSON 语法，再拒绝重复键（`duplicate_key`）或每对象键预算（`object_key_limit`），位置为第二次键或首个超预算键的引号字节索引，相对输入窗口。失败不返回部分 token 或缓冲区。
- 字符串解码严格校验 UTF-8、转义与代理对；非法控制字符、未配对代理项、无效转义、截断和尾随输入显式拒绝。
- `read_i64_window` 只接受规范整数拼写；`-9223372036854775808` 与 `9223372036854775807` 可还原，越界报 `integer_range`/`integer_width`，小数/指数/前导零/显式 `+` 报 `invalid_integer`。
- `read_u64_window` 保留超过 IEEE 754 及有符号 64 位范围的 ID；拒绝任何正负号、前导零、小数与指数。先验证全部有界数字字符，再检查数值范围；失败时 value 为 0，不返回截断值。
- 数字扫描保留原始 lexeme（包括大数、负零、指数写法）；不把数字转换为浮点。

## 示例

```wang
import jsonwire;

fn main() {
    const wire = b"{\"z\":184467440737095516160}";
    const scan = jsonwire.scan_window(wire, 0, wire.Len(), wire.Len(), 2, 8);
    Assert(scan.ok);
    AssertEq(scan.tokens.Get(1).kind, "key");
    const n = jsonwire.read_i64_window(b"x-42y", 1, 3);
    Assert(n.ok);
    AssertEq(n.value, -42);
    Io.Println("jsonwire ok");
}
```

回归：`crates/wang-core/stdlib/tests/JsonWire.test.wang`（VM 严格套件），覆盖顺序/重复键原文保留、深度/token/窗口上限、UTF-8/代理对拒绝与 int64 / uint64 边界。WBC/原生后端共用同一 Wang 源码与宿主原语。2026-12-29：内置包实际 VM 与 macOS native 各 16/16 通过（包括 uint64 与唯一键模式）；本轮未单独验证 WBC 或其他平台。
