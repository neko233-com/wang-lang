pub use wang_h2_static_proof::*;
pub use wang_tls_static_proof::*;
pub use wang_h3_proof::*;
#[no_mangle]
pub extern "C" fn wang_h2_tls_archive_version() -> u32 { 1 }
/// Private static provider boundary. Checked C descriptor shim owns error typing.
#[no_mangle]
pub unsafe extern "C" fn wang_secure_verify_ed25519(k: *const u8, kl: usize, m: *const u8, ml: usize, s: *const u8, sl: usize) -> i32 {
    if k.is_null() || m.is_null() || s.is_null() || kl!=32 || sl!=64 || ml>1_048_576 { return -1; }
    use ring::signature::{UnparsedPublicKey, ED25519};
    let key=std::slice::from_raw_parts(k,kl);
    let message=std::slice::from_raw_parts(m,ml);
    let signature=std::slice::from_raw_parts(s,sl);
    i32::from(UnparsedPublicKey::new(&ED25519,key).verify(message,signature).is_ok())
}
