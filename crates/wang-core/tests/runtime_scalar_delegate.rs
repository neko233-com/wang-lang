use wang_core::{driver::build_sources,BufferHost,Vm,Value};
fn check(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),source.into())])}
#[test]
fn source_runtime_named_scalar_delegates_really_select_copy_and_call(){
    let source=r#"fn Add(a:int32,b:int32)->int32{return a+b;} fn Sub(a:int32,b:int32)->int32{return a-b;}
    fn Pick(which:bool)->int32{var selector=Add;if (which){selector=Sub;}const copy=selector;selector=Add;return selector(10,3)*100+copy(10,3);}
    fn main(){}"#;
    let mut vm=Vm::new(BufferHost::default());vm.load(check(source).unwrap(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Pick",vec![Value::Bool(false)]).unwrap(),Value::Int(1313)));
    assert!(matches!(vm.run_function(0,"Pick",vec![Value::Bool(true)]).unwrap(),Value::Int(1307)));
}
#[test]
fn runtime_delegate_rejects_wrong_signature_escape_and_unsupported_targets(){
    let prefix="fn Add(x:int32)->int32{return x+1;} fn Wide(x:int64)->int64{return x;} fn StringEcho(x:string)->string{return x;} ";
    let cases=[
        ("fn main(){var selected=Add;selected=Wide;}","E_DELEGATE_SIGNATURE"),
        ("fn main(){var selected=Add;var erased:Any=selected;}","E_DELEGATE_ESCAPE"),
        ("fn Escapes()->Any{var selected=Add;return selected;} fn main(){}","E_DELEGATE_ESCAPE"),
        ("fn main(){var selected=StringEcho;}","E_DELEGATE_SIGNATURE"),
        ("async fn Work(){var selected=Add;selected(1);} fn main(){}","E_DELEGATE_CONTEXT"),
        ("@NoAlloc fn Work(){var selected=Add;selected(1);} fn main(){}","E_DELEGATE_CONTEXT"),
        ("fn main(){var selected=Add;selected(1,2);}","E_DELEGATE_SIGNATURE"),
    ];
    for (body,code) in cases{let source=format!("{prefix}{body}");let diagnostics=check(&source).unwrap_err();assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some(code)),"{source}\n{diagnostics:?}");}
}

#[test]
fn actual_wbc_runtime_delegate_dispatch_and_malformed_op_refusal(){
    use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
    let source=r#"fn Add(a:int32,b:int32)->int32{return a+b;} fn Sub(a:int32,b:int32)->int32{return a-b;}
    pub fn Pick(which:bool)->int32{var selector=Add;if (which){selector=Sub;}const copy=selector;selector=Add;return selector(10,3)*100+copy(10,3);}
    fn main(){}"#;let project=check(source).unwrap();let (_,bytes,report)=build_lib2_project(project,"runtime-delegate").unwrap();assert!(report.aot_only.iter().all(|item|item.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert!(image.code.methods.iter().flat_map(|method|method.code.iter()).any(|ins|ins.op==Op::MakeDelegate));assert!(image.code.methods.iter().flat_map(|method|method.code.iter()).any(|ins|ins.op==Op::CallDelegate));assert!(!image.code.methods.iter().flat_map(|method|method.code.iter()).any(|ins|ins.op==Op::CallIndirect));
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();let name=registry.export_names().into_iter().find(|n|n.ends_with(".Pick")).unwrap();
    assert_eq!(registry.call_export(&name,&[BcValue::I64(0)]).unwrap(),BcValue::I32(1313));assert_eq!(registry.call_export(&name,&[BcValue::I64(1)]).unwrap(),BcValue::I32(1307));
    let baseline=registry.handle_count();for _ in 0..64{assert_eq!(registry.call_export(&name,&[BcValue::I64(1)]).unwrap(),BcValue::I32(1307));}assert_eq!(registry.handle_count(),baseline);
    let mut malformed=image.clone();malformed.code.methods.iter_mut().flat_map(|method|method.code.iter_mut()).find(|ins|ins.op==Op::CallDelegate).unwrap().imm|=1<<31;
    let invalid=malformed.encode().unwrap();assert!(registry.load(&invalid).is_err());assert_eq!(registry.handle_count(),baseline);assert_eq!(registry.call_export(&name,&[BcValue::I64(0)]).unwrap(),BcValue::I32(1313));
    let mut malformed=image;malformed.code.methods.iter_mut().flat_map(|method|method.code.iter_mut()).find(|ins|ins.op==Op::MakeDelegate).unwrap().imm=u32::MAX;assert!(registry.load(&malformed.encode().unwrap()).is_err());
    registry.load(&bytes).unwrap();registry.drain_archived();assert_eq!(registry.handle_count(),0);assert_eq!(registry.call_export(&name,&[BcValue::I64(1)]).unwrap(),BcValue::I32(1307));
}

#[test]
fn forged_delegate_narrow_argument_and_result_words_reject_after_valid_register_load(){
    use wang_core::hybrid::{build::build_lib2_project,bytecode::{Instruction,Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
    use wang_core::ir::delegate::DelegateScalar;
    assert_eq!(DelegateScalar::Bool.canonical_word(BcValue::I64(2)),None);
    assert_eq!(DelegateScalar::U8.canonical_word(BcValue::I32(-1)),None);
    assert_eq!(DelegateScalar::U16.canonical_word(BcValue::I32(65536)),None);
    assert_eq!(DelegateScalar::I16.canonical_word(BcValue::I32(32768)),None);
    assert_eq!(DelegateScalar::F32.canonical_word(BcValue::F64(1.0+f64::EPSILON)),None);
    assert!(DelegateScalar::F32.canonical_word(BcValue::F64(-0.0)).is_some());assert!(DelegateScalar::F32.canonical_word(BcValue::F64(f64::from(f32::NAN))).is_some());
    let project=check("fn Echo(value:int8)->int8{return value;} pub fn Probe()->int8{var selected=Echo;return selected(7);} fn main(){}").unwrap();
    let (_,bytes,_)=build_lib2_project(project,"delegate-narrow").unwrap();let base=Lib2Image::decode(&bytes).unwrap();
    let mut good=HybridRegistry::new();good.load(&bytes).unwrap();let name=good.export_names().into_iter().find(|name|name.ends_with(".Probe")).unwrap();assert_eq!(good.call_export(&name,&[]).unwrap(),BcValue::I32(7));
    let mut forged=base.clone();let code=forged.code.methods.iter_mut().find(|method|method.code.iter().any(|ins|ins.op==Op::CallDelegate)).unwrap();let pc=code.code.iter().position(|ins|ins.op==Op::CallDelegate).unwrap();let base_reg=code.code[pc].imm as u8;assert_eq!(code.code[pc-1].op,Op::Mov);assert_eq!(code.code[pc-1].a,base_reg);code.code[pc-1]=Instruction::new(Op::Const32,base_reg,0,0,256);
    let mut hostile=HybridRegistry::new();hostile.load(&forged.encode().unwrap()).unwrap();let err=hostile.call_export(&name,&[]).unwrap_err().to_string();assert!(err.contains("noncanonical scalar argument"),"{err}");
    let mut forged=base;let target=forged.image.methods.iter().find(|method|method.name=="Echo").unwrap().code.unwrap().method as usize;let code=&mut forged.code.methods[target];let pc=code.code.iter().position(|ins|ins.op==Op::Ret).unwrap();assert!(pc>0&&!code.code[pc-1].op.is_safepoint());let ret=code.code[pc].a;code.code[pc-1]=Instruction::new(Op::Const32,ret,0,0,256);
    let mut hostile=HybridRegistry::new();hostile.load(&forged.encode().unwrap()).unwrap();let err=hostile.call_export(&name,&[]).unwrap_err().to_string();assert!(err.contains("noncanonical scalar result"),"{err}");
}
