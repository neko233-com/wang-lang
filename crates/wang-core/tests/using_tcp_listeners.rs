use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue,BUILTIN_USING_ACQUIRE_LISTENER,BUILTIN_USING_RELEASE,BUILTIN_USING_LISTENER_ADDR,BUILTIN_USING_READER_SIZE},container::Lib2Image,vm::HybridRegistry}};
fn check(s:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),s.into())])}
#[test]
fn listener_using_rejects_escape_manual_close_and_wrong_family(){
    for body in [
        "const alias=server;return Result.Ok(0 as int64);",
        "return Result.Ok(server);",
        "Net.TryClose(server);return Result.Ok(0 as int64);",
        "Net.Close(server);return Result.Ok(0 as int64);",
        "Sys.FsByteReaderSize(server);return Result.Ok(0 as int64);",
        "Net.TcpSend(server,\"x\");return Result.Ok(0 as int64);",
        "sink(server);return Result.Ok(0 as int64);",
        "Task.Launch(sink,server);return Result.Ok(0 as int64);",
        "const x:any=server;return Result.Ok(0 as int64);",
    ]{
        let s=format!("fn sink(x:int64){{}} fn bad()->Result<int64,string>{{using const server=Result.Try(Net.TryTcpListen(\"127.0.0.1:0\"));{body}}} fn main(){{}}");
        assert!(check(&s).is_err(),"unexpected using escape: {s}");
    }
}
const SOURCE:&str=r#"
fn two()->Result<int64,string>{
    using const first=Result.Try(Net.TryTcpListen("127.0.0.1:0"));
    {
        using const second=Result.Try(Net.TryTcpListen("127.0.0.1:0"));
        const addr=Net.LocalAddr(second);
        Assert(addr.Len()>0);
    }
    return Result.Ok(1 as int64);
}
pub fn Probe()->int64{return Result.UnwrapOr(two(),-1 as int64);}
fn main(){}
"#;
fn export(registry:&mut HybridRegistry,name:&str,args:&[BcValue])->Result<BcValue,wang_core::hybrid::vm::VmModuleError>{
    let key=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();registry.call_export(&key,args)
}
#[cfg(any(target_os="macos",all(target_os="linux",target_arch="x86_64"),all(windows,target_arch="x86_64")))]
#[test]
fn forged_listener_lease_rejects_other_family_out_of_order_and_missing_capability(){
    let (_,bytes,report)=build_lib2_project(check(SOURCE).unwrap(),"checked-listener").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let base=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(base.encode().unwrap(),bytes);
    assert!(base.required_capabilities.iter().any(|c|c=="Net"));
    let method=base.image.methods.iter().find(|m|m.name=="two").unwrap().code.unwrap().method as usize;
    let mut out_of_order=base.clone();
    let first=out_of_order.code.methods[method].code.iter().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_USING_ACQUIRE_LISTENER).unwrap().a;
    out_of_order.code.methods[method].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_USING_RELEASE).unwrap().b=first;
    let mut registry=HybridRegistry::new();registry.load(&out_of_order.encode().unwrap()).unwrap();
    for _ in 0..130{let e=export(&mut registry,"Probe",&[]).unwrap_err().to_string();assert!(e.contains("E_RESOURCE_OWNER"),"{e}");}
    let mut wrong_family=base.clone();
    wrong_family.code.methods[method].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_USING_LISTENER_ADDR).unwrap().imm=BUILTIN_USING_READER_SIZE;
    // A rehashed malicious image even with both capabilities cannot cross the exact lease family.
    if !wrong_family.required_capabilities.iter().any(|c|c=="Sys"){wrong_family.required_capabilities.push("Sys".into());wrong_family.required_capabilities.sort();}
    let mut registry=HybridRegistry::new();registry.load(&wrong_family.encode().unwrap()).unwrap();
    let e=export(&mut registry,"Probe",&[]).unwrap_err().to_string();assert!(e.contains("E_RESOURCE_OWNER"),"{e}");
    let mut missing=base.clone();missing.required_capabilities.retain(|c|c!="Net");assert!(missing.encode().is_err());
    let mut valid=HybridRegistry::new();valid.load(&bytes).unwrap();assert_eq!(export(&mut valid,"Probe",&[]).unwrap(),BcValue::I64(1));
}
