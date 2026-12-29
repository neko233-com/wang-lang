use wang_core::driver::build_sources;

#[test]
fn type_declarations_are_module_items_only_but_composition_is_legal(){
    for source in [
        "class Outer { class Inner { x:int32; } } fn main(){}",
        "class Outer { private class Inner { x:int32; } } fn main(){}",
        "struct Outer { class Inner {} } fn main(){}",
        "interface Outer { class Inner {} } fn main(){}",
        "enum Outer { class Inner {} } fn main(){}",
        "fn main(){ class Local { x:int32; } }",
        "fn main(){ if(true){ pub class Local {} } }",
    ]{
        let errors=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).err().expect(source);
        assert_eq!(errors.iter().filter(|d|d.code.as_deref()==Some("E_NESTED_TYPE_DECLARATION")).count(),1,"{source}: {errors:?}");
    }
    let source="class Child { x:int32; } class Parent { child:Child; } fn main(){const p=new Parent{child:new Child{x:7}};AssertEq(p.child.x,7);}";
    assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_ok());
}
