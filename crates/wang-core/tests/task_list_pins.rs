use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value,BUILTIN_TASK_LIST_NEW,BUILTIN_LIST_NEW},container::Lib2Image,vm::HybridRegistry}};
const SOURCE:&str=r#"
pub fn Fresh()->Task{return Task.AfterMs(0);}
pub fn Token()->CancellationToken{return Cancel.Token();}
pub fn Store(t:Task)->int64{
    const handles:List<Task> =List.New();
    handles.Push(t);
    Assert(handles.Get(0).Join());
    const moved=handles.Pop();
    Assert(moved.Join());
    return handles.Len() as int64;
}
pub fn Probe()->int64{
    const handles:List<Task> =List.New();
    handles.Push(Task.AfterMs(0));
    Assert(handles.Get(0).Join());
    handles.Clear();
    return handles.Len() as int64;
}
fn main(){}
"#;
fn checked(s:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),s.into())])}
fn export(r:&mut HybridRegistry,n:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{
    let name=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{n}"))).unwrap();r.call_export(&name,args)
}
#[test]
fn exact_task_pin_list_rejects_foreign_stale_wrong_kind_and_forged_cell(){
    let (_,bytes,report)=build_lib2_project(checked(SOURCE).unwrap(),"task-list").unwrap();
    assert!(report.aot_only.iter().all(|f|f.key.ends_with("::main")),"{:?}",report.aot_only);
    let base=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(base.encode().unwrap(),bytes);
    let mut owner=HybridRegistry::new();owner.load(&bytes).unwrap();
    let mut foreign=HybridRegistry::new();foreign.load(&bytes).unwrap();
    let task=export(&mut owner,"Fresh",&[]).unwrap();
    assert!(export(&mut foreign,"Store",&[task]).is_err());
    let token=export(&mut owner,"Token",&[]).unwrap();
    assert!(export(&mut owner,"Store",&[token]).is_err());
    assert!(export(&mut owner,"Store",&[Value::Ref(0)]).is_err());
    assert_eq!(export(&mut owner,"Store",&[task]).unwrap(),Value::I64(0));
    let Value::Ref(raw)=task else{panic!()};assert!(owner.release_handle(raw));
    assert!(export(&mut owner,"Store",&[task]).is_err());
    let mut forged=base.clone();
    let code=forged.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
    forged.code.methods[code].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_TASK_LIST_NEW).unwrap().imm=BUILTIN_LIST_NEW;
    let mut bad=HybridRegistry::new();bad.load(&forged.encode().unwrap()).unwrap();let error=export(&mut bad,"Probe",&[]).unwrap_err().to_string();assert!(error.contains("E_TASK_LIST_OWNER")||error.contains("invalid WBC owner handle"),"{error}");
    let mut no_cap=base.clone();no_cap.required_capabilities.retain(|c|c!="Task");assert!(no_cap.encode().is_err());
    assert_eq!(export(&mut owner,"Probe",&[]).unwrap(),Value::I64(0));
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==34{marker=Some((off,end));}off=end;}
    let(start,end)=marker.expect("required Task list marker");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
#[test]
fn direct_annotated_class_capture_does_not_claim_unimplemented_transfer(){
    let source=r#"@ThreadSafe class Config{readonly value:int64;} fn worker(c:Config){} fn main(){const c=new Config{value:1};const t=Task.Launch(worker,c);t.Join();}"#;
    let diagnostics=checked(source).err().expect("direct class must not be passed as raw pointer");
    assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_TASK_CAPTURE_UNSAFE")));
}
