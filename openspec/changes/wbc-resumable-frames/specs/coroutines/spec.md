## ADDED Requirements

### Requirement: WBC non-blocking resumable frames
WBC MUST suspend a resumable task at `await` by saving its bytecode PC and live registers and releasing its worker thread, then resume from the saved PC when the awaited target becomes terminal. Suspension MUST preserve owned value aliasing and Arc/token reference counts, enforce a 256 active resumable-task capacity, drop cancelled frames synchronously, reject awaited ancestor cycles as task failures, and drain spawned root tasks before normal process exit.

#### Scenario: Multiple awaits and ownership values
- **WHEN** a WBC async task awaits two gated tasks while holding string/bool/Arc captures and aliases
- **THEN** VM and WBC outputs match, the second await suspends without blocking a worker, and Arc counts return to baseline after completion.

#### Scenario: Capacity, cancellation and drain
- **WHEN** 256 resumable tasks are suspended and a 257th is launched
- **THEN** the 257th task fails without retaining captures, cancellation releases suspended captures synchronously, slots are reusable, and unjoined roots finish before WBC exit.

#### Scenario: Ancestor and panic parity
- **WHEN** a WBC task synchronously joins an ancestor, awaits an ancestor, panics, or fails with division by zero
- **THEN** synchronous join returns false, awaited ancestor/panic cases fail the task with the same `wang: task panic:` stderr line as VM, and outcomes match VM/native.
