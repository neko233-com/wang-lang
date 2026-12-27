//! A wasm32 host needs aligned temporary storage for the same Embed ABI
//! records that a native host puts on its own stack. These exports allocate
//! only within this WebAssembly instance and keep no engine handles.

use std::cell::RefCell;

use crate::abi::{WangConfig, WangValue};

const MAX_BYTES: usize = 16 * 1024 * 1024;

thread_local! {
    static SCRATCH: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

const _: () = {
    assert!(std::mem::size_of::<WangConfig>() == 44);
    assert!(std::mem::offset_of!(WangConfig, single_thread) == 32);
    assert!(std::mem::size_of::<WangValue>() == 40);
    assert!(std::mem::offset_of!(WangValue, u) == 16);
    assert!(std::mem::offset_of!(WangValue, s_len) == 36);
};

/// Browser scratch layout revision for the Embed v2 wasm32 records.
#[no_mangle]
pub extern "C" fn wang_embed_web_scratch_version() -> u32 {
    1
}

/// Returns an eight-byte-aligned writable region for temporary ABI arguments.
/// Zero or over-limit sizes fail without changing the existing allocation.
/// The region can move on the next successful reservation. A host must
/// finish all reads and ABI calls before reserving again or clearing it.
#[no_mangle]
pub extern "C" fn wang_embed_web_scratch_reserve(bytes: usize) -> *mut u8 {
    if bytes == 0 || bytes > MAX_BYTES {
        return std::ptr::null_mut();
    }
    SCRATCH.with(|slot| {
        let mut data = slot.borrow_mut();
        let words = bytes.div_ceil(8);
        if words > data.len() {
            let extra = words - data.len();
            if data.try_reserve_exact(extra).is_err() {
                return std::ptr::null_mut();
            }
            data.resize(words, 0);
        }
        data.as_mut_ptr().cast()
    })
}

/// Releases the region. Completes no engine calls and does not shut down the
/// interpreter, which the host still owns through the binding ABI.
#[no_mangle]
pub extern "C" fn wang_embed_web_scratch_clear() {
    SCRATCH.with(|slot| *slot.borrow_mut() = Vec::new());
}
