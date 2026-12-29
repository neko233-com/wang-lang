//! Object symbol privacy for private compiler-only callable ABIs.
use super::*;
use cranelift_object::object::{self,Object,ObjectSymbol,SymbolScope};
#[test]
fn private_callable_native_object_symbols_are_compilation_local(){
    let build=crate::tests::in_memory_build(r#"
fn Inc(value:int32)->int32{return value+1;}
fn apply(operation:fn(int32)->int32,value:int32)->int32{return operation(value);}
fn applyCapture(operation:closure()->int32)->int32{return operation();}
fn PublicProbe(value:int32)->int32{
    const callback:closure()->int32=()=>value+1;
    return apply(Inc,value)+applyCapture(callback);
}
fn main(){AssertEq(PublicProbe(7),16);}
"#);
    let (bytes,_,whm)=AotCompiler::new(&build,false,None,Vec::new(),false).unwrap().compile().unwrap();
    let file=object::File::parse(bytes.as_slice()).unwrap();
    let symbol=|name:&str|file.symbols().find(|s|s.name().ok().is_some_and(|symbol|symbol.trim_start_matches('_')==name)).unwrap();
    for key in ["m0::apply","m0::applyCapture","m0::$wang-scoped-callable$0"]{
        let sym=symbol(&symbol_for(key));assert!(sym.is_definition());assert_eq!(sym.scope(),SymbolScope::Compilation,"{key}");
    }
    let meta=AotHybridMeta::decode(&whm).unwrap();
    for name in ["apply","applyCapture","$wang-scoped-callable$0"]{assert!(!meta.entries.entries().iter().any(|e|e.key().name_hash==wang_core::hybrid::abi::fnv1a64(name.as_bytes())),"private callable must not have hybrid host entry");}
    let public=symbol(&symbol_for("m0::PublicProbe"));
    assert!(public.is_definition()&&public.scope()!=SymbolScope::Compilation);
    let wrappers=file.symbols().filter(|s|s.name().ok().is_some_and(|n|n.trim_start_matches('_').starts_with("wang_scoped_callable_env_"))).collect::<Vec<_>>();
    assert_eq!(wrappers.len(),1);
    assert_eq!(wrappers[0].scope(),SymbolScope::Compilation);
}
