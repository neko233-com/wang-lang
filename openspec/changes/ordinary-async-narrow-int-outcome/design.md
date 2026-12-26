## Design

- Checker: top-level async functions returning `int8`/`int16`/`uint8`/`uint16`/`uint32` return `Type::AsyncTask(payload)`; `await` returns `task_outcome_type(payload)` (`$taskoutcome:<type>`). `TaskOutcome` pattern parsing maps these payloads to the existing `PayloadLane` variants and requires one identifier/`_` binding; binding type comes from the lane.
- VM: scheduler captures narrow signed/unsigned values into `TaskValue::Bits`; `task_await_outcome_lane` masks to the lane width and emits the Ready word; Cancelled/Failed remain `2<<32`/`3<<32`.
- WBC: new builtins 610–614 encode each lane using a 0xff/0xffff/0xffff_ffff mask from the task result; scalar register lowering selects by async payload type and verifier registers `PayloadEnum` result signatures.
- Native AOT: scalar task thunks store narrow integer results in `wang_task_store_result`; await outcome masks by payload lane (8/16/32) and builds Ready word. Narrow async workers use fallible task frames.
