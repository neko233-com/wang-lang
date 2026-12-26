//! Inferred generic value structs with concrete scalar layouts.
use wang_core::{
    driver::build_sources, types::{FloatTy, IntTy, UIntTy}, BufferHost,
    CheckedProject, Diagnostic, Type, Vm,
};
const SOURCE: &str = include_str!("../../../tests/GenericValueStruct.test.wang");
fn check(source: &str) -> Result<std::sync::Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn generic_value_structs_compute_concrete_pod_layouts() {
    let project = check(SOURCE).unwrap();
    let instances = project.structs.values()
        .filter(|def| def.is_value && def.generic_instance.is_some())
        .collect::<Vec<_>>();
    assert_eq!(instances.len(), 6);
    let find = |template: &str, tuple: &[Type]| instances.iter().find(|def| {
        def.generic_instance.as_ref().is_some_and(|origin|
            origin.template == template && origin.concrete_types == tuple)
    }).unwrap_or_else(|| panic!("missing {template} {tuple:?}"));
    let i32_ty = Type::Int(IntTy::I32);
    let i64_ty = Type::Int(IntTy::I64);
    let f32_ty = Type::Float(FloatTy::F32);
    let u64_ty = Type::UInt(UIntTy::U64);

    let pair_i32 = find("m0::ScalarPair", &[i32_ty.clone()]);
    assert_eq!(pair_i32.fields.iter().map(|(_, ty, _)| ty.clone()).collect::<Vec<_>>(), vec![i32_ty.clone(), i32_ty.clone()]);
    let layout = project.value_layout(&pair_i32.key).unwrap();
    assert_eq!((layout.size, layout.align), (8, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 4)]);

    let pair_i64 = find("m0::ScalarPair", &[i64_ty.clone()]);
    let layout = project.value_layout(&pair_i64.key).unwrap();
    assert_eq!((layout.size, layout.align), (16, 8));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 8), (8, 8)]);

    let mixed = find("m0::MixedShape", &[i32_ty.clone(), f32_ty.clone()]);
    assert_eq!(mixed.fields.iter().map(|(_, ty, _)| ty.clone()).collect::<Vec<_>>(), vec![i32_ty.clone(), i32_ty.clone(), f32_ty.clone()]);
    let layout = project.value_layout(&mixed.key).unwrap();
    assert_eq!((layout.size, layout.align), (12, 4));
    let wide = find("m0::MixedShape", &[u64_ty, i32_ty.clone()]);
    let layout = project.value_layout(&wide.key).unwrap();
    assert_eq!((layout.size, layout.align), (16, 8));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 8), (8, 4), (12, 4)]);

    let scaled = find("m0::Scaled", &[i32_ty]);
    let layout = project.value_layout(&scaled.key).unwrap();
    assert_eq!((layout.size, layout.align), (8, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 4)]);
    assert!(instances.iter().all(|def| !def.is_pub && def.type_params.is_empty()));
}

#[test]
fn generic_value_structs_execute_and_reject_unsupported_layouts() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "generic value structs passed\n");

    for (source, code) in [
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let a:int32=1; let b:int64=2; let p = new Pair { a:a, b:b }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let p = new Pair { a:true, b:false }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let p = new Pair { a:\"x\", b:\"y\" }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let f:float64=1.0; let p = new Pair { a:f, b:f }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let p = new Pair<int64,int32> { a:1, b:2 }; }", "E_GENERIC_CLASS_ARGS"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ let wide:int64=1; let p = new Pair<int32> { a:wide, b:2 }; }", "E_GENERIC_CLASS_ARGS"),
        ("struct Bad<T> { a:string; b:T; }\nfn main(){ let p = new Bad { a:\"x\", b:2 }; }", "E_GENERIC_CLASS_DECL"),
        ("struct Bad<T> { a:T; fn get()->T{return self.a;} }\nfn main(){ let p = new Bad { a:2 }; }", "E_VALUE_LAYOUT"),
        ("struct Missing<A,B> { a:A; }\nfn main(){ let p = new Missing { a:2 }; }", "E_GENERIC_CLASS_DECL"),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)
            || (code == "E_VALUE_LAYOUT" && error.message.contains("generic value struct"))),
            "{source}: {errors:?}");
    }
}
