## Design

- Checker generalizes the owned-sum container helper to `List`, `ReadOnlyList` and `Queue`; `Queue<Error>` construction from `Queue.New()` coerces to `Queue<OwnedSum>` and class/global storage uses the same helper.
- VM uses the shared `Value::Queue` `Rc<RefCell<VecDeque<Value>>>`; cloning retains payload refs and dropping old values releases them naturally.
- WBC uses the existing inline-sum/ref sequence builtins: `SEQ_PUSH_REF`, `SEQ_POP_REF` (front pop), `SEQ_GET_REF` at index 0 for `Peek`, `COLLECTION_CLEAR` and `COLLECTION_LEN`; hosted `HostValue::Queue` clones share `Value` payloads.
- AOT queue lowering retains on `Peek` in `queue_read.rs`, transfers ownership on `Pop`/`Dequeue`, acquires owned refs on push via `own_result`, and emits a queue-pop release loop for `Clear` (using `queue_pop`, not list tail pop).
- No new runtime builtins or native C object changes are required.
