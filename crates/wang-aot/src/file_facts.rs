//! Retire private file dispatch receipts after projecting checked scalar fields.
//! Neither the envelope nor its owned keys, paths or diagnostic strings escape.
use super::*;

// Both px_fs_dispatch and wang_win_fs return t_env_map. Do not infer a
// layout from an arbitrary JSON return type or from the builtin name prefix.
#[derive(Clone, Copy, PartialEq)]
enum Receipt {
    Metadata,
    Exists,
    Lock,
    Unit,
}

impl Receipt {
    fn for_op(op: &str) -> Option<Self> {
        Some(match op {
            "Sys.FsStat" => Self::Metadata,
            "Sys.FsExists" => Self::Exists,
            "Sys.FsLockExclusive" => Self::Lock,
            "Sys.FsUnlock"
            | "Sys.FsWriteByteBufAtomic"
            | "Sys.FsWriteByteBufNewAtomic"
            | "Sys.FsWriteTextAtomic"
            | "Sys.FsWriteTextNewAtomic"
            | "Sys.FsRemove" => Self::Unit,
            _ => return None,
        })
    }
}

enum Projection {
    Boolean,
    Integer,
    TextTest { literal: String, negate: bool },
}

struct Uses<'a> {
    program: &'a CheckedProject,
    name: &'a str,
    receipt: Receipt,
    reads: Vec<(u32, String, Projection)>,
}
impl Uses<'_> {
    fn builtin(&self, e: &Expr, expected: &str) -> bool {
        matches!(self.program.resolutions.get(e.id as usize),Some(Res::Builtin{name}) if name==expected)
    }
    fn field(&self, args: &[Expr]) -> Option<String> {
        let [get] = args else { return None };
        let ExprKind::Call { args: fields, .. } = &get.kind else {
            return None;
        };
        let [doc, path] = fields.as_slice() else {
            return None;
        };
        if !matches!(&doc.kind,ExprKind::Ident(n) if n==self.name) || !self.builtin(get, "Json.Get")
        {
            return None;
        }
        literal_string(path)
    }
    fn read(&mut self, e: &Expr, args: &[Expr]) -> bool {
        let Some(path) = self.field(args) else {
            return false;
        };
        let (op, projection) = match path.as_str() {
            "ok" => ("Json.AsBool", Projection::Boolean),
            "value" if self.receipt == Receipt::Exists => ("Json.AsBool", Projection::Boolean),
            "value" if self.receipt == Receipt::Lock => ("Json.AsI64", Projection::Integer),
            "value.is_file" | "value.is_dir" | "value.is_symlink"
                if self.receipt == Receipt::Metadata =>
            {
                ("Json.AsBool", Projection::Boolean)
            }
            "value.size" | "value.modified" | "value.permissions"
                if self.receipt == Receipt::Metadata =>
            {
                ("Json.AsI64", Projection::Integer)
            }
            _ => return false,
        };
        if !self.builtin(e, op) {
            return false;
        }
        self.reads.push((e.id, path, projection));
        true
    }
    fn text_test(&mut self, id: u32, op: BinOp, text: &Expr, other: &Expr) -> bool {
        let ExprKind::Call { args, .. } = &text.kind else {
            return false;
        };
        if !self.builtin(text, "Json.AsString") {
            return false;
        }
        let Some(path) = self.field(args) else {
            return false;
        };
        if !matches!(path.as_str(), "kind" | "path") {
            return false;
        }
        let Some(literal) = literal_string(other) else {
            return false;
        };
        self.reads.push((
            id,
            path,
            Projection::TextTest {
                literal,
                negate: op == BinOp::Ne,
            },
        ));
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
            ExprKind::Binary { op, left, right } => {
                (matches!(op, BinOp::Eq | BinOp::Ne)
                    && (self.text_test(e.id, *op, left, right)
                        || self.text_test(e.id, *op, right, left)))
                    || (self.expr(left) && self.expr(right))
            }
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
    // The Windows ARM64 stock lane has a separate bounded frame and
    // dispatcher profile. Keep its existing checked JSON path.
    fn admits_file_facts(&self, state: &FnState) -> bool {
        self.runtime.plugin.is_none() && !state.fallible_task_frame && !self.module.stock_arm64()
    }

    // A direct success check has no local binding. Only a literal key is
    // side-effect free. Do not bypass an alias, helper or dynamic key.
    pub(super) fn inline_file_fact(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        expr: &Expr,
    ) -> Result<Option<Value>, String> {
        let ExprKind::Call { args, .. } = &expr.kind else {
            return Ok(None);
        };
        let [get] = args.as_slice() else {
            return Ok(None);
        };
        let builtin = |e: &Expr| match self.program.resolutions.get(e.id as usize) {
            Some(Res::Builtin { name }) => Some(name.as_str()),
            _ => None,
        };
        if builtin(expr) != Some("Json.AsBool") || builtin(get) != Some("Json.Get") {
            return Ok(None);
        }
        let ExprKind::Call { args, .. } = &get.kind else {
            return Ok(None);
        };
        let [init, path] = args.as_slice() else {
            return Ok(None);
        };
        let ExprKind::Call { args, .. } = &init.kind else {
            return Ok(None);
        };
        let Some(op) = builtin(init) else {
            return Ok(None);
        };
        let Some(receipt) = Receipt::for_op(op) else {
            return Ok(None);
        };
        if literal_string(path).as_deref() != Some("ok") || !self.admits_file_facts(state) {
            return Ok(None);
        }
        self.require_builtin_module("json", op)?;
        let previous = state.current_span.replace(init.span);
        let raw = self.builtin_call(b, state, init, op, args, None)?;
        state.current_span = previous;
        let flags = MemFlagsData::trusted();
        let entries = b.ins().load(types::I64, flags, raw, 24);
        // The first field is always an immediate bool, including errors.
        let ok = b.ins().load(types::I64, flags, entries, 8);
        self.retire_file_receipt(b, raw, entries, receipt);
        self.emit_fail_loc(b, state)?;
        let checked = self
            .call_runtime(b, self.runtime.json_checked_bool, &[ok])
            .ok_or("missing file success check")?;
        Ok(Some(self.as_bool(b, checked)))
    }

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
        let Some(receipt) = Receipt::for_op(op) else {
            return Ok(false);
        };
        if state.lookup(name).is_some() || !self.admits_file_facts(state) {
            return Ok(false);
        }
        let ExprKind::Call { args, .. } = &init.kind else {
            return Ok(false);
        };
        let mut uses = Uses {
            program: self.program,
            name,
            receipt,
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
        for (id, path, projection) in uses.reads {
            let value = if let Some(v) = fields.get(&path) {
                *v
            } else {
                let key = self.make_string(b, path.as_bytes())?;
                // Only immutable leaves. Failure can leave a null metadata field.
                let leaf = self
                    .call_runtime(b, self.runtime.json_get_path, &[raw, key])
                    .ok_or("missing file fact")?;
                self.free_rt(b, key);
                fields.insert(path, leaf);
                leaf
            };
            let fact = match projection {
                Projection::Boolean => (value, true),
                Projection::Integer => (value, false),
                Projection::TextTest { literal, negate } => {
                    // t_env_map always owns a string for kind and path, even
                    // on failure. Compare it while it is still live. Only the
                    // immediate JSON boolean survives the envelope cleanup.
                    let expected = self.make_string(b, literal.as_bytes())?;
                    let equal = self
                        .call_runtime(b, self.runtime.str_eq, &[value, expected])
                        .ok_or("missing file text comparison")?;
                    self.free_rt(b, expected);
                    let result = if negate {
                        let different = b.ins().icmp_imm_s(IntCC::Equal, equal, 0);
                        self.bool_widen(b, different)
                    } else {
                        equal
                    };
                    let leaf = self
                        .call_runtime(b, self.runtime.json_from_bool, &[result])
                        .ok_or("missing file text fact")?;
                    (leaf, true)
                }
            };
            state.file_facts.insert(id, fact);
        }
        // Same compiler-owned layout as secure_win_read_buffer. Both map
        // constructors insert fresh keys with owned_key=0. No field order
        // dependency inside px_metadata / t_sys_stat_value, which differ.
        let flags = MemFlagsData::trusted();
        let entries = b.ins().load(types::I64, flags, raw, 24);
        self.retire_file_receipt(b, raw, entries, receipt);
        Ok(true)
    }

    fn retire_file_receipt(
        &mut self,
        b: &mut FunctionBuilder,
        raw: Value,
        entries: Value,
        receipt: Receipt,
    ) {
        // Lock success holds a tagged integer. Unlike the three diagnostic
        // strings, an out-of-immediate-range TJsonWide is independent of the
        // shallow map and must remain readable until the guarded conversion.
        // Never treat a handle, null failure payload or wide box as text.
        let flags = MemFlagsData::trusted();
        if receipt == Receipt::Metadata {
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
        compiler
            .compile_function_body(&mut b, &mut FnState::new(), &main, None)
            .unwrap();
        b.seal_all_blocks();
        b.finalize(compiler.module.target_config());
        let mut checked = vec![];
        let mut freed = false;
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
                    if !entry.bound.is_some_and(|f| f.as_u32() == index) {
                        continue;
                    }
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
        let calls = checked_calls(
            r#"fn main(){
            const s=Sys.FsStat("missing",false);
            Io.Println(Json.AsI64(Json.Get(s,"value.size")));
        }"#,
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "wang_json_checked_i64");
    }

    #[test]
    fn missing_file_guard_precedes_size_conversion() {
        let calls = checked_calls(
            r#"fn main(){
            const s=Sys.FsStat("missing",false);
            if(!Json.AsBool(Json.Get(s,"ok"))){return;}
            Io.Println(Json.AsI64(Json.Get(s,"value.size")));
        }"#,
        );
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
    fn lock_handle_is_projected_only_under_the_original_success_guard() {
        let calls = checked_calls(
            r#"fn main(){
                const r=Sys.FsLockExclusive("busy.lock");
                if(!Json.AsBool(Json.Get(r,"ok"))){return;}
                Io.Println(Json.AsI64(Json.Get(r,"value")));
            }"#,
        );
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, "wang_json_checked_bool");
        assert_eq!(calls[1].0, "wang_json_checked_i64");
        assert_ne!(calls[0].1, calls[1].1);
    }

    #[test]
    fn retire_atomic_and_stream_receipts_used_only_for_success() {
        for operation in [
            r#"Sys.FsUnlock(-1 as int64)"#,
            r#"Sys.FsWriteTextAtomic("file","text")"#,
            r#"Sys.FsWriteTextNewAtomic("file","text")"#,
            r#"Sys.FsWriteByteBufNewAtomic("file",b"test")"#,
            r#"Sys.FsRemove("file")"#,
        ] {
            assert!(
                frees(&format!(
                    r#"fn main(){{const r={operation};Io.Println(Json.AsBool(Json.Get(r,"ok")));}}"#
                )),
                "{operation}"
            );
            assert!(
                frees(&format!(
                    r#"fn main(){{Io.Println(Json.AsBool(Json.Get({operation},"ok")));}}"#
                )),
                "{operation}"
            );
        }
    }

    #[test]
    fn raw_atomic_success_reuses_stock_file_dispatch_without_a_json_root() {
        let build = crate::tests::in_memory_build(
            r#"fn main(){
                const bytes=b"ok";
                Io.Println(Json.AsBool(Json.Get(Sys.FsWriteByteBufAtomic("page",bytes),"ok")));
            }"#,
        );
        for target in [
            "aarch64-apple-darwin",
            "x86_64-unknown-linux-musl",
            "x86_64-pc-windows-msvc",
        ] {
            let mut compiler =
                AotCompiler::new(&build, false, Some(target), Vec::new(), false).unwrap();
            compiler.stock_no_external_ffi = true;
            let (bytes, _, _) = compiler.compile().unwrap();
            let object = object::File::parse(bytes.as_slice()).unwrap();
            let imports = |name: &str| {
                object.symbols().any(|symbol| {
                    symbol.is_undefined()
                        && symbol
                            .name()
                            .is_ok_and(|actual| actual.trim_start_matches('_') == name)
                })
            };
            assert!(imports("wang_map_free"), "{target}");
            assert!(imports("wang_json_checked_bool"), "{target}");
            assert!(!imports("wang_json_root"), "{target}");
        }
    }

    #[test]
    fn unproved_receipts_keep_the_json_root_and_original_checks() {
        for expression in [
            r#"const r=Sys.FsLockExclusive("l");Io.Println(Json.AsBool(Json.Get(r,"value")));"#,
            r#"const r=Sys.FsLockExclusive("l");const s=r;Io.Println(Json.AsI64(Json.Get(r,"value")));Io.Println(Json.Stringify(s));"#,
            r#"const r=Sys.FsUnlock(1 as int64);Io.Println(Json.AsI64(Json.Get(r,"value")));"#,
            r#"const k="ok";Io.Println(Json.AsBool(Json.Get(Sys.FsUnlock(1 as int64),k)));"#,
            r#"Io.Println(Json.AsBool(Json.Get(Sys.FsWalk("file"),"ok")));"#,
            r#"Io.Println(Json.AsString(Json.Get(Sys.FsLockExclusive("l"),"path")));"#,
        ] {
            assert!(
                !frees(&format!(r#"fn main(){{{expression}}}"#)),
                "{expression}"
            );
        }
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
    fn compare_owned_metadata_text_before_releasing_the_root() {
        let calls = checked_calls(
            r#"fn main(){
            const s=Sys.FsStat("missing",false);
            if(!Json.AsBool(Json.Get(s,"ok"))){
                if(Json.AsString(Json.Get(s,"kind"))=="NotFound"){
                    Io.Println("missing"!=Json.AsString(Json.Get(s,"path")));
                }
                Io.Println(Json.AsString(Json.Get(s,"kind"))!="PermissionDenied");
                return;
            }
            if(Json.AsBool(Json.Get(s,"value.is_symlink"))){return;}
            Io.Println(Json.AsI64(Json.Get(s,"value.size")));
        }"#,
        );
        assert_eq!(calls.len(), 6);
        assert!(calls[..5]
            .iter()
            .all(|(name, _)| name == "wang_json_checked_bool"));
        assert_eq!(calls[5].0, "wang_json_checked_i64");
        assert!(frees(
            r#"fn main(){
            const s=Sys.FsExists("a");
            Io.Println(Json.AsString(Json.Get(s,"kind"))!="NotFound");
        }"#
        ));
    }
    #[test]
    fn no_metadata_release_when_comparison_is_not_provably_local() {
        for example in [
            r#"const text=Json.AsString(Json.Get(s,"kind"));Io.Println(text=="NotFound");"#,
            r#"const key="kind";Io.Println(Json.AsString(Json.Get(s,key))=="NotFound");"#,
            r#"const missing="NotFound";Io.Println(Json.AsString(Json.Get(s,"kind"))==missing);"#,
            r#"Io.Println(Json.AsString(Json.Get(s,"value"))=="NotFound");"#,
            r#"Io.Println(Json.AsString(Json.Get(s,"kind"))=="NotFound");const t=s;Io.Println(Json.Stringify(t));"#,
            r#"Json.Set(s,"kind",Json.FromString("NotFound"));Io.Println(Json.AsString(Json.Get(s,"kind"))=="NotFound");"#,
        ] {
            assert!(!frees(&format!(
                r#"fn main(){{const s=Sys.FsStat("a",false);Io.Println(Json.AsBool(Json.Get(s,"ok")));{example}}}"#
            )));
        }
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
