## ADDED Requirements

### Requirement: Consistent editor binding sites

In a program with a checked editor entry, Wang MUST validate editor roles on both the root and directly imported files. It MUST reject a factory in the entry file, a factory acting as a handler and a role on an incompatible declaration. A qualified callback whose receiver is ambiguous with a module alias MUST fail. Third-party metadata remains independent.

#### Scenario: A misplaced button is moved into a separate module

- **WHEN** a directly imported class has a button method without a form
- **THEN** the checker diagnoses the misplaced binding in the imported source before dispatch.

#### Scenario: An SDK factory doubles as a handler

- **WHEN** a host also has an event role or an action selects the factory
- **THEN** validation rejects the conflict and identifies the factory.

#### Scenario: Both a form and a module use the same identifier

- **WHEN** a qualified reference can select a member of the form or an imported function
- **THEN** the compiler reports the ambiguity before generating a call.

#### Scenario: A caller expects source checks on an already compiled executable

- **WHEN** wang run receives a .wanglib archive with --editor-entry or --strip-editor
- **THEN** the CLI MUST refuse the source-only mode before loading or watching the archive, including in JSON diagnostic mode. Program arguments following -- remain ordinary data.
