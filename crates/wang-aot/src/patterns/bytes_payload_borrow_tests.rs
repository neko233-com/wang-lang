//! Assert the generated owner operations independently of an RSS reading.
use super::*;

fn clones(arms: &str) -> bool {
    let source = format!(
        r#"
        import Binary;
        fn copy(dst:bytes, offset:int32, src:bytes, start:int32, n:int32)->bool {{
            src[0] = 123;
            return true;
        }}
        fn Probe(input:Result<bytes,string>, data:bytes, at:int32, n:int32, hash:int64)->bool {{
            return match (input) {{
                {arms}
                Result.Error(_) => false,
            }};
        }}
        fn main() {{
            const r:Result<bytes,string> = Result.Ok(b"x");
            Assert(Probe(r,Bytes.New(4),0,1,0));
        }}"#
    );
    let build = crate::tests::in_memory_build(&source);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let probe = compiler.program.functions["m0::Probe"].clone();
    let (id, sig) = compiler.funcs["m0::Probe"].clone();
    let mut body = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, id.as_u32()), sig,
    );
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut body, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &probe, None).unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());

    let called = |id| matches!(id, RuntimeId::Slot(i) if compiler.runtime.imports[i].bound.is_some());
    assert!(called(compiler.runtime.result_retain));
    assert!(called(compiler.runtime.result_release));
    called(compiler.runtime.result_clone_payload)
}

#[test]
fn bytes_payload_borrow_observers_preserve_subject_ownership() {
    assert!(!clones("Result.Ok(block) => block==data,"));
    assert!(!clones("Result.Ok(block) => data!=block,"));
    assert!(!clones("Result.Ok(block) => block==data.Slice(at,at+n),"));
    assert!(clones("Result.Ok(block) => data==block.Slice(at,at+n),"));
    assert!(!clones("Result.Ok(block) => block.Len()==n&&Binary.copy(data,at,block,0,n),"));
    assert!(!clones("Result.Ok(block) => block.Len()==n&&Result.UnwrapOr(Crypto.Sha256Append(hash,at as int64,block),-1 as int64)==at+n,"));
    assert!(!clones("Result.Ok(block) if (block.Len()==n) => block[0]==120, Result.Ok(_) => false,"));
}

#[test]
fn bytes_payload_borrow_rejects_writes_user_calls_and_retaining_guards() {
    assert!(clones("Result.Ok(block) => Binary.copy(block,at,data,0,n),"));
    assert!(clones("Result.Ok(block) => copy(data,at,block,0,n),"));
    assert!(clones("Result.Ok(block) if (copy(data,at,block,0,n)) => true, Result.Ok(_) => false,"));
}
