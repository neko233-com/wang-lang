# Verification (candidate)

- `cargo test -p wang-cli --test wbc_dynamic_channel --offline`: 3/3 passed (positive scalar TryReceive casts across int widths, bool, float32 exact, string; 8 rejection cases with matching VM/WBC `cannot cast` diagnostics).
- `cargo test -p wang-cli --test wbc_net --offline`: 5/5 passed (Net.TcpSendWindow echo window; Http.Get/Http.Post/Net.HttpFetch/local server; Http.Serve VM/WBC HTTP response; WebSocket listen/error; existing loopback/helpers; run 3x stable).
- `cargo test -p wang-cli --test wbc_sys_dominance --offline`: 2/2 passed (branch dominance + all Sys.Sync primitives).
- `cargo test -p wang-aot --lib wbc_backend::tests --offline`: 9/9 passed (builtin IDs 615–618 classified `any-cast`).
- `cargo test --workspace --all-targets --offline`: passed (included in fast-check `cargo-test-all-targets`).
- `pwsh -NoProfile -File ./scripts/fast-check.ps1 -Batch`: 6/6 passed (`build/fast-check/20261227-090534.log`; stdlib 4326 passed/1 skipped, tests 52465 passed/3 skipped, examples 49 passed/1 skipped; format/cargo check/cargo test all passed).
- `pwsh -NoProfile -File ./scripts/check-capability-docs.ps1 -Wang ./target/debug/wang`: passed.
- `target/debug/wang format . --check`: 1199 file(s) checked, 0 formatted.
- Scope note: native AOT on this macOS arm64 host explicitly rejects dynamic `any` integer casts (`E_NATIVE_ANY_INT`) and `Net.TcpSendWindow` (`AOT Net.TcpSendWindow currently supports Windows x64 only`); VM/WBC parity is verified here and native AOT limits remain documented boundaries.
