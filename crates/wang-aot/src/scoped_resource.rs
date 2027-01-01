//! Prove last use before emitting a lexical Channel/Task retirement.
//!
//! This is intentionally an allowlist on checked operations. Handles that
//! flow to a call, spawn, aggregate, store or return keep the existing domain
//! lifetime. Test all paths before emitting *any* cleanup, including loop
//! backedges where an earlier emitted break may follow a later escape.
use super::*;

struct BorrowOnly<'a> {
    program: &'a CheckedProject,
    names: HashSet<String>,
}

impl BorrowOnly<'_> {
    fn is_owner(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Ident(name) if self.names.contains(name))
    }

    fn expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(_) => !self.is_owner(expr),
            ExprKind::Call { callee, args } => {
                if !args.iter().all(|arg| self.expr(arg)) { return false; }
                if let ExprKind::Field { base, .. } = &callee.kind {
                    if self.is_owner(base) {
                        // Only checked built-in methods borrow their receiver.
                        // An extension with a similar name may publish it.
                        return matches!(self.program.resolutions.get(expr.id as usize),
                            Some(Res::Method { name }) if matches!(name.as_str(),
                                "Send" | "SendBlocking" | "TrySend" | "Receive" | "Recv" |
                                "ReceiveOr" | "TryReceive" | "TryRecv" | "TryReceiveOption" |
                                "Close" | "IsClosed" | "IsClosedForSend" | "IsClosedForReceive" |
                                "Capacity" | "Len" | "Size" | "Join" | "Cancel" | "IsDone" |
                                "IsCompleted" | "IsCancelled" | "IsFailed"));
                    }
                }
                self.expr(callee)
            }
            ExprKind::Array(items) => items.iter().all(|v| self.expr(v)),
            ExprKind::Field { base, .. } => self.expr(base),
            ExprKind::Index { base, index } => self.expr(base) && self.expr(index),
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } | ExprKind::Await(expr) => self.expr(expr),
            ExprKind::Binary { left, right, .. }
            | ExprKind::Range { start: left, end: right } => self.expr(left) && self.expr(right),
            ExprKind::Str(parts) => parts.iter().all(|p| match p {
                StrSeg::Expr(e) => self.expr(e),
                _ => true,
            }),
            ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_)
            | ExprKind::BytesLit(_) | ExprKind::EnumVariant { .. } => true,
            // Unsupported expression shapes must never imply a last use.
            ExprKind::StructLit { .. } | ExprKind::Match { .. }
            | ExprKind::TypeApply { .. } | ExprKind::Lambda { .. } => false,
        }
    }

    fn body(&self, body: &Body) -> bool {
        body.executable_prefix().iter().all(|ins| self.statement(&ins.op))
    }

    fn statement(&self, op: &Statement) -> bool {
        match op {
            Statement::Bind { init, .. } | Statement::PropagateResult { operand: init, .. }
            | Statement::Evaluate(init) | Statement::Spawn(init) | Statement::Return(Some(init)) =>
                self.expr(init),
            Statement::Assign(store) => self.expr(&store.target) && self.expr(&store.rhs),
            Statement::Scope(inner) => self.body(inner),
            Statement::Branch { condition, if_true, if_false } =>
                self.expr(condition) && self.body(if_true) && if_false.as_ref().is_none_or(|b| self.body(b)),
            Statement::While { condition, body, .. } => self.expr(condition) && self.body(body),
            Statement::Range { bounds, body, .. } =>
                self.expr(&bounds.start) && self.expr(&bounds.end) && self.body(body),
            Statement::Return(None) | Statement::Jump(_) => true,
        }
    }
}

impl AotCompiler<'_> {
    // First ARM64 resource cohort has one fresh direct local binding, no alias,
    // shadow, reassignment, arbitrary nested flow or escape while live. The
    // exact same existing scope cleanup predicate is also checked after emission.
    pub(super) fn arm64_resource_site(&self,state:&FnState,body:&Body,position:usize)->Result<Option<(String,wang_core::ast::ExprId)>,String>{
        let instructions=body.executable_prefix();
        let Statement::Bind{name,init}=&instructions[position].op else{return Ok(None);};
        let Some(Res::Builtin{name:builtin})=self.program.resolutions.get(init.id as usize) else{return Ok(None);};
        let domain = self.arm64_fallible_domain.domain_constructor(state.arm64_domain_key(), init.id);
        let fallible = self.arm64_fallible_domain.launch(state.arm64_domain_key(), init.id).is_some();
        if domain && !matches!(builtin.as_str(),"Channel.Create"|"Channel.Buffered")
            || fallible && builtin!="Task.LaunchFallible" {
            return Err("ARM64 resource proof constructor mismatch".into());
        }
        if !matches!(builtin.as_str(),"Task.Launch"|"Channel.Create"|"Channel.Buffered") && !fallible{return Ok(None);}
        if state.arm64_resource_block_depth!=1||!state.loops.is_empty()||state.lookup(name).is_some(){return Err("ARM64 resource requires fresh outer direct local binding".into());}
        // The independent domain proof covers all uses including the single
        // checked worker transfer. This root never receives lexical cleanup.
        if domain { return Ok(Some((name.clone(),init.id))); }
        let proof=BorrowOnly{program:self.program,names:HashSet::from([name.clone()])};
        for ins in &instructions[position+1..]{
            match &ins.op{
                Statement::Bind{name:local,init} if local!=name&&!proof.is_owner(init)&&proof.expr(init)=>{},
                Statement::Evaluate(expr) if proof.expr(expr)=>{},
                Statement::Return(None)=>{},
                _=>return Err("ARM64 resource requires direct lexical nonescaping use".into()),
            }
        }
        Ok(Some((name.clone(),init.id)))
    }
    pub(super) fn local_disposer(&self, init: &Expr) -> Option<RuntimeId> {
        if self.typed_plan.is_some() { return None; }
        let Res::Builtin { name } = self.program.resolutions.get(init.id as usize)? else { return None; };
        match name.as_str() {
            "Channel.Create" | "Channel.Buffered" | "Channel.Unlimited" | "Channel.Rendezvous" =>
                Some(self.runtime.channel_local_drop),
            "Task.Launch" | "Task.LaunchWith" | "Task.LaunchScoped" | "Task.LaunchFallible" =>
                Some(self.runtime.task_local_drop),
            _ => None,
        }
    }

    pub(super) fn track_scoped_resource(&self, state: &mut FnState, body: &Body, position: usize) {
        let instructions = body.executable_prefix();
        let Statement::Bind { name, init } = &instructions[position].op else { return; };
        let Some(dispose) = self.local_disposer(init) else { return; };
        let Some(variable) = state.lookup(name) else { return; };
        let mut proof = BorrowOnly { program: self.program, names: HashSet::from([name.clone()]) };
        for ins in &instructions[position + 1..] {
            if let Statement::Bind { name, init } = &ins.op {
                // A direct, same-scope alias cannot outlive this owner unless
                // a later use of the alias itself escapes.
                if proof.is_owner(init) {
                    proof.names.insert(name.clone());
                    continue;
                }
            }
            if !proof.statement(&ins.op) { return; }
        }
        state.drops.push(Cleanup::ScopedResource { variable, dispose });
    }

    pub(super) fn retire_resource_domains(&mut self, builder: &mut FunctionBuilder) {
        if self.typed_plan.is_some() { return; }
        let bound = |id| matches!(id, RuntimeId::Slot(i) if self.runtime.imports[i].bound.is_some());
        let channels = bound(self.runtime.channel_create);
        let tasks = self.runtime.task_spawn_owned_ctx.into_iter().chain([
            self.runtime.task_spawn_detached, self.runtime.task_spawn, self.runtime.task_spawn_scoped,
            self.runtime.task_spawn_fallible, self.runtime.task_spawn_checked_leaf
        ]).any(bound);
        if tasks { self.call_runtime(builder, self.runtime.task_domain_drop, &[]); }
        if channels { self.call_runtime(builder, self.runtime.channel_domain_drop, &[]); }
    }
}
