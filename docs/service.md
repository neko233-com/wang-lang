# Trusted Wang services

Build the CLI from this revision with `cargo build --locked --release -p wang-cli`. Run a trusted source program with `wang run --service path/to/Main.wang`. Run the smoke fixture with `wang run --service tests/ServiceRuntime.wang`.

## Boundary

This is an explicit process-wide capability for the standalone source interpreter. Every module in the program shares it. Only run reviewed source and dependencies. These primitives perform real network, filesystem (including absolute paths outside the ordinary Wang sandbox), subprocess and database operations as the current OS identity. Use a dedicated low-privilege account. The flag cannot be combined with watch, module profiles, archive execution or workspace-member selection. Ordinary run and embedding do not enable the capability. It is not an AOT, WBC or browser/Wasm target. There is no dynamic library load or native pointer conversion at the Wang call site.

Each primitive consumes one JSON value and returns JSON. A successful command without data returns true. Operational failures return null. Absence, timeout and an invalid request handle can each return null. Validate arguments and results. Platform implementation lives in `crates/wang-core/src/service`. Application policy, SQL, configuration parsing rules and lifecycle are Wang code.

## Built-in service APIs

- [HTTP/1.1 and HTTP/2](http2.md) and [HTTP/3 and QUIC](service-h3.md) share bounded async I/O. A JSON object selects the async TCP listener. A string address retains the original HTTP/1 listener.
- Enable response negotiation with `compress: true`. It selects Brotli or gzip when the client accepts them. Range responses, encoded bodies, and `Cache-Control: no-transform` retain their bytes. Keep `gzip: true` for gzip-only compatibility.
- `Net.HttpFetch(url, options)` accepts `proto` values `1.1`, `2` or `3`. Set `caPem` for a private CA, `decompress` for transparent gzip/Brotli decoding, and `maxResponseBytes` to bound input and decoded content (64 MiB default, maximum 256 MiB). The normal HTTP/1 and HTTP/2 clients pool connections by protocol. Private roots stay request-local. HTTP/3 requires TLS and UDP, with no implicit downgrade.
- [Archive and compression](service-archive.md) and [TCP, asynchronous file I/O, sendfile and crawler policy](service-io.md) include working examples and backend limits.

## Libraries

- [wang-http](https://github.com/neko233-com/wang-http) wraps Sys.HttpListen, HttpAccept, HttpBody, HttpForm and HttpReply. Bind one address, receive one request descriptor, consume the body at most once and reply exactly once even after rejection. Request IDs are process-local. Files stream from disk. Multipart staging uses exclusively created numeric files under a trusted directory. The caller owns complete parts. The primitive cleans its incomplete writes. Terminate TLS at an upstream proxy with rate, body and connection limits.
- [wang-sqlite](https://github.com/neko233-com/wang-sqlite) uses a process-scoped connection. SqlOpen selects the database, SqlBatch runs fixed statements, SqlQuery binds scalar positional arguments, SqlMigration initializes user_version 0 inside a transaction, and SqlBackup copies a database. Use bounded pages, not a complete table as a JSON result. The runtime links bundled SQLite through rusqlite.
- [wang-service](https://github.com/neko233-com/wang-service) wraps Sys.Service primitives for environment, configuration, metadata, directory pages, notifications, subprocess invocation, archives, hashing, random values, password verification inputs, shared state and concurrency limits. A watch delivers coalesced paths, not a lossless journal. Overflow signals a full sweep. Iterate a directory cursor to completion. Exec uses a direct argument vector and a bounded stdout pipe. A process must scope its own trusted input/output paths.

The ServiceRuntime fixture checks a loopback listener, an empty queue, invalid handle/JSON and parameterized SQLite. Plain run must fail before opening a listener.
