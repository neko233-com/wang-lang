//! Finite depth-two scalar sum payload codec. No allocation, no recursive type carrier.
use super::{FloatTy, InlineSum, SumPayload, SumWidth};

/// Compact exact identity of one flat scalar sum, as the child of a nested sum.
/// 0..8 = Option, 8..72 = Result. Only ≤32-bit non-owning scalar leaves.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct NestedScalarSum(u8);

const N: u8 = 8;
impl NestedScalarSum {
    const fn leaf(payload: SumPayload) -> Option<u8> {
        Some(match payload {
            SumPayload::Bool => 0,
            SumPayload::Signed(SumWidth::W8) => 1,
            SumPayload::Signed(SumWidth::W16) => 2,
            SumPayload::Signed(SumWidth::W32) => 3,
            SumPayload::Unsigned(SumWidth::W8) => 4,
            SumPayload::Unsigned(SumWidth::W16) => 5,
            SumPayload::Unsigned(SumWidth::W32) => 6,
            SumPayload::Float(FloatTy::F32) => 7,
            _ => return None,
        })
    }
    const fn decode_leaf(index: u8) -> SumPayload {
        match index {
            0 => SumPayload::Bool,
            1 => SumPayload::Signed(SumWidth::W8),
            2 => SumPayload::Signed(SumWidth::W16),
            3 => SumPayload::Signed(SumWidth::W32),
            4 => SumPayload::Unsigned(SumWidth::W8),
            5 => SumPayload::Unsigned(SumWidth::W16),
            6 => SumPayload::Unsigned(SumWidth::W32),
            7 => SumPayload::Float(FloatTy::F32),
            _ => unreachable!(),
        }
    }
    pub const COUNT: u8 = N+N*N;
    pub const fn from_code(code:u8)->Option<Self> {
        if code<Self::COUNT { Some(Self(code)) } else { None }
    }
    pub const fn code(self)->u8 { self.0 }
    pub const fn from_layout(layout: InlineSum)->Option<Self> {
        match layout {
            InlineSum::Option(p)=>match Self::leaf(p){Some(i)=>Some(Self(i)),None=>None},
            InlineSum::Result(a,b)=>match(Self::leaf(a),Self::leaf(b)){
                (Some(a),Some(b))=>Some(Self(N+a*N+b)),_=>None,
            },
            _=>None,
        }
    }
    pub const fn layout(self)->InlineSum {
        if self.0<N{InlineSum::Option(Self::decode_leaf(self.0))}
        else{
            let code=self.0-N;
            InlineSum::Result(Self::decode_leaf(code/N),Self::decode_leaf(code%N))
        }
    }
    pub const fn bits(self)->u8 {
        match self.layout(){
            InlineSum::Option(p)=>p.bits()+1,
            InlineSum::Result(a,b)=>{let a=a.bits();let b=b.bits();(if a>b{a}else{b})+1},
            _=>unreachable!(),
        }
    }
}
