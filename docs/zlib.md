# zlib：单流有界 RFC 1950/1951 解码

`import zlib;` 是纯 Wang 的有界单流 zlib（RFC 1950 包装 + RFC 1951 DEFLATE 块）解码器，不用宿主压缩库、不保留全局状态。依赖内置 `binary` 与 `checksum`。

## 接口

| API | 说明 |
|---|---|
| `zlib.decode_window(data, offset, length, max_input, max_output, max_work) -> Decoded` | 解压给定窗口中的恰好一个完整 zlib 流；`Decoded` 字段 `ok: bool, code: string, data: bytes`。成功时 `data` 为独立解压结果，失败时为空且保留错误码 |
| `zlib.DecodePrefix(data, offset, length, max_input, max_output, max_work) -> Prefix` | 解码一个流前缀并报告已消费字节/剩余工作预算；`Prefix` 字段 `ok, code, data, consumed, remaining` |

## 边界与拒绝

- 支持存储块、固定 Huffman 与动态 Huffman；限制窗口回溯距离到 32 KiB，按声明长度与输入边界拒绝截断/非法码。
- 拒绝不支持的字典（`unsupported_dictionary`）、保留块/长度码（`reserved_block`/`reserved_length_code`/`reserved_distance_code`）、非法存储长度、非法 Huffman 重复、校验和不匹配（`checksum_mismatch`）、尾随数据（`trailing_deflate`）。
- `max_input`、`max_output`、`max_work` 是独立硬上限；越界返回 `input_limit`/`output_limit`/`work_limit`，不返回部分输出。窗口参数越界返回 `invalid_window`。
- 只解压单个 zlib 成员；不自动拼接多成员、不猜测字典、不调用宿主编解码。

## 示例

```wang
import zlib;

fn main() {
    const wire = Crypto.HexDecodeBytes("7801010500faff004100ff4203490183");
    const out = zlib.decode_window(wire, 0, wire.Len(), wire.Len(), 5, 100000);
    Assert(out.ok);
    AssertEq(Crypto.HexEncode(out.data), "004100ff42");
    Io.Println("zlib ok");
}
```

回归：`crates/wang-core/stdlib/tests/Zlib.test.wang`（VM 严格套件），覆盖存储/固定/动态块、最大距离与窗口上限、校验和/边界拒绝和工作/输出预算；模块策略可由 profile 显式拒绝 `zlib` 依赖。WBC/原生后端共用同一 Wang 源码与宿主原语。
