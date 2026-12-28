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
    assert_eq!(instances.len(), 10);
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

    let scaled = find("m0::Scaled", &[i32_ty.clone()]);
    let layout = project.value_layout(&scaled.key).unwrap();
    assert_eq!((layout.size, layout.align), (8, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 4)]);

    let packed = find("m0::Packed", &[i32_ty.clone()]);
    assert_eq!(packed.fields.iter().map(|(_, ty, _)| ty.clone()).collect::<Vec<_>>(),
        vec![i32_ty.clone(), Type::Struct("m0::Leaf".into())]);
    let layout = project.value_layout(&packed.key).unwrap();
    assert_eq!((layout.size, layout.align), (12, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 8)]);

    let fixed = find("m0::FixedWords", &[i32_ty.clone()]);
    let layout = project.value_layout(&fixed.key).unwrap();
    assert_eq!((layout.size, layout.align), (12, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 8)]);

    let leaf = Type::Struct("m0::Leaf".into());
    let boxed = find("m0::Boxed", &[leaf]);
    assert!(boxed.key.contains("$ref_"), "non-scalar parameter key encodes nominal child: {}", boxed.key);
    let layout = project.value_layout(&boxed.key).unwrap();
    assert_eq!((layout.size, layout.align), (12, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 8), (8, 4)]);

    let blocks = find("m0::Blocks", &[i32_ty]);
    let layout = project.value_layout(&blocks.key).unwrap();
    assert_eq!((layout.size, layout.align), (12, 4));
    assert_eq!(layout.fields.iter().map(|f| (f.offset, f.size)).collect::<Vec<_>>(), vec![(0, 4), (4, 8)]);
    assert!(instances.iter().all(|def| !def.is_pub && def.type_params.is_empty()));
}

#[test]
fn generic_value_structs_execute_and_reject_unsupported_layouts() {
    let mut vm = Vm::new(BufferHost::default());
    vm.load(check(SOURCE).unwrap(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "generic value structs passed\n");

    for (source, code) in [
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const a:int32=1; const b:int64=2; const p = new Pair { a:a, b:b }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const p = new Pair { a:true, b:false }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const p = new Pair { a:\"x\", b:\"y\" }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const f:float64=1.0; const p = new Pair { a:f, b:f }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const p = new Pair<int64,int32> { a:1, b:2 }; }", "E_GENERIC_CLASS_ARGS"),
        ("struct Pair<T> { a:T; b:T; }\nfn main(){ const wide:int64=1; const p = new Pair<int32> { a:wide, b:2 }; }", "E_GENERIC_CLASS_ARGS"),
        ("struct Bad<T> { a:string; b:T; }\nfn main(){ const p = new Bad { a:\"x\", b:2 }; }", "E_GENERIC_CLASS_DECL"),
        ("struct Bad<T> { a:T; fn get()->T{return self.a;} }\nfn main(){ const p = new Bad { a:2 }; }", "E_VALUE_LAYOUT"),
        ("struct Missing<A,B> { a:A; }\nfn main(){ const p = new Missing { a:2 }; }", "E_GENERIC_CLASS_DECL"),
        ("class Ref { n:int32; }\nstruct Bad<T> { a:T; b:Ref; }\nfn main(){ const r = new Ref { n:1 }; const p = new Bad { a:2, b:r }; }", "E_GENERIC_CLASS_DECL"),
        ("struct Bad<T> { a:T; b:[T; 2]; }\nfn main(){ const p = new Bad { a:2, b:[1,2] }; }", "E_GENERIC_CLASS_DECL"),
        ("struct Bad<T> { a:T; b:[string; 2]; }\nfn main(){ const p = new Bad { a:2, b:[\"x\",\"y\"] }; }", "E_GENERIC_CLASS_DECL"),
        ("struct Leaf { code:int32; }\nstruct Bad<T> { a:T; b:Leaf; }\nfn main(){ const p = new Bad { a:2, b:3 }; }", "E_GENERIC_CLASS_INFERENCE"),
        ("struct Bad<T> { a:T; b:[int32; 2]; }\nfn main(){ const p = new Bad { a:2, b:[1] }; }", "E_FIXED_ARRAY_INIT"),
    ] {
        let errors = check(source).expect_err("expected rejection");
        assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)
            || (code == "E_VALUE_LAYOUT" && error.message.contains("generic value struct"))),
            "{source}: {errors:?}");
    }
}
