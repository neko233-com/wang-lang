## MODIFIED Requirements

### Requirement: Indexed sequence traversal
Wang MUST accept `for value in sequence` and `for index, value in sequence` for List, Array and ReadOnlyList. Evaluate the sequence once, fix its length at entry, read elements in order and bind an optional immutable zero-based index and the immutable current element. Preserve body-local shadowing, cleanup and control flow across VM, WBC and native AOT.

#### Scenario: Iterating game slots
- **WHEN** a loop skips one slot, observes later updates or exits early
- **THEN** each index denotes the original position and the element is read at that iteration.

#### Scenario: Invalid bindings
- **WHEN** pair names coincide, the input is a range or not indexable, or a binding is assigned
- **THEN** the compiler MUST reject the program.

#### Scenario: Navigation
- **WHEN** looking up or renaming either source binding
- **THEN** local navigation MUST report only real source occurrences in that scope.
