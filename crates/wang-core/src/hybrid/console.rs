//! One bounded host console owner for WBC cooperative frames. Workers never
//! call a potentially blocking OS writer. Ordinary coordinators may drain.
use std::{io::{self, Write}, sync::{Arc, Mutex, OnceLock, atomic::{AtomicUsize, Ordering}, mpsc::{self, SyncSender, TrySendError}}};

#[derive(Clone, Copy)]
pub(super) enum Stream { Out, Err }
const MAX_ROWS: usize = 1024;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const BACKPRESSURE: &str = "E_WBC_CONSOLE_BACKPRESSURE: bounded cooperative output queue is full";
const UNAVAILABLE: &str = "E_WBC_CONSOLE_IO: output service unavailable";

enum Message { Text(Stream, Vec<u8>), Barrier(SyncSender<Result<(), String>>) }
struct Console { tx: SyncSender<Message>, bytes: Arc<AtomicUsize>, failure: Arc<Mutex<Option<String>>>, limit: usize }
impl Console {
    fn start(rows: usize, limit: usize, mut write: impl FnMut(Stream, &[u8]) -> io::Result<()> + Send + 'static,
        mut flush: impl FnMut() -> io::Result<()> + Send + 'static) -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel(rows);
        let bytes = Arc::new(AtomicUsize::new(0));
        let failure = Arc::new(Mutex::new(None));
        let owner_bytes = bytes.clone(); let owner_failure = failure.clone();
        std::thread::Builder::new().name("wang-wbc-console".into()).spawn(move || {
            let record = |error: io::Error| {
                let mut slot = owner_failure.lock().unwrap();
                if slot.is_none() { *slot = Some(format!("E_WBC_CONSOLE_IO: {error}")); }
            };
            while let Ok(msg) = rx.recv() {
                match msg {
                    Message::Text(stream, text) => {
                        let healthy = owner_failure.lock().unwrap().is_none();
                        if healthy { if let Err(error) = write(stream, &text) { record(error); } }
                        owner_bytes.fetch_sub(text.len(), Ordering::AcqRel);
                    }
                    Message::Barrier(reply) => {
                        let healthy = owner_failure.lock().unwrap().is_none();
                        if healthy { if let Err(error) = flush() { record(error); } }
                        let result = owner_failure.lock().unwrap().clone().map_or(Ok(()), Err);
                        let _ = reply.send(result);
                    }
                }
            }
        }).map_err(|error| format!("{UNAVAILABLE}: {error}"))?;
        Ok(Self { tx, bytes, failure, limit })
    }
    fn enqueue(&self, stream: Stream, text: &str, newline: bool) -> Result<(), String> {
        if let Some(error) = self.failure.lock().unwrap().clone() { return Err(error); }
        let len = text.len().checked_add(usize::from(newline)).ok_or(BACKPRESSURE)?;
        let mut used = self.bytes.load(Ordering::Acquire);
        loop {
            let next = used.checked_add(len).filter(|next| *next <= self.limit).ok_or(BACKPRESSURE)?;
            match self.bytes.compare_exchange_weak(used, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break, Err(actual) => used = actual,
            }
        }
        let mut data = Vec::new();
        if data.try_reserve_exact(len).is_err() { self.bytes.fetch_sub(len, Ordering::AcqRel); return Err(BACKPRESSURE.into()); }
        data.extend_from_slice(text.as_bytes()); if newline { data.push(b'\n'); }
        match self.tx.try_send(Message::Text(stream, data)) {
            Ok(()) => Ok(()),
            Err(error) => { self.bytes.fetch_sub(len, Ordering::AcqRel);
                Err(match error { TrySendError::Full(_) => BACKPRESSURE, TrySendError::Disconnected(_) => UNAVAILABLE }.into()) }
        }
    }
    fn drain(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(0);
        self.tx.send(Message::Barrier(tx)).map_err(|_| UNAVAILABLE.to_string())?;
        rx.recv().map_err(|_| UNAVAILABLE.to_string())?
    }
}
static CONSOLE: OnceLock<Result<Console, String>> = OnceLock::new();
fn write(stream: Stream, data: &[u8]) -> io::Result<()> {
    match stream { Stream::Out => io::stdout().lock().write_all(data), Stream::Err => io::stderr().lock().write_all(data) }
}
fn flush() -> io::Result<()> { io::stdout().flush()?; io::stderr().flush() }
pub(super) fn enqueue(stream: Stream, text: &str, newline: bool) -> Result<(), String> {
    CONSOLE.get_or_init(|| Console::start(MAX_ROWS, MAX_BYTES, write, flush)).as_ref().map_err(Clone::clone)?.enqueue(stream, text, newline)
}
pub(super) fn drain() -> Result<(), String> {
    match CONSOLE.get() { None => Ok(()), Some(result) => result.as_ref().map_err(Clone::clone)?.drain() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_writer_preserves_order_and_bounds_inflight_output() {
        let (entered_tx, entered_rx) = mpsc::sync_channel(0);
        let (release_tx, release_rx) = mpsc::sync_channel(0);
        let output = Arc::new(Mutex::new(Vec::new())); let sink = output.clone();
        let mut first = true;
        let owner = Console::start(2, 4, move |_, data| {
            if first { first=false; entered_tx.send(()).unwrap(); release_rx.recv().unwrap(); }
            sink.lock().unwrap().extend_from_slice(data); Ok(())
        }, || Ok(())).unwrap();
        owner.enqueue(Stream::Out,"a",true).unwrap(); entered_rx.recv().unwrap();
        owner.enqueue(Stream::Err,"b",true).unwrap();
        assert!(owner.enqueue(Stream::Out,"c",false).unwrap_err().contains("BACKPRESSURE"));
        release_tx.send(()).unwrap(); owner.drain().unwrap();
        assert_eq!(&*output.lock().unwrap(), b"a\nb\n");
        owner.enqueue(Stream::Out,"c",false).unwrap(); owner.drain().unwrap();
        assert_eq!(&*output.lock().unwrap(), b"a\nb\nc");
    }
    #[test]
    fn writer_failure_is_reported_at_root_barrier() {
        let owner=Console::start(2, 4, |_,_| Err(io::Error::other("synthetic sink failure")), || Ok(())).unwrap();
        owner.enqueue(Stream::Out,"x",false).unwrap();
        assert!(owner.drain().unwrap_err().contains("synthetic sink failure"));
        assert!(owner.enqueue(Stream::Out,"y",false).unwrap_err().contains("synthetic sink failure"));
    }
}
