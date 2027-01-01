//! Exact return provenance for temporary text consumed in the same
//! expression. Never infer ownership from names or a callee's return type.
use super::*;
use wang_core::ast::Stmt;

pub(super) fn fresh(project: &CheckedProject, expr: &Expr) -> bool {
    if !matches!(expr.kind, ExprKind::Call { .. })
        || project.types.get(expr.id as usize) != Some(&Type::Str)
    {
        return false;
    }
    let Some(res) = project.resolutions.get(expr.id as usize) else {
        return false;
    };
    let Some(call) = Call::lower(expr, res) else {
        return false;
    };
    match (call.target, call.arguments()) {
        // Byte opcode 6 returns a checked, independent text snapshot.
        (CallTarget::BuiltinMethod { name: "AsString", receiver }, []) => matches!(
            project.types.get(receiver.id as usize), Some(Type::Bytes | Type::MemView)
        ),
        (CallTarget::Builtin("ToString"), [arg]) => matches!(
            project.types.get(arg.id as usize),
            Some(
                Type::Int(_)
                    | Type::UInt(_)
                    | Type::Float(_)
                    | Type::LitInt(_)
                    | Type::LitFloat(_)
                    | Type::Bool
                    | Type::Enum(_)
            )
        ),
        (CallTarget::Builtin("Json.Stringify"), [_]) => true,
        // Each owned combinator copies exactly one selected string.
        (
            CallTarget::Builtin("Result.UnwrapOr" | "Result.ErrorOr" | "Option.UnwrapOr"),
            [arg, _],
        ) => {
            matches!(project.types.get(arg.id as usize), Some(Type::InlineSum(layout)) if layout.has_owned_payload())
        }
        (
            CallTarget::Function {
                module,
                name,
                is_extern: false,
            },
            _,
        ) => {
            let key = format!("m{module}::{name}");
            let Some(f) = project.functions.get(&key) else {
                return false;
            };
            if f.is_extern || f.is_async || !f.annotations.is_empty() || f.ret != Type::Str {
                return false;
            }
            let Some(body) = &f.body else { return false };
            let [Stmt::Return {
                value: Some(result),
                ..
            }] = body.stmts.as_slice()
            else {
                return false;
            };
            // A literal/interpolation always creates its own buffer, as does
            // non-mutating binary concatenation. Exclude all passthroughs.
            TextPlan::materializes_temporary(project, result)
        }
        _ => false,
    }
}
