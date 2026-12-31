use super::*;
#[test]
fn owner_domain_quota_and_no_counter_on_refusal() {
    let mut a = Ledger::new(Domain::Gpu, 2, 8).unwrap();
    let mut b = Ledger::new(Domain::Gpu, 2, 8).unwrap();
    let x = a.acquire(Kind::GpuResource, 5).unwrap();
    assert_eq!(b.release(x), Err(Error::Stale));
    assert_eq!(b.begin(x), Err(Error::Stale));
    assert_eq!(a.acquire(Kind::Frame, 1), Err(Error::WrongDomain));
    assert_eq!(a.acquire(Kind::GpuResource, 4), Err(Error::Quota));
    assert_eq!(a.usage(), (1, 5));
    let y = a.acquire(Kind::GpuResource, 3).unwrap();
    assert_eq!(y.serial, x.serial + 1);
    assert_eq!(a.acquire(Kind::GpuResource, 1), Err(Error::Quota));
    assert_eq!(a.usage(), (2, 8));
    assert!(Ledger::new(Domain::Gpu, 257, 8).is_err());
    assert!(Ledger::new(Domain::Gpu, 1, LIMIT + 1).is_err());
}
#[test]
fn exact_terminal_and_quarantine() {
    let mut a = Ledger::new(Domain::Capture, 2, 16).unwrap();
    let x = a.acquire(Kind::Frame, 8).unwrap();
    let y = a.acquire(Kind::Frame, 8).unwrap();
    let t = a.begin(x).unwrap();
    assert_eq!(a.begin(y), Err(Error::Busy));
    assert_eq!(a.acquire(Kind::Frame, 1), Err(Error::Busy));
    assert_eq!(a.release(y), Err(Error::Busy));
    let bad = Ticket { key: t.key, fence: t.fence + 1 };
    assert_eq!(a.complete(bad, Outcome::Completed), Err(Error::Stale));
    a.complete(t, Outcome::Uncertain).unwrap();
    assert_eq!(a.phase(), Phase::Quarantined);
    assert_eq!(a.release(x), Err(Error::Busy));
    assert_eq!(a.finish_retirement(), Err(Error::Phase));
    a.complete(t, Outcome::Cancelled).unwrap();
    assert_eq!(a.complete(t, Outcome::Completed), Err(Error::Stale));
    assert_eq!(a.phase(), Phase::Draining);
    assert_eq!(a.finish_retirement(), Err(Error::Busy));
    a.release(x).unwrap(); a.release(y).unwrap(); a.finish_retirement().unwrap();
    assert_eq!(a.phase(), Phase::Closed);
}
#[test]
fn resize_old_generation_cannot_publish_or_release_new_epoch() {
    let mut a = Ledger::new(Domain::Window, 1, 8).unwrap();
    let x = a.acquire(Kind::Window, 8).unwrap();
    let t = a.begin(x).unwrap();
    a.request_retirement(Reason::Resize).unwrap();
    assert_eq!(a.begin(x), Err(Error::Phase));
    assert_eq!(a.finish_retirement(), Err(Error::Busy));
    a.complete(t, Outcome::Completed).unwrap(); a.release(x).unwrap(); a.finish_retirement().unwrap();
    let y = a.acquire(Kind::Window, 8).unwrap(); let u = a.begin(y).unwrap();
    assert_ne!(x, y); assert_ne!(t, u);
    assert_eq!(a.complete(t, Outcome::Completed), Err(Error::Stale));
    assert_eq!(a.release(x), Err(Error::Stale));
    a.complete(u, Outcome::Completed).unwrap(); a.release(y).unwrap();
}
#[test]
fn loss_escalates_drain_and_never_reopens() {
    let mut a = Ledger::new(Domain::AudioOutput, 1, 8).unwrap();
    assert_eq!(a.acquire(Kind::InputBuffer, 1), Err(Error::WrongDomain));
    let x = a.acquire(Kind::OutputBuffer, 8).unwrap(); let t = a.begin(x).unwrap();
    a.request_retirement(Reason::Resize).unwrap(); a.complete(t, Outcome::Uncertain).unwrap();
    a.request_retirement(Reason::DeviceLost).unwrap();
    assert_eq!(a.request_retirement(Reason::Cancel), Err(Error::Phase));
    assert_eq!(a.phase(), Phase::Quarantined);
    a.complete(t, Outcome::Cancelled).unwrap(); a.release(x).unwrap(); a.finish_retirement().unwrap();
    assert_eq!(a.phase(), Phase::Closed);
    assert_eq!(a.acquire(Kind::OutputBuffer, 1), Err(Error::Phase));
}
#[test]
fn no_wrap_and_no_fence_alias() {
    let mut a = Ledger::new(Domain::Font, 2, 8).unwrap();
    a.serial = LIMIT - 1;
    let x = a.acquire(Kind::Glyph, 1).unwrap(); assert_eq!(x.serial, LIMIT);
    assert_eq!(a.acquire(Kind::Glyph, 1), Err(Error::Exhausted));
    a.fence = LIMIT - 1; let t = a.begin(x).unwrap(); assert_eq!(t.fence, LIMIT);
    a.complete(t, Outcome::Completed).unwrap(); assert_eq!(a.begin(x), Err(Error::Exhausted));
    a.release(x).unwrap(); a.request_retirement(Reason::Disable).unwrap(); a.epoch = LIMIT;
    assert_eq!(a.finish_retirement(), Err(Error::Exhausted)); assert_eq!(a.phase(), Phase::Draining);
}
