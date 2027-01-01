//! The match retains its boxed subject across the guard and the chosen arm.
//! Reuse its private bytes only for proved synchronous reads. A scalar
//! return alone says nothing about a call that could retain an argument.
use super::*;
use wang_core::ir::SimdOp;

pub(super) fn observes_only(
    program: &CheckedProject,
    name: &str,
    guard: Option<&Expr>,
    result: &Expr,
) -> bool {
    let proof = Reads { program, name, in_copy: false, destination: false };
    matches!(program.types.get(result.id as usize), Some(Type::Bool | Type::Int(_) | Type::UInt(_)))
        && guard.is_none_or(|g| proof.expr(g))
        && proof.expr(result)
}

struct Reads<'a> {
    program: &'a CheckedProject,
    name: &'a str,
    in_copy: bool,
    destination: bool,
}

impl Reads<'_> {
    fn source(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Ident(name) if name == self.name)
            && self.program.types.get(expr.id as usize) == Some(&Type::Bytes)
            && matches!(self.program.resolutions.get(expr.id as usize), Some(Res::None))
    }

    fn expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => name != self.name,
            ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_) => true,
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr),
            // Byte equality reads both operands in place. A nested expression
            // still needs its own proof, including calls producing bytes.
            ExprKind::Binary { op: BinOp::Eq | BinOp::Ne, left, right }
                if self.program.types.get(left.id as usize) == Some(&Type::Bytes)
                    && self.program.types.get(right.id as usize) == Some(&Type::Bytes) =>
                (self.source(left) || self.expr(left)) && (self.source(right) || self.expr(right)),
            ExprKind::Binary { left, right, .. } => self.expr(left) && self.expr(right),
            ExprKind::Index { base, index } => (self.source(base) || (self.destination && self.expr(base))) && self.expr(index),
            ExprKind::Call { .. } => {
                let Some(call) = self.program.resolutions.get(expr.id as usize)
                    .and_then(|r| Call::lower(expr, r)) else { return false };
                match (call.target, call.arguments()) {
                    (CallTarget::BuiltinMethod { name: "Len", receiver }, []) =>
                        self.source(receiver) || self.expr(receiver),
                    // Comparing the borrowed payload with an independent
                    // byte range is a synchronous read of both sides.
                    (CallTarget::BuiltinMethod { name: "Slice", receiver }, [start,end])
                        if self.program.types.get(receiver.id as usize) == Some(&Type::Bytes) =>
                        self.expr(receiver) && self.expr(start) && self.expr(end),
                    (CallTarget::Builtin("Crypto.Sha256Append"), [hash, offset, src]) =>
                        self.source(src) && self.expr(hash) && self.expr(offset),
                    (CallTarget::Builtin("Result.UnwrapOr"), [input, fallback]) =>
                        self.expr(input) && self.expr(fallback),
                    (CallTarget::Simd(SimdOp::Load), [src, offset]) =>
                        (self.source(src) || (self.destination && self.expr(src))) && self.expr(offset),
                    (CallTarget::Simd(SimdOp::Store), [dst, offset, lanes]) =>
                        (self.expr(dst) || (self.destination && self.source(dst)))
                            && self.expr(offset) && self.expr(lanes),
                    (CallTarget::Function { module, name: "copy", is_extern: false },
                        [dst, at, src, offset, length]) if !self.in_copy =>
                        self.source(src) && self.expr(dst) && self.expr(at)
                            && self.expr(offset) && self.expr(length)
                            && !call.requires_checked_direct_call() && checked_copy(self.program, module, false),
                    _ => false,
                }
            }
            // Aggregate construction, nested matches, views, closures,
            // task transfers and every other unproved expression shape.
            _ => false,
        }
    }

    fn body(&self, body: &Body) -> bool {
        body.executable_prefix().iter().all(|ins| match &ins.op {
            Statement::Bind { name, init } => name != self.name && self.expr(init),
            Statement::Evaluate(expr) | Statement::Return(Some(expr)) => self.expr(expr),
            Statement::Assign(store) => {
                let safe_target = match &store.target.kind {
                    ExprKind::Ident(name) => name != self.name,
                    ExprKind::Index { base, index } =>
                        (self.expr(base) || (self.destination && self.source(base))) && self.expr(index),
                    _ => false,
                };
                safe_target && self.expr(&store.rhs)
            }
            Statement::Branch { condition, if_true, if_false } =>
                self.expr(condition) && self.body(if_true)
                    && if_false.as_ref().is_none_or(|b| self.body(b)),
            Statement::While { condition, body, .. } => self.expr(condition) && self.body(body),
            _ => false,
        })
    }
}

// Binary.copy is implemented in Wang. Check the resolved declaration
// and every use of the selected parameter, including stores on loop edges.
// Future library edits outside this subset revert to detached extraction.
pub(crate) fn checked_copy(program: &CheckedProject, module: usize, destination: bool) -> bool {
    let Some(package) = wang_core::builtin_packages::lookup("Binary") else { return false };
    let Some(owner) = program.modules.get(module) else { return false };
    if owner.id != module || owner.source.text != package.source { return false; }
    let Some(copy) = program.functions.get(&format!("m{module}::copy")) else { return false };
    let index = if destination { 0 } else { 2 };
    if copy.is_async || copy.is_extern || copy.module != module || copy.ret != Type::Bool
        || copy.params.len() != 5 || copy.params[index].1 != Type::Bytes {
        return false;
    }
    let Ok(Some(body)) = executable_body(program, copy) else { return false };
    Reads { program, name: &copy.params[index].0, in_copy: true, destination }.body(body)
}
