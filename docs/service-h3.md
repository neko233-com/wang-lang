# Wang 服务模式的 HTTP/3 和 QUIC

`wang run --service Main.wang` 在可信源码 VM 中启用这些接口。它们都收一个 JSON 值，失败返回 null。监听只接受带端口的 IP 地址，端口 0 由系统分配。证书链和私钥使用 PEM 文件，TCP 与 UDP 分别配置。部署时给进程最小的文件读取权限，客户端的证书域名或 IP 必须匹配证书 SAN。HTTP/3 使用 UDP、TLS 1.3 与 ALPN `h3`，不能通过只转发 TCP 的代理直达。

## HTTP/3

```wang
fn main() {
    const config = Json.Parse(r#"{"address":"127.0.0.1:6882","cert":"tls/chain.pem","key":"tls/server.pem","maxConnections":128,"maxStreams":64,"timeoutMs":30000}"#);
    const port = Sys.Http3Listen(config).AsI64();
    Assert(port > 0);
    const request = Sys.Http3Accept(Json.FromI64(10000));
    if (Json.Type(request) != "null") {
        const result = Json.Parse(r#"{"status":200,"headers":{"Content-Type":"text/plain"},"text":"hello","compress":true}"#);
        Json.Set(result, "rid", Json.Get(request, "rid"));
        Assert(Json.AsBool(Sys.HttpReply(result)));
    }
    Sys.Http3Close(Json.Object());
}
```

- `Sys.Http3Listen` 返回绑定的端口。成功换绑会关闭原监听及其连接。当前进程可以同时保留一个 H3 监听和一个原生 QUIC 监听。为二者选择不同的 UDP 地址或端口。
- `Sys.Http3Accept` 接收等待毫秒数，返回 `rid`、`protocol`、`peer`、`method`、`headers`、`path`、`query`、`length`。无 HTTP/1 监听时也可使用 `Sys.HttpAccept`，并存时请分别接收。应用可用 Wang 任务处理多个已接收的请求。
- `Sys.HttpBody` 读取一次 JSON 正文，调用者传入 `rid` 和字节上限 `limit`，最大 16 MiB。与 `Sys.HttpForm` 二选一。multipart 必须给出 Content-Length，单请求上限 1 GiB，延用原来的 `dir`、`type`、`maxBytes` 和 `maxFiles`。只在授权和目录验证后接收文件。
- `Sys.HttpReply` 沿用 `rid`、`status`、`headers`、`text` 或 `file`、`range`、`compress` 或 `gzip`。同一个请求只能回复一次。文件按 64 KiB 分块发送。Range 和压缩行为与 HTTP/1 共用。无效和过期句柄返回 null。
- `Net.HttpFetch` 请求使用 HTTPS URL、`proto:"3"`、`timeoutMs` 和可选 `caPem`（受信 CA 的 PEM 文本）。响应 `Version` 为 `HTTP/3`。测试证书只能用于测试环境。关闭服务使用 `Sys.Http3Close(Json.Object())`。

## 原生 QUIC 双向流

- `Sys.QuicListen` 监听参数同上，另接受 `alpn`，默认 `wang/1`。保留 `h3` 给 HTTP/3。
- `Sys.QuicAccept` 收到对端开启并发送数据的双向流，返回 `sid`、`connection` 和 `peer`。同一连接可发起多个独立流。标识只在当前进程内有效。
- `Sys.QuicRead` 使用 `{"sid":123,"limit":65536}`，读取最多 1 MiB，得到 `{"base64":"QQBC","eof":false}`。这是字节流，短读正常，必须按协议帧或 EOF 继续读取。
- `Sys.QuicWrite` 使用 `{"sid":123,"base64":"QQBC"}`。使用无填充 URL-safe Base64，每次解码后最多 1 MiB。读取和写入可并行。写完调用 `Sys.QuicClose`，传入含 `sid` 的对象并结束该流。关闭整个监听使用 `Sys.QuicShutdown(Json.Object())`。
- `Sys.QuicExchange` 发送一次请求并读到响应 EOF。传入 `address`、`serverName`、`caPem`、`alpn`、`base64`、`limit` 和 `timeoutMs`，返回响应的 `base64`。

[Wang 回环示例](../tests/ServiceHttp3.wang) 读取当前目录的 `config.json`。提供上面示例的证书链和私钥路径，把地址设成 `127.0.0.1:0`，并把测试 CA 的 PEM 文本放入 `caPem`。服务端证书需包含 localhost 和 127.0.0.1 的 SAN。证书和配置只保留在本机。

## 限额与复验

每个监听默认允许 128 个连接，最多 4096 个。所有连接共用 64 个并发处理名额，最多 1024 个。握手最多 10 秒，空闲及单次操作默认 30 秒，可配置为 100 到 300000 毫秒。满载时拒绝连接或重置新流，队列已满或超时返回 null。两个协议共用固定的 2 个 Tokio 网络工作线程，文件与压缩交给最多 4 个阻塞工作线程。不会为每条连接启动单独的操作系统线程。

运行 `cargo test --locked -j 2 -p wang-core --lib -- service::h3::tests`，回环测试复用仓库现有的 localhost 证书。测试包含不信任的 CA、ALPN 冲突、并行请求、带查询参数的 POST、压缩、Range、multipart、长度限制和 QUIC 二进制分块读写。
