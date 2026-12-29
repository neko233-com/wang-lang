# Combined native TLS/H2 runtime

One opt-in static Rust archive using existing bounded mature rustls and h2 adapters, rather than linking duplicate independent Rust staticlibs. Exact pinned Cargo.lock, no root workspace membership or default dependency, no sockets or runtime thread. See [native integration](../../docs/native-h2-tls.md). TLS1.3 exact ALPN h2, explicit HTTPS pseudo-scheme mode; separate default HTTP1 TLS and H2C remain. No public gateway or HTTP3 claim.

Build offline (Linux x64 musl) and run actual independent Go TLS/H2 peer:

```bash
bash crates/wang-h2-tls-runtime/run-proof.sh /absolute/path/to/wang
```

The fixture is scoped, no real traffic, no downloads or credential reuse, one Kiri 1CPU / 256MiB / 45-second CPU/time cap; disposable cert/key files and owned scratch removed. The Wang native source fixture and Go peer test are committed, not binaries or keys.

中文：单一组合静态归档，通过成熟 rustls/h2 组合，实现 Linux x64 musl 可选 AOT；严格 TLS1.3、ALPN h2、证书及主机名验证，HTTPS 伪首部单独模式。默认 HTTP1 TLS/H2C 不变，无公网、H3 或性能承诺。
