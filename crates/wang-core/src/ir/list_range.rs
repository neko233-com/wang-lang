//! Checked List range operations. The runtime image descriptor fixes the
//! ordinary scalar/string or owned inline-sum element shape before mutation.

use crate::types::{FloatTy, InlineSum, IntTy, Type};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListRangeOp {
    InsertRange,
    RemoveRange,
    GetRange,
    LastIndexOf,
}

impl ListRangeOp {
    pub fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "InsertRange" => Self::InsertRange,
            "RemoveRange" => Self::RemoveRange,
            "GetRange" => Self::GetRange,
            "LastIndexOf" => Self::LastIndexOf,
            _ => return None,
        })
    }

    pub const fn mutates(self) -> bool {
        matches!(self, Self::InsertRange | Self::RemoveRange)
    }
}

pub const LIST_RANGE_BOUNDS: &str = "List range index/count or resulting length is out of bounds";

pub fn checked_list_range(len: usize, index: i64, count: i64) -> Option<std::ops::Range<usize>> {
    if len > i32::MAX as usize { return None; }
    let start = usize::try_from(index).ok()?;
    let count = usize::try_from(count).ok()?;
    if start > len || count > len - start { return None; }
    Some(start..start + count)
}

pub fn checked_list_insert_range(len: usize, index: i64, incoming: usize) -> Option<usize> {
    let range = checked_list_range(len, index, 0)?;
    if len.checked_add(incoming)? > i32::MAX as usize { return None; }
    Some(range.start)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListRangeLane {
    String,
    Int32,
    Int64,
    Float64,
    Bool,
    Owned(InlineSum),
}

impl ListRangeLane {
    pub fn checked(ty: &Type) -> Option<Self> {
        Some(match ty {
            Type::Str => Self::String,
            Type::Int(IntTy::I32) => Self::Int32,
            Type::Int(IntTy::I64) => Self::Int64,
            Type::Float(FloatTy::F64) => Self::Float64,
            Type::Bool => Self::Bool,
            Type::InlineSum(layout) if layout.has_owned_payload() => Self::Owned(*layout),
            _ => return None,
        })
    }

    pub const fn needle_tag(self) -> u32 {
        match self {
            Self::String => 0,
            Self::Int32 => 1,
            Self::Int64 => 2,
            Self::Float64 => 3,
            Self::Bool => 4,
            Self::Owned(_) => 5,
        }
    }

    pub const fn code(self) -> u32 {
        match self {
            Self::Owned(layout) => 16 + layout.code(),
            _ => self.needle_tag(),
        }
    }

    pub fn decode(code: i64) -> Option<Self> {
        Some(match code {
            0 => Self::String,
            1 => Self::Int32,
            2 => Self::Int64,
            3 => Self::Float64,
            4 => Self::Bool,
            17..=199 => {
                let layout = InlineSum::from_code((code - 16) as u32)?;
                if !layout.has_owned_payload() { return None; }
                Self::Owned(layout)
            }
            _ => return None,
        })
    }
}
