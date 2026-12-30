# Cranelift bundled source notice

This repository includes Cranelift 0.138.1 crates cranelift-codegen and
cranelift-codegen-meta, under Apache-2.0 WITH LLVM-exception. Original
LICENSE and source notices are preserved unchanged in each crate.
Original distribution package SHA256, exact source paths/hashes and
local modifications are recorded in CRANELIFT-PROVENANCE.json.

Local change: opt-in embedder post-register-allocation final-frame bound
before prologue emission. Default zero leaves all existing targets'
behavior unchanged. No Windows ARM64 target admission is implied.

Upstream project: https://github.com/bytecodealliance/wasmtime
