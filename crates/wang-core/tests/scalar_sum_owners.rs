use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,Value,BUILTIN_OWNER_BIND,BUILTIN_SCALAR_SUM_BIND,BUILTIN_SCALAR_SUM_RELEASE},container::Lib2Image,vm::HybridRegistry}};
fn invoke(r:&mut HybridRegistry,name:&str,args:&[Value])->Result<Value,wang_core::hybrid::vm::VmModuleError>{
    let name=r.export_names().into_iter().find(|s|s.ends_with(&format!(".{name}"))).unwrap();
    r.call_export(&name,args)
}
#[test]
fn flat_scalar_sums_recycle_exact_host_slots_without_changing_copies(){
    let mut source=include_str!("../../../tests/CheckedWbcScalarSumOwners.test.wang").to_string();
    source.push_str(r#"
    pub fn ReadScalar(value:Option<int32>)->int32{return Option.UnwrapOr(value,-1);}
    pub fn Borrowed(value:Option<int32>)->int32{const copy=value;return Option.UnwrapOr(copy,-1);}
    pub fn WrongCarrier()->int32{const own=Rc.New(7);return own.Get() as int32;}
    "#);
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    let(_,bytes,report)=build_lib2_project(project,"scalar-sum-owner").unwrap();
    assert!(report.aot_only.is_empty(),"{report:?}");
    let base=Lib2Image::decode(&bytes).unwrap();assert_eq!(base.encode().unwrap(),bytes);
    let mut reg=HybridRegistry::new();reg.load(&bytes).unwrap();
    let before=reg.handles().live();
    for count in [128,1024]{
        assert_eq!(invoke(&mut reg,"RepeatedScalars",&[Value::I32(count)]).unwrap(),Value::I64(i64::from(count)*i64::from(count-1)));
        assert_eq!(reg.handles().live(),before,"bounded scalar sum handles at {count} iterations");
    }
    let sum=invoke(&mut reg,"MakeScalar",&[Value::I32(17),Value::I64(1)]).unwrap();
    assert_eq!(invoke(&mut reg,"ReadScalar",&[sum]).unwrap(),Value::I32(17));
    assert_eq!(invoke(&mut reg,"Borrowed",&[sum]).unwrap(),Value::I32(17));
    let Value::Ref(raw)=sum else{panic!("scalar sum handle")};assert!(reg.release_handle(raw));
    assert_eq!(reg.handles().live(),before,"returned scalar sum retained only until explicit host release");
    assert_eq!(invoke(&mut reg,"CopyAndContainer",&[]).unwrap(),Value::I32(5));
    let mut forged=base.clone();
    let code=forged.image.methods.iter().find(|m|m.name=="WrongCarrier").unwrap().code.unwrap().method as usize;
    forged.code.methods[code].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_OWNER_BIND).unwrap().imm=BUILTIN_SCALAR_SUM_BIND;
    let mut bad=HybridRegistry::new();bad.load(&forged.encode().unwrap()).unwrap();
    assert!(invoke(&mut bad,"WrongCarrier",&[]).is_err());
    let mut forged=base.clone();
    let code=forged.image.methods.iter().find(|m|m.name=="Borrowed").unwrap().code.unwrap().method as usize;
    forged.code.methods[code].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_SCALAR_SUM_BIND).unwrap().imm=BUILTIN_SCALAR_SUM_RELEASE;
    let mut bad=HybridRegistry::new();bad.load(&forged.encode().unwrap()).unwrap();
    let borrowed=invoke(&mut bad,"MakeScalar",&[Value::I32(22),Value::I64(1)]).unwrap();
    assert!(invoke(&mut bad,"Borrowed",&[borrowed]).is_err());
    assert_eq!(invoke(&mut bad,"ReadScalar",&[borrowed]).unwrap(),Value::I32(22),"forged borrowed release must not destroy the source");
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];let mut off=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while off<body.len(){let len=u32::from_le_bytes(body[off+1..off+5].try_into().unwrap())as usize;let end=off+37+len;if body[off]==36{marker=Some((off,end));}off=end;}
    let(start,end)=marker.expect("required scalar-sum owner marker");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);assert!(Lib2Image::decode(&missing).is_err());
}
#[test]
fn unsupported_generic_scalar_sum_container_is_not_silently_admitted(){
    let source="pub fn Probe(){const values:List<Option<int32>> = List.New();values.Push(Option.Some(1));}";
    assert!(build_sources("Main.wang",&[("Main.wang".into(),source.into())]).is_err());
}
#[test]
#[ignore="use exact old compiler artifact supplied by scoped compatibility runner"]
fn old_archive_scalar_sum_survives_unrelated_legacy_owner_cleanup(){
    let path=std::env::var_os("WANG_TEST_OLD_SCALAR_SUM_WBC").expect("explicit legacy archive");
    let archive=std::fs::read(path).unwrap();let mut reg=HybridRegistry::new();reg.load(&archive).unwrap();
    assert_eq!(invoke(&mut reg,"Legacy",&[]).unwrap(),Value::I32(7));
}
