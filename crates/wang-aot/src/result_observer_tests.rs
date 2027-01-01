//! Inspect the checked observer in isolation. A helper creating a box must
//! not make a release in some unrelated function count as a successful drop.
use super::*;

fn releases(body: &str) -> bool {
    let source = format!(
        r#"
        fn Make() -> Result<int64,string> {{return Result.Ok(7 as int64);}}
        fn Probe(input:Result<int64,string>)->bool{{ {body} }}
        fn main() {{Assert(Probe(Make()));}}"#
    );
    let build = crate::tests::in_memory_build(&source);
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
    matches!(compiler.runtime.result_release, RuntimeId::Slot(i) if compiler.runtime.imports[i].bound.is_some())
}

#[test]
fn result_observer_retires_temporary_boxes() {
    assert!(releases("return Result.IsOk(Make());"));
    assert!(releases("return Result.UnwrapOr(Make(),0 as int64)==7;"));
    assert!(releases("return Result.IsErr(Sys.FsByteReaderSize(-1));"));
    assert!(releases("return Option.IsSome(Result.ToOption(Make()));"));
    assert!(releases(r#"return Result.ErrorOr(Make(),"ok")=="ok";"#));
}

#[test]
fn result_observer_keeps_borrowed_input_alive() {
    assert!(!releases(
        "return Result.IsOk(input)&&Result.UnwrapOr(input,0 as int64)==7;"
    ));
    assert!(!releases("return Option.IsSome(Result.ToOption(input));"));
    assert!(!releases(
        r#"return Result.ErrorOr(input,"ok")=="ok"&&Result.IsOk(input);"#
    ));
}
