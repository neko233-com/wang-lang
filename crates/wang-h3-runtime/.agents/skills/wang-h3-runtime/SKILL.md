---
name: wang-h3-runtime
description: Mature HTTP/3 QUIC bounded offline feasibility, exact h3 ALPN, TLS trust, flow pressure, trailers and reset on separate loopback peers.
---

# H3 feasibility

Read crate README first. This is an isolated Rust executable using cached h3/h3-quinn/quinn and rustls; not a Wang native API, C ABI, AOT adapter or gateway. Same implementation both peers, separate processes; do not call independent HTTP3 interoperability.

- One current-thread runtime per process, no spawned OS worker thread; one QUIC connection, 8 bidirectional/8 control streams, 16KiB stream/64KiB connection receive and send windows, 8KiB generated DATA chunks, 16KiB header section, 128 request fields, explicit local endpoint only. 0-RTT and datagrams disabled. Never expose a public bind, insecure certificate/name skip or ALPN fallback.
- TLS1.3 exact h3; root CA/name validation. Wait authenticated handshake before H3 request. Preserve flow pressure (upload incomplete before fast), don't use large bodies or replay. h3 send_trailers requires explicit finish. Fail on timeout; no negative test may pass via timeout.
- Run only `bash crates/wang-h3-runtime/run-proof.sh --mac` or `--linux`, offline cached dependencies, one lane at a time, no GitHub Actions/downloads/new services. Kiri 1CPU/256MiB/network none, 45s cap. Disposable certificates only; clean owned scratch/PIDs.
- Next actual work: bounded Wang-owned API and lifecycle adapter (prefer explicit caller-driven runtime/handle windows), independent implementation interop, fixed-route gateway policy, flow ownership and cancellation, security/fuzz, production pressure. No broad performance or platform claim before those gates.
