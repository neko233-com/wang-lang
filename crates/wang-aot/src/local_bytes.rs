//! Lexical ownership for nonescaping byte buffers on the existing native ABI.
use super::*;
use wang_core::ir::SimdOp;
use wang_core::ast::{Block as SourceBlock, ExprId, Stmt};

#[derive(Default)]
pub(super) struct Plan {
    sites: HashSet<ExprId>,
}

impl Plan {
    pub(super) fn checked(project: &CheckedProject, f: &FnDef) -> Option<Box<Self>> {
        if f.is_async || f.is_extern || project.continuation(&f.key).is_some() {
            return None;
        }
        let mut proof = Proof { project, active: HashMap::new(), plan: Self::default() };
        proof.block(f.body.as_ref()?);
        (!proof.plan.sites.is_empty()).then(|| Box::new(proof.plan))
    }

    pub(super) fn owns(&self, id: ExprId) -> bool {
        self.sites.contains(&id)
    }
}

// An immutable local qualifies only after all uses in its lexical suffix,
// including later loop iterations, have been checked. One walk per function.
// Removing a candidate is irreversible. Shadowing may disqualify the outer
// binding but cannot grant a second owner to an earlier allocation.
struct Proof<'a> {
    project: &'a CheckedProject,
    active: HashMap<&'a str, ExprId>,
    plan: Plan,
}

impl<'a> Proof<'a> {
    fn ty(&self, e: &Expr) -> Option<&Type> {
        self.project.types.get(e.id as usize)
    }

    // bytes_runtime.inc opcodes 0, 4 and 7 return separate TWangStr
    // headers and storage, released together by wang_rt_free_str.
    // Do not admit views (opcodes 5/9/12), user methods or extensions.
    fn fresh(&self, e: &Expr) -> bool {
        if self.ty(e) != Some(&Type::Bytes) { return false; }
        let Some(res) = self.project.resolutions.get(e.id as usize) else { return false; };
        let Some(call) = Call::lower(e, res) else { return false; };
        match (call.target, call.arguments()) {
            (CallTarget::Builtin("Bytes.New" | "Bytes.FromString"), [_]) => true,
            (CallTarget::BuiltinMethod { name: "Slice", receiver }, [_, _]) =>
                matches!(self.ty(receiver), Some(Type::Bytes | Type::MemView)),
            (CallTarget::BuiltinMethod { name: "AsBytes", receiver }, []) =>
                self.ty(receiver) == Some(&Type::Str),
            _ => false,
        }
    }

    fn block(&mut self, body: &'a SourceBlock) {
        let mut introduced = Vec::new();
        for stmt in &body.stmts {
            match stmt {
                Stmt::Let { name, mutable, using_resource, init, .. } => {
                    self.expr(init);
                    self.active.remove(name.as_str());
                    if !mutable && !using_resource && self.fresh(init) {
                        self.active.insert(name, init.id);
                        introduced.push(name.as_str());
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    self.expr(target);
                    self.expr(value);
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    self.expr(cond);
                    self.block(then_block);
                    if let Some(other) = else_block { self.block(other); }
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(cond);
                    self.block(body);
                }
                Stmt::For { var, start, end, body, .. } => {
                    self.expr(start);
                    self.expr(end);
                    self.active.remove(var.as_str());
                    self.block(body);
                }
                Stmt::Expr(e) | Stmt::Return { value: Some(e), .. } => self.expr(e),
                Stmt::Block(inner) => self.block(inner),
                Stmt::Spawn { .. } => self.active.clear(),
                Stmt::Return { value: None, .. } | Stmt::Break(_) | Stmt::Continue(_) => {}
            }
        }
        for name in introduced {
            if let Some(id) = self.active.remove(name) { self.plan.sites.insert(id); }
        }
    }

    fn borrowed(&mut self, e: &Expr) {
        if matches!(e.kind, ExprKind::Ident(_))
            && self.ty(e) == Some(&Type::Bytes)
            && matches!(self.project.resolutions.get(e.id as usize), Some(Res::None))
        {
            return;
        }
        self.expr(e);
    }

    fn expr(&mut self, e: &Expr) {
        if self.active.is_empty() { return; }
        match &e.kind {
            ExprKind::Ident(name) => { self.active.remove(name.as_str()); }
            ExprKind::Call { callee, args } => {
                let call = self.project.resolutions.get(e.id as usize)
                    .and_then(|r| Call::lower(e, r));
                // These synchronous intrinsics only consume the supplied
                // bytes during the call. Receipts never carry the input.
                if let Some(CallTarget::Builtin(
                    "Sys.FsWriteByteBufAtomic" | "Sys.FsWriteByteBufNewAtomic" |
                    "Sys.FsAppendByteWriter" | "Crypto.Sha256Append"
                )) = call.as_ref().map(|c| &c.target) {
                    for arg in args { self.borrowed(arg); }
                    return;
                }
                if let Some(c) = &call {
                    match c.target {
                        CallTarget::Simd(SimdOp::Load | SimdOp::Store) => {
                            for arg in args { self.borrowed(arg); }
                            return;
                        }
                        CallTarget::Function { module, name: "copy", is_extern: false }
                            if args.len() == 5 && !c.requires_checked_direct_call() =>
                        {
                            for (i, arg) in args.iter().enumerate() {
                                if matches!(i, 0 | 2)
                                    && matches!(&arg.kind, ExprKind::Ident(n) if self.active.contains_key(n.as_str()))
                                    && patterns::bytes_payload_borrow::checked_copy(self.project, module, i == 0)
                                {
                                    self.borrowed(arg);
                                } else {
                                    self.expr(arg);
                                }
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                if let Some(CallTarget::BuiltinMethod {
                    receiver, name: "Len" | "Get" | "Set" | "Clear" | "Slice" | "AsString",
                }) = call.map(|c| c.target) {
                    self.borrowed(receiver);
                } else {
                    self.expr(callee);
                }
                for arg in args { self.expr(arg); }
            }
            ExprKind::Index { base, index } => {
                self.borrowed(base);
                self.expr(index);
            }
            ExprKind::Binary { op: BinOp::Eq | BinOp::Ne, left, right }
                if self.ty(left) == Some(&Type::Bytes) && self.ty(right) == Some(&Type::Bytes) =>
            {
                self.borrowed(left);
                self.borrowed(right);
            }
            ExprKind::Binary { left, right, .. } | ExprKind::Range { start: left, end: right } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, value) in fields { self.expr(value); }
            }
            ExprKind::Array(items) => {
                for item in items { self.expr(item); }
            }
            ExprKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    arm.pattern.visit(&mut |item| self.expr(item));
                    if let Some(guard) = &arm.guard { self.expr(guard); }
                    self.expr(&arm.result);
                }
            }
            ExprKind::Str(parts) => {
                for part in parts {
                    if let StrSeg::Expr(inner) = part { self.expr(inner); }
                }
            }
            ExprKind::TypeApply { callee: expr, .. } | ExprKind::Field { base: expr, .. }
            | ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr),
            ExprKind::Await(_) | ExprKind::Lambda { .. } => self.active.clear(),
            ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_)
            | ExprKind::BytesLit(_) | ExprKind::EnumVariant { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(source: &str) -> usize {
        let build = crate::tests::in_memory_build(source);
        let project = &build.program;
        let f = &project.functions["m0::main"];
        Plan::checked(project, f).map_or(0, |plan| plan.sites.len())
    }

    #[test]
    fn local_owners_survive_checked_copy_and_simd_borrows_only() {
        assert_eq!(count(r#"
            import Binary;
            fn main() {
                const a=Bytes.New(32);
                const b=a.Slice(0,24);
                Simd.Store(b,0,Simd.Load(a,0));
                Assert(Binary.copy(a,2,b,0,20));
                Assert(Binary.copy(b,3,b,0,16));
            }
        "#), 2);
        assert_eq!(count(r#"
            fn copy(dst:bytes, at:int32, src:bytes, offset:int32, length:int32)->bool {
                const alias=[src,dst];
                return alias.Len()==2;
            }
            fn main(){
                const a=Bytes.New(32);
                const b=Bytes.New(16);
                Assert(copy(a,0,b,0,16));
            }
        "#), 0);
    }

    #[test]
    fn ordinary_object_imports_disposer_only_for_fresh_and_borrowed_locals() {
        use cranelift_object::object::{Object, ObjectSymbol};
        let releases = |source| {
            let build = crate::tests::in_memory_build(source);
            let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
            let (bytes, _, _) = compiler.compile().unwrap();
            let file = object::File::parse(bytes.as_slice()).unwrap();
            let found = file.symbols().any(|s| s.is_undefined()
                && matches!(s.name(), Ok("wang_rt_free_str" | "_wang_rt_free_str")));
            found
        };
        assert!(releases("fn main(){ const b=Bytes.New(32); b[0]=1; b.Clear(); }"));
        assert!(!releases("fn main(){ const b=Bytes.New(32); const alias=b; alias.Clear(); }"));
    }

    #[test]
    fn byte_copies_are_independent_and_loop_exits_stay_lexical() {
        assert_eq!(count(r#"
            fn main() {
                const source = "abc".AsBytes();
                const copy = source.Slice(0, source.Len());
                for i in 0..3 {
                    const page = Bytes.New(8);
                    page[1] = copy[i];
                    if (i == 0) { continue; }
                    if (i == 1) { break; }
                    if (page.Get(1) == 98) { return; }
                    page.Clear();
                }
                AssertEq(source.AsString(), copy.AsString());
            }
        "#), 3);
    }

    #[test]
    fn decline_views_aliases_unknown_arguments_and_published_data() {
        assert_eq!(count(r#"
            class Box { Data:bytes; }
            fn read(buf:bytes)->int32 { return buf.Len(); }
            fn main() {
                const a = Bytes.New(3);
                const b = a.View().Sub(0,1);
                const c = Bytes.New(3);
                const alias = c;
                const d = Bytes.New(3);
                const length = read(d);
                const e = Bytes.New(3);
                const holder = new Box{Data:e};
                const f = Bytes.New(3);
                holder.Data = f;
                const g = Bytes.New(3);
                const nested = [g];
                var h = Bytes.New(3);
                h = h.Slice(0,2);
            }
        "#), 0);
    }

    #[test]
    fn a_late_escape_disqualifies_the_entire_loop_even_before_a_backedge() {
        assert_eq!(count(r#"
            fn main() {
                var published = b"";
                for i in 0..3 {
                    const data = Bytes.New(9);
                    if (i == 0) { continue; }
                    if (i == 1) { break; }
                    published = data;
                }
            }
        "#), 0);
    }

    #[test]
    fn synchronous_byte_writes_do_not_capture_slice_owners() {
        assert_eq!(count(r#"
            fn main() {
                const source=Bytes.New(4096);
                const payload=source.Slice(0,2031);
                const r=Sys.FsWriteByteBufAtomic("output",payload);
                Assert(Json.AsBool(Json.Get(r,"ok")));
            }
        "#),2);
    }

    #[test]
    fn same_spelling_in_user_methods_cannot_create_owned_bytes() {
        assert_eq!(count(r#"
            class Source {
                Buffer:bytes;
                fn Slice(first:int32,last:int32)->bytes { return self.Buffer; }
                fn AsBytes()->bytes { return self.Buffer; }
            }
            fn main() {
                const obj = new Source{Buffer:b"abc"};
                const a = obj.Slice(0,2);
                const b = obj.AsBytes();
            }
        "#), 0);
    }
}
