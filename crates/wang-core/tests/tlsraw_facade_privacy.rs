use wang_core::driver::build_sources;
const TLSRAW:&str=include_str!("../stdlib/TlsRaw.wang");
fn check(fragment:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{
    let main=format!(r#"import "TlsRaw.wang" as TlsRaw;fn main(){{{fragment}}}"#);
    build_sources("Main.wang",&[("Main.wang".into(),main),("TlsRaw.wang".into(),TLSRAW.into())])
}
#[test]
fn raw_facade_exposes_only_supported_operations(){
    let supported=r#"const p=TlsRaw.Open("","",Bytes.New(0),0);Assert(!p.IsOpen());Assert(!p.IsVerified());AssertEq(p.LastError(),"invalid_tls_connect_options");p.Close();"#;
    assert!(check(supported).is_ok());
    for (body,code) in [
        (r#"const p=TlsRaw.Open("","",Bytes.New(0),0);p.Verified=true;"#,"E_PRIVATE_FIELD_SCOPE"),
        (r#"const p=TlsRaw.Open("","",Bytes.New(0),0);p.Socket=1;p.Session=2;"#,"E_PRIVATE_FIELD_SCOPE"),
        (r#"const p=TlsRaw.Open("","",Bytes.New(0),0);p.sendCiphertext(Bytes.New(1),0,1);"#,"E_PRIVATE_METHOD"),
        (r#"const p=TlsRaw.Open("","",Bytes.New(0),0);p.feedCiphertext();"#,"E_PRIVATE_METHOD"),
        (r#"const p=new TlsRaw.Pipe{Socket:1,Config:1,Session:1,Name:"",Verified:true,UpgradeAttempted:true,PreludeReadBytes:0,PreludeWriteBytes:0,Input:Bytes.New(0),Output:Bytes.New(0),Poll:Bytes.New(0),Start:0,End:0,AdmissionDeadline:0,Deadline:0,Error:""};"#,"E_PRIVATE_FIELD_SCOPE"),
        (r#"const p=TlsRaw.Open("","",Bytes.New(0),0);Reflect.FieldSet(p,"Verified",true);"#,"E_PRIVATE_FIELD_SCOPE"),
    ] {
        let errors=check(body).err().expect(body);
        assert!(errors.iter().any(|d|d.code.as_deref()==Some(code)||d.message.contains("private")),"{body}: {errors:?}");
    }
}
