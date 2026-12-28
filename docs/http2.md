# 共享 TCP 监听器

在受信任的 `wang run --service` 进程中，`Sys.Http2Listen(config)` 与对象形式的 `Sys.HttpListen(config)` 使用相同的 TCP 监听器。返回实际端口，配置中使用端口 0 可让系统分配空闲端口。原有字符串形式的 `Sys.HttpListen(address)` 保留原有行为。

```json
{
  "address": "127.0.0.1:0",
  "cert": "config/server.pem",
  "key": "config/server-key.pem",
  "maxConnections": 128,
  "maxStreams": 64,
  "timeoutMs": 30000
}
```

- 同时提供 PEM 证书链和私钥时使用 TLS 1.3。ALPN 支持 `h2` 和 `http/1.1`。缺少其中一项或材料无效时监听失败。两项都省略时允许明文 HTTP/1.1 与直接发送 HTTP/2 连接前言的 h2c，适用于本地测试。明文不会保护认证信息。
- 上例的三个限制为默认值。连接数范围 1 到 4096，并发请求数范围 1 到 1024，超时范围 100 到 300000 毫秒。请求队列容量与并发请求上限相同。超出连接上限时断开新连接，请求队列已满时返回 503。慢客户端受握手、空闲和读写超时约束。
- `Sys.Http2Accept(timeoutMs)` 返回请求描述或空值。检查 `protocol`、`rid`、`method`、`path`、`query`、`headers`、`peer` 和 `length`。请求编号只在当前服务进程中有效。仅在没有传统 HTTP 监听器时，`Sys.HttpAccept` 可用于读取这一队列。
- `Sys.HttpBody` 与 `Sys.HttpForm` 共用一次读取机会。JSON 受调用方 limit 和 16 MiB 双重限制。multipart 需声明 Content-Length，单请求最大 1 GiB，还须配置暂存目录、文件数量与每个文件的字节上限。
- 使用 `Sys.HttpReply` 返回文本或文件。文件按客户端实际读取进度分块发送，单次最多 64 KiB，支持 Range 和 HEAD。返回 true 表示响应已交给 HTTP 层，客户端仍可能中断传输。
- `Sys.Http2Close(Json.Object())` 停止接入新连接，已接入的连接最多有 3 秒完成现有请求，若配置的超时更短则按该值排空。可在排空期间用已取得的 rid 完成回复。

实现位于 `crates/wang-core/src/service/tcp_http.rs`。HTTP/1.1、HTTP/2 与 HTTP/3 复用 Tokio 运行时，不为每条连接新建线程。可用 `cargo test --locked -j 2 -p wang-core --lib service::tcp_http::tests` 运行私有 CA 和本机回环验证。
