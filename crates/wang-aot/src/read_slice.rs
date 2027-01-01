//! An exact slice in the final position of a synchronous read never needs
//! to materialize the byte copy. Keep the original slice trap on invalid
//! bounds and never expose the stack descriptor as a language value.
use super::*;
use cranelift_codegen::ir::{StackSlotData, StackSlotKind};

impl AotCompiler<'_> {
    pub(super) fn read_slice_operand(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        e: &Expr,
    ) -> Result<Value, String> {
        let call = self
            .program
            .resolutions
            .get(e.id as usize)
            .and_then(|r| Call::lower(e, r));
        let Some(call) = call else {
            return self.expr(b, state, e);
        };
        let (
            CallTarget::BuiltinMethod {
                name: "Slice",
                receiver,
            },
            [lo, hi],
        ) = (call.target, call.arguments())
        else {
            return self.expr(b, state, e);
        };
        // No view owner, temporary, redirected call, untyped index, or
        // suspension. The local owner outlives the entire statement.
        if self.runtime.plugin.is_some()
            || self.module.stock_arm64() // preserve the bounded Windows ARM64 frame
            || state.fallible_task_frame
            || !matches!(&receiver.kind,ExprKind::Ident(name) if state.lookup(name).is_some())
            || self.expr_type(receiver.id)? != Type::Bytes
            || self.expr_type(e.id)? != Type::Bytes
        {
            return self.expr(b, state, e);
        }
        let previous = state.current_span.replace(e.span);
        let owner = self.expr(b, state, receiver)?;
        let start = self.expr(b, state, lo)?;
        let end = self.expr(b, state, hi)?;
        let start = self.coerce_sig_arg(b, start, types::I64);
        let end = self.coerce_sig_arg(b, end, types::I64);
        let size = self.bytes_call(b, state, 1, &[owner])?;
        let ordered = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, start, end);
        let inside = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, end, size);
        let allowed = b.ins().band(ordered, inside);
        let good = b.create_block();
        let bad = b.create_block();
        let done = b.create_block();
        b.append_block_param(done, types::I64);
        b.ins().brif(allowed, good, &[], bad, &[]);
        b.switch_to_block(bad);
        b.seal_block(bad);
        let failure = self.bytes_call(b, state, 4, &[owner, start, end])?;
        b.ins().jump(done, &[BlockArg::Value(failure)]);
        b.switch_to_block(good);
        b.seal_block(good);
        // ABI shared with Bytes.WithReadWindow. No pointer survives the
        // enclosing read, even across a loop backedge.
        let slot =
            b.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 40, 3));
        let address = b
            .ins()
            .stack_addr(self.module.target_config().pointer_type(), slot, 0);
        let view = self.bytes_call(b, state, 12, &[owner, start, end, address])?;
        b.ins().jump(done, &[BlockArg::Value(view)]);
        b.switch_to_block(done);
        b.seal_block(done);
        let value = b.block_params(done)[0];
        state.current_span = previous;
        self.emit_task_failure_check(b, state)?;
        self.emit_test_failure_check(b, state)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cranelift_codegen::ir::Function;

    fn windows(expr: &str) -> usize {
        let build = crate::tests::in_memory_build(&format!(
            r#"fn Probe(a:bytes,b:bytes)->bool{{return {expr};}}
               fn main(){{Probe(Bytes.New(4),Bytes.New(4));}}"#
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
        body.sized_stack_slots
            .values()
            .filter(|slot| slot.size == 40)
            .count()
    }

    #[test]
    fn borrow_only_the_final_direct_local_read() {
        assert_eq!(windows("a==b.Slice(1,3)"), 1);
        assert_eq!(windows("a!=b.Slice(1,3)"), 1);
        assert_eq!(windows("a.Slice(1,3)==b"), 0);
        assert_eq!(windows("a==Bytes.New(4).Slice(1,3)"), 0);
    }
}
