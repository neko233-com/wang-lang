use std::sync::Arc;

use wang_core::ast::{Expr, ExprKind};
use wang_core::driver::build_sources;
use wang_core::ir::{executable_body, Body, ConstructorPlan, Statement};
use wang_core::types::IntTy;
use wang_core::{CheckedProject, Diagnostic, Type};

const MAIN: &str = include_str!("../../../tests/fixtures/annotated-readonly-generic-locals/Main.wang");
const WEST: &str = include_str!("../../../tests/fixtures/annotated-readonly-generic-locals/West.wang");
const EAST: &str = include_str!("../../../tests/fixtures/annotated-readonly-generic-locals/East.wang");

fn check(main: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[
        ("main.wang".into(), main.into()),
        ("West.wang".into(), WEST.into()),
        ("East.wang".into(), EAST.into()),
    ])
}

fn initializer<'a>(body: &'a Body, target: &str) -> Option<&'a Expr> {
    body.instructions.iter().find_map(|ins| match &ins.op {
        Statement::Bind { name, init } if name.as_str() == target => Some(init),
        Statement::Scope(nested) => initializer(nested, target),
        _ => None,
    })
}

#[test]
fn readonly_generic_local_annotations_preserve_existing_checked_identity() {
    let p = check(MAIN).unwrap();
    let ownership = wang_core::ownership::check(&p);
    assert!(ownership.is_empty(), "{ownership:?}");
    assert_eq!(WEST, EAST);
    let west = p.modules[p.entry].aliases["West"];
    let east = p.modules[p.entry].aliases["East"];
    assert_ne!(west, east);

    let body = executable_body(&p, &p.functions[&format!("m{}::main", p.entry)]).unwrap().unwrap();
    let init = |name: &str| initializer(&body, name).expect("expected checked binding");
    let outer = ConstructorPlan::lower(&p, init("existing")).unwrap();
    let Type::Struct(outer_key) = &p.types[init("annotated").id as usize] else {
        panic!("annotated alias must keep exact original class")
    };
    assert!(matches!(&init("annotated").kind, ExprKind::Ident(id) if id == "existing"));
    assert_eq!(&outer.definition.key, outer_key);
    let origin = outer.definition.generic_instance.as_ref().unwrap();
    assert_eq!(origin.template, format!("m{}::Survey", p.entry));
    let west_key = format!("m{west}::$wang-class$Cell$int8$bool");
    let east_key = format!("m{east}::$wang-class$Cell$int8$bool");
    let west_ty = Type::Struct(west_key.clone());
    let east_ty = Type::Struct(east_key.clone());
    assert_eq!(origin.concrete_types, [west_ty.clone(), east_ty.clone()]);
    for key in [&west_key, &east_key] {
        assert_eq!(p.structs[key].generic_instance.as_ref().unwrap().concrete_types, [Type::Int(IntTy::I8), Type::Bool]);
    }
    for (name, expected) in [("inside_near", &west_ty), ("inside_far", &east_ty), ("after", &west_ty)] {
        let expression = init(name);
        let ExprKind::Call { callee, .. } = &expression.kind else { panic!("checked call") };
        let ExprKind::Field { base, name } = &callee.kind else { panic!("checked method") };
        assert_eq!(name, "Coordinate");
        assert_eq!(&p.types[base.id as usize], expected);
        assert_eq!(p.types[expression.id as usize], Type::Int(IntTy::I8));
    }
    let update = init("updated");
    assert_eq!(p.types[update.id as usize], west_ty);
    let update_plan = ConstructorPlan::lower(&p, update).unwrap();
    assert_eq!(update_plan.definition.key, west_key);
    let fields = update_plan.initializers().collect::<Result<Vec<_>, _>>().unwrap();
    assert!(matches!(&fields[1].expression.kind, ExprKind::Call { .. }));
    assert_eq!(fields[1].name, "coordinate");
    assert_eq!(p.structs.values().filter(|def| def.generic_instance.is_some()).count(), 3);
}

#[test]
fn readonly_generic_local_annotations_do_not_infer_types_or_enable_escape() {
    let declarations = "import \"West.wang\" as West; import \"East.wang\" as East; \
        class Pair<A,B> { readonly a:A; readonly b:B; }";
    let bindings = "const west_coordinate:int8 = 7; const east_coordinate:int8 = 8; \
        const w = new West.Cell { coordinate:west_coordinate, occupied:true }; \
        const e = new East.Cell { coordinate:east_coordinate, occupied:false }; \
        const pair = new Pair { a:w, b:e };";

    for (tail, expected) in [
        ("const bad:East.Cell<int8,bool> = w;", "E_GENERIC_CLASS_ANNOTATION"),
        ("const bad:West.Cell<bool,int8> = w;", "E_GENERIC_CLASS_ANNOTATION"),
        ("const bad:Pair<East.Cell<int8,bool>,West.Cell<int8,bool>> = pair;", "E_GENERIC_CLASS_ANNOTATION"),
        ("const bad:West.Cell<int8,bool> = new West.Cell { coordinate:7, occupied:true };", "E_GENERIC_CLASS_ANNOTATION"),
        ("const bad:West.Cell<int8,bool,int8> = w;", "E_GENERIC_CLASS_ANNOTATION"),
        ("var bad:West.Cell<int8,bool> = w;", "E_GENERIC_CLASS_TARGET"),
        ("const same:West.Cell<int8,bool> = w; const boxed:any = same;", "E_GENERIC_CLASS_TARGET"),
        ("const same:West.Cell<int8,bool> = w; const list = [same];", "E_GENERIC_CLASS_TARGET"),
    ] {
        let source = format!("{declarations} fn main() {{ {bindings} {tail} }}");
        let issues = check(&source).unwrap_err();
        assert!(issues.iter().any(|d| d.code.as_deref() == Some(expected)), "{issues:?}");
    }
    for decl in [
        "fn consume(value:West.Cell<int8,bool>) {}",
        "fn produce()->West.Cell<int8,bool> { const coordinate:int8=1; return new West.Cell {coordinate:coordinate, occupied:true}; }",
        "async fn no_local() { const coordinate:int8=1; const bad:West.Cell<int8,bool> = new West.Cell {coordinate:coordinate, occupied:true}; }",
    ] {
        let source = format!("{declarations} {decl} fn main() {{}}");
        let issues = check(&source).unwrap_err();
        assert!(issues.iter().any(|d| d.code.as_deref() == Some("E_GENERIC_CLASS_TARGET")), "{issues:?}");
    }
}


#[test]
fn borrowed_nested_owner_return_is_explicitly_rejected() {
    let source = MAIN.replacen("readonly near: Near;", "readonly near: Near; fn NearCell() -> Near { return self.near; }", 1);
    assert_ne!(source, MAIN);
    let project = check(&source).unwrap();
    let issues = wang_core::ownership::check(&project);
    assert!(issues.iter().any(|d| d.code.as_deref() == Some("E_BORROW_ESCAPE")), "{issues:?}");
}
