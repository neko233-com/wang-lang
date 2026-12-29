// Both ABI families come from their existing, independently bounded engines.
// One Rust staticlib owns the dependency graph, allocator and unwind symbols;
// no duplicate staticlib link or protocol reimplementation.
pub use wang_h2_static_proof::*;
pub use wang_tls_static_proof::*;

/// Explicit link identity; no socket, data or session side effects.
#[no_mangle]
pub extern "C" fn wang_h2_tls_archive_version() -> u32 {
    1
}
