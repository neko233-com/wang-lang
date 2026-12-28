//! Source-independent ownership for WBC's Copy Ref(u64) process handles.
//! No layout or wire change. Registers, messages and escaped host handles
//! carry strong pins next to the numeric value, not inside the instruction.
use super::bytecode::{self, Value};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
    sync::{Arc, LazyLock, Mutex, Weak},
};

pub(super) const CHANNEL: u32 = 0xFFFF_FFFD;
pub(super) const CANCEL: u32 = 0xFFFF_FFFE;
pub(super) const TASK: u32 = 0xFFFF_FFFF;

#[derive(Debug, PartialEq)]
pub(super) struct Owner(u64);
pub(super) type Pin = Arc<Owner>;
static OWNERS: LazyLock<Mutex<HashMap<u64, Weak<Owner>>>> = LazyLock::new(Default::default);

thread_local! {
    // An instruction that moves a result out of a register frame, queue or
    // global retains it until the caller commits the destination register.
    static HANDOFF: RefCell<Option<Pin>> = const { RefCell::new(None) };
    static RELEASING: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// A raw ID may never spill into the reserved kind bits or alias an old
/// value. Refuse creation instead of wrapping the lower 32 bits.
pub(super) fn next_id(counter: &AtomicU64) -> Option<u64> {
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            (id <= u32::MAX as u64).then(|| id + 1)
        })
        .ok()
}

/// Every public entry and worker thread owns one scoped transfer slot.
/// An error, unwind, or host declining a return must never leave a root in TLS.
pub(super) struct TransferScope(Option<Pin>);
impl TransferScope {
    pub(super) fn enter() -> Self {
        Self(HANDOFF.with(RefCell::take))
    }
}
impl Drop for TransferScope {
    fn drop(&mut self) {
        handoff(self.0.take())
    }
}

pub(super) fn publish(raw: u64) -> u64 {
    let pin = Arc::new(Owner(raw));
    let former = OWNERS.lock().unwrap().insert(raw, Arc::downgrade(&pin));
    debug_assert!(former.is_none());
    handoff(Some(pin));
    #[cfg(all(test, not(target_arch = "wasm32")))]
    super::bytecode::handle_lifetime_tests::track(raw);
    raw
}

pub(super) fn resource(value: Value) -> Option<u64> {
    let Value::Ref(raw) = value else { return None };
    matches!((raw >> 32) as u32, CHANNEL | CANCEL | TASK).then_some(raw)
}

pub(super) fn borrow(value: Value) -> Option<Pin> {
    let raw = resource(value)?;
    OWNERS.lock().unwrap().get(&raw)?.upgrade()
}

pub(super) fn handoff(pin: Option<Pin>) {
    // Release the displaced pin outside the RefCell borrow.
    let _ = HANDOFF.try_with(|saved| {
        let old = saved.replace(pin);
        drop(old);
    });
}

pub(super) fn claim(value: Value) -> Option<Pin> {
    let raw = resource(value)?;
    HANDOFF.with(|saved| {
        if saved.borrow().as_ref().is_some_and(|pin| pin.0 == raw) {
            saved.take()
        } else {
            borrow(value)
        }
    })
}

/// Sparse table. Scalar-only calls don't allocate or access the registry.
#[derive(Default)]
pub(super) struct Registers {
    pins: HashMap<usize, Pin>,
    pub(super) exception: Option<Pin>,
}
impl Registers {
    pub(super) fn write(&mut self, index: usize, value: Value) {
        if let Some(pin) = claim(value) {
            self.pins.insert(index, pin);
        } else if !self.pins.is_empty() {
            self.pins.remove(&index);
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let slot = OWNERS.lock().unwrap().remove(&self.0);
        debug_assert!(slot.is_some());
        // A queue can own the final reference to another queue. Never drop
        // its contents under an index lock and do not recurse down that chain.
        if RELEASING
            .try_with(|work| {
                work.borrow_mut().push(self.0);
                if work.borrow().len() > 1 {
                    return;
                }
                loop {
                    let Some(&raw) = work.borrow().last() else {
                        break;
                    };
                    let index = work.borrow().len() - 1;
                    release(raw);
                    work.borrow_mut().swap_remove(index);
                }
            })
            .is_err()
        {
            release(self.0);
        }
    }
}

fn release(raw: u64) {
    let id = raw & 0xFFFF_FFFF;
    match (raw >> 32) as u32 {
        CHANNEL => super::vm::release_channel(id),
        TASK => bytecode::release_task(id),
        CANCEL => bytecode::release_token(id),
        _ => unreachable!("process handle"),
    }
}
