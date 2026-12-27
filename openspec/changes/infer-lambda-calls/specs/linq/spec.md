## ADDED Requirements

### Requirement: Concrete callback signatures

Mapping callbacks MUST infer the result of synchronous non-generic Wang function calls, concrete fields and methods, and supported fixed-signature text and numeric operations. The normal checker MUST validate every synthesized function body and reject captured outer locals, void results and incompatible call arguments.

#### Scenario: Player projection
- **WHEN** a query reads a field or calls a concrete method on each player
- **THEN** VM, WBC and native preserve element order and execute each call once per selected element.

#### Scenario: Typed transform and skipped inputs
- **WHEN** an Option or Result transform uses a checked helper
- **THEN** the mapper preserves the other branch, its payload and short-circuit behavior.

#### Scenario: Lexical shadowing
- **WHEN** an argument references an outer binding shadowing a module global
- **THEN** the checker rejects the capture with `E_LAMBDA_CONTEXT` before callback lowering.
