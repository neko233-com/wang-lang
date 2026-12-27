# WBC built-in package coverage

## Purpose

Require executable package-level coverage and numeric parity for the checked WBC backend.

## Requirements

### Requirement: Direct WBC coverage of registered packages
The regression suite SHALL discover each built-in package's declared Wang tests from the checked project, require complete WBC lowering, and execute each runnable test in a fresh WBC instance.

#### Scenario: Registered suites
- **WHEN** a package has direct `@Test` functions and an unrelated main
- **THEN** every runnable test executes through the encoded and loaded WBC image regardless of main's calls

#### Scenario: Missing coverage
- **WHEN** a package is absent, a test cannot be lowered or a suite has no runnable tests
- **THEN** the gate fails and identifies the affected package

### Requirement: Numeric conversion at WBC boundaries
The WBC execution path SHALL preserve raw integer encodings and apply the VM's canonical NaN rules to numeric float64 conversions.

#### Scenario: Signaling NaN with payload
- **WHEN** bytes containing a signed NaN are decoded and re-encoded as a float64
- **THEN** the numeric encoding is canonical and the source bytes read as uint64 remain unchanged

#### Scenario: Checked integer conversion
- **WHEN** a checked expression casts an integer literal to an unsigned type
- **THEN** WBC uses the declared width and sign before applying any allowed promotion

### Requirement: Verified method calls in loop conditions
WBC guards SHALL admit checked class and interface method calls under the same signature verification, short-circuit evaluation, and fresh Bool proof as other guards.

#### Scenario: Conditional stream reader
- **WHEN** a loop calls a method on a reader or interface to decide whether to continue
- **THEN** each reachable check evaluates the method exactly once and consumes the current result

#### Scenario: Invalid guard
- **WHEN** the guard does not produce a fresh Bool on all paths
- **THEN** verification refuses the graph
