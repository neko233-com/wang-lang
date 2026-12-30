//! Private deadline ownership. An entry leaves the queue exactly once, for
//! delivery or cancellation. It carries one linear ticket supplied by the
//! caller, never a worker lease or a user callable.

use crate::ir::DeadlineFailure;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Instant,
};

// Staged private adapter; no typed source/backend route admits deadlines yet.
#[allow(dead_code)]
pub(crate) mod owned;

pub(crate) trait DeadlineTicket: Send + 'static {
    type Retirement: Send + 'static;

    fn cancelled(&self) -> bool;

    // Earliest immutable user/ancestor token deadline, if present.
    fn cancel_at(&self) -> Option<Instant> { None }

    /// Publish this item outside the service gate. If supplied, the
    /// retirement receipt must outlive this item's active-count decrement.
    fn finish(self) -> Option<Self::Retirement>;
}

struct Deadline<T, K> {
    ticket: T,
    cancel_at: Option<K>,
}

// Ordered span keys include a monotonic registration sequence; equal due
// times retain FIFO, and cancellation/normal delivery remove the same key.
struct Deadlines<T, K = Instant> {
    queue: BTreeMap<(K, u64), Deadline<T, K>>,
    timed_cancel: BTreeSet<(K, K, u64)>,
    cancelled: BTreeSet<(K, u64)>,
    next_seq: u64,
}
impl<T, K: Copy + Ord> Deadlines<T, K> {
    fn new() -> Self {
        Self { queue: BTreeMap::new(), timed_cancel: BTreeSet::new(), cancelled: BTreeSet::new(), next_seq: 0 }
    }
    fn add(&mut self, at: K, ticket: T, cancel_at: Option<K>, cancelled: bool) -> bool {
        let previous = self.next();
        let seq = self.next_seq;
        self.next_seq = seq.checked_add(1).expect("admission checked sequence capacity");
        let key = (at, seq);
        if let Some(cancel_at) = cancel_at { self.timed_cancel.insert((cancel_at, at, seq)); }
        if cancelled { self.cancelled.insert(key); }
        self.queue.insert(key, Deadline { ticket, cancel_at });
        self.next() != previous
    }
    fn next(&self) -> Option<K> {
        let due = self.queue.first_key_value().map(|((at,_),_)| *at);
        let cancel = self.timed_cancel.first().map(|(at,_,_)| *at);
        match (due, cancel) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a,b) => a.or(b),
        }
    }
    fn take(&mut self, key: (K,u64)) -> Option<T> {
        let deadline = self.queue.remove(&key)?;
        if let Some(at) = deadline.cancel_at { self.timed_cancel.remove(&(at, key.0, key.1)); }
        self.cancelled.remove(&key);
        Some(deadline.ticket)
    }
    // Only scan this bounded live queue on an explicit cancellation pulse;
    // ordinary expiry and equal-time delivery use indexed operations.
    fn refresh_cancelled(&mut self, cancelled: impl Fn(&T) -> bool) {
        for (key, deadline) in &self.queue {
            if cancelled(&deadline.ticket) { self.cancelled.insert(*key); }
        }
    }
    fn pop_ready(&mut self, now: K) -> Option<T> {
        if let Some(key) = self.cancelled.first().copied() { return self.take(key); }
        if let Some((_,due,seq)) = self.timed_cancel.first().copied().filter(|(at,_,_)| *at <= now) {
            return self.take((due,seq));
        }
        let key = self.queue.first_key_value().map(|(key,_)| *key).filter(|(at,_)| *at <= now)?;
        self.take(key)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Admission {
    Ordinary,
    OwnedUnused,
    OwnedUsed,
    OwnedSealed,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    OrdinarySealed,
}

struct State<T> {
    admission: Admission,
    deadlines: Deadlines<T>,
    running: bool,
    thread: Option<thread::JoinHandle<()>>,
    #[cfg(test)]
    sleeping_on: Option<Instant>,
    #[cfg(test)]
    retirement_fence: Option<RetirementFence>,
    #[cfg(all(test, windows, target_arch = "x86_64"))]
    owned_idle_exit: Option<(
        std::sync::mpsc::Sender<thread::ThreadId>,
        std::sync::mpsc::Receiver<()>,
    )>,
    // A reactor may own a ticket after it is unlinked and before publishing
    // terminal outcome. It still counts against the service admission cap.
    active: usize,
    cancel_dirty: bool,
}

pub(crate) struct TimerQueue<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

#[cfg(test)]
pub(crate) struct RetirementProbe {
    pub(crate) terminal: std::sync::mpsc::Receiver<usize>,
    pub(crate) release: std::sync::mpsc::Sender<()>,
    pub(crate) retired: std::sync::mpsc::Receiver<usize>,
}

#[cfg(test)]
struct RetirementFence {
    terminal: std::sync::mpsc::Sender<usize>,
    release: std::sync::mpsc::Receiver<()>,
    retired: std::sync::mpsc::Sender<usize>,
}

impl<T: DeadlineTicket> TimerQueue<T> {
    pub(crate) fn new() -> Arc<Self> {
        Self::new_with_admission(Admission::Ordinary)
    }

    fn new_with_admission(admission: Admission) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                admission,
                deadlines: Deadlines::new(),
                running: false,
                thread: None,
                #[cfg(test)]
                sleeping_on: None,
                #[cfg(test)]
                retirement_fence: None,
                #[cfg(all(test, windows, target_arch = "x86_64"))]
                owned_idle_exit: None,
                active: 0,
                cancel_dirty: false,
            }),
            changed: Condvar::new(),
        })
    }

    /// On thread creation/admission failure, ownership has not been published.
    /// The caller still owns the ticket it supplied and must finish its record.
    pub(crate) fn register(
        self: &Arc<Self>,
        at: Instant,
        ticket: T,
    ) -> Result<(), (T, DeadlineFailure)> {
        let state = self.state.lock().expect("deadline queue poisoned");
        self.register_locked(state, at, ticket)
    }

    fn register_locked(
        self: &Arc<Self>,
        mut state: std::sync::MutexGuard<'_, State<T>>,
        at: Instant,
        ticket: T,
    ) -> Result<(), (T, DeadlineFailure)> {
        let limit = match crate::ir::active_timer_capacity() {
            Ok(limit) => limit,
            Err(reason) => return Err((ticket, reason)),
        };
        match state.admission {
            Admission::Ordinary => {}
            Admission::OwnedUnused if !state.running && state.thread.is_none() => {
                state.admission = Admission::OwnedUsed;
            }
            _ => return Err((ticket, DeadlineFailure::ServiceUnavailable)),
        }
        if state.active >= limit {
            return Err((ticket, DeadlineFailure::Capacity));
        }
        if state.deadlines.next_seq == u64::MAX {
            return Err((ticket, DeadlineFailure::ServiceUnavailable));
        }
        if !state.running {
            // Hold the gate until the first entry is linked, so the new
            // service cannot observe an empty queue and leave early.
            // An idle reactor has released this gate permanently. Join
            // that generation here before allowing another OS thread.
            if let Some(previous) = state.thread.take() {
                previous.join().expect("deadline reactor panicked");
            }
            state.running = true;
            let reactor = self.clone();
            match thread::Builder::new()
                .name("wang-deadlines".into())
                .spawn(move || reactor.run())
            {
                Ok(thread) => state.thread = Some(thread),
                Err(_) => {
                    state.running = false;
                    return Err((ticket, DeadlineFailure::ServiceUnavailable));
                }
            }
        }
        // A parent's cancellation may already have sent its notification
        // before this ticket was linked. A cancelled tail must also wake
        // the reactor, even when it leaves an unrelated head unchanged.
        let cancelled = ticket.cancelled();
        let cancel_at = ticket.cancel_at();
        let changed = state.deadlines.add(at, ticket, cancel_at, cancelled);
        state.active += 1;
        if changed || cancelled {
            self.changed.notify_all();
        }
        Ok(())
    }

    /// Flags are published before this call. Locking the same gate as the
    /// waiter prevents a cancel/rearm notification from being lost.
    pub(crate) fn cancellation_changed(&self) {
        let mut state = self.state.lock().expect("deadline queue poisoned");
        state.cancel_dirty = true;
        self.changed.notify_all();
    }

    pub(crate) fn wait_idle(&self) {
        let state = self.state.lock().expect("deadline queue poisoned");
        let mut state = self
            .changed
            .wait_while(state, |state| state.running)
            .expect("deadline queue poisoned");
        if let Some(thread) = state.thread.take() {
            thread.join().expect("deadline reactor panicked");
        }
    }

    #[cfg(test)]
    pub(crate) fn probe_retirement(&self) -> RetirementProbe {
        let mut state = self.state.lock().expect("deadline queue poisoned");
        assert!(state.retirement_fence.is_none());
        let (terminal, terminal_seen) = std::sync::mpsc::channel();
        let (release, proceed) = std::sync::mpsc::channel();
        let (retired, retirement_seen) = std::sync::mpsc::channel();
        state.retirement_fence = Some(RetirementFence { terminal, release: proceed, retired });
        RetirementProbe { terminal: terminal_seen, release, retired: retirement_seen }
    }

    fn run(&self) {
        let mut state = self.state.lock().expect("deadline queue poisoned");
        loop {
            if std::mem::take(&mut state.cancel_dirty) { state.deadlines.refresh_cancelled(DeadlineTicket::cancelled); }
            let ticket = state.deadlines.pop_ready(Instant::now());
            if let Some(ticket) = ticket {
                drop(state);
                // Never hold the service gate when publishing terminal Task
                // state or dispatching waiters into the existing scheduler.
                let retirement = ticket.finish();
                state = self.state.lock().expect("deadline queue poisoned");
                #[cfg(test)]
                let fence = retirement.as_ref().and_then(|_| state.retirement_fence.take());
                #[cfg(test)]
                if let Some(fence) = &fence {
                    let active = state.active;
                    drop(state);
                    if fence.terminal.send(active).is_ok() {
                        let _ = fence.release.recv_timeout(std::time::Duration::from_secs(5));
                    }
                    state = self.state.lock().expect("deadline queue poisoned");
                }
                state.active -= 1;
                if let Some(receipt) = retirement {
                    #[cfg(test)]
                    let active = state.active;
                    // Never acquire the ownership ledger under the timer
                    // gate. This reactor still owns this service generation.
                    drop(state);
                    drop(receipt);
                    #[cfg(test)]
                    if let Some(fence) = fence {
                        let _ = fence.retired.send(active);
                    }
                    state = self.state.lock().expect("deadline queue poisoned");
                }
                continue;
            }
            let Some(next) = state.deadlines.next() else {
                debug_assert_eq!(state.active, 0);
                state.running = false;
                self.changed.notify_all();
                #[cfg(all(test, windows, target_arch = "x86_64"))]
                if let Some((idle, release)) = state.owned_idle_exit.take() {
                    drop(state);
                    if idle.send(thread::current().id()).is_ok() {
                        let _ = release.recv_timeout(std::time::Duration::from_secs(5));
                    }
                }
                return;
            };
            // Idle waiters share this Condvar. Register/cancel notifies all
            // so none can consume the earliest-head notification.
            #[cfg(test)]
            {
                state.sleeping_on = Some(next);
            }
            state = self
                .changed
                .wait_timeout(state, next.saturating_duration_since(Instant::now()))
                .expect("deadline queue poisoned")
                .0;
            #[cfg(test)]
            {
                state.sleeping_on = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc::{self, Sender},
        },
        time::Duration,
    };

    #[test]
    fn authored_deadline_order_uses_fifo_ties_and_cancel_claims_once() {
        let mut deadlines = Deadlines::new();
        assert!(deadlines.add(30, "late", None, false));
        assert!(deadlines.add(10, "first eligible", None, false));
        assert!(!deadlines.add(10, "second eligible", None, false));
        assert!(!deadlines.add(20, "cancelled in middle", None, false));
        assert_eq!(deadlines.next(), Some(10));
        assert_eq!(deadlines.pop_ready(9), None);
        deadlines.refresh_cancelled(|t| *t == "cancelled in middle");
        assert_eq!(deadlines.pop_ready(9), Some("cancelled in middle"));
        assert_eq!(deadlines.pop_ready(9), None);
        assert_eq!(deadlines.pop_ready(10), Some("first eligible"));
        assert_eq!(deadlines.pop_ready(10), Some("second eligible"));
        assert_eq!(deadlines.pop_ready(10), None);
        assert_eq!(deadlines.pop_ready(30), Some("late"));
        assert_eq!(deadlines.next(), None);
    }

    #[derive(Debug)]
    struct Ticket {
        id: usize,
        flag: Arc<AtomicBool>,
        done: Sender<(usize, bool, thread::ThreadId)>,
    }

    impl DeadlineTicket for Ticket {
        type Retirement = ();

        fn cancelled(&self) -> bool {
            self.flag.load(Ordering::SeqCst)
        }
        fn finish(self) -> Option<Self::Retirement> {
            self.done
                .send((self.id, self.cancelled(), thread::current().id()))
                .unwrap();
            None
        }
    }

    #[test]
    fn one_reactor_preempts_later_head_cancels_and_restarts_after_idle() {
        const TIMEOUT: Duration = Duration::from_secs(5);
        let queue = TimerQueue::<Ticket>::new();
        let (send, done) = mpsc::channel();
        let held = Arc::new(AtomicBool::new(false));
        let later = Instant::now() + Duration::from_secs(60);
        for id in 0..32 {
            queue
                .register(
                    later,
                    Ticket {
                        id,
                        flag: Arc::clone(&held),
                        done: send.clone(),
                    },
                )
                .unwrap();
        }
        let now = Instant::now();
        for id in 32..34 {
            queue
                .register(
                    now,
                    Ticket {
                        id,
                        flag: Arc::default(),
                        done: send.clone(),
                    },
                )
                .unwrap();
        }
        let (id, cancelled, reactor) = done.recv_timeout(TIMEOUT).unwrap();
        assert_eq!((id, cancelled), (32, false));
        assert_ne!(reactor, thread::current().id());
        assert_eq!(done.recv_timeout(TIMEOUT).unwrap(), (33, false, reactor));
        let bound = Instant::now() + TIMEOUT;
        while queue.state.lock().unwrap().sleeping_on != Some(later) {
            assert!(
                Instant::now() < bound,
                "reactor never reached its far-future wait"
            );
            thread::yield_now();
        }
        // The parent cancellation happened before this dormant child was
        // linked; no subsequent cancellation pulse can rescue it.
        queue
            .register(
                later + Duration::from_millis(1),
                Ticket {
                    id: 35,
                    flag: Arc::new(AtomicBool::new(true)),
                    done: send.clone(),
                },
            )
            .unwrap();
        assert_eq!(done.recv_timeout(TIMEOUT).unwrap(), (35, true, reactor));
        held.store(true, Ordering::SeqCst);
        queue.cancellation_changed();
        // The reactor can have scanned the first entries when the shared
        // cancellation flag flips. Every ticket completes once on this
        // reactor; FIFO ties are a deadline-order guarantee, not a
        // guarantee about which concurrent cancellation is noticed first.
        let mut seen = [false; 32];
        for _ in 0..seen.len() {
            let (id, cancelled, which) = done.recv_timeout(TIMEOUT).unwrap();
            assert!(cancelled);
            assert_eq!(which, reactor);
            let slot = seen.get_mut(id).expect("unexpected cancelled ticket");
            assert!(!*slot, "duplicate cancelled ticket {id}");
            *slot = true;
        }
        assert!(seen.into_iter().all(|ticket| ticket));
        queue.wait_idle();
        assert_eq!(queue.state.lock().unwrap().active, 0);
        queue
            .register(
                Instant::now(),
                Ticket {
                    id: 34,
                    flag: Arc::default(),
                    done: send,
                },
            )
            .unwrap();
        let (id, cancelled, next) = done.recv_timeout(TIMEOUT).unwrap();
        assert_eq!((id, cancelled), (34, false));
        assert_ne!(reactor, next);
        queue.wait_idle();
    }

    #[derive(Debug)]
    struct TimedTicket {
        id: usize,
        deadline: Instant,
        done: Sender<(usize, bool, thread::ThreadId)>,
    }
    impl DeadlineTicket for TimedTicket {
        type Retirement = ();
        fn cancelled(&self) -> bool { Instant::now() >= self.deadline }
        fn cancel_at(&self) -> Option<Instant> { Some(self.deadline) }
        fn finish(self) -> Option<Self::Retirement> {
            self.done.send((self.id,self.cancelled(),thread::current().id())).unwrap();
            None
        }
    }
    #[test]
    fn token_deadline_wakes_32_far_future_tickets_without_manual_pulse() {
        let q = TimerQueue::<TimedTicket>::new();
        let (send, done) = mpsc::channel();
        let cancelled_at = Instant::now() + Duration::from_millis(100);
        let due = Instant::now() + Duration::from_secs(60);
        for id in 0..32 {
            q.register(due, TimedTicket { id, deadline: cancelled_at, done: send.clone() }).unwrap();
        }
        assert_eq!(q.state.lock().unwrap().active, 32);
        let reactor = q.state.lock().unwrap().thread.as_ref().unwrap().thread().id();
        let mut seen = [false; 32];
        for _ in 0..32 {
            let (id, cancelled, worker) = done.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(cancelled);
            assert_eq!(worker, reactor);
            assert!(!seen[id]); seen[id]=true;
        }
        q.wait_idle();
        let state = q.state.lock().unwrap();
        assert_eq!(state.active,0);assert!(state.deadlines.queue.is_empty());
        assert!(state.deadlines.cancelled.is_empty() && state.deadlines.timed_cancel.is_empty());
        assert!(state.thread.is_none() && !state.running);
        eprintln!("32 timed cancellations, one actual reactor thread ID, zero retained after join");
    }

    #[test]
    fn indexed_cancel_and_expiry_remove_each_exact_ticket_once() {
        let mut q = Deadlines::new();
        assert!(q.add(40,1,Some(5),false));
        assert!(!q.add(40,2,Some(10),false));
        assert!(!q.add(20,3,None,false));
        assert_eq!(q.next(),Some(5));
        q.refresh_cancelled(|ticket| *ticket==2);
        assert_eq!(q.pop_ready(1),Some(2)); // explicit pulse before own token deadline
        assert_eq!(q.pop_ready(4),None);
        assert_eq!(q.pop_ready(5),Some(1)); // timed cancel removes due row
        assert_eq!(q.pop_ready(20),Some(3));
        assert_eq!(q.pop_ready(40),None);
        assert!(q.queue.is_empty()&&q.timed_cancel.is_empty()&&q.cancelled.is_empty());
    }
}
