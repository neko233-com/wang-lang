//! Host-side accounting only. The actual provider retains physical resources
//! until a trusted terminal/drain acknowledgement. Never fed by Wang input.
use std::sync::atomic::{AtomicU64, Ordering};
const LIMIT: u64 = i64::MAX as u64;
const MAX_RECORDS: usize = 256;
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Domain { Window, Capture, AudioInput, AudioOutput, Gpu, Font }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind { Window, Frame, InputBuffer, OutputBuffer, GpuResource, Glyph }
impl Kind {
    fn domain(self) -> Domain { match self { Self::Window => Domain::Window, Self::Frame => Domain::Capture, Self::InputBuffer => Domain::AudioInput, Self::OutputBuffer => Domain::AudioOutput, Self::GpuResource => Domain::Gpu, Self::Glyph => Domain::Font } }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Key { owner: u64, domain: Domain, epoch: u64, serial: u64, kind: Kind }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ticket { key: Key, fence: u64 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase { Open, Draining, Quarantined, Closed }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason { Resize, Cancel, Disable, Close, DeviceLost }
impl Reason { fn restartable(self) -> bool { matches!(self, Self::Resize | Self::Cancel | Self::Disable) } }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome { Completed, Cancelled, Uncertain }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error { Quota, Exhausted, WrongDomain, Stale, Busy, Phase }
struct Record { key: Key, bytes: u64 }
/// A ledger must live as long as any provider work it accounts for. Dropping
/// this value alone never proves that a native resource may be released.
pub struct Ledger {
    owner: u64, domain: Domain, epoch: u64, serial: u64, fence: u64,
    record_limit: usize, byte_limit: u64, bytes: u64, records: Vec<Record>,
    phase: Phase, reason: Option<Reason>, pending: Option<Ticket>,
}
impl Ledger {
    pub fn new(domain: Domain, record_limit: usize, byte_limit: u64) -> Result<Self, Error> {
        if record_limit == 0 || record_limit > MAX_RECORDS || byte_limit == 0 || byte_limit > LIMIT { return Err(Error::Quota); }
        let mut records = Vec::new();
        records.try_reserve_exact(record_limit).map_err(|_| Error::Quota)?;
        let owner = NEXT_OWNER.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| if n <= LIMIT { n.checked_add(1) } else { None }).map_err(|_| Error::Exhausted)?;
        Ok(Self { owner, domain, epoch: 1, serial: 0, fence: 0, record_limit, byte_limit, bytes: 0, records, phase: Phase::Open, reason: None, pending: None })
    }
    pub fn phase(&self) -> Phase { self.phase }
    pub fn usage(&self) -> (usize, u64) { (self.records.len(), self.bytes) }
    fn index(&self, key: Key) -> Result<usize, Error> {
        if key.owner != self.owner || key.epoch != self.epoch || key.domain != self.domain { return Err(Error::Stale); }
        self.records.iter().position(|r| r.key == key).ok_or(Error::Stale)
    }
    fn advance(n: u64) -> Result<u64, Error> { n.checked_add(1).filter(|v| *v <= LIMIT).ok_or(Error::Exhausted) }
    pub fn acquire(&mut self, kind: Kind, bytes: u64) -> Result<Key, Error> {
        if self.phase != Phase::Open { return Err(Error::Phase); }
        if self.pending.is_some() { return Err(Error::Busy); }
        if kind.domain() != self.domain { return Err(Error::WrongDomain); }
        if bytes == 0 || self.records.len() == self.record_limit || bytes > self.byte_limit - self.bytes { return Err(Error::Quota); }
        let serial = Self::advance(self.serial)?;
        let key = Key { owner: self.owner, domain: self.domain, epoch: self.epoch, serial, kind };
        self.records.push(Record { key, bytes }); self.serial = serial; self.bytes += bytes; Ok(key)
    }
    pub fn release(&mut self, key: Key) -> Result<(), Error> {
        let i = self.index(key)?;
        if self.pending.is_some() || self.phase == Phase::Quarantined { return Err(Error::Busy); }
        let old = self.records.swap_remove(i); self.bytes -= old.bytes; Ok(())
    }
    pub fn begin(&mut self, key: Key) -> Result<Ticket, Error> {
        if self.phase != Phase::Open { return Err(Error::Phase); }
        self.index(key)?;
        if self.pending.is_some() { return Err(Error::Busy); }
        let fence = Self::advance(self.fence)?;
        let ticket = Ticket { key, fence }; self.fence = fence; self.pending = Some(ticket); Ok(ticket)
    }
    pub fn request_retirement(&mut self, reason: Reason) -> Result<(), Error> {
        match self.phase {
            Phase::Open => { self.reason = Some(reason); self.phase = Phase::Draining; }
            Phase::Draining | Phase::Quarantined if self.reason.is_some_and(Reason::restartable) && !reason.restartable() => { self.reason = Some(reason); }
            _ => return Err(Error::Phase),
        }
        Ok(())
    }
    /// Only provider-confirmed terminal outcomes release the pending accounting.
    /// An uncertain result retains the exact ticket and blocks every release.
    pub fn complete(&mut self, ticket: Ticket, outcome: Outcome) -> Result<(), Error> {
        if self.pending != Some(ticket) { return Err(Error::Stale); }
        if outcome == Outcome::Uncertain {
            self.phase = Phase::Quarantined;
            // Uncertainty without an existing explicit retirement is fatal.
            if self.reason.is_none() { self.reason = Some(Reason::DeviceLost); }
        } else {
            self.pending = None;
            if self.phase == Phase::Quarantined { self.phase = Phase::Draining; }
        }
        Ok(())
    }
    /// Caller must have retired every provider resource after terminal proof.
    pub fn finish_retirement(&mut self) -> Result<(), Error> {
        if self.phase != Phase::Draining { return Err(Error::Phase); }
        if self.pending.is_some() || !self.records.is_empty() { return Err(Error::Busy); }
        let reason = self.reason.ok_or(Error::Phase)?;
        if reason.restartable() {
            let epoch = Self::advance(self.epoch)?;
            self.epoch = epoch; self.fence = 0; self.reason = None; self.phase = Phase::Open;
        } else { self.phase = Phase::Closed; }
        Ok(())
    }
}
#[cfg(test)]
mod tests;
