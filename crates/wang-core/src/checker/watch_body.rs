//! Private source-watch replay. Only checked signed-i64 body slots with exact
//! local arithmetic/direct imported scalar interfaces can be copied; no
//! declaration, diagnostics, IR, or program is cached here.
use std::ops::Range;

use super::*;
use crate::ir::{Code, Compute, Integer};

const MAX_FUNCTIONS: usize = 4096;
const MAX_DIRTY_DECLARATIONS: usize = 256;
const MAX_BODY_EXPRESSIONS: usize = 512;
const MAX_IMPORTED_CALLS: usize = 16;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchBodyStats {
    pub checked: u64,
    pub replayed: u64,
    pub elapsed_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BodyRange {
    slots: Range<usize>,
    span: Span,
}

#[derive(Clone)]
struct ImportedCallBoundary {
    alias: String,
    key: String,
    module: usize,
    name: String,
    params: Vec<(String, Type)>,
    ret: Type,
}

impl ImportedCallBoundary {
    fn matches(&self, owner: &ModuleUnit, functions: &HashMap<String, FnDef>) -> bool {
        owner.source_file_aliases.contains(&self.alias)
            && owner.aliases.get(&self.alias) == Some(&self.module)
            && functions.get(&self.key).is_some_and(|target| {
                imported_scalar_target(target) && target.module == self.module
                    && target.name == self.name && target.params == self.params
                    && target.ret == self.ret
            })
    }
}

#[derive(Clone)]
struct BodyProof {
    range: BodyRange,
    calls: Vec<ImportedCallBoundary>,
}

#[derive(Default)]
pub(crate) struct BodyProofs(HashMap<String, BodyProof>);

pub(crate) struct WatchBodyCheck<'a> {
    allow_replay: bool,
    prior: Option<(&'a CheckedProject, &'a BodyProofs, usize)>,
    ranges: HashMap<String, BodyRange>,
    proven: BodyProofs,
    pub(crate) stats: WatchBodyStats,
}

impl<'a> WatchBodyCheck<'a> {
    pub(crate) fn new(
        enabled: bool,
        prior: Option<(&'a CheckedProject, &'a BodyProofs)>,
        modules: &[ModuleUnit],
        entry: usize,
    ) -> Self {
        Self {
            allow_replay: enabled,
            prior: prior.filter(|_| enabled).and_then(|(old, proof)| {
                compare_generation(old, modules, entry).map(|dirty| (old, proof, dirty))
            }),
            ranges: HashMap::new(),
            proven: BodyProofs::default(),
            stats: WatchBodyStats::default(),
        }
    }

    pub(super) fn renumber(&mut self, module: &mut ModuleUnit, next: &mut ExprId) {
        if !self.allow_replay {
            module.ast.renumber(next);
            return;
        }
        let id = module.id;
        module.ast.renumber_with_functions(next, &mut |decl, slots| {
            if self.ranges.len() >= MAX_FUNCTIONS || slots.len() > MAX_BODY_EXPRESSIONS
                || slots.is_empty() || !possible_function(decl) {
                return;
            }
            let key = format!("m{id}::{}", decl.name);
            self.ranges.insert(key, BodyRange {
                span: decl.body.as_ref().expect("renumbered free function body").span,
                slots: slots.start as usize..slots.end as usize,
            });
        });
    }

    pub(super) fn replay(&mut self, f: &FnDef, owner: &ModuleUnit, functions: &HashMap<String, FnDef>,
        types: &mut [Type], res: &mut [Res]) -> bool {
        let Some((old, receipts, dirty)) = self.prior else { return false };
        if f.module == dirty || !is_candidate(f) { return false; }
        let Some(current) = self.ranges.get(&f.key) else { return false };
        let Some(proof) = receipts.0.get(&f.key) else { return false };
        if &proof.range != current || !proof.calls.iter().all(|call| call.matches(owner, functions)) {
            return false;
        }
        let Some(before) = old.functions.get(&f.key) else { return false };
        if f.module != before.module || f.params != before.params || f.ret != before.ret
            || f.span != before.span || !is_candidate(before) {
            return false;
        }
        let slots = current.slots.clone();
        let (Some(old_types), Some(old_res), Some(new_types), Some(new_res)) = (
            old.types.get(slots.clone()), old.resolutions.get(slots.clone()),
            types.get_mut(slots.clone()), res.get_mut(slots),
        ) else { return false };
        if !new_types.iter().all(|ty| *ty == Type::Void)
            || !new_res.iter().all(|r| *r == Res::None) {
            return false;
        }
        new_types.clone_from_slice(old_types);
        new_res.clone_from_slice(old_res);
        self.proven.0.insert(f.key.clone(), proof.clone());
        self.stats.replayed += 1;
        true
    }

    pub(super) fn record(&mut self, f: &FnDef, owner: &ModuleUnit, functions: &HashMap<String, FnDef>,
        types: &[Type], res: &[Res]) {
        if !self.allow_replay || !is_candidate(f) { return; }
        let Some(range) = self.ranges.get(&f.key) else { return };
        let Some(sites) = closed(f) else { return };
        if sites.len() > MAX_IMPORTED_CALLS { return; }
        let mut calls = Vec::with_capacity(sites.len());
        let mut call_slots = HashSet::new();
        let mut qualification_slots = HashSet::new();
        for site in sites {
            let call = site.call as usize;
            let qualifiers = [site.callee as usize, site.base as usize];
            if !range.slots.contains(&call) || !call_slots.insert(call)
                || !qualifiers.iter().all(|slot| range.slots.contains(slot) && qualification_slots.insert(*slot)) {
                return;
            }
            let Some(Res::Fn { module, name, is_extern: false, dll: None, take_params, mutable_params }) = res.get(call)
                else { return };
            if *module == f.module || name != &site.name || !take_params.is_empty() || !mutable_params.is_empty()
                || !owner.source_file_aliases.contains(&site.alias)
                || owner.aliases.get(&site.alias) != Some(module) { return; }
            if site.alias.len() > 128 || name.len() > 128 { return; }
            let key = format!("m{module}::{name}");
            let Some(target) = functions.get(&key) else { return };
            if !imported_scalar_target(target) || target.module != *module || target.name.as_str() != name.as_str()
                || target.params.len() != site.arity { return; }
            calls.push(ImportedCallBoundary { alias: site.alias, key, module: *module, name: name.clone(),
                params: target.params.clone(), ret: target.ret.clone() });
        }
        let (Some(types), Some(res)) = (types.get(range.slots.clone()), res.get(range.slots.clone()))
            else { return };
        for (i, (ty, resolution)) in types.iter().zip(res).enumerate() {
            let slot = range.slots.start + i;
            if qualification_slots.contains(&slot) {
                // A module alias and its qualified callee are syntax-only,
                // not values, methods, captures or separately evaluated expressions.
                if *ty != Type::Void || !matches!(resolution, Res::None) { return; }
                continue;
            }
            if !matches!(ty, Type::Int(IntTy::I64) | Type::LitInt(_)) { return; }
            if call_slots.contains(&slot) {
                if !matches!(resolution, Res::Fn { .. }) { return; }
            } else if !matches!(resolution, Res::None | Res::Compute { op: Compute {
                code: Code::Constant(_) | Code::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul),
                integer: Some(Integer::Signed(IntTy::I64)), ..
            }}) { return; }
        }
        self.proven.0.insert(f.key.clone(), BodyProof { range: range.clone(), calls });
    }

    pub(crate) fn into_proofs(self) -> Option<BodyProofs> {
        self.allow_replay.then_some(self.proven)
    }
}

fn possible_function(decl: &FnDecl) -> bool {
    let signed = |ty: &TypeRef| matches!(&ty.kind,
        TypeRefKind::Named { module: None, name, args }
            if args.is_empty() && matches!(name.as_str(), "int" | "int64"));
    !decl.is_pub && decl.name != "main" && decl.name.len() <= 128
        && plain_declaration(decl)
        && decl.params.len() <= 16
        && decl.params.iter().all(|param| signed(&param.ty))
        && decl.ret.as_ref().is_some_and(signed)
}

fn plain_declaration(decl: &FnDecl) -> bool {
    !decl.is_async && decl.body.is_some() && decl.dll.is_none()
        && decl.type_params.is_empty() && decl.annotations.is_empty()
        && decl.params.iter().all(|param| param.mode == ParamMode::Borrow)
}

fn is_candidate(f: &FnDef) -> bool {
    f.body.is_some() && !f.is_pub && !f.is_async && !f.is_extern && f.dll.is_none()
        && f.generic_instance.is_none() && f.type_params.is_empty()
        && f.annotations.is_empty() && f.take_params.is_empty() && f.mutable_params.is_empty()
        && f.params.iter().all(|(_, ty)| *ty == Type::Int(IntTy::I64))
        && f.ret == Type::Int(IntTy::I64)
}

// Direct calls are proven separately against the checked resolution and
// exact current target boundary. Restrict them to imported public ordinary
// free i64 functions; no dynamic/nominal/generic/async or ownership effects.
fn imported_scalar_target(f: &FnDef) -> bool {
    f.is_pub && f.key == format!("m{}::{}", f.module, f.name) && f.body.is_some()
        && !f.is_async && !f.is_extern && f.dll.is_none()
        && f.generic_instance.is_none() && f.type_params.is_empty() && f.annotations.is_empty()
        && f.take_params.is_empty() && f.mutable_params.is_empty()
        && f.params.len() <= 16 && f.params.iter().all(|(name, ty)| name.len() <= 128 && *ty == Type::Int(IntTy::I64))
        && f.ret == Type::Int(IntTy::I64)
}

struct CallSite {
    call: ExprId,
    callee: ExprId,
    base: ExprId,
    alias: String,
    name: String,
    arity: usize,
}

fn closed(f: &FnDef) -> Option<Vec<CallSite>> {
    let (last, leading) = f.body.as_ref()
        .filter(|body| body.stmts.len() <= 64)?.stmts.split_last()?;
    let mut locals: HashMap<&str, bool> = f.params.iter().map(|(name, _)| (name.as_str(), false)).collect();
    let mut calls = Vec::new();
    for stmt in leading {
        match stmt {
            Stmt::Let { name, mutable, ty: None, init, .. }
                if expression(init, &locals, &mut calls) && !locals.contains_key(name.as_str()) =>
            {
                locals.insert(name, *mutable);
            }
            Stmt::Assign { target, op: AssignOp::Set, value, .. }
                if matches!(&target.kind, ExprKind::Ident(name)
                    if locals.get(name.as_str()) == Some(&true))
                    && expression(value, &locals, &mut calls) => {}
            _ => return None,
        }
    }
    matches!(last, Stmt::Return { value: Some(value), .. } if expression(value, &locals, &mut calls))
        .then_some(calls)
}

fn expression(expr: &Expr, locals: &HashMap<&str, bool>, calls: &mut Vec<CallSite>) -> bool {
    match &expr.kind {
        ExprKind::Int(_) => true,
        ExprKind::Ident(name) => locals.contains_key(name.as_str()),
        ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul, left, right } =>
            expression(left, locals, calls) && expression(right, locals, calls),
        ExprKind::Call { callee, args } => {
            let ExprKind::Field { base, name } = &callee.kind else { return false };
            let ExprKind::Ident(alias) = &base.kind else { return false };
            if locals.contains_key(alias.as_str()) || args.len() > 16
                || !args.iter().all(|arg| expression(arg, locals, calls)) { return false; }
            calls.push(CallSite { call: expr.id, callee: callee.id, base: base.id,
                alias: alias.clone(), name: name.clone(), arity: args.len() });
            true
        }
        _ => false,
    }
}

// The driver has already resolved the new graph and validated the same exact
// effective policy, profile and consumed locks. Compare the actual module
// identities again; a body hit is not permission to reuse an old import edge.
fn compare_generation(old: &CheckedProject, new: &[ModuleUnit], entry: usize) -> Option<usize> {
    if old.entry != entry || old.modules.len() != new.len() { return None; }
    let mut dirty = None;
    for (before, after) in old.modules.iter().zip(new) {
        if before.id != after.id || before.path != after.path || before.source.path != after.source.path
            || before.package_root != after.package_root || before.is_dep != after.is_dep
            || before.aliases != after.aliases || before.source_file_aliases != after.source_file_aliases {
            return None;
        }
        if !Arc::ptr_eq(&before.source, &after.source) && before.source.text != after.source.text {
            if dirty.is_some() || after.id == entry || !after.aliases.is_empty()
                || !same_leaf_declarations(old, before, after) {
                return None;
            }
            dirty = Some(after.id);
        }
    }
    dirty
}

fn same_leaf_declarations(old: &CheckedProject, before: &CheckedModule, after: &ModuleUnit) -> bool {
    if after.ast.items.is_empty() || after.ast.items.len() > MAX_DIRTY_DECLARATIONS
        || old.globals.values().any(|def| def.module == before.id)
        || old.structs.values().any(|def| def.module == before.id)
        || old.enums.values().any(|def| def.module == before.id)
        || old.interfaces.values().any(|def| def.module == before.id)
        || old.functions.values().filter(|def| def.module == before.id).count() != after.ast.items.len() {
        return false;
    }
    let mut old_end = 0;
    let mut new_end = 0;
    let old_bytes = before.source.text.as_bytes();
    let new_bytes = after.source.text.as_bytes();
    for item in &after.ast.items {
        let Item::Fn(decl) = item else { return false };
        if !plain_declaration(decl) { return false; }
        let key = format!("m{}::{}", before.id, decl.name);
        let Some(f) = old.functions.get(&key) else { return false };
        let (Some(old_body), Some(new_body)) = (&f.body, &decl.body) else { return false };
        let (a, b) = (old_body.span, new_body.span);
        let (Some(old_head), Some(new_head)) = (
            old_bytes.get(old_end..a.start as usize),
            new_bytes.get(new_end..b.start as usize),
        ) else { return false };
        if old_head != new_head || !delimited(old_bytes, a) || !delimited(new_bytes, b) {
            return false;
        }
        old_end = a.end as usize;
        new_end = b.end as usize;
    }
    old_bytes.get(old_end..) == new_bytes.get(new_end..)
}

fn delimited(bytes: &[u8], span: Span) -> bool {
    let Some(part) = bytes.get(span.start as usize..span.end as usize) else { return false };
    part.first() == Some(&b'{') && part.last() == Some(&b'}')
}
