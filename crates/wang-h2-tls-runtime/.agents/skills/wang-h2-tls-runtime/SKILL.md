---
name: wang-h2-tls-runtime
description: Work on exact opt-in combined Wang static TLS1.3 ALPN H2 and bounded independent native peer verification.
---

# Combined TLS/H2 runtime

Read [README](../../../README.md) and repository `docs/native-h2-tls.md`. This is one isolated static archive with one Rust dependency graph; no root workspace/default link. Do not concatenate two independent static libs or accept broad ALPN negotiation/fallback.

- Use `Net.TlsH2ClientConfig(ca)` or `Net.TlsH2ServerConfig(cert,key)`, same validated TLS Feed/Drain/Read/Write/status/close as native TLS. TLS1.3 only, exact ALPN h2 required, client CA/name verification required; explicit H2 HTTPS mode `Net.H2OpenForHttps(server)` checks scheme but does **not** establish trust. Never feed/drain H2 application bytes before authenticated TLS status, authenticate EOF/close_notify, no plaintext or HTTP1 fallback.
- Both imports (or either secure config/HTTPS mode import) resolve only `WANG_H2_TLS_STATIC_ARCHIVE` + `WANG_H2_TLS_UNWIND_ARCHIVE`. Target Linux x64 musl only; ordinary and standalone H2C/TLS default unchanged. Use typed byte windows and actual credit release; no replay, no arbitrary endpoint.
- `bash crates/wang-h2-tls-runtime/run-proof.sh /absolute/compiler` uses cached offline Cargo and one isolated bounded Kiri Ubuntu x64 gate, disposable local keys, exact Go H2 client and origin. No secrets, network, downloads, or Actions. Coordinate Kiri lane, clean owned scratch. Source fixture actual two roles, held/fast multiplex and 256KiB, trailers/RST/GOAWAY, wrong CA/name/ALPN/no ALPN and unsafe scheme. Do not claim gateway TLS H2, HTTP3, public security, cross-platform or throughput before actual independent acceptance.
