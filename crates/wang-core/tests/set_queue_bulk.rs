//! Scoped Set size preflight and denied collection mutation/type combinations.
use wang_core::{driver::build_sources, ir::SetBulkOp};

#[test]
fn set_and_queue_reject_unsupported_or_readonly_mutations() {
    let cases = [
        "fn f(a: ReadOnlySet<string>, b: ReadOnlySet<string>) { a.AddRange(b); } fn main() {}",
        "fn f(a: ReadOnlySet<string>, b: ReadOnlySet<string>) { a.RemoveRange(b); } fn main() {}",
        "fn main() { const a: Set<float64> = Set.New(); a.Union(a); }",
        "fn main() { const a: Set<Option<string>> = Set.New(); a.RemoveRange(a); }",
        "fn main() { const a: Set<string> = Set.New(); const b: Set<int32> = Set.New(); a.AddRange(b); }",
        "fn main() { const q: Queue<Option<string>> = Queue.New(); q.PeekOr(Option.Some(\"x\")); }",
        "fn main() { const q: Queue<int32> = Queue.New(); q.DequeueOr(\"x\"); }",
    ];
    for source in cases {
        assert!(build_sources("Main.wang", &[("Main.wang".into(),source.into())]).is_err(), "{source}");
    }
}

#[test]
fn set_bulk_bounds_preflight_without_allocating_huge_data() {
    use SetBulkOp::*;
    let m = i32::MAX as usize;
    assert!(AddRange.size_supported(m, m, true));
    assert!(Union.size_supported(m, m, true));
    assert!(!Union.size_supported(m, 1, false));
    assert!(!AddRange.size_supported(m, 1, false));
    assert!(AddRange.size_supported(m - 1, 1, false));
    assert!(RemoveRange.size_supported(m, m, false));
    assert!(Intersection.size_supported(m, m, false));
    assert!(!RemoveRange.size_supported(m + 1, 0, false));
    assert!(!Union.size_supported(usize::MAX, 1, false));
}
