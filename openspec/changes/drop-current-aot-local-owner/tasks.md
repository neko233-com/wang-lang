## 1. Native local owner retirement

- [x] 1.1 Reproduce a leaked replacement and repeated release of the previous value.
- [x] 1.2 Make normal and failure cleanup read the current variable.
- [x] 1.3 Verify aliasing, weak expiry, loop and branch exits, and existing rejection proofs.

## 2. Local evidence

The original native backend failed the reassignment test in `WbcScopedOwners.test.wang` and both new lexical tests. After correcting cleanup, the new borrowed-receiver case still failed on native alone. The corrected native trace matched the VM's previous-owner, current, alias and final counts of 0, 3, 4 and 2.

- `cargo test --offline -j 2 -p wang-aot --lib -- native_case_tests:: local_strong::` passed 30 tests. Includes source and WBC execution of all three new cases, no surviving WBC handles, Cranelift cleanup on both sides of replacement, checked failure, normal exit and specialist proof refusals.
- `cargo test --offline -j 2 -p wang-core --test f2_weak_local_upgrade` passed 4 tests including rejection of mutable optional references, erased payloads and unproved task transport.
- `cargo test --offline -j 2 -p wang-cli --test wbc_resumable_frames` passed 4 tests, including cancelled and failed frames.
- After `cargo build --offline -j 2 -p wang-cli`, ran `wang test tests/AotCurrentOwner.test.wang --strict -q -j 2` and `wang test tests/WbcScopedOwners.test.wang --strict -q -j 2` on VM and with `--native`. Both files passed all three tests in each mode. Native checks for F2DirectStrongTemporaries, F2WeakReturnTemporaries, OwnedArcPair, WeakClassUpgrade, TaskResourceCleanup and RcOptionAsyncFrame passed all 11 cases. Built and ran the standalone `F2WeakLocalUpgrade.test.wang` entry with `build-bin --backend native --no-plugins`.
