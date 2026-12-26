# Design

- `SumPayload::from_option_scalar` admits `Type::Str`/`Type::Bytes` as `OwnedStr`/`OwnedBytes`; `InlineSum::has_owned_payload`/`carrier`/`owned_payload_tag`/`owned_result_kind` include `Option`.
- VM reuses `OwnedResultValue` box with layout family Option; WBC layout codes 12/13 map Option(OwnedStr/OwnedBytes) and HybridHost already handles owned payload handles; AOT `result_pack`/`result_matches` derive error/absence tag by layout family (Option None tag 1 and nil handle; Result Err tag 1), and `WangResultBox` reuse is family-neutral.
- Owned sum whole-value equality is structural across VM/WBC/AOT: AOT branches on result tags and compares owned payloads via `wang_str_eq` or scalar slots; fields/globals/containers/async/FFI and anonymous closures remain rejected.
- Option combinators reuse checked register lowering: owned payload extraction uses boxed carrier `result_matches`/`result_payload_typed`, packing uses `result_pack`, `OrElse` clones owned Some payload into an independent box and lazily calls only on None; Map/AndThen accept named sync callbacks producing scalar or owned supported Options; `Option.Filter` preserves/ drops owned payloads.
