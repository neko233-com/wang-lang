use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Vm};

fn checked(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn self_and_forward_reads_of_required_globals_are_rejected_at_the_use() {
    for (source, read) in [
        ("const view: memview = view; fn main() {}", "view"),
        (
            "const a: memview = later; const later_src = b\"\"; const later: memview = later_src.View(); fn main() {}",
            "later",
        ),
    ] {
        let issues = checked(source).unwrap_err();
        assert_eq!(issues.len(), 1, "{issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
        let span = issue.span.unwrap();
        assert_eq!(&source[span.start as usize..span.end as usize], read);
        assert!(issue.notes[0].contains("has no valid default"));
    }
}

#[test]
fn calls_and_receivers_follow_the_checked_direct_operation_graph() {
    let source = r#"
class Reader {
    unused: int32;
    fn inspect() -> int32 {
        return later.Len();
    }
}
const reader = new Reader { unused: 0 };
const observed: int32 = wrapper(true);
const later_src = b"wang";
const later: memview = later_src.View();
fn wrapper(take_branch: bool) -> int32 {
    if (take_branch) { return one_more(1); }
    return 0;
}
fn one_more(depth: int32) -> int32 {
    if (depth > 0) { return one_more(depth - 1); }
    return reader.inspect();
}
fn main() {}
"#;
    let issues = checked(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        "wrapper(true)"
    );
    assert!(issue
        .notes
        .iter()
        .any(|note| note.contains("Reader.inspect")));
    assert!(issue
        .notes
        .iter()
        .any(|note| note.contains("`later` has no valid default")));
}

#[test]
fn required_and_scalar_dependencies_are_ready_in_both_diamond_orders() {
    for (first, first_alias, second, second_alias) in [("left", "Left", "right", "Right"), ("right", "Right", "left", "Left")] {
        let entry = format!(
            r#"
import "{first}.wang" as {first_alias};
import "{second}.wang" as {second_alias};
fn main() {{
    Io.Println(Right.observed_size());
    Io.Println(Right.observed_scalar());
}}
"#
        );
        let program = build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry),
                (
                    "shared.wang".into(),
                    r#"
pub const backing_src = b"wang";
pub const backing: memview = backing_src.View();
pub const scalar: int = 7;
pub fn size() -> int32 { return backing.Len(); }
"#
                    .into(),
                ),
                ("left.wang".into(), r#"import "shared.wang" as Shared;"#.into()),
                (
                    "right.wang".into(),
                    r#"
import "shared.wang" as Shared;
const observed: int32 = peek();
const prior: int = Shared.scalar;
fn peek() -> int32 { return Shared.size(); }
pub fn observed_size() -> int32 { return observed; }
pub fn observed_scalar() -> int { return prior; }
"#
                    .into(),
                ),
            ],
        )
        .unwrap();
        let mut vm = Vm::new(BufferHost::new());
        vm.load(program, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), "4\n7\n");
    }
}

#[test]
fn existing_scalar_defaults_and_reachable_store_order_still_run() {
    let code = r#"
const numeric_snapshot: int = read_scalar();
var scalar: int = 7;
const ready_src = b"abc";
const ready: memview = ready_src.View();
const written: int32 = write_without_reading();
var later_src = b"wang";
var later: memview = later_src.View();
fn read_scalar() -> int {
    return scalar;
}
fn write_without_reading() -> int32 {
    later = b"ignored".View();
    if (false && later.Len() > 0) {
        return later.Len();
    }
    while (false) {
        return later.Len();
    }
    for unused in 2..2 {
        return later.Len();
    }
    if (!false) { return ready.Len(); }
    return later.Len();
}
fn main() {
    Io.Println(numeric_snapshot);
    Io.Println(scalar);
    Io.Println(written);
    Io.Println(later.Len());
}
"#;
    let program = checked(code).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "0\n7\n3\n4\n");
}

#[test]
fn a_local_named_like_a_later_global_is_not_a_global_read() {
    let program = checked(
        r#"
const early: int32 = helper();
const later_src = b"wang";
const later: memview = later_src.View();
fn helper() -> int32 {
    const later = b"safe".View();
    return later.Len();
}
fn main() { Io.Println(early); }
"#,
    )
    .unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "4\n");
}

#[test]
fn detached_body_is_later_but_its_evaluated_argument_is_not() {
    let program = r#"
const kickoff: int32 = setup();
const later_src = b"wang";
const later: memview = later_src.View();
fn worker(n: int32) { Io.Println(later.Len() + n); }
fn setup() -> int32 {
    wang func worker(1);
    return 1;
}
fn main() {}
"#;
    checked(program).unwrap();
    let invalid = program.replace("worker(1)", "worker(later.Len())");
    let issues = checked(&invalid).unwrap_err();
    assert_eq!(issues[0].code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
}

#[test]
fn initializer_types_follow_source_order_even_before_annotated_globals() {
    let program = checked(r#"
class Word { value: int; }
const z_word = new Word { value: 42 };
const a_read: int = z_word.value;
const z_read = z_word.value;
fn main() {
    Io.Println(a_read);
    Io.Println(z_read);
}
"#).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "42\n42\n");
}

#[test]
fn unresolved_implicit_forward_type_is_rejected_at_the_read() {
    let source = "const first: int = later; const later = 7; fn main() {}";
    let issues = checked(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].code.as_deref(), Some("E_GLOBAL_INFERENCE"));
    let span = issues[0].span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "later");
}

#[test]
fn boolean_match_initialization_visits_only_selected_results_and_applicable_guards() {
    let source = include_str!("../../../tests/F2GlobalInitMatch.test.wang");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(source).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "7\n11\n22\n31\n1\n");
}

#[test]
fn boolean_match_initialization_preserves_reachable_reads_and_exact_spans() {
    for expr in [
        "match (later.Len() > 0) { true => 1, _ => 0 }",
        "match (true) { true if (later.Len() > 0 && false) => 1, _ => 0 }",
        "match (true) { true if (decision) => 1, _ => later.Len() }",
        "match (decision) { true if (true) => 1, false if (later.Len() > 0) => 2, _ => 3 }",
        "match (true) { true if (false) => 1, _ => match (false) { false => later.Len(), _ => 2 } }",
        "match (0) { 0 => later.Len(), _ => 0 }",
    ] {
        let source = format!(
            "var decision: bool = false; const early: int32 = {expr}; \
             const view_backing = b\"wang\"; const later: memview = view_backing.View(); fn main() {{}}"
        );
        let issues = checked(&source).unwrap_err();
        assert_eq!(issues.len(), 1, "{expr}: {issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"), "{expr}");
        let span = issue.span.unwrap();
        assert_eq!(span.start as usize, source.find("later").unwrap(), "{expr}");
        assert_eq!(&source[span.start as usize..span.end as usize], "later");
    }
}

#[test]
fn boolean_match_initialization_reports_only_the_reachable_helper() {
    let source = r#"
const early: int32 = inspect();
const later_src = b"wang";
const later: memview = later_src.View();
fn inspect() -> int32 {
    return match (false) {
        true if (dead_guard()) => 1,
        _ => read_view(),
    };
}
fn dead_guard() -> bool { return later.Len() > 0; }
fn read_view() -> int32 { return later.Len(); }
fn main() {}
"#;
    let issues = checked(source).unwrap_err();
    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.code.as_deref(), Some("E_GLOBAL_INIT_ORDER"));
    let span = issue.span.unwrap();
    assert_eq!(&source[span.start as usize..span.end as usize], "inspect()");
    assert!(issue.notes.iter().any(|n| n.contains("read in `read_view`")));
}

#[test]
fn boolean_match_initialization_still_checks_all_arms_and_static_coverage() {
    let source = "const early: int32 = match (true) { true => 1, false => false }; fn main() {}";
    let issues = checked(source).unwrap_err();
    assert!(issues
        .iter()
        .any(|issue| issue.message.contains("type mismatch")));
    for (arms, code) in [
        ("true => 1", "E_MATCH_MISSING"),
        ("_ => 1, false => 2", "E_MATCH_UNREACHABLE"),
        ("[1] => 1, _ => 2", "E_MATCH_PATTERN"),
    ] {
        let source = format!("const early: int32 = match (true) {{ {arms} }}; fn main() {{}}");
        let issues = checked(&source).unwrap_err();
        assert!(
            issues.iter().any(|issue| issue.code.as_deref() == Some(code)),
            "{issues:?}"
        );
    }
}
