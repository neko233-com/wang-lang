# Wang 服务归档与压缩

`Sys.ServiceArchive(request)` 接收一个 JSON 对象。仅受信任的源码服务使用 `wang run --service` 开启。普通运行会得到 `E_MODULE_DENIED`。服务按当前系统账号权限操作文件，失败返回 `null`。使用受控的输入文件与输出父目录，勿把客户端给出的主机路径直接转给此接口。

## 打包两个文件

```wang
fn main() {
    const q = Json.Parse(r#"{"op":"pack","format":"tar.gz","output":"mix.tgz","files":[{"name":"voice/a.wav","path":"a.wav"},{"name":"units/b.wav","path":"b.wav"}],"maxBytes":2147483648,"maxEntries":50}"#);
    const result = Sys.ServiceArchive(q);
    Assert(Json.Type(result) != "null");
    Io.Println(Json.Stringify(result));
}
```

## 操作与参数

| 格式 | `op=pack` | `op=unpack` | `op=list` |
| --- | --- | --- | --- |
| `tar`、`tar.gz` 或 `tgz`、`zip` | `files` 中每项都有归档名 `name` 和源文件 `path`，`output` 为新文件 | `input` 为归档，`output` 为新目录 | 读取 `input` 并逐项校验 |
| `gzip` 或 `gz`、`brotli` 或 `br` | `input` 为单文件，`output` 为新文件 | `input` 为压缩流，`output` 为新文件 | 解码 `input` 以计算原始长度 |

`format` 必填，扩展名不影响编解码器。ZIP 默认用 Deflate 写入，支持读取 Stored 和 Deflate，含普通单盘 ZIP64。压缩流、解码和文件复制按块进行，不把整个文件存入内存。返回的 `format` 是规范格式名，`bytes` 是未压缩字节总数，`count` 是项数，`items` 给出各项的 `name`、`size` 和 `directory`。单文件流使用占位名称 `data`。列表操作会读取并校验数据流，不会落盘。

```json
{"op":"list","format":"tgz","input":"mix.tgz"}
```

```json
{"op":"unpack","format":"tgz","input":"mix.tgz","output":"restored","maxBytes":2147483648}
```

```json
{"op":"pack","format":"br","input":"voice.json","output":"voice.json.br"}
```

## 限额和边界

- `maxBytes` 默认为 536870912，必须是 1 到 9223372036854775807 的整数。限制未压缩字节总数，也限制打包后文件的大小。为压缩头和填充保留余量。解压时同时校验声明大小和实际字节数。
- `maxEntries` 默认为 4096，最大为 65535。归档名最多 1024 个 UTF-8 字节，最多 64 段。ZIP 中央目录与 tar 扩展头分别限制为 16 MiB，单个 tar 扩展头最多 64 KiB。
- 仅接受普通文件和目录成员。拒绝绝对名称、父路径、驱动器前缀、反斜杠、保留设备名、文件与子目录冲突、重复名称及仅大小写不同的同名目标。拒绝归档链接、特殊文件、加密 ZIP、稀疏 tar 与分卷。只还原文件内容和目录，不恢复权限、时间及所有者。
- 主机输入路径不能指向链接，输出父目录须已存在，不能使用父级跳转或链接路径。请选择服务独占且不允许不受信任账号写入的目录。将内容暂存到目标父目录下的随机私有目录，成功后发布，不覆盖已有目标。单文件发布需要文件系统支持硬链接。普通失败会清理暂存目录，进程异常终止后可能残留 `.wang-archive-*`。
- 当前入口属于非 Wasm 的受信任源码 VM，不保证 WBC、原生独立程序或浏览器可用。原有 `Sys.ServiceZip` 保持原调用方式。

## 验证

```powershell
wang run --service tests/ServiceArchive.wang
cargo test --offline --locked -j 2 -p wang-core --lib service::archive::tests
```

在可信工作目录准备请求文件后，可执行 `wang run --service tests/ServiceArchive.wang -- request.json`。常规回归不传参数，覆盖八种格式名、中文路径、空文件、重复目标、输出限额和失败清理。
