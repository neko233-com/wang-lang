//! Retire private file metadata after projecting checked scalar fields.
//! No key, JSON cell, path, number box or untyped value may escape.
use super::*;

struct Uses<'a> {
    program: &'a CheckedProject,
    name: &'a str,
    stat: bool,
    reads: Vec<(u32, String, bool)>,
}
impl Uses<'_> {
    fn builtin(&self, e: &Expr, expected: &str) -> bool {
        matches!(self.program.resolutions.get(e.id as usize),Some(Res::Builtin{name}) if name==expected)
    }
    fn read(&mut self, e: &Expr, args: &[Expr]) -> bool {
        let [get] = args else { return false };
        let ExprKind::Call { args: fields, .. } = &get.kind else {
            return false;
        };
        let [doc, path] = fields.as_slice() else {
            return false;
        };
        if !matches!(&doc.kind,ExprKind::Ident(n) if n==self.name) || !self.builtin(get, "Json.Get")
        {
            return false;
        }
        let Some(path) = literal_string(path) else {
            return false;
        };
        let boolean = match path.as_str() {
            "ok" => true,
            "value" if !self.stat => true,
            "value.is_file" | "value.is_dir" | "value.is_symlink" if self.stat => true,
            "value.size" | "value.modified" | "value.permissions" if self.stat => false,
            _ => return false,
        };
        if !self.builtin(e, if boolean { "Json.AsBool" } else { "Json.AsI64" }) {
            return false;
        }
        self.reads.push((e.id, path, boolean));
        true
    }
    fn expr(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(n) => n != self.name,
            ExprKind::Call { callee, args } => {
                self.read(e, args) || (self.expr(callee) && args.iter().all(|a| self.expr(a)))
            }
            ExprKind::Field { base, .. } => self.expr(base),
            ExprKind::Index { base, index } => self.expr(base) && self.expr(index),
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr),
            ExprKind::Binary { left, right, .. } => self.expr(left) && self.expr(right),
            ExprKind::Str(parts) => parts.iter().all(|p| match p {
                StrSeg::Expr(x) => self.expr(x),
                _ => true,
            }),
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::EnumVariant { .. } => true,
            _ => false,
        }
    }
    fn body(&mut self, b: &Body) -> bool {
        b.executable_prefix().iter().all(|i| self.stmt(&i.op))
    }
    fn stmt(&mut self, s: &Statement) -> bool {
        match s {
            Statement::Bind { name, init } => name != self.name && self.expr(init),
            Statement::Return(Some(x)) | Statement::Evaluate(x) => self.expr(x),
            Statement::Return(None) | Statement::Jump(_) => true,
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                self.expr(condition)
                    && self.body(if_true)
                    && if_false.as_ref().is_none_or(|b| self.body(b))
            }
            Statement::Scope(b) => self.body(b),
            _ => false,
        }
    }
}
impl AotCompiler<'_> {
    pub(super) fn bind_file_facts(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        body: &Body,
        pos: usize,
    ) -> Result<bool, String> {
        let list = body.executable_prefix();
        let Statement::Bind { name, init } = &list[pos].op else {
            return Ok(false);
        };
        let Some(Res::Builtin { name: op }) = self.program.resolutions.get(init.id as usize) else {
            return Ok(false);
        };
        if !matches!(op.as_str(), "Sys.FsStat" | "Sys.FsExists")
            || state.lookup(name).is_some()
            || self.runtime.plugin.is_some()
            || state.fallible_task_frame
            || self.module.stock_arm64()
        {
            return Ok(false);
        }
        let ExprKind::Call { args, .. } = &init.kind else {
            return Ok(false);
        };
        let stat = op == "Sys.FsStat";
        let mut uses = Uses {
            program: self.program,
            name,
            stat,
            reads: vec![],
        };
        if !list[pos + 1..].iter().all(|i| uses.stmt(&i.op)) || uses.reads.is_empty() {
            return Ok(false);
        }
        self.require_builtin_module("json", op)?;
        // Keep the original filesystem dispatcher and permission checks. It
        // constructs a raw t_env_map. Do not allocate the mutable root cell.
        let previous = state.current_span.replace(init.span);
        let raw = self.builtin_call(b, state, init, op, args, None)?;
        state.current_span = previous;
        let mut fields = HashMap::new();
        for (id, path, boolean) in uses.reads {
            let value = if let Some(v) = fields.get(&path) {
                *v
            } else {
                let key = self.make_string(b, path.as_bytes())?;
                // Every admitted projection is a scalar or null on failure.
                let leaf = self
                    .call_runtime(b, self.runtime.json_get_path, &[raw, key])
                    .ok_or("missing file fact")?;
                self.free_rt(b, key);
                fields.insert(path, leaf);
                leaf
            };
            state.file_facts.insert(id, (value, boolean));
        }
        // Same compiler-owned layout as secure_win_read_buffer. Both map
        // constructors insert fresh keys with owned_key=0. No field order
        // dependency inside px_metadata / t_sys_stat_value, which differ.
        let flags = MemFlagsData::trusted();
        let entries = b.ins().load(types::I64, flags, raw, 24);
        if stat {
            let meta = b.ins().load(types::I64, flags, entries, 104);
            let has_meta = b.create_block();
            let done = b.create_block();
            b.ins().brif(meta, has_meta, &[], done, &[]);
            b.switch_to_block(has_meta);
            let keys = b.ins().load(types::I64, flags, meta, 24);
            for i in 0..6 {
                let k = b.ins().load(types::I64, flags, keys, i * 24);
                self.free_rt(b, k);
            }
            self.call_runtime(b, self.runtime.map_free, &[meta]);
            b.ins().jump(done, &[]);
            b.switch_to_block(done);
        }
        for i in 0..5 {
            let k = b.ins().load(types::I64, flags, entries, i * 24);
            self.free_rt(b, k);
            if (1..=3).contains(&i) {
                let text = b.ins().load(types::I64, flags, entries, i * 24 + 8);
                self.free_rt(b, text);
            }
        }
        self.call_runtime(b, self.runtime.map_free, &[raw]);
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use cranelift_codegen::ir::{ExternalName, Function, InstructionData};
    use cranelift_object::object::{Object, ObjectSymbol};

    fn checked_calls(source: &str) -> Vec<(String, Block)> {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let main = compiler.program.functions["m0::main"].clone();
        let (id, sig) = compiler.funcs["m0::main"].clone();
        let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut context = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut body, &mut context);
        compiler.compile_function_body(&mut b, &mut FnState::new(), &main, None).unwrap();
        b.seal_all_blocks();
        b.finalize(compiler.module.target_config());
        let mut checked = vec![];
        let mut freed = false;
        for block in body.layout.blocks() {
            for inst in body.layout.block_insts(block) {
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { continue };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { continue };
                let index = body.params.user_named_funcs()[*name].index;
                for entry in &compiler.runtime.imports {
                    if !entry.bound.is_some_and(|f| f.as_u32() == index) { continue; }
                    match entry.name.as_str() {
                        "wang_map_free" => freed = true,
                        "wang_json_as_i64" | "wang_json_as_bool" => panic!("unchecked conversion"),
                        "wang_json_checked_i64" | "wang_json_checked_bool" => {
                            assert!(freed, "checked conversion moved into eager projection");
                            checked.push((entry.name.clone(), block));
                        }
                        _ => {}
                    }
                }
            }
        }
        checked
    }

    #[test]
    fn missing_file_unguarded_size_keeps_null_trap() {
        let calls = checked_calls(r#"fn main(){
            const s=Sys.FsStat("missing",false);
            Io.Println(Json.AsI64(Json.Get(s,"value.size")));
        }"#);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "wang_json_checked_i64");
    }

    #[test]
    fn missing_file_guard_precedes_size_conversion() {
        let calls = checked_calls(r#"fn main(){
            const s=Sys.FsStat("missing",false);
            if(!Json.AsBool(Json.Get(s,"ok"))){return;}
            Io.Println(Json.AsI64(Json.Get(s,"value.size")));
        }"#);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "wang_json_checked_bool");
        assert_eq!(calls[1].0, "wang_json_checked_i64");
        assert_ne!(calls[0].1, calls[1].1);
    }

    fn frees(source: &str) -> bool {
        let build = crate::tests::in_memory_build(source);
        let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let (bytes, _, _) = compiler.compile().unwrap();
        let obj = object::File::parse(bytes.as_slice()).unwrap();
        let found = obj.symbols().any(|s| {
            s.is_undefined() && matches!(s.name(), Ok("wang_map_free" | "_wang_map_free"))
        });
        found
    }
    #[test]
    fn private_file_facts_have_bounded_lifetime() {
        assert!(frees(
            r#"fn main(){const s=Sys.FsStat("a",false);
        if(!Json.AsBool(Json.Get(s,"ok"))){return;}
        Io.Println(Json.AsI64(Json.Get(s,"value.size")));
    }"#
        ));
        assert!(frees(
            r#"fn main(){const s=Sys.FsExists("a");Io.Println(Json.AsBool(Json.Get(s,"value")));}"#
        ));
    }
    #[test]
    fn aliases_mutation_and_dynamic_paths_keep_the_original_root() {
        for example in [
            r#"const t=s;Io.Println(Json.Stringify(t));"#,
            r#"Json.Set(s,"value.size",Json.FromI64(2));"#,
            r#"const key="ok";Io.Println(Json.AsBool(Json.Get(s,key)));"#,
            r#"Io.Println(Json.AsString(Json.Get(s,"path")));"#,
            r#"Io.Println(Json.AsI64(Json.Get(Json.Get(s,"value"),"size")));"#,
        ] {
            assert!(!frees(&format!(
                r#"fn main(){{const s=Sys.FsStat("a",false);Io.Println(Json.AsBool(Json.Get(s,"ok")));{example}}}"#
            )));
        }
    }
}
