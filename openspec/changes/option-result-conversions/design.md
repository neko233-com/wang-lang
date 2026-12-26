# Design

- Checker in `Result.` builtins validates one Result operand, rejects `has_owned_payload()`, derives output via `InlineSum::from_option_type(ok payload)`.
- VM builtin reads `inline_layout`/`inline_variant`/`inline_payload` and packs `Option::Option(okp)` with Some or None.
- Register lowerer emits `InlineSumVariant(Ok)` branch, extracts Ok payload, `InlineSumPack(Some)` on Ok and `InlineSumPack(None)` on Error; kind output is InlineSum (including split Option payloads).
- AOT emits equivalent blocks with `inline_sum::is_variant/payload/pack`, preserving split I32x4 carriers.
- `Option.OkOr` uses `Res::OptionOkOr`/`CallTarget::OptionOkOr`; both arguments evaluate eagerly (receiver then error). Register/AOT branch on Some, pack Result.Ok(payload) or Result.Error(error) with scalar validation; owned/unsupported error types are rejected at check time (`E_OPTION_OK_OR_PAYLOAD`).
