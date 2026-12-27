2026-12-27 · macOS arm64

- `wang build-bin examples/MatchSnapshot.wang --target windows-arm64 --no-plugins -o build/rc105/win-auto` originally panicked in Cranelift on Aarch64AdrPrelPgHi21. The cross test reproduced the panic. The old types object also failed the freestanding import test on qsort.
- The same build now produces a PE32+ ARM64 console executable. `llvm-readobj --coff-imports` reports KERNEL32, WS2_32 and system Universal CRT API sets. The explicitly configured Zig driver and default driver were both tested. No ARM64 Windows execution was claimed.
- `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly` first rejected implicit C declarations. After removing the redundant sort and unsafe string assumptions, it produced the tracked x64 object with SHA-256 `d436c7b5d5977f329a1f683fd1ddb989bae04f1372a1fa152ed8a0d64e2ac59e`.
- `cargo test -p wang-aot --lib -- windows_cross_tests:: native_object:: wbc_backend:: native_cache:: zig_cc::` passed 18/18. `cargo test -p wang-cli --test aot_direct_builtin_parity --test native_random_builtins` passed 6/6.
