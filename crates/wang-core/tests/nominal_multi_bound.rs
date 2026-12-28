//! Multiple interface bounds on one inferred generic type parameter.
use std::{collections::BTreeSet, path::PathBuf};
use wang_core::{
    ast::{ExprKind, Item, Stmt, TypeRefKind},
    checker::Res,
    driver::build_sources,
    parser::parse_file,
    BufferHost, SourceFile, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/NominalMultiBound.test.wang");

fn check(source: &str) -> Result<std::sync::Arc<wang_core::CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn parser_records_both_bounds_and_vm_instantiates_both_classes() {
    let (ast, errors) = parse_file(SourceFile::new(PathBuf::from("main.wang"), SOURCE));
    assert!(errors.is_empty(), "{errors:?}");
    let Item::Fn(decl) = ast.items.iter().find(|item| matches!(item, Item::Fn(f) if f.name == "Combine"))
        .expect("Combine declaration") else { panic!("fn item") };
    assert_eq!(decl.type_params.as_slice(), &[String::from("T")]);
    assert_eq!(decl.type_bounds.len(), 2);
    assert!(matches!(&decl.type_bounds[0], (0, bound) if matches!(&bound.kind,
        TypeRefKind::Named { module: None, name, args } if name == "IAdd" && args.is_empty())));
    assert!(matches!(&decl.type_bounds[1], (0, bound) if matches!(&bound.kind,
        TypeRefKind::Named { module: None, name, args } if name == "IMul" && args.is_empty())));

    let project = check(SOURCE).unwrap();
    let originals = project.functions.values().filter_map(|f| f.generic_instance.as_ref())
        .map(|origin| origin.template.as_str()).collect::<BTreeSet<_>>();
    assert!(originals.iter().any(|key| key.ends_with("::Combine")));
    let instances = project.functions.values().filter(|f| f.generic_instance.as_ref()
        .is_some_and(|origin| origin.template.ends_with("::Combine"))).collect::<Vec<_>>();
    assert_eq!(instances.len(), 2);
    let mut concrete = BTreeSet::new();
    for f in instances {
        let [Type::Struct(owner)] = f.generic_instance.as_ref().unwrap().concrete_types.as_slice()
            else { panic!("nominal concrete") };
        concrete.insert(project.structs[owner].name.clone());
        assert_eq!(project.structs[owner].implements.len(), 2);
        let [Stmt::Return { value: Some(call), .. }] = f.body.as_ref().unwrap().stmts.as_slice()
            else { panic!("return") };
        let ExprKind::Call { callee, args } = &call.kind else { panic!("call") };
        let ExprKind::Field { name, .. } = &callee.kind else { panic!("field call") };
        assert_eq!(name, "Mul");
        let [inner_expr] = args.as_slice() else { panic!("inner call") };
        let ExprKind::Call { callee: inner, .. } = &inner_expr.kind else { panic!("inner call") };
        let ExprKind::Field { name, .. } = &inner.kind else { panic!("inner field") };
        assert_eq!(name, "Add");
        for expr in [call, args.first().unwrap()] {
            assert!(matches!(&project.resolutions[expr.id as usize],
                Res::UserMethod { key, .. } if key.ends_with("::Add") || key.ends_with("::Mul")));
        }
    }
    assert_eq!(concrete, BTreeSet::from(["First".to_string(), "Second".to_string()]));

    let orig = project.functions.values().find(|f| f.name == "Combine" && f.generic_instance.is_none())
        .expect("template");
    let [Stmt::Return { value: Some(call), .. }] = orig.body.as_ref().unwrap().stmts.as_slice()
        else { panic!("template return") };
    let ExprKind::Call { callee, args } = &call.kind else { panic!("template call") };
    let ExprKind::Field { name, .. } = &callee.kind else { panic!("template field") };
    assert_eq!(name, "Mul");
    let [inner_expr] = args.as_slice() else { panic!("template inner call") };
    assert!(matches!(inner_expr.kind, ExprKind::Call { .. }));
    assert!(matches!(&project.resolutions[call.id as usize],
        Res::InterfaceMethod { method, .. } if method == "Mul"));
    assert!(matches!(&project.resolutions[args[0].id as usize],
        Res::InterfaceMethod { method, .. } if method == "Add"));

    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "multi-bound generics passed\n");
}

#[test]
fn multi_bound_declarations_and_unrelated_classes_are_rejected() {
    let prefix = r#"
        interface IAdd { fn Add(n: int32) -> int32; }
        interface IMul { fn Mul(n: int32) -> int32; }
        interface IRead { fn Read(n: int32) -> int32; }
        interface IDup { fn Read(n: int32) -> int32; }
        class Both implements IAdd, IMul {
            readonly bias: int32;
            fn Add(n: int32) -> int32 { return self.bias + n; }
            fn Mul(n: int32) -> int32 { return self.bias * n; }
        }
        class OnlyAdd implements IAdd {
            readonly bias: int32;
            fn Add(n: int32) -> int32 { return self.bias + n; }
        }
        class BothDup implements IRead, IDup {
            fn Read(n: int32) -> int32 { return n; }
        }
        class RawBox<T> { readonly value: T; }
    "#;
    for (declaration, code) in [
        (
            "fn Combine<T: IAdd + IMul>(x: T, n: int32) -> int32 { return x.Mul(x.Add(n)); }\nfn main() { const x = new OnlyAdd { bias: 1 }; Combine(x, 2); }",
            "E_GENERIC_BOUND_ARGUMENT",
        ),
        (
            "fn Combine<T: IAdd + IMul>(x: T, n: int32) -> int32 { return x.Mul(x.Add(n)); }\nfn main() { const x = new BothDup { }; Combine(x, 2); }",
            "E_GENERIC_BOUND_ARGUMENT",
        ),
        (
            "fn BothRead<T: IRead + IDup>(x: T, n: int32) -> int32 { return x.Read(n); }\nfn main() {}",
            "E_GENERIC_BOUND_DECL",
        ),
        (
            "fn Duplicate<T: IAdd + IAdd>(x: T, n: int32) -> int32 { return x.Add(n); }\nfn main() {}",
            "E_GENERIC_BOUND_DECL",
        ),
        (
            "fn Applied<T: IAdd + IMul<int32>>(x: T, n: int32) -> int32 { return x.Add(n); }\nfn main() {}",
            "E_GENERIC_BOUND_DECL",
        ),
        (
            "fn Unknown<T: IAdd + IMul>(x: T, n: int32) -> int32 { return x.Nope(n); }\nfn main() {}",
            "E_GENERIC_BOUND_BODY",
        ),
    ] {
        let errors = check(&format!("{prefix}\n{declaration}")).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)),
            "{declaration}: {errors:?}");
    }
}
