## Why

WBC load-time validation already checked stackmaps, exception/resume PC ranges and catch types, but malformed program sections could still reference out-of-range or duplicate registers/interfaces/imports/constants/debug indices, or mismatch a function's program frame/exception table ownership. These must be rejected before installation/activation rather than surfacing during execution.

## What Changes

- Extend `WbcProgram::validate` to reject invalid type-interface handles, parameter register bounds/duplicates, >256 registers, duplicate/out-of-range import entries, out-of-range constant type/function handles, duplicate resume live slots, and inconsistent debug indices/sections.
- Extend `LoadedLib::from_image`'s `validate_program_tables` to check program `num_regs` equals the real code frame, param registers lie within it, function exception_table ownership matches, resume live slots are unique, and resolved import targets exist in the image method table.
- Add focused `hybrid::program` unit rejections and VM load-time program/resume/import rejection tests.

## Impact

Malformed WBC program sections are rejected earlier at load time; valid archives and wire format are unchanged. No public syntax or ABI change. WBC lowering gaps and nonblocking continuations remain separate follow-ups.
