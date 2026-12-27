## ADDED Requirements

### Requirement: Load-time WBC program reference and frame validation
Before a WBC module is installed or activated, its program tables MUST be structurally valid: all referenced type/function handles exist, parameter registers are unique and within the declared/real frame, imports are unique and resolve to image methods when targeted, resume live slots are unique, exception table ownership matches its function, and debug metadata indices are consistent. Malformed inputs MUST be rejected at load time.

#### Scenario: Malformed program metadata is rejected
- **WHEN** a decoded WBC program has invalid interface/constant/import handles, duplicate param registers/live slots, frame/num_regs mismatch, mismatched exception_table owner, or invalid debug index
- **THEN** `WbcProgram::validate` or `LoadedLib::from_image` returns a structured error before code execution, while valid archives still load.
