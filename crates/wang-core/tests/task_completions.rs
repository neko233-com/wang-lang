use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::Value,container::Lib2Image,vm::HybridRegistry}};
fn export(r:&mut HybridRegistry,n:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{
    let name=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{n}"))).unwrap();
    r.call_export(&name,args)
}
#[test]
fn completion_owner_actual_terminal_refill_and_exact_authority(){
    let mut source=include_str!("../../../tests/CheckedTaskCompletions.test.wang").to_string();
    source.push_str(r#"
    pub fn Fresh()->Task{return Task.AfterMs(0);}
    pub fn Token()->CancellationToken{return Cancel.Token();}
    pub fn Accept(t:Task)->bool{const q=Task.Completions(1);return q.Track(0,t);}
    "#);
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let(_,bytes,report)=build_lib2_project(project,"completion-owner").unwrap();
    assert!(report.aot_only.is_empty(),"{report:?}");
    let base=Lib2Image::decode(&bytes).unwrap();assert_eq!(base.encode().unwrap(),bytes);
    let mut owner=HybridRegistry::new();owner.load(&bytes).unwrap();
    let mut foreign=HybridRegistry::new();foreign.load(&bytes).unwrap();
    let task=export(&mut owner,"Fresh",&[]).unwrap();
    assert_eq!(export(&mut foreign,"Accept",&[task]).unwrap(),Value::I64(0));
    let token=export(&mut owner,"Token",&[]).unwrap();
    assert_eq!(export(&mut owner,"Accept",&[token]).unwrap(),Value::I64(0));
    assert_eq!(export(&mut owner,"Accept",&[Value::Ref(0)]).unwrap(),Value::I64(0));
    assert_eq!(export(&mut owner,"Accept",&[task]).unwrap(),Value::I64(1));
    // Scope exit unregisters, and a task's terminal notification can be
    // claimed by exactly one owner over its lifetime.
    assert_eq!(export(&mut owner,"Accept",&[task]).unwrap(),Value::I64(0));
    let Value::Ref(raw)=task else{panic!()};assert!(owner.release_handle(raw));
    assert_eq!(export(&mut owner,"Accept",&[task]).unwrap(),Value::I64(0));
    assert_eq!(export(&mut owner,"RunCompletions",&[]).unwrap(),Value::I32(7));
    let before=owner.handles().live();
    assert_eq!(export(&mut owner,"RefillCompletions",&[Value::I32(128)]).unwrap(),Value::I32(128));
    assert_eq!(owner.handles().live(),before,"zero resident handle growth after 128 jobs");
    assert_eq!(export(&mut owner,"RefillCompletions",&[Value::I32(1024)]).unwrap(),Value::I32(1024));
    assert_eq!(owner.handles().live(),before,"zero resident handle growth after 1024 jobs");
    let mut no_cap=base.clone();no_cap.required_capabilities.retain(|c|c!="Task");assert!(no_cap.encode().is_err());
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==35{marker=Some((off,end));}off=end;}
    let(start,end)=marker.expect("required completion marker");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
