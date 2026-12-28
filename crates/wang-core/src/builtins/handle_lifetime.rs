//! Ownership shared by each VM handle and its admitted queue payloads.
//! The table protects a live producer, never an extra observer.
use super::{channel_table, retire_task_slot, task_record};
use std::cell::RefCell;

#[derive(Debug)]
pub(crate) enum HandleLease {
    Channel(i64),
    Task(i64),
}

impl Drop for HandleLease {
    fn drop(&mut self) {
        match *self {
            Self::Channel(id) => retire_channel(id),
            Self::Task(id) => {
                let Some(slot) = task_record(id) else { return };
                let mut state = slot.state.lock().expect("task state poisoned");
                if state.terminal.is_none() {
                    state.retire_on_terminal = Some(id);
                    return;
                }
                drop(state);
                retire_task_slot(id, &slot);
            }
        }
    }
}

// A queue may itself contain the last handle to another channel. Drain
// that chain iteratively without holding the table mutex across destructors.
fn retire_channel(id: i64) {
    thread_local! {
        static PENDING: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    }
    PENDING.with(|pending| {
        pending.borrow_mut().push(id);
        if pending.borrow().len() > 1 {
            return;
        }
        loop {
            let Some(&next) = pending.borrow().last() else {
                break;
            };
            let slot = channel_table()
                .lock()
                .expect("channel table poisoned")
                .remove(&next);
            let index = pending.borrow().len() - 1;
            drop(slot);
            pending.borrow_mut().swap_remove(index);
        }
    });
}
