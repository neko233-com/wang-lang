//! Exact lexical resource protocols; only resolved checked acquisitions can
//! create owners. This registry is independent of parser syntax and backend.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ResourceKind {
    HeldByteReader,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseContract {
    CheckedBoolString,
    Void,
}
impl ResourceKind {
    pub const fn code(self)->u8{match self{Self::HeldByteReader=>1}}
    pub const fn acquire(self)->&'static str{match self{Self::HeldByteReader=>"Sys.FsOpenByteReader"}}
    pub const fn close(self)->&'static str{match self{Self::HeldByteReader=>"Sys.FsCloseByteReader"}}
    pub const fn capability(self)->&'static str{match self{Self::HeldByteReader=>"Sys"}}
    pub const fn close_contract(self)->CloseContract{match self{Self::HeldByteReader=>CloseContract::CheckedBoolString}}
    pub fn from_acquire(name:&str)->Option<Self>{[Self::HeldByteReader].into_iter().find(|kind|kind.acquire()==name)}
    pub fn permits_borrow(self,name:&str,slot:usize)->bool{
        slot==0&&match self{
            Self::HeldByteReader=>matches!(name,"Sys.FsByteReaderSize"|"Sys.FsReadByteReaderRange"),
        }
    }
}
