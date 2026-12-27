## Design

- `stage.rs` gains `#[cfg(unix)] mod platform` mirroring the Windows held-directory contract: `symlink_metadata` directory checks plus opened `File` dev/ino agreement, `HeldDirectory` retaining the opened descriptor and path for `mark_remove`, and atomic no-replace rename via OS extension (`renameat2` on Linux/Android, `renamex_np` with `RENAME_EXCL` on macOS/iOS).
- `require_stage_platform` accepts `windows` or `unix`; `ExactSource::acquisition_protocol` validates an optional decimal non-zero `:port` on HTTPS host while retaining allowed hostname chars and rejecting malformed ports.
- Integration tests verify root HTTPS install/update, transitive `require` selection/update/offline get/check/run, subpackage `--install --commit` with untrusted-CA rejection and trusted install/offline reuse.
