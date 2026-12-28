//! Multiple Wang workers may wait concurrently. Keep one bounded FIFO per
//! listener. A busy acceptor must not force the other workers to spin.
use super::V;
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

type Entry = (u64, V);
#[derive(Default)]
struct State {
    items: VecDeque<Entry>,
    closed: bool,
}
pub(super) struct Pending {
    capacity: usize,
    state: Mutex<State>,
    ready: Condvar,
}
impl Pending {
    pub fn new(capacity: usize) -> Arc<Self> {
        Arc::new(Self {
            capacity,
            state: Mutex::default(),
            ready: Condvar::new(),
        })
    }
    pub fn try_send(&self, item: Entry) -> Result<(), ()> {
        let mut state = self.state.lock().unwrap();
        if state.closed || state.items.len() >= self.capacity {
            return Err(());
        }
        state.items.push_back(item);
        self.ready.notify_one();
        Ok(())
    }
    pub fn recv_timeout(&self, wait: Duration) -> Result<Entry, ()> {
        let (mut state, _) = self
            .ready
            .wait_timeout_while(self.state.lock().unwrap(), wait, |state| {
                !state.closed && state.items.is_empty()
            })
            .unwrap();
        state.items.pop_front().ok_or(())
    }
    pub fn close(&self) {
        let mut state = self.state.lock().unwrap();
        state.closed = true;
        state.items.clear();
        self.ready.notify_all();
    }
}
#[test]
fn bounded_fifo_and_close() {
    let queue = Pending::new(1);
    queue.try_send((7, V::Null)).unwrap();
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
