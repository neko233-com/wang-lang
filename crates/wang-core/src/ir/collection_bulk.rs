//! Scoped deterministic ordinary collection operations. No callbacks or
//! cross-thread atomicity; bounds are checked before any bulk mutation.

use crate::types::{FloatTy, IntTy, Type};

fn primitive(ty: &Type) -> bool {
    matches!(ty, Type::Str | Type::Bool | Type::Int(IntTy::I32 | IntTy::I64))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetBulkOp {
    AddRange,
    RemoveRange,
    Union,
    Intersection,
}

impl SetBulkOp {
    pub fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "AddRange" => Self::AddRange,
            "RemoveRange" => Self::RemoveRange,
            "Union" => Self::Union,
            "Intersection" => Self::Intersection,
            _ => return None,
        })
    }
    pub fn supports(ty: &Type) -> bool { primitive(ty) }
    pub const fn mutates(self) -> bool {
        matches!(self, Self::AddRange | Self::RemoveRange)
    }
    pub const fn grows(self) -> bool {
        matches!(self, Self::AddRange | Self::Union)
    }
    pub fn size_supported(self, left: usize, right: usize, alias: bool) -> bool {
        let limit = i32::MAX as usize;
        left <= limit && right <= limit
            && (!self.grows() || alias || left.checked_add(right).is_some_and(|sum| sum <= limit))
    }
}

pub const SET_BULK_LIMIT_ERROR: &str = "Set bulk operation exceeds int32 element bound";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueFallbackOp {
    PeekOr,
    DequeueOr,
}

impl QueueFallbackOp {
    pub fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "PeekOr" => Self::PeekOr,
            "DequeueOr" => Self::DequeueOr,
            _ => return None,
        })
    }
    pub fn supports(ty: &Type) -> bool {
        primitive(ty) || matches!(ty, Type::Float(FloatTy::F64))
    }
    pub const fn removes(self) -> bool { matches!(self, Self::DequeueOr) }
}
