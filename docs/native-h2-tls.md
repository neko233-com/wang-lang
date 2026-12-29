# Native TLS1.3 ALPN H2 / 原生 TLS HTTP/2

Exact explicit Linux x64 musl native capability only. One combined static Rust archive from [wang-h2-tls-runtime](../crates/wang-h2-tls-runtime/README.md), not two independent static libs. Pinned h2/rustls/Ring dependency graph, no default workspace or link dependency. Existing standalone TLS (HTTP/1.1 ALPN) and H2C modes remain independent with unchanged env and API.

```wang
Net.TlsH2ClientConfig(ca: bytes) -> int64
Net.TlsH2ServerConfig(cert: bytes, key: bytes) -> int64
Net.H2OpenForHttps(server: bool) -> int64
```

Use standard [TLS socket-free byte window](native-tls.md) and [H2 event/credit APIs](native-h2.md). Exact h2 ALPN required with TLS1.3, never HTTP/1.1 fallback, client validates explicit CA and server SAN/name as before. Established status only after authenticated ALPN match. HTTP mode remains exact http scheme; explicit H2 HTTPS mode only accepts https scheme and rejects cleartext pseudo-scheme. **H2OpenForHttps is a scheme mode, not a TLS authentication claim.** Caller must establish correct TLS transport and withhold all H2 bytes until verified established status, retain partial TLS/H2 windows, distinguish authenticated close_notify from raw EOF, and return DATA credit only after actual consumption. No background threads or arbitrary destinations. No automatic retry/replay.

If both runtime imports are present, or either secure constructor/scheme symbol is imported, linker requires only the explicit trusted combined archive and unwind:
```sh
export WANG_H2_TLS_STATIC_ARCHIVE=/trusted/path/libwang_h2_tls_static.a
export WANG_H2_TLS_UNWIND_ARCHIVE="$(rustc --print target-libdir --target x86_64-unknown-linux-musl)/self-contained/libunwind.a"
```
Standalone archive envs are not substituted or concatenated. Both C shims are placed before the single shared Rust archive; link requires combined archive version identity. Ordinary programs ignore all archive envs. Non-native/unsupported targets fail closed, no silent mode substitution.

## Actual bounded proof

```sh
bash crates/wang-h2-tls-runtime/run-proof.sh /absolute/path/to/wang
```

Cached offline Cargo, isolated Linux x64 Kiri Ubuntu, network none, 1 CPU/256MiB/pids64, 45s hard cap. Actual Wang native independent Go TLS1.3 H2 server/client both roles: one TCP connection, withheld receive credit while other stream completes, exact 256KiB each way, trailer/reset isolation/GOAWAY; HTTPS client rejects http pseudo-scheme without dispatch. Negative Go TLS origin wrong CA, wrong server name, HTTP1-only ALPN or missing ALPN all fail before application bytes. No timeout counted as success. First secure test fixture accidentally retained literal http for client headers; corrected fixture only and exact rerun passed. Separate real standalone HTTP/1.1 TLS byte-window/close_notify and H2C independent Go multiplex/credit/256KiB/trailer/reset/GOAWAY gates passed using own archives and invalid unused combined env. Missing combined archive (both imports, secure-only, ALPN-only), Mac native unsupported, actual VM ALPN and ordinary static with invalid unused archive verified. WBC shared builtin dispatch explicitly rejects; not separately executed. No applied H2 gateway TLS, H3, public trust audit, soak/performance, Windows or macOS native execution claim.

Receipt SHA256:
- frozen compiler `b99b08467f5a218ff687887d5ecd2bfb376b0afa0a06cdc77b0a411d9b6a3602` (built with concurrently active disjoint aligned-value source; exact transport patch and artifacts pinned)
- combined archive `edce8dee2c5b1af953b8dff7007121524adce5d3c1c25dbf765e8e4d3bd0d81c`
- static Wang ELF `27a9523c3596281ad312cbaff9d5e4468b3949b0079e1731ff580231684ad49d`, Go gate `3c0e29dce7e7869afab0dac5a9a57b7f5acc37964fc78ff9e2e20ded3693dcee`
- fixture `132011c8ae505c2c9eb6ba4285eebe7b49046e4a63468aa787ba491d655d37b0`, Go fixture `99359030ebe0a16c66c76bcbc5e30c70f4949ca39978a707b554cd98a9816c25`, Cargo.lock `54dd2f00169e7d4209316ce34223fee9b5106e02616cb4bd7a4b9ce8f7d81eae`
- standalone TLS ELF `a528bdb58d3b7d2cd5483abea2ccf62bd8c0199ed9ca4358a122e0de447c143d`, standalone H2C ELF `5cbdaaa36d031c80f1606db943c30042a5b5d31c6310693669ff6a85ee073cec`.

中文：Wang Linux x64 musl 原生组合 TLS/H2 已用独立 Go 两侧实际验证，严格 TLS1.3/ALPN h2/证书及主机验证，HTTPS 伪首部与明文模式分离。组合归档独立可选，不改变默认链接或单独协议，失败无明文回退或自动重放。尚不等于公网生产 HTTP/2 网关。
