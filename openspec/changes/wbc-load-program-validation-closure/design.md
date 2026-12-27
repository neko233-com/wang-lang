## Design

- `WbcProgram::validate` stays pure/wire-level (no image): after duplicate id checks, validate all cross-reference sets (type interfaces against type ids, constants handles against type/function ids, imports against function ids and unique indices), function frame bounds/param uniqueness/register cap, resume live slot uniqueness, and debug_index against `DebugSection.lines` (or `u32::MAX` when no debug).
- `validate_program_tables` remains image-aware: cross-check every program function with `lib.code.methods[entry.code_index].num_regs`, check param registers vs real frame, verify function exception_table points to a table owned by that function, verify resume live slots unique, and verify non-sentinel import targets resolve through `image.method_by_handle`.
- Tests mutate decoded WBC fixtures/metadata and assert `ProgramError`/`VmModuleError::BadImage` before execution.
