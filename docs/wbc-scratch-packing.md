# WBC1 typed scratch-window packing

The compact eight-byte WBC1 instruction still has three eight-bit register operands; a method still has at most 256 physical registers. This change removes avoidable compiler pressure, not the encoded ABI limit.

The lowerer interns complete scratch type vectors, then deterministically packs compatible vectors by longest-first order, minimal occupied extent, minimal prefix movement, then smallest offset. Shared cells must have exactly the same `RegType`; conflicting types are disjoint. `RecordSetLane` writes its builtin result into the first scratch slot, so its complete pattern is exclusive from other shapes (identical original-pattern reuse is retained). Every normal call initializes the entire argument region before executing. Missing scratch windows fail closed; all physical counts and one-past-end positions are checked before narrowing. The verifier and runtime are unchanged; there is no new register opcode, wire version or type erasure.

Focused `wang-core` actual archive proof (Mac arm64): `wbc_scratch_pressure` 2/2. Three real methods use runtime-derived `Bytes` seed, with 242/243/244 simultaneously live scalar locals and exact final sum. Previous compiler SHA-256 `7611688e9ffe1d0a3894ece1fc930717efbc8dca1558373a2e126e4b08966703` emitted 256 registers at 242 and refused 243 with `TooManyRegisters(257)`. Current verified archive methods use 254/255/256 physical slots respectively; decoded WANGWBC1 re-encodes byte-identically, actual registry execution checks expected output, and overlapping Bytes.Get/Set patterns share their exact typed prefix while the conflicting allocation pattern stays separate. At 245 live locals the actual method remains unsupported with `TooManyRegisters(257)` rather than wrapping or falling back. A separate branch fixture executes both paths (7/8), preserving typed register merges.

This is a compact-format admission gain; it does not claim unrestricted writes, methods, argument arity, wide register format, full language parity, or a throughput improvement. The wider-format/verifier working-set change remains a separate design.

Actual grouped compile: Wang CLI SHA-256 `bb5e5e1f3bf927f0a8bf05068a591a367f4dfdd5088060a6f0492f571823e57e`; this combined build also contains separate completion work not included in this source stage. Focused scratch unit tests 3/3 and integration 2/2 passed under CWANG=0. No full test or other platform signoff.


## Checked lexical scalar spill slots

The next compiler boundary was earlier than scratch packing: the old checked
IR assigned an eight-bit physical register to every live lexical local. A
valid function with 257 or 512 live scalar values could therefore fail before
bytecode emission. The current compiler selects a spill plan before assigning
those registers, bounding the number of physical temporaries independently
from the number of admitted lexical scalar slots. The selection threshold is
an optimization trigger, not a new source-language arity limit.

This is a deliberately bounded, forward-control-flow subset of synchronous
ordinary WBC functions whose local storage is scalar. The source and IR
checks preserve the exact scalar kind, source evaluation order, branch
definite assignment, compound assignment and lexical retirement. WBC opcodes
125–127 (load/store/clear) use a checked slot index and exact physical
I32/I64/F64 carrier; language Bool uses the existing I64 carrier. The archive
has one recomputed section 39 layout marker for affected methods. Loader proof
rejects inconsistent types, out-of-bounds and noncontiguous layouts,
uninitialized loads or clears, invalid CFG edges, absent/mismatched markers,
and unsupported effects. A raw embedding host cannot confer authority by
merely claiming a layout; the loaded image supplies the independently verified
layout, and a foreign raw call is refused before host effects. Native WBC
slab lowering and cooperative/parked activation of spill-bearing methods are
not silently admitted.

The resident slot budget is 1 MiB per active checked frame, with checked
32-byte conservative slot charge and an actual runtime carrier allocation
check. The verifier also bounds proof rows/work and archive layout metadata;
the existing call depth bound remains. No reference, owner, pointer, task
snapshot, async/resume, handler or backward-loop spill support is claimed.
The compact instruction's register operand width and unrelated >256 physical
register pressure (such as simultaneous reference operands) are not removed.
A wide/sparse register/verifier design remains separate.

Actual Mac arm64 stock0 CLI SHA-256
`138392bb11927d9037cab651cb7a2bd99eb59f09dc63cb1fcfa288c863dd7c64`:
the exact earlier red Lexical257 and Lexical512 sources (SHA-256
`21a261b938360e84830984a9e549e41530c8d67aa1fde05aed75a6b41aa72e7a` and
`ec7ef2e42626a078bba1a154c491a9094180325cb73e094ab7b69a8013eb54a3`)
both check with zero ownership diagnostics, execute source VM 1/1 and WBC
1/1, with zero unsupported/skipped. The independent actual archive test
`wbc_scalar_spill` 4/4 reports 257 live locals using 9 physical registers and
260 typed slots, and 512 live locals using 9 physical registers and 515 typed
slots, preserving runtime-seeded signed wrapping arithmetic and both branches.
Mixed I32/Bool/binary64 spills preserve the exact bits of negative zero;
malformed-layout and raw false-authority cases reject before effects. Adjacent
scratch packing 2/2, WBC class move 3/3 and sequential range pair reuse 1/1 also
passed. These are focused bounded real tests, not a large-memory workload,
throughput benchmark, full release or cross-platform signoff.

The same source wave subsequently changed only an internal JsonWire measurement helper to avoid exporting an unintended nominal API and rebuilt the CLI as SHA-256 `8acd3c126e81a8e58906d514225b50c7be0bf4cc15e28a9f90a7b71a03c42656`. No spill implementation or pressure fixture changed; the preceding affected-backend evidence is retained rather than repeating the same tests.
