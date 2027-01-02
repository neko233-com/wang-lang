//! Multiple Wang workers may wait concurrently. Keep one bounded FIFO per
//! listener. A busy acceptor must not force the other workers to spin.
use super::V;
use std::{
    collections::VecDeque,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Condvar, Mutex},
    time::Duration,
};

type Entry = (u64, V);
struct Queued {
    entry: Entry,
    queued: Arc<AtomicBool>,
}
#[derive(Default)]
struct State {
    items: VecDeque<Queued>,
    closed: bool,
}
pub(super) struct Pending {
    capacity: usize,
    state: Mutex<State>,
    ready: Condvar,
}
/// The route owns this ticket until retirement. Once delivered by accept or
/// removed by close, its fast drop path does not lock or scan the FIFO.
#[must_use = "retain the pending admission ticket for the active route"]
pub(super) struct Admission {
    queue: Arc<Pending>,
    queued: Arc<AtomicBool>,
}
impl Drop for Admission {
    fn drop(&mut self) {
        if !self.queued.load(Ordering::Acquire) {
            return;
        }
        let mut state = self.queue.state.lock().unwrap();
        // Pop/close and this retirement are serialized by the queue lock.
        if !self.queued.swap(false, Ordering::AcqRel) {
            return;
        }
        // The token, not a numeric route ID, identifies this exact entry.
        if let Some(index) = state.items.iter().position(|item| Arc::ptr_eq(&item.queued, &self.queued)) {
            let _ = state.items.remove(index);
        }
    }
}
impl Pending {
    pub fn new(capacity: usize) -> Arc<Self> {
        Arc::new(Self {
            capacity,
            state: Mutex::default(),
            ready: Condvar::new(),
        })
    }
    pub fn try_send(self: &Arc<Self>, item: Entry) -> Result<Admission, ()> {
        let mut state = self.state.lock().unwrap();
        if state.closed || state.items.len() >= self.capacity {
            return Err(());
        }
        let queued = Arc::new(AtomicBool::new(true));
        state.items.push_back(Queued { entry: item, queued: queued.clone() });
        self.ready.notify_one();
        Ok(Admission { queue: Arc::clone(self), queued })
    }
    pub fn recv_timeout(&self, wait: Duration) -> Result<Entry, ()> {
        let (mut state, _) = self
            .ready
            .wait_timeout_while(self.state.lock().unwrap(), wait, |state| {
                !state.closed && state.items.is_empty()
            })
            .unwrap();
        let queued = state.items.pop_front().ok_or(())?;
        queued.queued.store(false, Ordering::Release);
        Ok(queued.entry)
    }
    pub fn close(&self) {
        let mut state = self.state.lock().unwrap();
        state.closed = true;
        for item in state.items.drain(..) {
            item.queued.store(false, Ordering::Release);
        }
        self.ready.notify_all();
    }
    #[cfg(test)]
    pub(super) fn is_empty_for_test(&self) -> bool {
        self.state.lock().unwrap().items.is_empty()
    }
}
#[test]
fn bounded_fifo_and_close() {
    let queue = Pending::new(1);
    let _first = queue.try_send((7, V::Null)).unwrap();
    assert!(queue.try_send((8, V::Null)).is_err());
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap().0, 7);
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let q = queue.clone();
            std::thread::spawn(move || q.recv_timeout(Duration::from_secs(5)))
        })
        .collect();
    queue.close();
    for r in readers {
        assert!(r.join().unwrap().is_err())
    }
    assert!(queue.try_send((1, V::Null)).is_err());
}

#[test]
fn unaccepted_retirement_recovers_capacity_and_preserves_fifo() {
    let queue = Pending::new(2);
    let retired = queue.try_send((7, V::from("retired"))).unwrap();
    let live = queue.try_send((8, V::from("live"))).unwrap();
    assert!(queue.try_send((9, V::Null)).is_err());
    drop(retired);
    let replacement = queue.try_send((9, V::from("replacement"))).unwrap();
    assert!(queue.try_send((10, V::Null)).is_err());
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap(), (8, V::from("live")));
    drop(live);
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap(), (9, V::from("replacement")));
    drop(replacement);
    assert!(queue.is_empty_for_test());
}

#[test]
fn retirement_targets_exact_entry_and_close_disarms_outstanding_tickets() {
    let queue = Pending::new(2);
    let first = queue.try_send((7, V::from("first"))).unwrap();
    let second = queue.try_send((7, V::from("second"))).unwrap();
    drop(first);
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap(), (7, V::from("second")));
    let after_accept = queue.try_send((7, V::from("after"))).unwrap();
    drop(second);
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap(), (7, V::from("after")));
    drop(after_accept);
    let closing = queue.try_send((7, V::Null)).unwrap();
    queue.close();
    drop(closing);
    assert!(queue.is_empty_for_test());
    assert!(queue.recv_timeout(Duration::ZERO).is_err());
    assert!(queue.try_send((7, V::Null)).is_err());
}

#[test]
fn accept_and_retirement_race_is_exact_and_capacity_recovers() {
    let queue = Pending::new(1);
    let ticket = queue.try_send((7, V::from("race"))).unwrap();
    let barrier = Arc::new(std::sync::Barrier::new(2));
    let reader = {
        let queue = queue.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            barrier.wait();
            queue.recv_timeout(Duration::ZERO)
        })
    };
    barrier.wait();
    drop(ticket);
    // Exactly one of dequeue and retirement wins. Neither may remove a later
    // entry or leave the old capacity occupied, regardless of lock ordering.
    if let Ok(entry) = reader.join().unwrap() {
        assert_eq!(entry, (7, V::from("race")));
    }
    assert!(queue.is_empty_for_test());
    let fresh = queue.try_send((7, V::from("fresh"))).unwrap();
    assert_eq!(queue.recv_timeout(Duration::ZERO).unwrap(), (7, V::from("fresh")));
    drop(fresh);
    assert!(queue.is_empty_for_test());
}
