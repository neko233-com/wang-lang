## ADDED Requirements

### Requirement: Checked function references in annotations

Unquoted callback paths MUST name accessible synchronous functions or methods. ShowIf, HideIf, EnableIf and DisableIf accept a field or a zero-argument bool callback. Button(onClick=...) and OnValueChanged accept at most one explicit argument. Metadata MUST preserve spelling without executing a callback. Quoted strings and plain button captions keep their literal meaning.

#### Scenario: A method on the current class

- **WHEN** `@ShowIf(Work.CanEdit)` refers to a synchronous parameterless bool method on Work
- **THEN** reflection returns Work.CanEdit and no method is invoked.

#### Scenario: Missing or ineligible target

- **WHEN** an action is missing, private to an imported module or has two parameters
- **THEN** compilation reports E_ANNOTATION_CALLBACK.

#### Scenario: Existing field condition

- **WHEN** `@ShowIf(enabled)` occurs on a field of a class with an enabled field
- **THEN** the existing field spelling is preserved.

### Requirement: Explicit player projection

The compiler MUST strip Editor-prefixed annotations and EditorOnly declarations when --strip-editor is selected. It MUST also drop functions and methods carrying Editor.Button, Editor.Toolbar, Editor.Preview, Editor.Predicate, Editor.OnChanged or Editor.OnValueChanged. Field storage and unrelated metadata MUST survive. Imports from Editor directories MUST be refused. The same projection MUST be applied before metadata generation and source-bearing Web output.

#### Scenario: A shared player class includes an editor method and an annotated game field

- **WHEN** compiling a player with --strip-editor
- **THEN** the method body and Editor annotations are absent while the ordinary field and third-party labels survive.

#### Scenario: A player still refers to a removed method

- **WHEN** live game code calls an editor-only method
- **THEN** normal checking fails before publication.
