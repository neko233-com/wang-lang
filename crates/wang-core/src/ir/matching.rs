//! Branch decisions shared by match execution and native reachability.
use crate::ast::{Expr, ExprKind, MatchArm, MatchPattern};
use crate::checker::{CheckedProject, Res};
use crate::types::{InlineVariant, Type};

use super::PayloadCase;

#[cfg(test)]
mod exact_bool_tests;

pub struct MatchPlan<'a> {
    pub subject: &'a Expr,
    arms: &'a [MatchArm],
    resolutions: Option<&'a [Res]>,
    // Only the checked exact-scalar view may replace a proven final Bool
    // literal or closed-enum variant with an unconditional edge. Raw match
    // plans never set this.
    exact_bool_tail: bool,
    exact_enum_tail: bool,
}

#[derive(Clone, Copy)]
pub struct MatchArmPlan<'a> {
    pub pattern: PatternPlan<'a>,
    pub guard: Option<&'a Expr>,
    pub result: &'a Expr,
}

#[derive(Clone, Copy)]
pub enum PatternPlan<'a> {
    Any,
    InlineSum(InlineVariant, Option<&'a str>),
    PayloadCase(&'a PayloadCase, Option<&'a str>),
    Constant(&'a Expr),
    Sequence(SequencePlan<'a>),
}

#[derive(Clone, Copy)]
pub struct SequencePlan<'a> {
    items: &'a [MatchPattern],
    rest: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternLength {
    Exactly(usize),
    AtLeast(usize),
}

impl PatternLength {
    pub fn accepts(self, length: usize) -> bool {
        match self {
            Self::Exactly(count) => length == count,
            Self::AtLeast(count) => length >= count,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternIndex {
    FromStart(usize),
    /// One-based distance from the end, e.g. FromEnd(1) is the last item.
    FromEnd(usize),
}

impl PatternIndex {
    pub fn resolve(self, length: usize) -> Option<usize> {
        let index = match self {
            Self::FromStart(index) => index,
            Self::FromEnd(offset) => length.checked_sub(offset)?,
        };
        (index < length).then_some(index)
    }
}

impl<'a> MatchPlan<'a> {
    pub fn lower(expr: &'a Expr) -> Option<Self> {
        let ExprKind::Match { subject, arms } = &expr.kind else {
            return None;
        };
        Some(Self { subject, arms, resolutions: None, exact_bool_tail: false, exact_enum_tail: false })
    }

    pub fn checked(expr: &'a Expr, resolutions: &'a [Res]) -> Option<Self> {
        let mut plan = Self::lower(expr)?;
        plan.resolutions = Some(resolutions);
        Some(plan)
    }

    /// Select a scalar result without emitting known-unreachable arms.
    /// Only inert, checked Bool literals can make an evaluated decision.
    pub(crate) fn literal_bool_arm(
        &self, types: &[Type], resolutions: &[Res], result: &Type,
    ) -> Option<&'a Expr> {
        if self.exact_bool_tail || self.arms.len() > 16
            || !matches!(result, Type::Bool | Type::Int(_) | Type::UInt(_))
        {
            return None;
        }
        let inert_bool = |expr: &Expr| {
            let id = expr.id as usize;
            match (&expr.kind, types.get(id), resolutions.get(id)) {
                (ExprKind::Bool(value), Some(Type::Bool), Some(Res::None)) => Some(*value),
                _ => None,
            }
        };
        let subject = inert_bool(self.subject)?;
        for arm in self.arms() {
            let matches = match arm.pattern {
                PatternPlan::Any => true,
                PatternPlan::Constant(expr) => inert_bool(expr)? == subject,
                _ => return None,
            };
            if !matches {
                continue; // the guard would not run
            }
            if let Some(guard) = arm.guard {
                if !inert_bool(guard)? {
                    continue;
                }
            }
            // Require the result's own checked type, not only equal
            // representation. No conversion or nominal erasure is inferred.
            return (types.get(arm.result.id as usize) == Some(result)).then_some(arm.result);
        }
        None
    }

    /// A borrowed ordered match with only exact non-owning scalar operands.
    /// Keep a final unguarded wildcard, or prove the final Bool literal is
    /// the only subject left after an earlier unguarded complementary literal.
    pub(crate) fn exact_scalar(self, types: &[Type], result: &Type) -> Option<Self> {
        self.exact_scalar_result(types, result, false, false)
    }

    /// WBC already carries binary32 and binary64 result lanes. Float patterns
    /// remain outside this proof; only the exact checked arm results may be
    /// floating-point values.
    pub(crate) fn exact_wbc_scalar(self, types: &[Type], result: &Type) -> Option<Self> {
        self.exact_scalar_result(types, result, true, false)
    }

    /// WBC-only exact match of one checked Bool/closed-enum subject
    /// into a flat non-owning Option. The same ordered arm/guard/tail proof
    /// applies; no Rc, owned, nested, or erased result is admitted here.
    pub(crate) fn exact_wbc_flat_option(self, types: &[Type], result: &Type) -> Option<Self> {
        let Type::InlineSum(layout @ crate::types::InlineSum::Option(_)) = result else { return None; };
        if !matches!(types.get(self.subject.id as usize), Some(Type::Bool | Type::Enum(_)))
            || layout.owns_rc() || layout.has_owned_payload() || layout.has_nested() {
            return None;
        }
        self.exact_scalar_result(types, result, false, true)
    }

    /// WBC-only ordered Bool match with a fresh, ordinary scalar-field class
    /// constructor in every arm. The result cannot carry an owned reference,
    /// generic/interface layout, arbitrary object alias, or lexical lease.
    /// The caller also excludes its checked shared/lexical owner cohorts.
    pub(crate) fn exact_wbc_fresh_scalar_class(self, project: &CheckedProject, result: &Type) -> Option<Self> {
        let Type::Struct(key) = result else { return None; };
        if project.types.get(self.subject.id as usize) != Some(&Type::Bool) { return None; }
        let def = project.structs.get(key)?;
        if def.is_value || !def.type_params.is_empty() || def.generic_instance.is_some()
            || !def.implements.is_empty() || !def.annotations.is_empty() || def.fields.is_empty()
            || def.fields.iter().any(|(_, ty, annotations)| !annotations.is_empty()
                || !matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Enum(_))) {
            return None;
        }
        for arm in self.arms() {
            if project.types.get(arm.result.id as usize) != Some(result)
                || !matches!(project.resolutions.get(arm.result.id as usize), Some(Res::StructCtor { key: source }) if source == key) {
                return None;
            }
            let ExprKind::StructLit { fields, .. } = &arm.result.kind else { return None; };
            if fields.len() != def.fields.len() { return None; }
            // Exact name and checked field type; the existing constructor
            // emitter evaluates the selected arm in declaration order.
            let mut written = std::collections::BTreeMap::new();
            for (name, expr) in fields {
                if written.insert(name.as_str(), expr).is_some() { return None; }
            }
            if def.fields.iter().any(|(name, ty, _)| written.get(name.as_str())
                .is_none_or(|expr| project.types.get(expr.id as usize) != Some(ty))) {
                return None;
            }
        }
        self.exact_scalar_result(&project.types, result, false, true)
    }

    fn exact_scalar_result(mut self, types: &[Type], result: &Type, float_result: bool, checked_non_scalar_result: bool) -> Option<Self> {
        fn scalar(ty: &Type) -> bool {
            matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Enum(_))
        }
        let subject = types.get(self.subject.id as usize)?;
        if !scalar(subject) || !(scalar(result) || (float_result && matches!(result, Type::Float(_))) || checked_non_scalar_result) || self.arms.is_empty() {
            return None;
        }

        // Always derive the proof from the written arms, never from a
        // previously specialized view of this plan.
        self.exact_bool_tail = false;
        self.exact_enum_tail = false;
        let enum_subject = matches!(subject, Type::Enum(_));
        let mut covered = [false; 2];
        let mut exact_bool_tail = false;
        let mut exact_enum_tail = false;
        for (index, arm) in self.arms().enumerate() {
            let literal = match arm.pattern {
                PatternPlan::Any => None,
                PatternPlan::Constant(value) if types.get(value.id as usize) == Some(subject) => {
                    match &value.kind {
                        ExprKind::Bool(value) if subject == &Type::Bool => Some(*value),
                        _ => None,
                    }
                }
                _ => return None,
            };
            if arm.guard.is_some_and(|guard| types.get(guard.id as usize) != Some(&Type::Bool))
                || types.get(arm.result.id as usize) != Some(result)
            {
                return None;
            }

            if index + 1 == self.arms.len() {
                if !arm.is_fallback() {
                    if enum_subject {
                        // Closed-set exhaustive enum matches are proven by the
                        // checker; the final variant is the residual arm.
                        if arm.guard.is_some()
                            || !matches!(arm.pattern, PatternPlan::Constant(_))
                        {
                            return None;
                        }
                        exact_enum_tail = true;
                    } else {
                        let tail = literal?;
                        if arm.guard.is_some() || covered[usize::from(tail)] || !covered[usize::from(!tail)] {
                            return None;
                        }
                        exact_bool_tail = true;
                    }
                }
            } else if arm.is_fallback() {
                return None;
            } else if arm.guard.is_none() {
                if let Some(value) = literal {
                    covered[usize::from(value)] = true;
                }
            }
        }
        self.exact_bool_tail = exact_bool_tail;
        self.exact_enum_tail = exact_enum_tail;
        Some(self)
    }

    pub fn arms(&self) -> impl Iterator<Item = MatchArmPlan<'a>> {
        let resolutions = self.resolutions;
        let proven_tail = (self.exact_bool_tail || self.exact_enum_tail)
            .then(|| self.arms.len() - 1);
        self.arms.iter().enumerate().map(move |(index, arm)| MatchArmPlan {
            pattern: if proven_tail == Some(index) {
                PatternPlan::Any
            } else {
                PatternPlan::lower(&arm.pattern, resolutions)
            },
            guard: arm.guard.as_ref(),
            result: &arm.result,
        })
    }
}

impl MatchArmPlan<'_> {
    pub fn is_fallback(self) -> bool {
        matches!(self.pattern, PatternPlan::Any) && self.guard.is_none()
    }
}

impl<'a> PatternPlan<'a> {
    fn lower(pattern: &'a MatchPattern, resolutions: Option<&'a [Res]>) -> Self {
        match pattern {
            MatchPattern::Any => Self::Any,
            MatchPattern::InlineSum { variant, binding } => Self::InlineSum(*variant, binding.as_ref().map(|(name, _)| name.as_str())),
            MatchPattern::Constant(value) => {
                match resolutions.and_then(|r| r.get(value.id as usize)) {
                    Some(Res::PayloadPattern { case, binding }) => {
                        Self::PayloadCase(case, binding.as_ref().map(|(name, _)| name.as_str()))
                    }
                    _ => Self::Constant(value),
                }
            }
            MatchPattern::Sequence { items, rest } => Self::Sequence(SequencePlan {
                items,
                rest: *rest,
            }),
        }
    }

    pub fn visit_constants(self, visit: &mut impl FnMut(&Expr)) {
        match self {
            Self::Any | Self::InlineSum(..) | Self::PayloadCase(..) => {}
            Self::Constant(value) => visit(value),
            Self::Sequence(sequence) => {
                for (_, pattern) in sequence.parts() {
                    pattern.visit_constants(visit);
                }
            }
        }
    }
}

impl<'a> SequencePlan<'a> {
    pub fn length(self) -> PatternLength {
        match self.rest {
            None => PatternLength::Exactly(self.items.len()),
            Some(_) => PatternLength::AtLeast(self.items.len()),
        }
    }

    /// Callers must first pass the length guard. Wildcards never read a slot.
    pub fn parts(self) -> impl Iterator<Item = (PatternIndex, PatternPlan<'a>)> {
        let count = self.items.len();
        let split = self.rest.unwrap_or(count);
        self.items.iter().enumerate().filter_map(move |(i, part)| {
            let plan = PatternPlan::lower(part, None);
            if matches!(plan, PatternPlan::Any) {
                return None;
            }
            let index = if i < split {
                PatternIndex::FromStart(i)
            } else {
                PatternIndex::FromEnd(count - i)
            };
            Some((index, plan))
        })
    }
}
