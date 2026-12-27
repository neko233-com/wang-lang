## Why

WBC currently draws Math.Random and Random.Float from distinct process-wide counters. Rooms interfere, the first draw repeats after a restart, and a failed reload changes the next result. This breaks game replay with an explicit VM seed.

## What Changes

- Use the VM's xorshift64 stream for interpreted source and its WBC exports.
- Stage candidate draws until installation. Preserve a worker's own stream across suspension.
- Keep Wang signatures, WBC encoding and native process seeding unchanged.

## Capabilities

### Modified Capabilities

- `interpreter` — seeded VM and WBC replay.

## Impact

Changes WBC random sequences and UUID draws, including programs that depended on an implicit process-wide sequence. Use an explicit VM seed for replay.
