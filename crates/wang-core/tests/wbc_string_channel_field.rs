use wang_core::driver::build_sources;
use wang_core::hybrid::{build::build_lib2_project,bytecode::Value as BcValue,container::Lib2Image,vm::HybridRegistry};
use sha2::{Digest,Sha256};
const SOURCE:&str=r#"
class Holder { Reply: Channel<string>; }
class Numeric { Reply: Channel<int64>; }
pub class Pool { pub fn Attach(reply:Channel<string>)->Holder { return new Holder{Reply:reply}; } }
fn Make()->Holder { const c:Channel<string> = Channel.Create(1); const pool=new Pool{}; return pool.Attach(c); }
fn Produce(reply:Channel<string>){reply.Send("immutable-世界");}
fn Consume(reply:Channel<string>){const _=reply.Receive();}
pub fn Probe()->int64{
    const holder=Make();
    // These do not flow to a String field. They retain ordinary channel
    // constructor semantics in the same checked project.
    const local:Channel<string> = Channel.Unlimited();
    const other:Channel<string> = Channel.Create(1);
    local.Send("ordinary");
    AssertEq(local.Receive(),"ordinary");
    other.Send("bounded");AssertEq(other.Receive(),"bounded");
    local.Close();other.Close();
    const first:Channel<int32> = Channel.Create(1);
    const second:Channel<int32> = Channel.Create(1);
    first.Send(7);
    AssertEq(Channel.Select([first,second]),0);
    AssertEq(first.Receive(),7);
    first.Close();second.Close();
    const alias=holder.Reply;
    const worker=Task.Launch(Produce,alias);
    Assert(worker.Join());
    AssertEq(holder.Reply.Len(),1);
    AssertEq(holder.Reply.Receive(),"immutable-世界");
    const waiting=Task.Launch(Consume,alias);
    waiting.Cancel();
    Assert(!waiting.Join());
    AssertEq(holder.Reply.Len(),0);
    holder.Reply.Close();
    Assert(holder.Reply.IsClosed());
    const numeric:Channel<int64> = Channel.Create(1);
    const n=new Numeric{Reply:numeric};
    n.Reply.Send(42);
    return n.Reply.Receive();
}
fn main(){}
"#;
#[test]
fn string_channel_field_process_pin_and_typed_marker(){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"string-channel-field").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let key=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&key,&[]).unwrap(),BcValue::I64(42));
    let body=&bytes[..bytes.len()-32];
    let target=u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;
    let mut at=16+target;let mut marker=None;
    while at<body.len(){
        let size=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;
        let end=at+37+size;if body[at]==29{marker=Some((at,end));}at=end;
    }
    let (start,end)=marker.expect("required section29");assert!(body[start+37..end].starts_with(b"wang.channel-field/typed/3"));
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut forged=body.to_vec();forged[end-1]^=1;
    let digest=Sha256::digest(&forged[start+37..end]);forged[start+5..start+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&forged);forged.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&forged).is_err());
}

#[test]
fn ambiguous_string_field_origins_refuse_only_the_field_store(){
    use wang_core::driver::Build;
    use wang_core::hybrid::build::build_wbc_executable;
    use wang_core::wanglib::ArchiveTarget;
    for source in [
        r#"
class Holder{Reply:Channel<string>;}
fn put()->Holder{
    var c:Channel<string> = Channel.Create(1);
    c=Channel.Create(2);
    return new Holder{Reply:c};
}
pub fn Probe(){const _=put();}
fn main(){Probe();}
"#,
    ]{
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let build=Build::from_checked(checked,std::path::PathBuf::from("."),"ambiguous-string-field","0.0.0");
        let (_,_,report)=build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
        assert!(report.aot_only.iter().any(|r|r.key.ends_with("::put")),"{report:?}");
    }
}

#[test]
fn public_string_channel_parameter_refuses_before_user_effects(){
    let source=r#"
class Holder{Reply:Channel<string>;}
pub fn Attach(c:Channel<string>,marker:Channel<int32>){marker.Send(1);const _=new Holder{Reply:c};}
pub fn Known()->int32{const c:Channel<string> = Channel.Create(1);const marker:Channel<int32> = Channel.Create(1);Attach(c,marker);const n=marker.Len();marker.Close();return n;}
pub fn IndirectWrong()->int32{const c:Channel<string> = Channel.Create(1);const marker:Channel<int32> = Channel.Create(1);const t=Task.Launch(Attach,c,marker);Assert(!t.Join());const n=marker.Len();marker.Close();return n;}
fn main(){}
"#;
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"typed-public-channel-param").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=|registry:&HybridRegistry,suffix:&str|registry.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
    let attach=name(&registry,".Attach");let known=name(&registry,".Known");let indirect=name(&registry,".IndirectWrong");
    let error=registry.call_export(&attach,&[BcValue::Ref(0),BcValue::Ref(0)]).unwrap_err();
    assert!(format!("{error:?}").contains("E_CHANNEL_FIELD_IDENTITY"));
    assert_eq!(registry.call_export(&indirect,&[]).unwrap(),BcValue::I32(0));
    assert_eq!(registry.call_export(&known,&[]).unwrap(),BcValue::I32(1));
}

#[test]
fn custom_default_host_cannot_enter_typed_channel_archive(){
    use wang_core::hybrid::{abi::{FieldHandle,MethodHandle,TypeHandle},bytecode::{VmError,VmHost},vm::{LoadedLib,HybridHost,HostHandleTable}};
    #[derive(Default)]
    struct Custom{entered:usize}
    impl VmHost for Custom{
        fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
        fn call_native(&mut self,_:MethodHandle,_:&[BcValue])->Result<BcValue,VmError>{panic!("unexpected native effect")}
        fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected allocation")}
        fn get_field(&mut self,_:u64,_:FieldHandle)->Result<BcValue,VmError>{panic!("unexpected read")}
        fn set_field(&mut self,_:u64,_:FieldHandle,_:BcValue)->Result<(),VmError>{panic!("unexpected write")}
    }
    let source=r#"class Holder{Reply:Channel<string>;} var trace:int64=0; pub fn Attach(c:Channel<string>){trace+=1;const _=new Holder{Reply:c};} pub fn Known(){const c:Channel<string> = Channel.Create(1);Attach(c);} pub fn Trace()->int64{return trace;} fn main(){}"#;
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,report)=build_lib2_project(checked,"custom-host-protected").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let lib=LoadedLib::decode(&bytes).unwrap();
    let mut host=Custom::default();
    for (suffix,args) in [(".Attach",vec![BcValue::Ref(0)]),(".Known",vec![])]{
        let name=lib.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
        let error=lib.call_export(&name,&args,&mut host).unwrap_err();
        assert!(format!("{error:?}").contains("E_CHANNEL_FIELD_IDENTITY"));
        assert_eq!(host.entered,0);
    }
    // A wrapper around a genuine concrete host is still a generic public
    // host and can deliberately omit a validation hook. No token or hook can
    // authorize it for the typed archive.
    struct Wrapper<'a>{real:HybridHost<'a>,entered:usize}
    impl VmHost for Wrapper<'_>{
        fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
        fn call_native(&mut self,m:MethodHandle,a:&[BcValue])->Result<BcValue,VmError>{self.real.call_native(m,a)}
        fn new_object(&mut self,t:TypeHandle)->Result<u64,VmError>{self.real.new_object(t)}
        fn get_field(&mut self,o:u64,f:FieldHandle)->Result<BcValue,VmError>{self.real.get_field(o,f)}
        fn set_field(&mut self,o:u64,f:FieldHandle,v:BcValue)->Result<(),VmError>{self.real.set_field(o,f,v)}
    }
    let mut handles=HostHandleTable::new();
    let real=HybridHost::new(&mut handles,None,Some(lib.symbols()));
    let mut wrapper=Wrapper{real,entered:0};
    for (suffix,args) in [(".Attach",vec![BcValue::Ref(0)]),(".Known",vec![])]{
        let name=lib.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
        let error=lib.call_export(&name,&args,&mut wrapper).unwrap_err();
        assert!(format!("{error:?}").contains("E_CHANNEL_FIELD_IDENTITY"));
        assert_eq!(wrapper.entered,0);
    }
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let trace=registry.export_names().into_iter().find(|n|n.ends_with(".Trace")).unwrap();
    let known=registry.export_names().into_iter().find(|n|n.ends_with(".Known")).unwrap();
    assert_eq!(registry.call_export(&trace,&[]).unwrap(),BcValue::I64(0));
    registry.call_export(&known,&[]).unwrap();
    assert_eq!(registry.call_export(&trace,&[]).unwrap(),BcValue::I64(1));
    let source="pub fn Probe()->int32{return 42;} fn main(){}";
    let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(checked,"custom-host-ordinary").unwrap();
    let lib=LoadedLib::decode(&bytes).unwrap();let name=lib.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(lib.call_export(&name,&[],&mut host).unwrap(),BcValue::I32(42));
    assert_eq!(host.entered,1);
}
