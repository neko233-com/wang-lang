# Built-in cron

`cron` is part of the Wang standard library, not an external package. No
`wang.toml` dependency is required.

```wang
import cron;
import datetime;

fn main() {
    const schedule = cron.parse("*/15 9-18 * * MON-FRI");
    const next = schedule.next_after(datetime.now().to_epoch_ms());
    Io.Println(datetime.from_epoch_ms(next).to_iso8601());
}
```

The source is embedded in the compiler and VM (`crates/wang-core/stdlib/Cron.wang`).
The implementation is pure Wang, so the interpreter, native AOT, Wasm, and
`.wanglib` share it.

## Supported syntax

- Five fields: `minute hour day-of-month month day-of-week`
- `*`, `?`, lists (`a,b`), ranges (`a-b`), steps (`*/n`, `a-b/n`, `a/n`)
- Month names `JAN`..`DEC`
- Weekday names `SUN`..`SAT`
- Day-of-week `0` and `7` both mean Sunday
- Standard day rule: when both day-of-month and weekday are restricted, either
  may match; when one is `*`, the other controls
- Fixed-offset schedules through `parse_at`

Not supported yet: seconds field, aliases such as `@daily`, and IANA/DST-aware
schedules. Use `datetime` fixed offsets for now.

## Sunday and stepped ranges

Use `0 9 * * 7`, `0 9 * * 0` or `0 9 * * SUN` for the same weekly event.
For example, `cron.parse_at("15 0 * * 0,SUN,7", 480)` fires once on Sunday
at 00:15 UTC+08:00 (Saturday 16:15 UTC), not three times. A restricted
day-of-month still combines with a restricted weekday using OR.

An explicit weekday range uses ascending endpoints 0 through 7. Steps start
at the left endpoint. Only selected values are folded from 7 to 0, then
duplicates are discarded. Thus `5-7/2` means Friday and Sunday, while
`4-7/2` means Thursday and Saturday. `SUN` always spells 0: use `FRI-7`,
not the descending range `FRI-SUN`. Descending ranges and weekday 8 are
invalid. Wildcards still cover 0 through 6; `*/2` selects Sunday, Tuesday,
Thursday and Saturday.

A positive step larger than the remaining span stops expansion at the current
value, including at the int64 maximum. Nonpositive steps are invalid. The
Sunday fix changes no other field bounds. Rebuild programs and archives to
use [the corrected parser](../openspec/changes/expand-weekday-sunday-alias/verification.md);
older versions reject explicit 7. For a mixed deployment, spell Sunday as
`SUN` or `0` and use lists such as `FRI,SUN` for ranges ending in 7.

## API

| Function | Result |
|---|---|
| `parse(expression)` | `CronSchedule` in UTC |
| `parse_at(expression, offset_minutes)` | schedule in a fixed offset |
| `next(expression, from_epoch_ms)` | one next epoch-ms |
| `next_at(expression, from_epoch_ms, offset)` | offset-aware next |
| `matches(expression, epoch_ms)` | boolean |

`CronSchedule` methods: `expression`, `offset`, `with_offset`,
`matches_epoch_ms`, `matches_date`, `next_after`, `next_matches`.

`matches_date(year, month, day, hour, minute)` tests explicit local civil fields. Invalid Gregorian dates (including impossible leap days and month/day combinations) and out-of-range clock fields return false, even for a wildcard schedule or a day-of-month/weekday OR rule. Weekday and leap calculations use the exact proleptic Gregorian 400-year cycle, so any signed int64 year is handled without overflowing calendar intermediates. This does not change epoch-based matching, fixed offsets, successor search, or cron expression syntax.

## Matching a minute vs. finding the next one

`matches_epoch_ms` tests the **containing** local minute. Offsets are whole
minutes; -1 ms in UTC still belongs to 23:59 on the previous day. In contrast,
`next_after` and the `next` wrappers skip the containing minute, even at its
exact start. For example, an every-minute rule returns 0 from either -1 or
-60000 ms. Each step of `next_matches` uses the same strict rule.

The search can jump across months, days and hours. It considers at most the
first later minute through 5 × 366 days after that candidate, inclusive.
It stops earlier at the last signed int64 millisecond minute start,
9223372036854720000. From one millisecond before that boundary, an
every-minute rule still returns the boundary. Starting there or later, or
finding no match in the window, triggers the existing
`cron: no match within five years for ...` panic. This is not a saturating API.

Rebuild programs and archives to pick up the
[minute-domain calculation](../openspec/changes/guard-cron-minute-domain/validation.md).
Earlier binaries can miss valid events near the upper limit or evaluate a
shifted minute on the wrong date at either end. No field syntax, timezone
database, `datetime` conversion or public signature changes.

## Test

```powershell
wang run examples\StdlibDatetimeCron.wang
wang test crates/wang-core/stdlib/tests/Cron.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/Cron.test.wang --strict --native -j 1
```

## Recoverable bounded successor and match batches

`CronSchedule.try_next_after(epoch_ms, max_minutes) -> NextResult` searches from the first minute strictly after the containing minute, through at most max_minutes successive minute starts (inclusive). Accepted horizon is 1..2,635,201 minutes, preserving the original five-year upper bound when set to its maximum. Calendar/month/day/hour skips use the same algorithm and fixed offset as the existing method.

`CronSchedule.try_next_matches(epoch_ms, count, max_minutes) -> MatchesResult` returns exactly count ordered matches under **one total horizon** from the initial input; it does not reset the horizon for every match. The accepted count is 0..4,096. A zero count returns a successful empty list under a valid horizon. Neither method mutates the schedule. Use a schedule produced by the existing parser; this is not a recoverable cron-expression parser.

- Successful result has `ok=true` and empty code, with epoch_ms or detached times list. Epoch value zero is valid, so always check ok.
- `invalid_limit` indicates invalid caller configuration; `no_match_within_horizon` indicates the requested successor or all requested matches cannot be found within the specified window; `range_exhausted` means that the window reached/passed the last representable int64 millisecond minute start and no further match occurred.
- Failure has `ok=false`, epoch_ms zero or empty times. No partial batch is exposed. Search remains in minute arithmetic until a hit so conversion to milliseconds never wraps. Existing `next_after` retains its previous panic behavior and exact horizon.
- The horizon and output count bound algorithmic search/result scope, not a latency/deadline or CPU reservation. No named IANA timezone or DST behavior is added.

Focused Mac arm64 acceptance: actual embedded Cron VM/native each passed 15/15, including final range, impossible date and whole-batch refusal. Actual CLI source VM, WBC archive and native passed the scoped Cron fixture.

Strict ownership: `with_offset` now returns a fresh snapshot of the five parsed calendar value lists instead of retaining aliases into the original schedule. It preserves expression, exact selected values, day rules and requested fixed offset. Future mutation of exposed implementation lists on one schedule does not alter the other. Normal parsed lists have bounded calendar field cardinalities.
