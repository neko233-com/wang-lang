//! Generic class instances with repeated type-parameter fields.
use std::sync::Arc;
use wang_core::{
    driver::build_sources, ir::executable_body, types::IntTy, BufferHost,
    CheckedProject, Diagnostic, Type, Vm,
};

const SOURCE: &str = include_str!("../../../tests/GenericRepeatedFields.test.wang");

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

fn rejects(source: &str, code: &str) {
    let errors = check(source).expect_err("expected rejection");
    assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)),
        "{source}: {errors:?}");
}

#[test]
fn repeated_fields_build_exact_layouts_and_getter_slots() {
    let project = check(SOURCE).unwrap();
    let i32_ty = Type::Int(IntTy::I32);
    let pair_instances = project.structs.values()
        .filter(|def| def.generic_instance.as_ref().is_some_and(|origin| origin.template == "m0::Pair"))
        .collect::<Vec<_>>();
    assert_eq!(pair_instances.len(), 2);
    for def in &pair_instances {
        let origin = def.generic_instance.as_ref().unwrap();
        assert_eq!(origin.concrete_types.len(), 1);
        assert_eq!(def.fields.len(), 2);
        assert_eq!(def.fields[0].1, origin.concrete_types[0]);
        assert_eq!(def.fields[1].1, origin.concrete_types[0]);
        assert_eq!(def.readonly_fields, ["left", "right"]);
        for getter in ["Left", "Right"] {
            let key = format!("{}::{getter}", def.key);
            let function = &project.functions[&key];
            assert_eq!(function.ret, origin.concrete_types[0]);
            assert!(executable_body(&project, function).unwrap().is_some());
        }
    }
    let triple_instances = project.structs.values()
        .filter(|def| def.generic_instance.as_ref().is_some_and(|origin| origin.template == "m0::Triple"))
        .collect::<Vec<_>>();
    assert_eq!(triple_instances.len(), 2);
    let mut tuples: Vec<Vec<Type>> = Vec::new();
    for def in &triple_instances {
        let origin = def.generic_instance.as_ref().unwrap();
        assert_eq!(origin.concrete_types.len(), 2);
        if !tuples.contains(&origin.concrete_types) {
            tuples.push(origin.concrete_types.clone());
        }
        assert_eq!(def.fields.len(), 3);
        assert_eq!(def.fields[0].1, origin.concrete_types[0]);
        assert_eq!(def.fields[1].1, origin.concrete_types[1]);
        assert_eq!(def.fields[2].1, origin.concrete_types[0]);
        for (getter, slot) in [("First", 0), ("Second", 1), ("Third", 0)] {
            let key = format!("{}::{getter}", def.key);
            let function = &project.functions[&key];
            assert_eq!(function.ret, origin.concrete_types[slot]);
        }
    }
    assert_eq!(tuples.len(), 2);
    assert!(pair_instances.iter().any(|def| def.generic_instance.as_ref().unwrap().concrete_types == vec![i32_ty.clone()]));
}

#[test]
fn concrete_scalar_fields_mix_with_parameter_slots() {
    let project = check(SOURCE).unwrap();
    let tagged = project.structs.values()
        .filter(|def| def.generic_instance.as_ref().is_some_and(|origin| origin.template == "m0::Tagged"))
        .collect::<Vec<_>>();
    assert_eq!(tagged.len(), 2);
    for def in &tagged {
        let origin = def.generic_instance.as_ref().unwrap();
        assert_eq!(origin.concrete_types.len(), 1);
        assert_eq!(def.fields.len(), 4);
        assert_eq!(def.fields[0].1, origin.concrete_types[0]);
        assert_eq!(def.fields[1].1, Type::Str);
        assert_eq!(def.fields[2].1, Type::Int(IntTy::I32));
        assert_eq!(def.fields[3].1, Type::Bool);
        let value_getter = &project.functions[&format!("{}::Value", def.key)];
        assert_eq!(value_getter.ret, origin.concrete_types[0]);
        assert_eq!(project.functions[&format!("{}::Label", def.key)].ret, Type::Str);
        assert_eq!(project.functions[&format!("{}::Code", def.key)].ret, Type::Int(IntTy::I32));
        assert_eq!(project.functions[&format!("{}::Enabled", def.key)].ret, Type::Bool);
    }
    rejects(
        "class Tagged<T> { readonly value:T; readonly label:string; }\nfn main(){ const t = new Tagged { value:1, label:2 }; }",
        "E_GENERIC_CLASS_INFERENCE",
    );
    rejects(
        "class Tagged<T> { readonly value:T; readonly label:string; }\nfn main(){ const t = new Tagged { value:1, label:\"x\", extra:true }; }",
        "E_GENERIC_CLASS_INFERENCE",
    );
}

#[test]
fn repeated_fields_execute_and_reject_mismatched_or_unused_slots() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "generic repeated fields passed\n");

    rejects(
        "class Pair<T> { readonly left:T; readonly right:T; }\nfn main(){ const a:int32 = 1; const b:int64 = 2; const p = new Pair { left:a, right:b }; }",
        "E_GENERIC_CLASS_INFERENCE",
    );
    rejects(
        "class Pair<T> { readonly left:T; readonly right:T; }\nfn main(){ const p = new Pair<int32> { left:1, right:\"x\" }; }",
        "E_GENERIC_CLASS_ARGS",
    );
    rejects(
        "class Pair<T> { readonly left:T; readonly right:T; }\nfn main(){ const p = new Pair<int32,bool> { left:1, right:2 }; }",
        "E_GENERIC_CLASS_ARGS",
    );
    rejects(
        "class Missing<A,B> { readonly value:A; }\nfn main(){ const x = new Missing { value:1 }; }",
        "E_GENERIC_CLASS_DECL",
    );
    rejects(
        "class Dup<T> { readonly a:T; readonly b:T; fn A()->T{return self.a;} fn B()->T{return self.a;} }\nfn main(){ const x = new Dup { a:1, b:2 }; }",
        "E_GENERIC_CLASS_DECL",
    );
    rejects(
        "class Dup<T> { readonly a:T; readonly a:T; }\nfn main(){ const x = new Dup { a:1, a:2 }; }",
        "E_GENERIC_CLASS_DECL",
    );
}
