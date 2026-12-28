use wang_core::{driver::build_sources, ownership, source::Diagnostic};

const CELL: &str = "
class Cell {
    n: int32;
    @ReturnsSelf pub fn bump() -> Cell { self.n += 1; return self; }
    @ReturnsSelf fn maybe(flag: bool) -> Cell {
        if (flag) { return self; }
        self.n += 2;
        return self;
    }
}";

fn strict(source: &str) -> Vec<Diagnostic> {
    let full = format!("{CELL}\n{source}");
    let p = build_sources("main.wang", &[("main.wang".into(), full)]).unwrap();
    ownership::check(&p)
}

fn one(source: &str, code: &str) {
    let errors = strict(source);
    assert_eq!(errors.len(), 1, "{source}: {errors:?}");
    assert_eq!(errors[0].code.as_deref(), Some(code), "{errors:?}");
}

#[test]
fn owned_chains_and_discarded_results_are_accepted() {
    let e = strict(
        "fn make() -> Cell { return new Cell {n:0}.bump().maybe(false); }
        fn use_cell() { const c = make(); c.bump(); c.maybe(true); AssertEq(c.n, 4); }",
    );
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn receiver_origin_survives_chains_and_container_stores() {
    one(
        "fn bad(c:Cell) -> any { const a:any=c.bump(); return a; }",
        ownership::E_BORROW_ESCAPE,
    );
    one("fn bad(c:Cell,b:bool)->Cell{const own=new Cell{n:0}; return (match (b){true=>own,false=>c}).bump();}", ownership::E_BORROW_ESCAPE);
    one(
        "fn bad(c:Cell) -> Cell { return c.bump().maybe(true); }",
        ownership::E_BORROW_ESCAPE,
    );
    one(
        "fn bad(c:Cell) { const xs:List<Cell> = List.New(); xs.Push(c.bump()); }",
        ownership::E_BORROW_ESCAPE,
    );
    one(
        "fn bad(c:Cell) { const a = c.bump(); a.n = 3; }",
        ownership::E_BORROW_WRITE,
    );
    one(
        "fn bad(c:Cell) { c.maybe(true).n = 3; }",
        ownership::E_BORROW_WRITE,
    );
    one(
        "class Other { fn bump() -> Other { return self; } }",
        ownership::E_BORROW_ESCAPE,
    );
}

#[test]
fn materializing_the_result_transfers_an_owned_local() {
    one(
        "fn bad() { const x = new Cell { n:1 }; const y = x.bump().bump(); x.bump(); }",
        ownership::E_MOVE_USE,
    );
}

#[test]
fn annotation_is_a_checked_contract_even_without_strict_mode() {
    for source in [
        "class C { @ReturnsSelf fn bad(other:C) -> C {return other;} }",
        "class C { @ReturnsSelf fn bad() -> C {return new C {};} }",
        "class C { @ReturnsSelf fn bad() -> C {const a = self; return a;} }",
        "class C { @ReturnsSelf fn bad() -> C {if(true){return self;} return new C {};} }",
        "class C { @ReturnsSelf fn bad() -> C {{const self = new C {}; return self;}} }",
        "class C { @ReturnsSelf fn bad() {} }",
        "class C { @ReturnsSelf(1) fn bad() -> C {return self;} }",
        "class C { @ReturnsSelf @ReturnsSelf fn bad() -> C {return self;} }",
        "@ReturnsSelf fn bad() -> int32 {return 1;}",
    ] {
        let e =
            build_sources("main.wang", &[("main.wang".into(), source.to_string())]).unwrap_err();
        assert!(
            e.iter()
                .any(|d| d.code.as_deref() == Some("E_RETURNS_SELF")),
            "{source}: {e:?}"
        );
    }
}

#[test]
fn receiver_moves_after_arguments_even_under_casts() {
    assert!(strict(
        "fn good() { const x = new Cell { n:1 }; const y = x.maybe(x.n>0).maybe(x.n>0); y.bump(); }"
    )
    .is_empty());
    for value in ["x.bump() as Cell", "(x.bump() as any) as Cell"] {
        one(
            &format!("fn bad() {{ const x = new Cell {{ n:1 }}; const y = {value}; x.bump(); }}"),
            ownership::E_MOVE_USE,
        );
    }
    one(
        "fn bad(x: Cell) -> any { return x.maybe(x.n>0) as any; }",
        ownership::E_BORROW_ESCAPE,
    );
}

#[test]
fn qualified_methods_have_the_same_origin_rules() {
    let project = build_sources("main.wang", &[
        ("cell.wang".into(),CELL.replace("class Cell","pub class Cell")),
        ("main.wang".into(),"import \"cell.wang\" as other; fn leak(c: other.Cell) -> other.Cell { return c.bump(); }".into()),
    ]).unwrap();
    let d = ownership::check(&project);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code.as_deref(), Some(ownership::E_BORROW_ESCAPE));
}
