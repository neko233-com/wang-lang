//! The map receiver never keeps the supplied key. It must not free
//! an alias returned by a user function, a parameter or a stored field.
use super::*;

fn frees(key: &str) -> bool {
    let source = format!(
        r#"
        fn Piece(n:int32,k:string)->string{{return ToString(n)+":"+k;}}
        fn Alias(k:string)->string{{return k;}}
        fn Mixed(k:string,select:bool)->string{{if(select){{return k;}}return "x";}}
        fn Probe(table:Map<string,int32>,k:string)->int32{{return table.GetOr({key},1);}}
        fn main(){{var m:Map<string,int32> = Map.New();Assert(Probe(m,"k")==1);}}"#
    );
    emits_text_free(&source)
}

fn emits_text_free(source: &str) -> bool {
    let build = crate::tests::in_memory_build(source);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let probe = compiler.program.functions["m0::Probe"].clone();
    let (id, sig) = compiler.funcs["m0::Probe"].clone();
    let mut body = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, id.as_u32()),
        sig,
    );
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut body, &mut context);
    compiler
        .compile_function_body(&mut builder, &mut FnState::new(), &probe, None)
        .unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    matches!(compiler.runtime.rt_free, RuntimeId::Slot(i) if compiler.runtime.imports[i].bound.is_some())
}

#[test]
fn text_call_fresh_keys() {
    for key in [r#""key""#, "ToString(12)", "Piece(1,k)"] {
        assert!(frees(key), "{key}");
    }
}

#[test]
fn text_call_borrowed_keys() {
    for key in ["k", "ToString(k)", "Alias(k)", "Mixed(k,true)"] {
        assert!(!frees(key), "{key}");
    }
}

#[test]
fn text_observer_prints_before_releasing_fresh_text_only() {
    for (operand, fresh) in [
        ("k", false),
        ("ToString(k)", false),
        ("ToString(123)", true),
        ("Json.Stringify(doc)", true),
        ("Json.AsString(doc)", false),
    ] {
        let source = format!(
            r#"fn Probe(k:string,doc:json){{Io.Println({operand});}}
               fn main(){{Probe("x",Json.Object());}}"#
        );
        let freed = emits_text_free(&source);
        assert_eq!(freed, fresh, "{operand}");
    }
}
