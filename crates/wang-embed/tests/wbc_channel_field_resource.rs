//! The independent checked C boundary must not expose a WBC field's process
//! resource handle or accept arbitrary writes after the guest gains custody.
use std::ptr;
use wang_embed::*;
use wang_core::{driver::build_sources,hybrid::build::build_lib2_project};
#[test]
fn wbc_channel_field_stays_opaque_to_c_host_and_guest_use_is_live(){
    let text="class Holder{Log:Channel<int>;Code:int32;}pub fn Make()->Holder{const c:Channel<int> = Channel.Create(2);return new Holder{Log:c,Code:19};}pub fn Use(h:Holder)->int64{h.Log.Send(37);return h.Log.Receive();}fn main(){}";
    let checked=build_sources("Main.wang",&[("Main.wang".into(),text.into())]).unwrap();
    let (_,archive,report)=build_lib2_project(checked,"channel-field-c").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let config=WangConfig::default();let mut engine=ptr::null_mut();
    assert_eq!(unsafe{wang_embed_init(&config,&mut engine)},WangStatus::Ok.as_i32());
    struct Guard(*mut WangEngine);impl Drop for Guard{fn drop(&mut self){wang_embed_shutdown(self.0);}}
    let _guard=Guard(engine);
    assert_eq!(wang_embed_load_bytecode(engine,archive.as_ptr(),archive.len()),WangStatus::Ok.as_i32());
    let mut out=WangValue::default();
    assert_eq!(wang_embed_call(engine,ptr::null(),0,b"Make".as_ptr().cast(),4,ptr::null(),0,&mut out),WangStatus::Ok.as_i32());
    assert_eq!(out.kind,WangValueKind::Obj as i32);let holder=wang_embed_result_handle(engine);assert_ne!(holder,0);
    out=WangValue{kind:WangValueKind::Int as i32,i:-77,..Default::default()};
    assert_eq!(wang_embed_value_get_key(engine,holder,b"Log".as_ptr().cast(),3,&mut out),WangStatus::UnsupportedValue.as_i32());assert_eq!(out.i,-77);
    let mut retained=holder;assert_eq!(unsafe{wang_embed_value_retain_key(engine,holder,b"Log".as_ptr().cast(),3,&mut retained)},WangStatus::UnsupportedValue.as_i32());assert_eq!(retained,holder);
    assert_ne!(wang_embed_value_set_key(engine,holder,b"Log".as_ptr().cast(),3,&out),WangStatus::Ok.as_i32());
    assert_eq!(wang_embed_value_get_key(engine,holder,b"Code".as_ptr().cast(),4,&mut out),WangStatus::Ok.as_i32());assert_eq!(out.i,19);
    let arg=WangValue{kind:WangValueKind::Handle as i32,u:holder,..Default::default()};
    assert_eq!(wang_embed_call(engine,ptr::null(),0,b"Use".as_ptr().cast(),3,&arg,1,&mut out),WangStatus::Ok.as_i32());assert_eq!(out.i,37);
    assert_eq!(wang_embed_value_release(engine,holder),WangStatus::Ok.as_i32());
}
