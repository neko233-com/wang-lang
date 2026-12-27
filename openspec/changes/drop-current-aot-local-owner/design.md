## Context

Assignment acquires a new value before releasing the old one. A cleanup that stores the initial SSA value conflicts with this rule.

## Decisions

Register cleanup after defining the local variable. At every exit, resolve the current SSA value for that particular declaration and apply its type's release operation. Existing temporary, local strong proof, local arena and record handling retain their dedicated paths.

## Risks / Trade-offs

Failure while computing a replacement still owns the old value. Failures after publication must release the replacement. Test both paths and a branch with a live alias. This change grants no new ownership conversions or sharing across workers.
