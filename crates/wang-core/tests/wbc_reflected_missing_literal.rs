use wang_core::driver::build_sources;
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value},vm::HybridRegistry};

#[test]
fn missing_literal_reflect_write_preserves_effects_and_never_dispatches_mutation(){
    let source=r#"
class Probe{Value:int32;}
var effects:int32=0;
fn mark_receiver(value:Probe)->Probe{effects=effects*10+1;return value;}
fn mark_value()->int32{effects=effects*10+2;return 9;}
pub fn Test()->int32{
    const probe=new Probe{Value:7};
    Assert(!Reflect.FieldSet(mark_receiver(probe),"Missing",mark_value()));
    AssertEq(probe.Value,7);
    return effects;
}
fn main(){}
"#;
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (lib,bytes,report)=build_lib2_project(checked,"missing-literal-reflection").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{report:?}");
    let body=lib.image.methods.iter().find(|m|m.name=="Test").unwrap().code.unwrap().method as usize;
    use wang_core::hybrid::bytecode::{BUILTIN_REFLECT_FIELD_SET_I32,BUILTIN_REFLECT_FIELD_SET_REF};
    assert!(!lib.code.methods[body].code.iter().any(|i|i.op==Op::CallBuiltin
        && (BUILTIN_REFLECT_FIELD_SET_I32..=BUILTIN_REFLECT_FIELD_SET_REF).contains(&i.imm)));
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Test")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),Value::I32(12));
}

#[test]
fn missing_literal_does_not_erase_invalid_source(){
    for source in [
        "class Probe{Value:int32;}fn main(){const p=new Probe{Value:1};Reflect.FieldSet(p,\"Missing\",Unknown());}",
        "class Probe{readonly Value:int32;}fn main(){const p=new Probe{Value:1};Reflect.FieldSet(p,\"Value\",7);}",
    ]{
        assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err());
    }
}
