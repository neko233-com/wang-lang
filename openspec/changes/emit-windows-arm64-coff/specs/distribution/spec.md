## MODIFIED Requirements

### Requirement: Windows ARM64 native address materialization
When compiling Windows ARM64, Wang MUST use Windows ARM64 machine code and COFF relocations for references to data and functions. An unrepresentable address fixup MUST produce a diagnostic before publishing the object.

#### Scenario: Shared game logic
- **WHEN** a game snapshot refers to strings, globals and runtime operations
- **THEN** page base and low offsets refer to valid COFF symbols and instructions, with normal call relocations retained.

#### Scenario: Unsupported encoding
- **WHEN** a page reference has a nonzero addend, invalid offset or unexpected opcode
- **THEN** object generation reports the unsupported reference without changing backend or guessing a displacement.

#### Scenario: Cross-link without a platform SDK
- **WHEN** Windows ARM64 is selected on another host without an explicit C driver
- **THEN** use the existing Zig bootstrap for the hosted C runtime and static link. Preserve MSVC-targeted Cranelift code and require a PE32+ ARM64 executable without MinGW runtime DLLs. Explicit driver overrides take precedence.

#### Scenario: Freestanding runtime
- **WHEN** building the x64 types object without a CRT
- **THEN** YAML checks and directory enumeration MUST avoid unprovided C string and sort imports. Filtering a sorted walk preserves sibling order.
