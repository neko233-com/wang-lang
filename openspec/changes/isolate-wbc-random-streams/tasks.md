## 1. Seeded replay

- [x] 1.1 Reproduce cross-backend divergence, isolation failure and failed candidate draws in wang-core integration tests.
- [x] 1.2 Share the VM stream with WBC, stage reload state and carry worker state across suspension.
- [x] 1.3 Check focused VM, WBC, Cranelift and reload regressions. Document migration and limits.

## 2. Local evidence

The original WBC stream produced `35` on the seed-2 sample where the VM produced `11`. Both the mixed-room test and rejected initializer test failed. After the fix, the following groups passed on macOS arm64.

- `cargo test -j 2 --offline -p wang-core --test seeded_wbc_random --test seeded_vm_random --test wbc_hot_schema` (3 + 2 + 10). Covers even, odd and maximum seeds, degenerate and wide intervals, float bits, UUID consumption, source and WBC interleaving, handle release, worker isolation, rollback and commit.
- `cargo test -j 2 --offline -p wang-core --features publisher-archives --lib hybrid::vm::tests` (29). Includes the suspended worker stream and failed signed-update commit.
- `cargo test -j 2 --offline -p wang-cli --test native_random_builtins --test wbc_resumable_frames` (1 + 4). Covers range and interval semantics on VM, WBC and Cranelift without assuming a seeded native process.
- `cargo test -j 2 --offline -p wang-core --test deterministic_frame_replay --test deterministic_replay_summary` (1 + 3).
