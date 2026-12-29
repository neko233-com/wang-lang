//! Checked named case descriptor and its private machine word.
use std::sync::Arc;

use crate::types::{SumPayload, SumWidth, Type};
use crate::Value;

/// The closed set of named case lanes. Reuse scalar widths without
/// adopting the Option/Result layout, tag or nominal identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadLane {
    Unit,
    Bool,
    Int8,
    Int16,
    Int32,
    UInt8,
    UInt16,
    UInt32,
    Float32,
    Int64, UInt64, Float64,
}

impl PayloadLane {
    const fn scalar(self) -> Option<SumPayload> {
        match self {
            Self::Unit => None,
            Self::Bool => Some(SumPayload::Bool),
            Self::Int8 => Some(SumPayload::Signed(SumWidth::W8)),
            Self::Int16 => Some(SumPayload::Signed(SumWidth::W16)),
            Self::Int32 => Some(SumPayload::Signed(SumWidth::W32)),
            Self::UInt8 => Some(SumPayload::Unsigned(SumWidth::W8)),
            Self::UInt16 => Some(SumPayload::Unsigned(SumWidth::W16)),
            Self::UInt32 => Some(SumPayload::Unsigned(SumWidth::W32)),
            Self::Float32 | Self::Int64 | Self::UInt64 | Self::Float64 => None,
        }
    }

    pub fn ty(self) -> Option<Type> {
        match self {
            Self::Float32 => Some(Type::Float(crate::types::FloatTy::F32)),
            Self::Int64 => Some(super::WideTaskKind::Int64.payload_type()),
            Self::UInt64 => Some(super::WideTaskKind::UInt64.payload_type()),
            Self::Float64 => Some(super::WideTaskKind::Float64.payload_type()),
            other => other.scalar().map(SumPayload::ty),
        }
    }

    pub fn mask(self) -> u64 {
        match self {
            Self::Float32 => 0xffff_ffff,
            Self::Int64 | Self::UInt64 | Self::Float64 => u64::MAX,
            other => other.scalar().map_or(0, SumPayload::mask),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PayloadCase {
    owner_module: usize,
    enum_key: Arc<str>,
    ordinal: u8,
    lane: PayloadLane,
}

impl PayloadCase {
    const SHIFT: u32 = 32;
    pub(crate) const MAX_CASES: usize = 16;

    pub(crate) fn new(
        owner_module: usize,
        enum_key: &str,
        ordinal: usize,
        lane: PayloadLane,
    ) -> Option<Self> {
        let wide = super::WideTaskKind::from_key(enum_key);
        let wide_lane = matches!(lane, PayloadLane::Int64 | PayloadLane::UInt64 | PayloadLane::Float64);
        if wide_lane && (ordinal != 0 || wide.map(|kind| kind.payload_type()) != lane.ty()) {
            return None;
        }
        if wide.is_some() && (ordinal > 2 || (ordinal == 0) != wide_lane) {
            return None;
        }
        if ordinal >= Self::MAX_CASES {
            return None;
        }
        Some(Self {
            owner_module,
            enum_key: Arc::from(enum_key),
            ordinal: ordinal as u8,
            lane,
        })
    }

    pub fn owner_module(&self) -> usize {
        self.owner_module
    }

    pub fn enum_key(&self) -> &str {
        &self.enum_key
    }

    pub fn ordinal(&self) -> u8 {
        self.ordinal
    }

    pub fn lane(&self) -> PayloadLane {
        self.lane
    }

    pub fn tag_word(&self) -> u64 {
        (u64::from(self.ordinal) + 1) << Self::SHIFT
    }

    /// Compare both the ordinal and the canonical padding (all 32 lower
    /// bits for unit, the unused 31 lower bits for bool).
    pub fn tag_mask(&self) -> u64 {
        !self.lane.mask()
    }

    pub(crate) fn encode(&self, payload: Option<Value>) -> Option<Value> {
        let lane = match (self.lane, payload) {
            (PayloadLane::Unit, None) => 0,
            (PayloadLane::Bool, Some(Value::Bool(value))) => u64::from(value),
            (PayloadLane::Int8, Some(Value::Int(value))) => u64::from(i8::try_from(value).ok()? as u8),
            (PayloadLane::Int16, Some(Value::Int(value))) => u64::from(i16::try_from(value).ok()? as u16),
            (PayloadLane::Int32, Some(Value::Int(value))) => u64::from(i32::try_from(value).ok()? as u32),
            (PayloadLane::UInt8, Some(Value::UInt(value))) => u64::from(u8::try_from(value).ok()?),
            (PayloadLane::UInt16, Some(Value::UInt(value))) => u64::from(u16::try_from(value).ok()?),
            (PayloadLane::UInt32, Some(Value::UInt(value))) => u64::from(u32::try_from(value).ok()?),
            (PayloadLane::Float32, Some(Value::Float(value))) => u64::from((value as f32).to_bits()),
            _ => return None,
        };
        Some(Value::PayloadEnum(
            self.enum_key.clone(),
            self.tag_word() | lane,
        ))
    }

    pub(crate) fn matches(&self, value: &Value) -> bool {
        if let Some(kind) = super::WideTaskKind::from_key(&self.enum_key) {
            return matches!(value, Value::WideTaskOutcome(outcome) if outcome.kind() == kind
                && outcome.state() as u8 == self.ordinal + 1);
        }
        matches!(value, Value::PayloadEnum(key, word) if key == &self.enum_key
            && *word & self.tag_mask() == self.tag_word())
    }

    pub(crate) fn payload(&self, value: &Value) -> Option<Value> {
        if let Some(kind) = super::WideTaskKind::from_key(&self.enum_key) {
            let Value::WideTaskOutcome(outcome) = value else { return None; };
            if !self.matches(value) || self.ordinal != 0 { return None; }
            let bits = outcome.payload(kind)?;
            return Some(match kind {
                super::WideTaskKind::Int64 => Value::Int(bits as i64),
                super::WideTaskKind::UInt64 => Value::UInt(bits),
                super::WideTaskKind::Float64 => Value::Float(f64::from_bits(bits)),
            });
        }
        let Value::PayloadEnum(_, word) = value else {
            return None;
        };
        if !self.matches(value) {
            return None;
        }
        let bits = *word & self.lane.mask();
        Some(match self.lane {
            PayloadLane::Unit => return None,
            PayloadLane::Bool => Value::Bool(bits != 0),
            PayloadLane::Int8 => Value::Int(i64::from(bits as u8 as i8)),
            PayloadLane::Int16 => Value::Int(i64::from(bits as u16 as i16)),
            PayloadLane::Int32 => Value::Int(i64::from(bits as u32 as i32)),
            PayloadLane::UInt8 | PayloadLane::UInt16 | PayloadLane::UInt32 => Value::UInt(bits),
            PayloadLane::Float32 => Value::Float(f64::from(f32::from_bits(bits as u32))),
            PayloadLane::Int64 | PayloadLane::UInt64 | PayloadLane::Float64 => return None,
        })
    }
}
