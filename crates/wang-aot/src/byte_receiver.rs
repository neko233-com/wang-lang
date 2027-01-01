//! Direct byte observers can retire a proven temporary receiver. Views and
//! arbitrary call results keep their owners. No allocation ABI changes.
use super::*;

enum Fresh<'a> {
    Buffer,
    Text(&'a Expr, bool),
}

// Opcodes 0, 4 and 7 of wang_bytes_op always allocate an independent header
// and buffer. Use the same proof for a local binding and a direct receiver.
fn origin<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<Fresh<'a>> {
    let ty = |e: &Expr| project.types.get(e.id as usize);
    if ty(expr) != Some(&Type::Bytes) {
        return None;
    }
    let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
    match (call.target, call.arguments()) {
        (CallTarget::Builtin("Bytes.New"), [_]) => Some(Fresh::Buffer),
        (
            CallTarget::BuiltinMethod {
                name: "Slice",
                receiver,
            },
            [_, _],
        ) if matches!(ty(receiver), Some(Type::Bytes | Type::MemView)) => Some(Fresh::Buffer),
        (CallTarget::Builtin("Bytes.FromString"), [text]) if ty(text) == Some(&Type::Str) => {
            Some(Fresh::Text(text, true))
        }
        (
            CallTarget::BuiltinMethod {
                name: "AsBytes",
                receiver,
            },
            [],
        ) if ty(receiver) == Some(&Type::Str) => Some(Fresh::Text(receiver, false)),
        _ => None,
    }
}

pub(super) fn fresh(project: &CheckedProject, expr: &Expr) -> bool {
    origin(project, expr).is_some()
}

impl AotCompiler<'_> {
    pub(super) fn byte_method(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        base: &Expr,
        name: &str,
        args: &[Expr],
    ) -> Result<Value, String> {
        let op = match name {
            "Len" => 1,
            "Get" => 2,
            "Set" => 3,
            "Slice" => 4,
            "Sub" => 5,
            "AsString" => 6,
            "View" => 9,
            "Clear" => 16,
            _ => return Err(format!("unsupported byte method {name}")),
        };
        // Never release an owner through a view, which may alias its header
        // or keep a generation link into it. Slice produces a real copy.
        let source = if matches!(op, 5 | 9) {
            None
        } else {
            origin(self.program, base)
        };
        if let Some(Fresh::Text(text, qualified)) = source {
            if matches!(op, 1 | 6) && args.is_empty() {
                if qualified {
                    self.require_builtin_module("Bytes", "Bytes.FromString")?;
                }
                // Immutable text has the same byte extent and no view owner.
                // Len counts bytes, not codepoints. AsString still validates
                // UTF-8 and makes its own copy before the source is released.
                let raw = self.expr(builder, state, text)?;
                let result = self.bytes_call(builder, state, op, &[raw])?;
                self.release_scalar_text_input(builder, state, text, raw)?;
                return Ok(result);
            }
        }
        let receiver = self.expr(builder, state, base)?;
        let mut values = vec![receiver];
        let pending = state.drops.len();
        if source.is_some() && !args.is_empty() {
            state.drops.push(Cleanup::TemporaryText(receiver));
        }
        values.extend(self.eval_args(builder, state, args)?);
        if source.is_some() && !args.is_empty() {
            // A checked failure in a later operand already took the cleanup
            // edge. Preserve any other owners created by those operands.
            if !matches!(state.drops.get(pending), Some(Cleanup::TemporaryText(v)) if *v == receiver)
            {
                return Err("invalid temporary byte receiver cleanup".into());
            }
            state.drops.remove(pending);
        }
        let result = self.bytes_call(builder, state, op, &values)?;
        if source.is_some() {
            self.free_rt(builder, receiver);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use cranelift_codegen::ir::{ExternalName, Function, InstructionData};

    // Only inspect Probe. A release at a caller or another helper is not proof.
    fn calls(result: &str, value: &str) -> Vec<&'static str> {
        let build = crate::tests::in_memory_build(&format!(
            r#"fn Forward(input:bytes)->bytes{{return input;}}
               fn Probe(input:bytes,k:string)->{result}{{return {value};}}
               fn main(){{Probe(Bytes.New(4),"test");}}"#
        ));
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let probe = compiler.program.functions["m0::Probe"].clone();
        let (id, sig) = compiler.funcs["m0::Probe"].clone();
        let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut body, &mut context);
        compiler
            .compile_function_body(&mut builder, &mut FnState::new(), &probe, None)
            .unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());
        let mut calls = vec![];
        for block in body.layout.blocks() {
            for inst in body.layout.block_insts(block) {
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else {
                    continue;
                };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else {
                    continue;
                };
                let index = body.params.user_named_funcs()[*name].index;
                for entry in &compiler.runtime.imports {
                    if entry.bound.is_some_and(|f| f.as_u32() == index) {
                        match entry.name.as_str() {
                            "wang_bytes_op" => calls.push("bytes"),
                            "wang_rt_free_str" => calls.push("free"),
                            _ => {}
                        }
                    }
                }
            }
        }
        calls
    }

    #[test]
    fn text_copy_is_avoided_only_for_direct_checked_observers() {
        for base in ["k.AsBytes()", "Bytes.FromString(k)"] {
            assert_eq!(calls("string", &format!("{base}.AsString()")), ["bytes"]);
            assert_eq!(calls("int32", &format!("{base}.Len()")), ["bytes"]);
        }
        assert_eq!(calls("bytes", "k.AsBytes()"), ["bytes"]);
        assert_eq!(calls("int32", "(k+k).AsBytes().Len()"), ["bytes", "free"]);
    }

    #[test]
    fn immediate_byte_owners_are_retired_after_the_last_read() {
        assert_eq!(
            calls("string", "input.Slice(0,2).AsString()"),
            ["bytes", "bytes", "free"]
        );
        assert_eq!(
            calls("int32", "Bytes.New(4).Len()"),
            ["bytes", "bytes", "free"]
        );
        assert_eq!(
            calls("string", "k.AsBytes().Slice(0,2).AsString()"),
            ["bytes", "bytes", "free", "bytes", "free"]
        );
    }

    #[test]
    fn receivers_do_not_consume_borrowed_or_escaping_bytes() {
        for base in ["input", "Forward(input)", "input.View()"] {
            assert!(!calls("string", &format!("{base}.AsString()")).contains(&"free"));
        }
        assert_eq!(calls("bytes", "input.Slice(0,2)"), ["bytes"]);
    }
}

// The stock Apple descriptor is the same 40-byte header used by the
// checked SIMD and byte-window paths. Keep the dispatcher for every trap,
// including expired views. Only verified owners reach the inline load
// or store. Materialize diagnostic locations on the runtime edge only.
impl AotCompiler<'_> {
    pub(super) fn checked_byte_access(
        &mut self,
        b: &mut FunctionBuilder,
        state: &FnState,
        op: i64,
        args: &[Value; 5],
    ) -> Result<Value, String> {
        use cranelift_codegen::ir::MemFlagsData;
        let buf = args[1];
        let inspect = b.create_block();
        let slow = b.create_block();
        let done = b.create_block();
        b.append_block_param(done, types::I64);
        let present = b.ins().icmp_imm_s(IntCC::NotEqual, buf, 0);
        b.ins().brif(present, inspect, &[], slow, &[]);
        b.switch_to_block(inspect);
        b.seal_block(inspect);
        let flags = MemFlagsData::new();
        let len = b.ins().load(types::I64, flags, buf, 8);
        if op == 1 {
            b.ins().jump(done, &[BlockArg::Value(len)]);
        } else {
            let ptr = b.ins().load(types::I64, flags, buf, 0);
            let owner = b.ins().load(types::I64, flags, buf, 32);
            let detached = b.ins().icmp_imm_s(IntCC::Equal, owner, 0);
            let direct = b.ins().icmp(IntCC::Equal, owner, buf);
            let original = b.ins().bor(detached, direct);
            let payload = b.ins().icmp_imm_s(IntCC::NotEqual, ptr, 0);
            let safe = b.ins().band(original, payload);
            let inside = b.ins().icmp(IntCC::UnsignedLessThan, args[2], len);
            let valid = b.ins().band(safe, inside);
            let access = b.create_block();
            b.ins().brif(valid, access, &[], slow, &[]);
            b.switch_to_block(access);
            b.seal_block(access);
            let addr = b.ins().iadd(ptr, args[2]);
            let value = if op == 2 {
                let value = b.ins().load(types::I8, flags, addr, 0);
                b.ins().uextend(types::I64, value)
            } else {
                let byte = b.ins().ireduce(types::I8, args[3]);
                b.ins().store(flags, byte, addr, 0);
                b.ins().iconst(types::I64, 0)
            };
            b.ins().jump(done, &[BlockArg::Value(value)]);
        }
        b.switch_to_block(slow);
        b.seal_block(slow);
        self.emit_fail_loc(b, state)?;
        let fallback = self
            .call_runtime(b, self.runtime.bytes_op, args)
            .ok_or("missing checked byte result")?;
        b.ins().jump(done, &[BlockArg::Value(fallback)]);
        b.switch_to_block(done);
        b.seal_block(done);
        Ok(b.block_params(done)[0])
    }
}
