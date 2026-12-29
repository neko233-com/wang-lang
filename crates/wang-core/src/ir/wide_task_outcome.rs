//! A dedicated 64-bit scalar TaskOutcome. The existing named enum word
//! has only 32 payload bits; neither its tag format nor Result is reused.
use crate::types::{FloatTy, IntTy, Type, UIntTy, TASK_OUTCOME_KEY_PREFIX};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WideTaskKind { Int64, UInt64, Float64 }

impl WideTaskKind {
    pub const fn code(self) -> u8 { match self { Self::Int64 => 1, Self::UInt64 => 2, Self::Float64 => 3 } }
    pub fn from_code(code: u8) -> Option<Self> { match code { 1 => Some(Self::Int64), 2 => Some(Self::UInt64), 3 => Some(Self::Float64), _ => None } }
    pub fn payload_type(self) -> Type {
        match self {
            Self::Int64 => Type::Int(IntTy::I64),
            Self::UInt64 => Type::UInt(UIntTy::U64),
            Self::Float64 => Type::Float(FloatTy::F64),
        }
    }
    pub fn from_payload(ty: &Type) -> Option<Self> {
        match ty {
            Type::Int(IntTy::I64) => Some(Self::Int64),
            Type::UInt(UIntTy::U64) => Some(Self::UInt64),
            Type::Float(FloatTy::F64) => Some(Self::Float64),
            _ => None,
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        match key.strip_prefix(TASK_OUTCOME_KEY_PREFIX)? {
            "int64" => Some(Self::Int64),
            "uint64" => Some(Self::UInt64),
            "float64" => Some(Self::Float64),
            _ => None,
        }
    }
    pub fn from_outcome(ty: &Type) -> Option<Self> {
        if let Type::PayloadEnum(key) = ty { Self::from_key(key) } else { None }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum WideTaskState { Ready = 1, Cancelled = 2, Failed = 3 }
impl WideTaskState {
    pub fn from_tag(tag: u8) -> Option<Self> {
        match tag { 1 => Some(Self::Ready), 2 => Some(Self::Cancelled), 3 => Some(Self::Failed), _ => None }
    }
}

/// Canonical inactive payload is always zero. Kind and state are never
/// reconstructed from the 64-bit active payload, preserving all its bits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WideTaskOutcome { kind: WideTaskKind, state: WideTaskState, bits: u64 }
impl WideTaskOutcome {
    pub fn ready(kind: WideTaskKind, bits: u64) -> Self { Self { kind, state: WideTaskState::Ready, bits } }
    pub fn terminal(kind: WideTaskKind, state: WideTaskState) -> Option<Self> {
        if state == WideTaskState::Ready { None } else { Some(Self { kind, state, bits: 0 }) }
    }
    pub fn kind(self) -> WideTaskKind { self.kind }
    pub fn state(self) -> WideTaskState { self.state }
    pub fn payload(self, expected: WideTaskKind) -> Option<u64> {
        (self.kind == expected && self.state == WideTaskState::Ready).then_some(self.bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wide_task_outcome_exact_kind_and_inactive_payload() {
        for (kind, other) in [(WideTaskKind::Int64, WideTaskKind::UInt64), (WideTaskKind::UInt64, WideTaskKind::Float64), (WideTaskKind::Float64, WideTaskKind::Int64)] {
            let full = WideTaskOutcome::ready(kind, u64::MAX);
            assert_eq!(full.payload(kind), Some(u64::MAX));
            assert_eq!(full.payload(other), None);
            for state in [WideTaskState::Cancelled, WideTaskState::Failed] {
                let inactive = WideTaskOutcome::terminal(kind, state).unwrap();
                assert_eq!(inactive.state(), state);
                assert_eq!(inactive.bits, 0);
                assert_eq!(inactive.payload(kind), None);
            }
            assert!(WideTaskOutcome::terminal(kind, WideTaskState::Ready).is_none());
        }
        assert!(WideTaskState::from_tag(0).is_none());
        assert!(WideTaskState::from_tag(4).is_none());
    }
}
