//! Exact named ARM64 fallible-call channel-domain admission. This is a proof
//! only: no lowering, runtime symbol, storage, cleanup, or target admission.
use std::collections::{HashMap, HashSet};
use wang_core::ast::{Expr, ExprId, ExprKind, Stmt, StrSeg};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::ir::{executable_body, Body, Statement};
use wang_core::types::{IntTy, Type};

type Site = (String, ExprId);
type Refs = HashMap<String, HashSet<Site>>;

#[derive(Default)]
pub(super) struct Proof {
    constructors: HashSet<Site>,
    launches: HashMap<Site, ExprId>,
    receivers: HashSet<Site>,
    parameters: HashSet<(String, String)>,
}

impl Proof {
    pub(super) fn domain_constructor(&self, key: &str, id: ExprId) -> bool {
        self.constructors.contains(&(key.to_owned(), id))
    }
    pub(super) fn launch(&self, key: &str, id: ExprId) -> Option<ExprId> {
        self.launches.get(&(key.to_owned(), id)).copied()
    }
    pub(super) fn receiver(&self, key: &str, id: ExprId) -> bool {
        self.receivers.contains(&(key.to_owned(), id))
    }
    pub(super) fn borrowed_parameter(&self, key: &str, name: &str) -> bool {
        self.parameters.contains(&(key.to_owned(), name.to_owned()))
    }
    /// The compiler passes its actual reachable set and selected entry roots.
    /// Unclassified/indirect forms leave the old admission boundary untouched.
    pub(super) fn checked(p: &CheckedProject, reachable: &[FnDef],
                          test_entries: &[(String, String)]) -> Result<Self, String> {
        if !p.globals.is_empty() { return Ok(Self::default()); }
        let mut g = Graph { p, functions: HashMap::new(), refs: HashMap::new() };
        for f in reachable {
            if g.functions.insert(f.key.clone(), f).is_some() { return Ok(Self::default()); }
            let Some(body) = executable_body(p, f).map_err(|e| e.to_string())? else {
                return Ok(Self::default());
            };
            let mut exprs = Vec::new();
            if !walk_body(body, &mut exprs, None) { return Ok(Self::default()); }
            for e in exprs {
                let r = p.resolutions.get(e.id as usize);
                match r {
                    Some(Res::Fn { module, name, is_extern: false, .. })
                    | Some(Res::FnRef { module, name }) => {
                        g.refs.entry(format!("m{module}::{name}")).or_default().insert((f.key.clone(), e.id));
                    }
                    // This first closed cohort has no reflection/indirect native
                    // dispatch. Unreviewed builtin call families are not proof.
                    Some(Res::Builtin { name }) if !matches!(name.as_str(),
                        "Arc.New"|"Channel.Create"|"Channel.Buffered"|"Task.LaunchFallible"|
                        "Assert"|"AssertEq"|"AssertNe"|"Math.Abs"|"Io.Print"|"Io.Println") =>
                            return Ok(Self::default()),
                    Some(Res::Fn { .. } | Res::DelegateRef { .. } | Res::DelegateCall { .. }
                        | Res::ScopedCallableRef { .. } | Res::ScopedCallableCall { .. }
                        | Res::Extension { .. } | Res::ResultCombinator { .. }
                        | Res::OptionCombinator { .. } | Res::ReadWindow { .. }
                        | Res::WriteWindow { .. } | Res::UserMethod { .. }
                        | Res::InterfaceMethod { .. }) => return Ok(Self::default()),
                    _ => {}
                }
                // A callable with no classified direct/builtin/method target
                // cannot establish a closed reference inventory.
                if matches!(&e.kind, ExprKind::Call { .. }) &&
                    !matches!(r, Some(Res::Fn { is_extern: false, .. } | Res::Builtin { .. }
                        | Res::Method { .. } | Res::Compute { .. } | Res::IntegerShift { .. }
                        | Res::Fma32 { .. } | Res::Simd { .. } | Res::InlineSum { .. })) {
                    return Ok(Self::default());
                }
            }
        }
        if g.refs.keys().any(|key| !g.functions.contains_key(key)) { return Ok(Self::default()); }
        let selected: HashSet<_> = test_entries.iter().map(|(key, _)| key.as_str()).collect();
        if selected.len() != test_entries.len() || selected.iter().any(|key| !g.functions.contains_key(*key)) {
            return Ok(Self::default());
        }
        let mut result = Self::default();
        for f in reachable {
            if !g.one_shot(f, &selected) { continue; }
            let Some(proven) = Candidate::owner(&g, f) else { continue; };
            // A candidate is independently closed, even if another root
            // tries to reference its worker/helper (in which case both refuse).
            if proven.allowed.iter().any(|(target, allowed)| {
                g.refs.get(target).is_none_or(|actual| !actual.is_subset(allowed))
            }) { continue; }
            // Domains live to the top-level drain: never accumulate unbounded roots.
            if result.constructors.len()>=16 { return Ok(Self::default()); }
            result.constructors.extend(proven.proof.constructors);
            result.launches.extend(proven.proof.launches);
            result.receivers.extend(proven.proof.receivers);
            result.parameters.extend(proven.proof.parameters);
        }
        Ok(result)
    }
}

fn i64_ty() -> Type { Type::Int(IntTy::I64) }
fn channel_ty() -> Type { Type::Channel(Box::new(i64_ty())) }
fn arc_ty() -> Type { Type::Arc(Box::new(i64_ty())) }
fn local(p: &CheckedProject, e: &Expr, name: &str, ty: &Type) -> bool {
    matches!(&e.kind, ExprKind::Ident(n) if n == name) &&
        matches!(p.resolutions.get(e.id as usize), Some(Res::None)) &&
        p.types.get(e.id as usize) == Some(ty)
}
fn builtin(p: &CheckedProject, e: &Expr, name: &str) -> bool {
    matches!(p.resolutions.get(e.id as usize), Some(Res::Builtin { name: n }) if n == name)
}
fn ordinary(f: &FnDef) -> bool {
    !f.is_pub && !f.is_extern && !f.is_async && f.body.is_some() &&
        f.take_params.is_empty() && f.mutable_params.is_empty() && f.type_params.is_empty() &&
        !f.is_specialization_template() && f.generic_instance.is_none() &&
        f.key == format!("m{}::{}", f.module, f.name)
}
fn name_is(e: &Expr, name: &str) -> bool {
    matches!(&e.kind, ExprKind::Ident(n) if n == name)
}
fn walk_expr<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) -> bool {
    out.push(e);
    match &e.kind {
        ExprKind::Call { callee, args } => walk_expr(callee, out) && args.iter().all(|a| walk_expr(a, out)),
        ExprKind::Array(items) => items.iter().all(|a| walk_expr(a, out)),
        ExprKind::Field { base, .. } => walk_expr(base, out),
        ExprKind::Index { base, index } => walk_expr(base, out) && walk_expr(index, out),
        ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } | ExprKind::Await(expr) => walk_expr(expr, out),
        ExprKind::Binary { left, right, .. } | ExprKind::Range { start: left, end: right } =>
            walk_expr(left, out) && walk_expr(right, out),
        ExprKind::Str(parts) => parts.iter().all(|s| match s {
            StrSeg::Expr(e) => walk_expr(e, out), _ => true,
        }),
        ExprKind::Ident(_) | ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_)
        | ExprKind::Bool(_) | ExprKind::BytesLit(_) | ExprKind::EnumVariant { .. } => true,
        ExprKind::StructLit { .. } | ExprKind::Match { .. } | ExprKind::TypeApply { .. }
        | ExprKind::Lambda { .. } => false,
    }
}
fn walk_body<'a>(body: &'a Body, out: &mut Vec<&'a Expr>, borrowed: Option<&str>) -> bool {
    body.executable_prefix().iter().all(|ins| match &ins.op {
        Statement::Bind { name, init } => borrowed != Some(name.as_str()) && walk_expr(init, out),
        Statement::Evaluate(e) | Statement::Return(Some(e)) => walk_expr(e, out),
        Statement::Spawn(e) => borrowed.is_none() && walk_expr(e, out),
        Statement::PropagateResult { operand, .. } => borrowed.is_none() && walk_expr(operand, out),
        Statement::Assign(store) => walk_expr(&store.target, out) && walk_expr(&store.rhs, out),
        Statement::Scope(b) => walk_body(b, out, borrowed),
        Statement::Branch { condition, if_true, if_false } =>
            walk_expr(condition, out) && walk_body(if_true, out, borrowed) &&
                if_false.as_ref().is_none_or(|b| walk_body(b, out, borrowed)),
        Statement::While { condition, body, .. } =>
            walk_expr(condition, out) && walk_body(body, out, borrowed),
        Statement::Range { binding, bounds, body, .. } =>
            borrowed != Some(binding.as_str()) && walk_expr(&bounds.start, out) &&
                walk_expr(&bounds.end, out) && walk_body(body, out, borrowed),
        Statement::Return(None) | Statement::Jump(_) => true,
    })
}
fn straight(body: &Body) -> bool {
    body.executable_prefix().iter().all(|ins| matches!(&ins.op,
        Statement::Bind { .. } | Statement::Evaluate(_) | Statement::Return(None)))
}
fn source_const(f: &FnDef, name: &str, init: &Expr) -> bool {
    f.body.as_ref().is_some_and(|b| b.stmts.iter().any(|s|
        matches!(s, Stmt::Let { name: n, init: e, mutable: false, .. } if n == name && e.id == init.id)))
}
fn previous_const<'a>(p: &CheckedProject, f: &FnDef, body: &'a Body,
                      before: usize, arg: &Expr, ty: &Type) -> Option<&'a Expr> {
    let ExprKind::Ident(name) = &arg.kind else { return None; };
    if !local(p, arg, name, ty) { return None; }
    let init = body.executable_prefix().get(..before)?.iter().rev().find_map(|ins| match &ins.op {
        Statement::Bind { name: n, init } if n == name => Some(init), _ => None,
    })?;
    (source_const(f, name, init) && p.types.get(init.id as usize) == Some(ty)).then_some(init)
}
struct Graph<'a> {
    p: &'a CheckedProject,
    functions: HashMap<String, &'a FnDef>,
    refs: Refs,
}
impl<'a> Graph<'a> {
    fn body(&self, f: &'a FnDef) -> Option<&'a Body> { executable_body(self.p, f).ok().flatten() }
    fn direct<'e>(&self, e: &'e Expr) -> Option<(&'a FnDef, &'e Expr, &'e [Expr])> {
        let ExprKind::Call { callee, args } = &e.kind else { return None; };
        if !matches!(&callee.kind, ExprKind::Ident(_)) { return None; }
        let Res::Fn { module, name, is_extern: false, take_params, mutable_params, .. } =
            self.p.resolutions.get(e.id as usize)? else { return None; };
        if !take_params.is_empty() || !mutable_params.is_empty() { return None; }
        let f = *self.functions.get(&format!("m{module}::{name}"))?;
        if !ordinary(f) || args.len()!=f.params.len() ||
            args.iter().zip(&f.params).any(|(a, (_, t))| self.p.types.get(a.id as usize)!=Some(t)) ||
            self.p.types.get(e.id as usize)!=Some(&f.ret) { return None; }
        Some((f, callee, args))
    }
    fn target(&self, e: &Expr) -> Option<&'a FnDef> {
        if !matches!(&e.kind, ExprKind::Ident(_)) { return None; }
        let Res::FnRef { module, name } = self.p.resolutions.get(e.id as usize)? else { return None; };
        let f = *self.functions.get(&format!("m{module}::{name}"))?;
        let Type::Fn(params, ret) = self.p.types.get(e.id as usize)? else { return None; };
        (ordinary(f) && **ret == f.ret && params.iter().eq(f.params.iter().map(|(_, t)| t))).then_some(f)
    }
    fn no_incoming(&self, f: &FnDef) -> bool { self.refs.get(&f.key).is_none_or(HashSet::is_empty) }
    fn one_shot(&self, f: &'a FnDef, tests: &HashSet<&str>) -> bool {
        if !ordinary(f) || f.ret!=Type::Void || !f.params.is_empty() { return false; }
        if !tests.is_empty() { return tests.contains(f.key.as_str()) && self.no_incoming(f); }
        let Some(main_key) = self.p.main_key() else { return false; };
        let Some(&main) = self.functions.get(&main_key) else { return false; };
        if !ordinary(main) || !self.no_incoming(main) || main.ret!=Type::Void || !main.params.is_empty() { return false; }
        if f.key==main.key { return true; }
        let Some(body) = self.body(main) else { return false; };
        if !straight(body) { return false; }
        let calls: Vec<_> = body.executable_prefix().iter().filter_map(|ins| {
            let Statement::Evaluate(e) = &ins.op else { return None; };
            let (target, callee, args) = self.direct(e)?;
            (target.key == f.key && args.is_empty()).then_some([e.id, callee.id])
        }).collect();
        calls.len()==1 && self.refs.get(&f.key).is_some_and(|actual| !actual.is_empty() &&
            actual.iter().all(|(caller,id)| caller==&main.key && calls[0].contains(id)))
    }
}
struct Candidate<'g, 'p> {
    g: &'g Graph<'p>, proof: Proof, allowed: Refs,
    active: HashSet<String>, done: HashMap<String, (usize, u64)>,
}
impl<'g, 'p> Candidate<'g, 'p> {
    fn owner(g: &'g Graph<'p>, f: &'p FnDef) -> Option<Self> {
        let p=g.p; let body=g.body(f)?;
        if !straight(body) { return None; }
        let mut names=HashSet::new();
        let mut root=None; let mut launch=None;
        for (i,ins) in body.executable_prefix().iter().enumerate() {
            if let Statement::Bind { name, init } = &ins.op {
                if !names.insert(name.clone()) { return None; }
                if builtin(p,init,"Channel.Create") || builtin(p,init,"Channel.Buffered") {
                    if root.replace((i,name,init)).is_some() { return None; }
                }
                if builtin(p,init,"Task.LaunchFallible") {
                    if launch.replace((i,name,init)).is_some() { return None; }
                }
            }
        }
        let (ci,channel,ctor)=root?; let (li,task,spawn)=launch?;
        if ci>=li || !source_const(f,channel,ctor) || !source_const(f,task,spawn)
            || p.types.get(ctor.id as usize)!=Some(&channel_ty())
            || p.types.get(spawn.id as usize)!=Some(&Type::Task)
            || p.checked_task_leaf(spawn.id).is_some() { return None; }
        let ExprKind::Call { args: capacity, .. } = &ctor.kind else { return None; };
        let [cap]=capacity.as_slice() else{return None;};
        let ExprKind::Int(capacity)=&cap.kind else{return None;};
        if !(1..=1024).contains(capacity) { return None; }
        let capacity=*capacity as u64;
        let ExprKind::Call { args, .. } = &spawn.kind else { return None; };
        let (target,args)=args.split_first()?; let worker=g.target(target)?;
        if worker.ret!=Type::Void || args.len()!=worker.params.len() || !(1..=3).contains(&args.len()) { return None; }
        let mut captured=None; let mut arc=None; let mut scalar=false;
        for (i,(arg,(_, formal))) in args.iter().zip(&worker.params).enumerate() {
            if p.types.get(arg.id as usize)!=Some(formal) ||
                !matches!(p.resolutions.get(arg.id as usize),Some(Res::None)) { return None; }
            if formal==&channel_ty() && local(p,arg,channel,formal) && captured.is_none() {
                captured=Some((i,arg.id));
            } else if formal==&arc_ty() && arc.is_none() {
                let ExprKind::Ident(n)=&arg.kind else { return None; };
                let init=previous_const(p,f,body,li,arg,formal)?;
                if !builtin(p,init,"Arc.New") { return None; }
                arc=Some((n.as_str(),arg.id));
            } else if formal==&i64_ty() && !scalar &&
                (matches!(&arg.kind,ExprKind::Int(_)) || previous_const(p,f,body,li,arg,formal).is_some()) {
                scalar=true;
            } else { return None; }
        }
        let (slot,operand)=captured?;
        let mut c=Self { g, proof:Proof::default(), allowed:HashMap::new(), active:HashSet::new(), done:HashMap::new() };
        c.allow(&worker.key,&f.key,target.id);
        let worker_sends=c.worker(worker,slot)?;
        let mut channel_uses=HashSet::from([operand]); let mut task_uses=HashSet::new();
        let mut arc_uses=HashSet::new(); if let Some((_,id))=arc { arc_uses.insert(id); }
        let mut exprs=Vec::new(); if !walk_body(body,&mut exprs,None) { return None; }
        for e in &exprs {
            if builtin(p,e,"Task.LaunchFallible") && e.id!=spawn.id { return None; }
            if (builtin(p,e,"Channel.Create") || builtin(p,e,"Channel.Buffered")) && e.id!=ctor.id { return None; }
            if let Some((base,method))=method(p,e) {
                // A borrowed worker may still be sending. Until Join dominance
                // is proved, refuse Close anywhere in this exact admitted domain.
                if local(p,base,channel,&channel_ty()) && method=="Close" { return None; }
                if local(p,base,channel,&channel_ty()) && matches!(method,"TrySend"|"ReceiveOr"|"IsClosed"|"Len") {
                    channel_uses.insert(base.id); c.proof.receivers.insert((f.key.clone(),base.id));
                } else if local(p,base,task,&Type::Task) && matches!(method,"Join"|"IsDone"|"IsCompleted"|"Cancel"|"IsCancelled"|"IsFailed") {
                    task_uses.insert(base.id);
                } else if arc.is_some_and(|(n,_)| local(p,base,n,&arc_ty())) && matches!(method,"StrongCount"|"Get"|"Clone") {
                    arc_uses.insert(base.id);
                }
            }
        }
        if exprs.iter().any(|e| (name_is(e,channel) && !channel_uses.contains(&e.id)) ||
            (name_is(e,task) && !task_uses.contains(&e.id)) ||
            arc.is_some_and(|(n,_)| name_is(e,n) && !arc_uses.contains(&e.id))) { return None; }
        // New buffered channel, exactly one admitted worker. Even if the
        // parent joins before reading, all possible Send/TrySend attempts fit.
        // TrySend conservatively costs one. No send in an unbounded loop.
        if worker_sends.checked_add(c.cost_body(body,channel)?)? > capacity { return None; }
        c.proof.constructors.insert((f.key.clone(),ctor.id));
        c.proof.launches.insert((f.key.clone(),spawn.id),operand);
        Some(c)
    }
    fn allow(&mut self,target:&str,caller:&str,id:ExprId) {
        self.allowed.entry(target.to_owned()).or_default().insert((caller.to_owned(),id));
    }
    fn worker(&mut self, f:&'p FnDef, slot:usize)->Option<u64> {
        if self.active.contains(&f.key) { return None; }
        if let Some((old,cost))=self.done.get(&f.key) { return (*old==slot).then_some(*cost); }
        if !ordinary(f) { return None; }
        let (name,ty)=f.params.get(slot)?;
        if ty!=&channel_ty() || f.params.iter().enumerate().any(|(i,(_,t))| i!=slot && t!=&i64_ty() &&
            (!self.active.is_empty() || t!=&arc_ty()))
            || !(f.ret==Type::Void || f.ret==i64_ty() || f.ret==Type::Array(Box::new(i64_ty()))) { return None; }
        let body=self.g.body(f)?;
        let mut exprs=Vec::new(); if !walk_body(body,&mut exprs,Some(name)) { return None; }
        let arc=f.params.iter().find_map(|(n,t)| (t==&arc_ty()).then_some(n.as_str()));
        if let Some(n)=arc {
            let mut ignored=Vec::new();
            if !walk_body(body,&mut ignored,Some(n)) { return None; }
        }
        self.active.insert(f.key.clone());
        let p=self.g.p; let mut uses=HashSet::new(); let mut arc_uses=HashSet::new();
        for e in &exprs {
            if matches!(p.resolutions.get(e.id as usize),Some(Res::Builtin {name}) if name.starts_with("Task.") ||
                matches!(name.as_str(),"Channel.Create"|"Channel.Buffered"|"Channel.Unlimited"|"Channel.Rendezvous")) {
                return None;
            }
            if let Some((base,m))=method(p,e) {
                if local(p,base,name,&channel_ty()) && matches!(m,"Send"|"TrySend") {
                    uses.insert(base.id); self.proof.receivers.insert((f.key.clone(),base.id));
                } else if arc.is_some_and(|n| local(p,base,n,&arc_ty())) && matches!(m,"Clone"|"Get"|"StrongCount") {
                    // The retained formal itself is borrowed; Clone produces
                    // an independent ordinary owner, never a transfer of this slot.
                    arc_uses.insert(base.id);
                }
            }
            if let Some((callee,callee_expr,args))=self.g.direct(e) {
                let slots: Vec<_>=args.iter().enumerate().filter(|(_,a)| local(p,a,name,&channel_ty())).collect();
                if slots.is_empty() { continue; }
                if slots.len()!=1 { return None; }
                let (i,a)=slots[0]; self.allow(&callee.key,&f.key,e.id); self.allow(&callee.key,&f.key,callee_expr.id);
                self.worker(callee,i)?;
                uses.insert(a.id);
            }
        }
        if exprs.iter().any(|e| (name_is(e,name) && !uses.contains(&e.id)) ||
            (p.types.get(e.id as usize)==Some(&channel_ty()) && !local(p,e,name,&channel_ty())) ||
            arc.is_some_and(|n| name_is(e,n) && !arc_uses.contains(&e.id))) { return None; }
        let sends=self.cost_body(body,name)?;
        self.active.remove(&f.key); self.done.insert(f.key.clone(),(slot,sends));
        self.proof.parameters.insert((f.key.clone(),name.clone()));
        Some(sends)
    }
    fn cost_expr(&self,e:&Expr,name:&str)->Option<u64> {
        let mut exprs=Vec::new(); if !walk_expr(e,&mut exprs) { return None; }
        let p=self.g.p; let mut count=0u64;
        for e in exprs {
            if method(p,e).is_some_and(|(base,m)| local(p,base,name,&channel_ty()) && matches!(m,"Send"|"TrySend")) {
                count=count.checked_add(1)?;
            }
            if let Some((target,_,args))=self.g.direct(e) {
                if args.iter().any(|arg| local(p,arg,name,&channel_ty())) {
                    count=count.checked_add(self.done.get(&target.key)?.1)?;
                }
            }
        }
        Some(count)
    }
    fn cost_body(&self,body:&Body,name:&str)->Option<u64> {
        let mut sum=0u64;
        for ins in body.executable_prefix() {
            let n=match &ins.op {
                Statement::Bind {init,..}|Statement::Evaluate(init)|Statement::Return(Some(init))=>self.cost_expr(init,name)?,
                // Sole checked store execution order: compound reads the place
                // and evaluates the place again after RHS, simple Set once.
                Statement::Assign(store)=>store.operands().try_fold(0u64,|n,e|n.checked_add(self.cost_expr(e,name)?))?,
                Statement::Scope(b)=>self.cost_body(b,name)?,
                Statement::Branch {condition,if_true,if_false}=>{
                    self.cost_expr(condition,name)?.checked_add(self.cost_body(if_true,name)?)?
                        .checked_add(if let Some(b)=if_false{self.cost_body(b,name)?}else{0})?
                }
                Statement::While {condition,body,..}=>{
                    if self.cost_expr(condition,name)?!=0 || self.cost_body(body,name)?!=0{return None;} 0
                }
                Statement::Range {bounds,body,..}=>{
                    if self.cost_body(body,name)?!=0{return None;}
                    self.cost_expr(&bounds.start,name)?.checked_add(self.cost_expr(&bounds.end,name)?)?
                }
                Statement::Return(None)|Statement::Jump(_)=>0,
                _=>return None,
            };
            sum=sum.checked_add(n)?;
        }
        Some(sum)
    }
}
fn method<'a>(p:&'a CheckedProject,e:&'a Expr)->Option<(&'a Expr,&'a str)> {
    let ExprKind::Call { callee, .. }=&e.kind else{return None;};
    let ExprKind::Field { base, .. }=&callee.kind else{return None;};
    let Res::Method { name }=p.resolutions.get(e.id as usize)? else{return None;};
    Some((base,name))
}

#[cfg(test)]
mod tests;
