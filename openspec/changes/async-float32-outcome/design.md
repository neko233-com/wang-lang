## Design

- `checker::direct_call_result` and interpreter/register lowerer async-direct whitelists include `Type::Float(F32)`.
- Scheduler sets `expect_f32_result`, captures `Value::Float(v)` via `numeric_f32_bits(v)` into `TaskValue::Bits`; `task_await_outcome_lane` with `PayloadLane::Float32` returns `(1 << 32) | bits`, Cancelled `2 << 32`, Failed `3 << 32`.
- `task_outcome_pattern` maps key suffix `float32` to `PayloadLane::Float32`; payload binding extraction already produces float32 values from the lane.
- AOT task thunk stores float32 return as fdemote→bitcast I32→uextend I64; AwaitOutcome masks low 32 bits; async float32 functions enter `fallible_task_frame` so panic records task failure. Pattern binding already handles Float32 payload lane.
- WBC builtin 623 encodes F64 task result via `numeric_f32_bits`; WBC async direct-call lowering emits TaskLaunchAsync; IR verifier/lowering map `TaskOutcome<float32>` await to 623 and pattern extraction uses Float32 lane lowering.
