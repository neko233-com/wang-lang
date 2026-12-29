//! Deterministic non-allocating range preflight and checked unsupported lanes.
use wang_core::{driver::build_sources, ir::{checked_list_insert_range,checked_list_range,ListRangeLane}};
#[test]
fn list_range_preflight_does_not_allocate_large_inputs() {
    let max = i32::MAX as usize;
    assert_eq!(checked_list_range(0,0,0), Some(0..0));
    assert_eq!(checked_list_range(5,5,0), Some(5..5));
    assert_eq!(checked_list_range(5,1,3), Some(1..4));
    for (len, index, count) in [(5,-1,0),(5,0,-1),(5,6,0),(5,3,3),(5,0,i64::MAX),(max+1,0,0)] {
        assert!(checked_list_range(len,index,count).is_none());
    }
    assert_eq!(checked_list_insert_range(max-2,(max-2) as i64,2), Some(max-2));
    assert!(checked_list_insert_range(max,0,1).is_none());
    assert!(checked_list_insert_range(1,0,usize::MAX).is_none());
    assert!(ListRangeLane::decode(-1).is_none());
    assert!(ListRangeLane::decode(5).is_none());
    assert!(ListRangeLane::decode(30).is_none()); // unsupported Rc option layout
}
#[test]
fn list_range_refuses_readonly_mutations_and_unsupported_types() {
    for source in [
        "fn f(x:ReadOnlyList<int32>, y:ReadOnlyList<int32>) { x.InsertRange(0,y); } fn main() {}",
        "fn f(x:ReadOnlyList<int32>) { x.RemoveRange(0,0); } fn main() {}",
        "fn main(){ const x: List<bytes> = List.New(); x.GetRange(0,0); }",
        "fn main(){ const x: List<Option<int32>> = List.New(); x.LastIndexOf(Option.None()); }",
        "fn main(){ const x: List<int32> = List.New(); const y: List<string> = List.New(); x.InsertRange(0,y); }",
        "fn main(){ const x: List<int32> = List.New(); x.GetRange(0,\"1\"); }",
    ] {
        assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err(), "{source}");
    }
}
