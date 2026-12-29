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

#[test]
fn private_wide_native_object_symbols_are_local_and_absent_from_host_metadata(){
    let build=crate::tests::in_memory_build(r#"
struct Wide { head:int32; signed:int64; scalar:float32; unsigned:uint64; }
fn echo(value:Wide)->Wide{return value;}
fn observe(value:Wide)->int64{return value.signed;}
fn PublicProbe()->int64{
    const original=new Wide {head:1,signed:9007199254740993,scalar:-0.0,unsigned:18446744073709551615};
    const result=echo(original);return observe(result);
}
fn main(){AssertEq(PublicProbe(),9007199254740993);}
"#);
    let compiler=AotCompiler::new(&build,false,None,Vec::new(),false).unwrap();
    let echo=signature_for(&compiler.program.functions["m0::echo"],&compiler).unwrap();
    assert_eq!(echo.params.iter().map(|p|p.value_type).collect::<Vec<_>>(),[types::I64,types::I64],"caller-owned sret then by-value source pointer");
    assert!(echo.returns.is_empty(),"never return a callee stack pointer");
    let observe=signature_for(&compiler.program.functions["m0::observe"],&compiler).unwrap();
    assert_eq!(observe.params.len(),1);
    assert_eq!(observe.returns.len(),1);
    let (bytes,_,whm)=compiler.compile().unwrap();
    let file=object::File::parse(bytes.as_slice()).unwrap();
    let symbol=|name:&str|file.symbols().find(|s|s.name().ok().is_some_and(|symbol|symbol.trim_start_matches('_')==name)).unwrap();
    for key in ["m0::echo","m0::observe"]{let sym=symbol(&symbol_for(key));assert!(sym.is_definition());assert_eq!(sym.scope(),SymbolScope::Compilation);}
    assert_ne!(symbol(&symbol_for("m0::PublicProbe")).scope(),SymbolScope::Compilation);
    let meta=AotHybridMeta::decode(&whm).unwrap();
    for name in ["echo","observe"]{assert!(!meta.entries.entries().iter().any(|e|e.key().name_hash==wang_core::hybrid::abi::fnv1a64(name.as_bytes())));}
}
