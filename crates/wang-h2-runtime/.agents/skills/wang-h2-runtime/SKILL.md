---
name: wang-h2-runtime
description: Build, extend, or integrate Wang's isolated native HTTP/2 h2c proof. Use for exact bounded feed/drain, multiplex streams, flow credit, metadata, trailer/reset/GOAWAY or independent actual Go H2C validation.
---

# H2 runtime proof skill

Read crate README and ABI header first; it defines exact limits, return codes and residual unsupported behavior. Use mature h2 pinned Cargo.lock, not a homemade HTTP/2 parser or existing wang-grpc unary HPACK as a generic proxy. This crate is isolated from the root Cargo workspace and linked only through the explicit native Linux x64 musl opt-in; read docs/native-h2.md.

- Caller owns numeric fixed socket and raw windows; library only processes bytes. One owner per session, no Tokio runtime/background thread. Maximum8 sessions,8 streams,128 lifetime,64KiB raw windows,16KiB header/data,32 events/128KiB queue.
- Use `wang_h2_drive`, `feed/drain`, then drain events; raw input/outputs and metadata never hold caller pointers. DATA credit released only by exact consumed bytes from a popped event; reset invalidates stale delivery, do not reuse stream IDs or replay unknown outcome.
- Header/event byte layouts and status bits are in README/header. Opt-in H2NextEventWithEnd code1 for initial REQUEST/RESPONSE semantic end (no DATA/trailers), old event code0 preserved. Forward terminal HEADERS with end=true, do not duplicate trailing END frame. On failed/closed, stop admission and abort affected incomplete work; advisory input bit cannot authorize feed when closed. H2C only, no TLS/ALPN/HTTP3/public deployment. GOAWAY local request server-only.
- Actual verification: `bash run-proof.sh --mac` for unit tests and independent Go H2C socket proof, `--linux` for cached Kiri x64 static direct ELF LLD musl cross proof. `--all` only when full freeze warranted. Use bounded offline builds, coordinate other Kiri workers, no GitHub Actions or new downloads. Clean owned scratch; keep unrelated reusable caches.
- Checked owner windows and native actual Go peer fixture are verified; next implement Wang-owned proxy route policy and exact downstream/upstream stream mapping. Core owner must coordinate before any shared source changes. Don't claim proxy HTTP/2 or production until that gate passes. Record exact source/lock/ELF and fixture results; failed/unverified scope remains open.
