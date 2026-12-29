//! Real creator-frame capturing callable ABI. Each callable points at a
//! generated typed environment thunk; captures are immutable stack slots.
use super::*;
use wang_core::ir::{
    delegate::DelegateSig,
    scoped_callable::{ScopedCallableSig,NATIVE_ENV_BYTES,THUNK_POINTER_OFFSET,CAPTURE_OFFSET,THUNK_PREFIX},
};
use cranelift_codegen::ir::{StackSlotData,StackSlotKind};

impl AotCompiler<'_>{
    fn callable_env_thunk(&mut self,key:&str,capture_sig:DelegateSig,signature:ScopedCallableSig)->Result<FuncId,String>{
        if let Some(id)=self.closure_thunk_ids.get(key).copied(){return Ok(id);}
        let f=self.program.functions.get(key).ok_or("missing scoped callable function")?;
        if !f.name.starts_with(THUNK_PREFIX)||signature.capture_signature(&f.params.iter().map(|(_,t)|t.clone()).collect::<Vec<_>>())!=Some(capture_sig)||f.ret!=signature.result().ty(){return Err("invalid exact scoped callable target".into());}
        let (target,target_sig)=self.funcs.get(key).cloned().ok_or("scoped callable target not declared")?;
        let ptr=self.module.target_config().pointer_type();
        if ptr!=types::I64{return Err("scoped callable requires checked 64-bit native target".into());}
        let ret=cl_type(&signature.result().ty())?.ok_or("void scoped callable result")?.ir();
        if target_sig.params.len()!=usize::from(capture_sig.arity())||target_sig.returns.len()!=1||target_sig.returns[0].value_type!=ret{return Err("scoped callable native thunk signature mismatch".into());}
        let mut sig=self.module.make_signature();
        sig.params.push(AbiParam::new(ptr));sig.returns.push(AbiParam::new(ret));
        let symbol=format!("__wang_scoped_callable_env_{}",self.closure_thunk_ids.len());
        let id=self.module.declare_function(&symbol,Linkage::Local,&sig).map_err(|e|format!("declare scoped environment thunk: {e}"))?;
        let mut ctx=Context::new();
        ctx.func=cranelift_codegen::ir::Function::with_name_signature(UserFuncName::user(0,id.as_u32()),sig);
        let mut fc=FunctionBuilderContext::new();
        {
            let mut builder=FunctionBuilder::new(&mut ctx.func,&mut fc);
            let entry=builder.create_block();
            builder.append_block_params_for_function_params(entry);
            builder.switch_to_block(entry);
            let env=builder.block_params(entry)[0];
            let args=target_sig.params.iter().enumerate().map(|(i,p)|builder.ins().load(p.value_type,MemFlagsData::trusted(),env,CAPTURE_OFFSET+i as i32*8)).collect::<Vec<_>>();
            let reference=self.module.declare_func_in_func(target,builder.func);
            let call=builder.ins().call(reference,&args);
            let result=builder.inst_results(call)[0];
            builder.ins().return_(&[result]);
            builder.seal_all_blocks();
            builder.finalize(self.module.target_config());
        }
        self.module.define_function(id,&mut ctx).map_err(|e|format!("define scoped environment thunk: {e:?}"))?;
        self.closure_thunk_ids.insert(key.to_owned(),id);
        Ok(id)
    }
    pub(super) fn scoped_callable_environment(&mut self,builder:&mut FunctionBuilder,state:&mut FnState,module:usize,name:&str,captures:&[(String,Type)],signature:ScopedCallableSig,capture_sig:DelegateSig)->Result<Value,String>{
        let key=format!("m{module}::{name}");
        let thunk=self.callable_env_thunk(&key,capture_sig,signature)?;
        let ptr=self.module.target_config().pointer_type();
        let storage=builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot,NATIVE_ENV_BYTES,3));
        let env=builder.ins().stack_addr(ptr,storage,0);
        let target=self.module.declare_func_in_func(thunk,builder.func);
        let pointer=builder.ins().func_addr(ptr,target);
        builder.ins().stack_store(ptr,pointer,storage,THUNK_POINTER_OFFSET);
        let zero=builder.ins().iconst(types::I64,0);
        for i in 0..wang_core::ir::scoped_callable::MAX_CAPTURES{
            builder.ins().stack_store(ptr,zero,storage,CAPTURE_OFFSET+i as i32*8);
        }
        for (i,((local,ty),lane)) in captures.iter().zip(capture_sig.params()).enumerate(){
            if *ty!=lane.ty(){return Err("scoped callable native capture mismatch".into());}
            let variable=state.lookup(local).ok_or("missing lexical capture local")?;
            let value=builder.use_var(variable);
            let ct=cl_type(ty)?.ok_or("void scoped capture")?.ir();
            let value=self.coerce_sig_arg(builder,value,ct);
            builder.ins().stack_store(ptr,value,storage,CAPTURE_OFFSET+i as i32*8);
        }
        Ok(env)
    }
    pub(super) fn call_scoped_callable(&mut self,builder:&mut FunctionBuilder,state:&mut FnState,callee:&Expr,signature:ScopedCallableSig)->Result<Value,String>{
        let env=self.expr(builder,state,callee)?;
        let ptr=self.module.target_config().pointer_type();
        if ptr!=types::I64||builder.func.dfg.value_type(env)!=ptr{return Err("invalid scoped callable environment".into());}
        let thunk=builder.ins().load(ptr,MemFlagsData::trusted(),env,THUNK_POINTER_OFFSET);
        let mut sig=self.module.make_signature();
        sig.params.push(AbiParam::new(ptr));
        sig.returns.push(AbiParam::new(cl_type(&signature.result().ty())?.ok_or("void scoped return")?.ir()));
        let sig_ref=builder.import_signature(sig);
        let call=builder.ins().call_indirect(sig_ref,thunk,&[env]);
        let result=builder.inst_results(call)[0];
        self.emit_task_failure_check(builder,state)?;
        self.emit_test_failure_check(builder,state)?;
        Ok(result)
    }
}
