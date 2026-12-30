//! Shared range and stable observable failure codes for checked timer Tasks.

pub const MAX_TASK_DELAY_MS: i64 = 60_000;
/// Process-local active timer quota; entries are allocated only when needed.
pub const DEFAULT_ACTIVE_TIMER_CAPACITY: usize = 65_536;
pub const MAX_ACTIVE_TIMER_CAPACITY: usize = 1_000_000;

fn parse_active_timer_capacity(value: Option<&str>) -> Result<usize, DeadlineFailure> {
    let Some(value) = value else { return Ok(DEFAULT_ACTIVE_TIMER_CAPACITY); };
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DeadlineFailure::ServiceUnavailable);
    }
    let count = value.bytes().try_fold(0usize, |n, d| n.checked_mul(10)?.checked_add(usize::from(d - b'0')))
        .filter(|n| (1..=MAX_ACTIVE_TIMER_CAPACITY).contains(n));
    count.ok_or(DeadlineFailure::ServiceUnavailable)
}

/// Read once per process, before timer admission; invalid values fail closed.
pub(crate) fn active_timer_capacity() -> Result<usize, DeadlineFailure> {
    static CAPACITY: std::sync::OnceLock<Result<usize, DeadlineFailure>> = std::sync::OnceLock::new();
    *CAPACITY.get_or_init(|| match std::env::var("WANG_TIMER_CAPACITY") {
        Ok(value) => parse_active_timer_capacity(Some(&value)),
        Err(std::env::VarError::NotPresent) => parse_active_timer_capacity(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(DeadlineFailure::ServiceUnavailable),
    })
}

#[cfg(test)]
mod capacity_tests {
    use super::*;
    #[test]
    fn timer_capacity_is_explicit_and_checked_without_large_allocations() {
        assert_eq!(parse_active_timer_capacity(None), Ok(65_536));
        for count in ["1", "256", "257", "512", "1000000"] {
            assert_eq!(parse_active_timer_capacity(Some(count)), Ok(count.parse().unwrap()));
        }
        for bad in ["", "0", "-1", "+1", " 512", "512 ", "1000001", "999999999999999999999999999999999999"] {
            assert_eq!(parse_active_timer_capacity(Some(bad)), Err(DeadlineFailure::ServiceUnavailable));
        }
    }
}

pub fn task_delay_ms(value: i64) -> Option<u64> {
    u64::try_from(value)
        .ok()
        .filter(|value| *value <= MAX_TASK_DELAY_MS as u64)
}

/// Same values as the private Win64 native runtime. Zero is reserved for a
/// Task with no own deadline failure, not a success or terminal predicate.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeadlineFailure {
    OutOfRange = 1,
    Capacity = 2,
    ServiceUnavailable = 3,
}
