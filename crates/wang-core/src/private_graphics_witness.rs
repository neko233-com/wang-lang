//! Fixed private checked-source cohort, available only behind a nondefault
//! test qualification feature. Not a public Wang capability, no WBC IDs.
use std::cell::Cell;
use std::sync::Arc;
use crate::{CheckedProject,Diagnostic};
thread_local! { static ACTIVE:Cell<bool>=const {Cell::new(false)}; }
pub(crate) fn active()->bool { ACTIVE.with(Cell::get) }

const VALID:&str=r#"fn main(){
    const handle:int64=11;
    const packet:bytes=Bytes.New(48);
    const opened:Result<int64,string> =Sys.GraphicsOpen(33,17,1,1);
    const uploaded:Result<int64,string> =Sys.GraphicsUpload(handle,packet);
    const submitted:Result<bool,string> =Sys.GraphicsSubmit(handle,packet);
    const read:Result<bytes,string> =Sys.GraphicsReadback(handle,1,2244);
    const retired:Result<bool,string> =Sys.GraphicsRetire(handle,17);
    const closed:Result<bool,string> =Sys.GraphicsClose(handle);
    Assert(Result.IsOk(opened));Assert(Result.IsOk(uploaded));Assert(Result.IsOk(submitted));
    Assert(Result.IsOk(read));Assert(Result.IsOk(retired));Assert(Result.IsOk(closed));
}"#;
const MIXED:&str=r#"fn main(){
    const opened=Sys.GraphicsOpen(33,17,1,1);Assert(Result.IsOk(opened));
    const surface=Sys.GuiSurfaceOpen(33,17,1,1);Assert(Result.IsOk(surface));
    const window=Sys.GuiCpuWindowOpen(33,17,"fixture",0);Assert(Result.IsOk(window));
    const font=Sys.FontFaceBegin(0 as int64,"fixture",0);Assert(Result.IsOk(font));
    const secure=Crypto.VerifyEd25519(Bytes.New(32),Bytes.New(0),Bytes.New(64));Assert(Result.IsOk(secure));
}"#;
const BAD_TYPE:&str="fn main(){const wrong:int64=33;Sys.GraphicsOpen(wrong,17,1,1);}";
const BAD_ARITY:&str="fn main(){Sys.GraphicsOpen(33,17,1);}";
const BAD_RETURN:&str="fn main(){const bad:Result<bool,string> =Sys.GraphicsOpen(33,17,1,1);}";
const RAW_FFI:&str=r#"fn main(){const pointer=Ptr.Resolve("fixture.invalid","wg_graphics_open");Io.Println(Ptr.CallI32(pointer));}"#;
#[derive(Clone,Copy,Debug)]
pub enum Fixture { Valid, Mixed, BadType, BadArity, BadReturn, RawFfi }
fn source(case:Fixture)->&'static str {
    match case {Fixture::Valid=>VALID,Fixture::Mixed=>MIXED,Fixture::BadType=>BAD_TYPE,
        Fixture::BadArity=>BAD_ARITY,Fixture::BadReturn=>BAD_RETURN,Fixture::RawFfi=>RAW_FFI}
}
fn check(source:&str)->Result<Arc<CheckedProject>,Vec<Diagnostic>> {
    crate::driver::build_sources("main.wang",&[("main.wang".into(),source.into())])
}
/// The only private feature entry: finite built-in fixtures, no caller
/// source text, no environment switch, no callback or escaping guard.
pub fn checked_fixture(case:Fixture)->Result<Arc<CheckedProject>,Vec<Diagnostic>> {
    struct Reset(bool);
    impl Drop for Reset {fn drop(&mut self){ACTIVE.with(|v|v.set(self.0));}}
    let _reset=Reset(ACTIVE.with(|v|v.replace(true)));
    check(source(case))
}
/// Prove that the same fixed source is rejected by the ordinary checker even
/// when this private Rust test qualification feature is compiled.
pub fn ordinary_refuses()->bool {check(VALID).is_err()}
