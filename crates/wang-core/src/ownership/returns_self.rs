//! A checked receiver identity, not an exemption for arbitrary method bodies.
//! The runtime calling convention is unchanged: the result is the receiver.
use super::State;
use crate::ast::{Block, Expr, ExprKind, FnDecl, Stmt};
use crate::checker::{CheckedProject, FnDef, Res, StructDef};
use crate::ir::{Call, CallTarget};
use crate::source::Span;
use crate::types::Type;

const MARKER: &str = "ReturnsSelf";
pub(crate) const ERROR: &str = "E_RETURNS_SELF";

pub(crate) fn validate(
    decl: &FnDecl,
    method: Option<(&StructDef, &Type)>,
) -> Option<(Span, &'static str)> {
    let mut markers = decl.annotations.iter().filter(|a| a.name == MARKER);
    let marker = markers.next()?;
    if !marker.args.is_empty() || markers.next().is_some() {
        return Some((
            marker.span,
            "@ReturnsSelf takes no arguments and may appear only once",
        ));
    }
    let Some((owner, Type::Struct(result))) = method else {
        return Some((
            marker.span,
            "@ReturnsSelf requires an instance method returning its concrete class",
        ));
    };
    if &owner.key != result
        || owner.is_value
        || !owner.type_params.is_empty()
        || !owner.implements.is_empty()
        || !decl.type_params.is_empty()
        || decl.is_async
        || decl.is_extern()
    {
        return Some((marker.span, "@ReturnsSelf requires a synchronous, non-generic, non-interface class method returning its own class"));
    }
    let mut found = false;
    if let Some(span) = invalid_return(decl.body.as_ref()?, &mut found) {
        return Some((
            span,
            "@ReturnsSelf requires an unshadowed self as the sole result of each return",
        ));
    }
    (!found).then_some((marker.span, "@ReturnsSelf requires a direct return self"))
}

// Check all syntax, including branches the flow pass may prove unreachable.
fn invalid_return(block: &Block, found: &mut bool) -> Option<Span> {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Return { value: Some(e), .. } if is_self(e) => *found = true,
            Stmt::Return { span, .. } => return Some(*span),
            Stmt::Let { name, span, .. }
            | Stmt::For {
                var: name, span, ..
            } if name == "self" => {
                return Some(*span);
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                if let Some(at) = invalid_return(then_block, found)
                    .or_else(|| else_block.as_ref().and_then(|b| invalid_return(b, found)))
                {
                    return Some(at);
                }
            }
            Stmt::Block(body) | Stmt::For { body, .. } | Stmt::While { body, .. } => {
                if let Some(at) = invalid_return(body, found) {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

pub(super) fn is_self(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(name) if name == "self")
}

pub(super) fn marked(f: &FnDef) -> bool {
    f.annotations.iter().any(|a| a.name == MARKER)
}

pub(super) fn receiver<'a>(p: &'a CheckedProject, e: &'a Expr) -> Option<&'a Expr> {
    let res = p.resolutions.get(e.id as usize)?;
    let Res::UserMethod { key, .. } = res else {
        return None;
    };
    if !marked(p.functions.get(key)?) {
        return None;
    }
    match Call::lower(e, res)?.target {
        CallTarget::UserMethod { receiver, .. } => Some(receiver),
        _ => None,
    }
}

// A consumed chain moves its original local only after argument evaluation.
// Do not execute argument or branch effects twice. Fields stay projections.
pub(super) fn transfer(p: &CheckedProject, e: &Expr, state: &mut State) {
    match &e.kind {
        ExprKind::Ident(name) => {
            if let Some(b) = state.binding_mut(name) {
                b.moved |= b.owning;
            }
        }
        ExprKind::Cast { expr, .. } => transfer(p, expr, state),
        ExprKind::Match { arms, .. } => {
            for arm in arms {
                transfer(p, &arm.result, state);
            }
        }
        _ => {
            if let Some(base) = receiver(p, e) {
                transfer(p, base, state);
            }
        }
    }
}
