//! Checker-only fixtures: no rejected initializer or Wang program is executed.
use wang_core::driver::build_sources;

fn project(body: &str) -> String {
    format!(
        r#"
const observed = inspect();
const later_src = b"ab";
const later: memview = later_src.View();
fn inspect() -> int32 {{
    const items = [1, 2];
    {body}
}}
fn reads(value: int32) -> bool {{ return value == later.Len(); }}
fn safe(value: int32) -> bool {{ return value > 0; }}
fn main() {{}}
"#
    )
}

fn blocked(body: &str) {
    let source = project(body);
    let issues = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
    assert_eq!(issues.len(), 1, "{body}: {issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{issues:?}");
    let span = issue.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "inspect()");
    assert!(issue.notes[0].contains("read in `reads` at "));
    assert!(issue.notes[1].contains("`later` has no valid default"));
}

fn accepted(source: &str) {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
        .unwrap_or_else(|issues| panic!("{source}: {issues:?}"));
}

#[test]
fn all_query_methods_follow_an_immutable_local_chain() {
    for method in ["Where", "Map", "Any", "All", "Count", "First"] {
        blocked(&format!(
            "const original = reads; const copied = original;
             const result = items.{method}(copied); return 0;"
        ));
    }
    for ty in ["List<int32>", "ReadOnlyList<int32>"] {
        blocked(&format!(
            "const values: List<int32> = [1, 2]; const rows: {ty} = values;
             const predicate = reads; return rows.Count(predicate);"
        ));
    }
}

#[test]
fn aliases_capture_the_binding_not_its_future_spelling() {
    blocked(
        "const predicate = reads; const copied = predicate;
         if (true) { const predicate = safe; return items.Count(copied); }
         return 0;",
    );
    blocked(
        "const predicate = safe;
         { const predicate = reads; const copied = predicate; return items.Count(copied); }",
    );
    // A block-local shadow is not visible after leaving that block.
    blocked(
        "const predicate = reads;
         { const predicate = safe; const ok = items.Count(predicate); }
         return items.Count(predicate);",
    );
}

#[test]
fn inner_mutable_and_early_exits_do_not_leak_targets() {
    let unproven = project(
        "const predicate = reads;
         { var predicate = reads; predicate = safe;
           const copied = predicate; return items.Count(copied); }",
    );
    let issues = build_sources("main.wang", &[("main.wang".into(), unproven.clone())]).unwrap_err();
    let [issue] = issues.as_slice() else { panic!("{issues:?}") };
    assert_eq!(issue.code.as_deref(), Some("E_DELEGATE_ESCAPE"));
    let span = issue.span.unwrap();
    assert_eq!(&unproven[span.start as usize..span.end as usize], "copied");
    let ready = unproven.replace(
        "const observed = inspect();\nconst later_src = b\"ab\";\nconst later: memview = later_src.View();",
        "const later_src = b\"ab\";\nconst later: memview = later_src.View();\nconst observed = inspect();",
    );
    assert_ne!(ready, unproven);
    // Reordering global initialization cannot make a runtime delegate an immutable LINQ predicate.
    let issues = build_sources("main.wang", &[("main.wang".into(), ready.clone())]).unwrap_err();
    let [issue] = issues.as_slice() else { panic!("{issues:?}") };
    assert_eq!(issue.code.as_deref(), Some("E_DELEGATE_ESCAPE"));
    let span = issue.span.unwrap();
    assert_eq!(&ready[span.start as usize..span.end as usize], "copied");
    // Both arms are considered. The first returns before the second is scanned.
    accepted(&project(
        "const predicate = safe;
         if (items.Len() > 0) { const predicate = reads; return 1; }
         else { return items.Count(predicate); }",
    ));
}

#[test]
fn references_skipped_queries_and_empty_receivers_are_not_calls() {
    accepted(&project(
        "const callback = reads; const unused = callback;
         if (false && items.Any(callback)) { return 0; }
         while (false) { const copy = callback; return items.Count(copy); }
         return items.Count();",
    ));
    accepted(
        r#"
const observed = inspect();
const later_src = b"ok";
const later: memview = later_src.View();
fn inspect() -> int32 {
    const callback = reads_any;
    return List.New().Count(callback);
}
fn reads_any(value: any) -> bool { return later.Len() > 0; }
fn main() {}
"#,
    );
}

#[test]
fn alias_can_read_an_earlier_initialized_global() {
    accepted(
        r#"
const ready_src = b"ok";
const ready: memview = ready_src.View();
const observed = inspect();
fn inspect() -> int32 {
    const rows: List<int32> = [1, 2];
    const visible: ReadOnlyList<int32> = rows;
    const predicate = reads;
    const saved = predicate;
    return rows.Count(predicate) + visible.Count(saved);
}
fn reads(value: int32) -> bool { return value == ready.Len(); }
fn main() {}
"#,
    );
}
