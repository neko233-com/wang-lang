## Why
Native Windows os.exec quoted the cmd /C switch, which changed an exit code of 7 to 1.

## What Changes
Preserve simple switches, keep argument escaping and test both output streams.

## Capabilities
### Modified Capabilities
- `stdlib-fs` specifies Windows argv transfer.

## Impact
Windows native runtime only.
