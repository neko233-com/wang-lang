# Maintained upstream Cranelift patch

The root Cargo patch uses exactly two vendored crates at upstream
0.138.1. Do not edit their source without updating the reviewed patch
and source manifest. To refresh, start from exact official original
crate archives (see provenance checksums), extract regular files only
and apply the small reviewed diff, verify exact per-file manifest.
Retain original LICENSE and notices. Never read or modify the user's
Cargo cache as a source patch method.

The max_final_frame_log2 setting defaults to zero. Only a qualified
stock Windows ARM64 compiler path may request 9 (512 bytes full final
frame), before out-of-line stack probing. A separate machine-code
unwind verifier remains mandatory and rejects unqualified frame shapes.
No target is promoted by this source dependency patch.

Acceptance: current pinned upstream source/patch manifest; exact offline
Cargo.lock path-only two row changes and all other identities unchanged;
actual small32/large8192/automatic late-spill refusal and COFF unwind
fixture; default-zero Mac arm64, Linux x64, Windows x64 codegen
equivalence and affected core tests. Physical target-specific provider
qualification is independent. See public release gates.
