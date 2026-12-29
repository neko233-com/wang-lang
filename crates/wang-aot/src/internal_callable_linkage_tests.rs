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

#[test]
fn wide_generic_copy_instances_keep_hidden_sret_and_private_symbols(){
    let project=wang_core::driver::build_sources("Main.wang",&[
        ("Main.wang".into(),include_str!("../../../tests/fixtures/WidePodGeneric/Main.wang").into()),
        ("West.wang".into(),include_str!("../../../tests/fixtures/WidePodGeneric/West.wang").into()),
        ("East.wang".into(),include_str!("../../../tests/fixtures/WidePodGeneric/East.wang").into()),
        ("Generic.wang".into(),include_str!("../../../tests/fixtures/WidePodGeneric/Generic.wang").into()),
    ]).unwrap();
    let build=Build::from_checked(project,".".into(),"wide-generic","0.1.0");
    let compiler=AotCompiler::new(&build,false,None,Vec::new(),false).unwrap();
    let instances=compiler.program.functions.values().filter(|f|f.name.starts_with("$wang-wide-copy$")).collect::<Vec<_>>();
    assert_eq!(instances.len(),5);
    let mut symbols=Vec::new();
    let mut hidden=0usize;
    for f in instances{
        let signature=signature_for(f,&compiler).unwrap();
        let wide_result=compiler.wide_local_words(&f.ret).is_some();
        assert_eq!(signature.params.len(),f.params.len()+usize::from(wide_result));
        if wide_result{
            hidden+=1;
            assert_eq!(signature.params[0].value_type,types::I64);
            assert!(signature.returns.is_empty(),"wide generic result is caller-owned hidden sret");
        }else{assert_eq!(signature.returns.len(),1);}
        let (id,_)=&compiler.funcs[&f.key];
        assert_eq!(compiler.module.declarations().get_function_decl(*id).linkage,Linkage::Local);
        symbols.push((f.name.clone(),symbol_for(&f.key)));
    }
    assert_eq!(hidden,4);
    let (bytes,_,whm)=compiler.compile().unwrap();
    let file=object::File::parse(bytes.as_slice()).unwrap();
    let meta=AotHybridMeta::decode(&whm).unwrap();
    for (name,symbol) in symbols{
        let emitted=file.symbols().find(|s|s.name().ok().is_some_and(|n|n.trim_start_matches('_')==symbol)).unwrap();
        assert!(emitted.is_definition()&&emitted.scope()==SymbolScope::Compilation);
        assert!(!meta.entries.entries().iter().any(|e|e.key().name_hash==wang_core::hybrid::abi::fnv1a64(name.as_bytes())));
    }
}

#[test]
fn owned_callable_native_stack_copy_sret_and_local_symbols(){
    let build=crate::tests::in_memory_build(include_str!("../../../tests/fixtures/OwnedScalarClosure/Main.wang"));
    let compiler=AotCompiler::new(&build,false,None,Vec::new(),false).unwrap();
    for name in ["make","choose","makeBits","makeFloat"]{
        let f=&compiler.program.functions[&format!("m0::{name}")];
        assert_eq!(compiler.wide_local_words(&f.ret),Some(10));
        let signature=signature_for(f,&compiler).unwrap();
        assert_eq!(signature.params.len(),f.params.len()+1);
        assert_eq!(signature.params[0].value_type,types::I64);
        assert!(signature.returns.is_empty(),"owning closure cannot return an expiring native stack pointer");
    }
    let names=compiler.program.functions.values().filter(|f|compiler.has_private_wide_call(f)||wang_core::ir::scoped_callable::thunk_name(&f.name)).map(|f|(f.name.clone(),symbol_for(&f.key))).collect::<Vec<_>>();
    let (bytes,_,whm)=compiler.compile().unwrap();
    let file=object::File::parse(bytes.as_slice()).unwrap();
    let meta=AotHybridMeta::decode(&whm).unwrap();
    for (name,symbol) in names{
        let emitted=file.symbols().find(|s|s.name().ok().is_some_and(|n|n.trim_start_matches('_')==symbol)).unwrap();
        assert!(emitted.is_definition()&&emitted.scope()==SymbolScope::Compilation,"{name}");
        assert!(!meta.entries.entries().iter().any(|e|e.key().name_hash==wang_core::hybrid::abi::fnv1a64(name.as_bytes())));
    }
}
