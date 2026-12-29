//! Private aligned wide POD call ABI. Native result storage belongs to
//! the caller; each callee snapshots incoming value words into its frame.
use super::*;
impl AotCompiler<'_>{
    pub(super) fn has_private_wide_call(&self,f:&FnDef)->bool{
        let private=|t:&Type|self.wide_local_words(t).is_some()||matches!(t,Type::Struct(key) if self.program.is_private_pod_tree(key));
        private(&f.ret)||f.params.iter().any(|(_,t)|private(t))
    }
    pub(super) fn emit_private_wide_call(&mut self,builder:&mut FunctionBuilder,state:&mut FnState,plan:Call<'_>,module:usize,name:&str)->Result<Value,String>{
        let key=format!("m{module}::{name}");
        let f=self.program.functions.get(&key).ok_or("private wide function missing")?.clone();
        if !self.has_private_wide_call(&f)||f.is_pub||f.is_async||f.is_extern||f.key!=format!("m{}::{}",f.module,f.name)||!f.type_params.is_empty()||!f.annotations.is_empty()||!f.take_params.is_empty()||!f.mutable_params.is_empty(){return Err("unproved private wide POD function boundary".into());}
        let (func,sig)=self.funcs.get(&key).cloned().ok_or("private wide function not declared")?;
        let sret=if let Some(words)=self.wide_local_words(&f.ret){
            let address=self.wide_local_slot(builder,words)?;
            let zero=builder.ins().iconst(types::I32,0);
            for i in 0..words{builder.ins().store(MemFlagsData::new(),zero,address,(i*4) as i32);}
            Some(address)
        }else{None};
        if plan.arguments().len()!=f.params.len()||sig.params.len()!=f.params.len()+usize::from(sret.is_some()){return Err("invalid private wide native signature".into());}
        let mut values=Vec::with_capacity(sig.params.len());
        if let Some(address)=sret{values.push(address);}
        for (i,(arg,(_,ty))) in plan.arguments().iter().zip(&f.params).enumerate(){
            let raw=self.expr(builder,state,arg)?;
            let expected=sig.params[i+usize::from(sret.is_some())].value_type;
            if self.wide_local_words(ty).is_some()&&(expected!=types::I64||builder.func.dfg.value_type(raw)!=types::I64){return Err("private wide argument is not a checked aligned value storage".into());}
            values.push(self.coerce_sig_arg(builder,raw,expected));
        }
        let callee=self.module.declare_func_in_func(func,builder.func);
        let call=builder.ins().call(callee,&values);
        let result=if let Some(address)=sret{
            if !builder.inst_results(call).is_empty(){return Err("private wide return must use caller-owned sret, not callee pointer".into());}
            address
        }else{builder.inst_results(call).first().copied().unwrap_or_else(||builder.ins().iconst(types::I64,0))};
        self.emit_task_failure_check(builder,state)?;
        self.emit_test_failure_check(builder,state)?;
        Ok(result)
    }
}
