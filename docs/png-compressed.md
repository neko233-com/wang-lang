# png_compressed：显式压缩 PNG 解码

`import png_compressed;` 是独立的压缩 RGBA8 PNG 解码入口；它显式依赖 `png`（容器/IHDR/CRC/IDAT 边界）、`zlib` 与 `binary`，不改变旧 `png` 包的导入闭包。旧 `png.decode_rgba8` 继续只处理存储块并明确拒绝压缩数据。

## 接口

| API | 参数 | 结果 |
|---|---|---|
| `png_compressed.decode_rgba8` | `data: bytes, offset: int32, length: int32, max_bytes: int32, max_output_bytes: int32, max_work: int64` | 返回 `png.Decoded { ok, code, width, height, data }`；成功时输出紧凑 RGBA8 像素字节 |

## 边界与拒绝

- 使用 `png.checked_idat_snapshot` 校验 PNG 签名/块/CRC/IHDR/IDAT 边界，再用 `zlib.decode_window` 解压并校验扫描线长度；支持 PNG 过滤器 0（None）、1（Sub）、2（Up）、3（Average）、4（Paeth，固定 left/above/corner tie 顺序）。
- `max_bytes`、`max_output_bytes`、`max_work` 独立限额；容器扫描、解压、过滤和像素分配均计入工作预算。负数限额报 `invalid_limit`，窗口越界 `invalid_window`，超预算 `byte_limit`/`output_limit`/`work_limit`。
- 故障不发布部分图像：损坏 zlib、非扫描线长度、非法过滤/调色/压缩方法、CRC 不匹配等返回 `ok: false`、`width/height = 0`、空 `data`，并保留稳定错误码（如 `invalid_scanline_length`/`unsupported_filter`/`checksum_mismatch`）。
- 不接受交错、非 8 位/非 RGBA 颜色类型或带透明块的额外语义；只支持显式 RGBA8 8-bit PNG 解码契约。

## 示例

```wang
import png;
import png_compressed;

fn main() {
    const src = Crypto.HexDecodeBytes("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000a49444154789c6300010000050001...");
    const out = png_compressed.decode_rgba8(src, 0, src.Len(), src.Len(), 4096, 100000);
    Assert(out.ok);
    Io.Println(out.width, out.height);
}
```

（示例中的 PNG 字节请替换为完整合法夹具。）回归：`crates/wang-core/stdlib/tests/PngCompressed.test.wang`（VM 严格套件），覆盖固定/动态 DEFLATE 的真实压缩 PNG、透明像素/过滤重建、工作预算和损坏输入拒绝；`crates/wang-core/stdlib/tests/Zlib.test.wang` 覆盖底层解压边界。模块策略可分别拒绝 `png_compressed`、其隐式 `zlib` 依赖或旧 `png`。
