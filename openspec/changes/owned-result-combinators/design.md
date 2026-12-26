## Design

- Checker relaxes owned input/output rejection for `Result.Map`/`MapErr`/`AndThen`/`OrElse` while retaining existing signature/preserved-arm validation and `InlineSum::from_result_types` single-owned-arm enforcement.
- VM uses existing `OwnedResultValue` box; callback branches build outputs with `Value::sum_value` and non-callback branches repack preserved payloads; AndThen/OrElse validate callback layout equality.
- WBC register lowering's generic `lower_result_combinator` already uses `InlineSumVariant`/`InlineSumPayload`/`InlineSumPack`/named callbacks, so owned layout codes 12/13 flow through without a new opcode.
- AOT uses `result_matches`/`result_payload_typed` for owned inputs, `result_pack` for owned outputs (including scalar slots inside owned layouts), preserves callback raw ABI for Map/MapErr results, uses output-typed done block, and releases tracked temporaries after the result is materialized.
