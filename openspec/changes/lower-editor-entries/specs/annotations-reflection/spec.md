## MODIFIED Requirements

### Requirement: Checked compile-time name queries

Wang MUST check the single operand of `nameof` and `typeof` and return an ordinary string without evaluating the operand. `nameof` MUST return the selected declaration or member spelling. `typeof` MUST return the declared or inferred static type. The checker MUST reject unresolved, inaccessible or malformed targets. Ordinary annotations MUST admit declaration paths for `nameof` and named types for `typeof`. No runtime query opcode or new annotation metadata value is required.

#### Scenario: An imported class exposes a field used by inspector metadata

- **WHEN** source contains `@Editor.ShowIf(nameof(lib.Review.enabled))` and lib.Review declares enabled
- **THEN** reflection reads the string enabled, and a misspelled or private declaration is rejected.

#### Scenario: A query contains an index or function call

- **WHEN** `typeof(items.Get(99))` is checked for an empty list of int32
- **THEN** the result is int32 and no access or bounds trap occurs.

#### Scenario: Reflection retains guardrails

- **WHEN** `Reflect.New(typeof(Cell))` selects a short name shared by two classes
- **THEN** the same ambiguity diagnostic is emitted as for a direct string literal.

### Requirement: Checked function references in annotations

Unquoted callback paths MUST name accessible synchronous functions or methods. Editor.ShowIf and Editor.EnableIf accept a field or a zero-argument bool callback. Editor.Button(onClick=...) and Editor.OnValueChanged accept at most one explicit argument. Metadata MUST preserve spelling without executing a callback. Callback slots reject quoted strings. Plain button captions and unrelated metadata keep their literal meaning.

#### Scenario: A method on the current class

- **WHEN** `@Editor.ShowIf(Work.CanEdit)` refers to a synchronous parameterless bool method on Work
- **THEN** reflection returns Work.CanEdit and no method is invoked.

#### Scenario: Missing or ineligible target

- **WHEN** an action is missing, private to an imported module or has two parameters
- **THEN** compilation reports E_ANNOTATION_CALLBACK.

#### Scenario: Existing field condition

- **WHEN** `@Editor.ShowIf(enabled)` occurs on a field of a class with an enabled field
- **THEN** the existing field spelling is preserved.

### Requirement: Explicit player projection

The compiler MUST strip Editor-prefixed annotations and Editor.Only declarations when --strip-editor is selected. It MUST also drop functions and methods carrying Editor.Host, Editor.Register, Editor.Inspect, Editor.Button, Editor.Toolbar or Editor.Preview. Field storage and unrelated metadata MUST survive. Imports from Editor directories MUST be refused. The same projection MUST be applied before metadata generation and source-bearing Web output.

#### Scenario: A shared player class includes an editor method and an annotated game field

- **WHEN** compiling a player with --strip-editor
- **THEN** the method body and Editor annotations are absent while the ordinary field and third-party labels survive.

#### Scenario: A player still refers to a removed method

- **WHEN** live game code calls an editor-only method
- **THEN** normal checking fails before publication.

## ADDED Requirements

### Requirement: Native editor entry construction

Wang MUST lower one directly imported public, synchronous, parameterless `@Editor.Host` factory to ordinary typed calls in memory. It MUST reject manual main, multiple hosts, ambiguous or duplicate callbacks and quoted conditions. With `--editor-entry` a missing host MUST fail. Ordinary programs without a host MUST keep their entry. The player projection MUST never generate an editor entry.

#### Scenario: An editor form binds a method

- **WHEN** a host is imported and a class declares fields, a condition, a change handler and a button
- **THEN** the checker constructs a typed receiver from the host, dispatches the named functions through ordinary calls and reports changed fields and predicate results to the host.

#### Scenario: A project reorders methods

- **WHEN** an unrelated method is added or moved
- **THEN** action identity remains stable and the old identifier cannot silently invoke a different method.

#### Scenario: A legacy hand-written entry is supplied

- **WHEN** a user imports an editor host and also declares main, or requests an editor entry for an ordinary program
- **THEN** checking fails with an actionable diagnostic and no code runs.
