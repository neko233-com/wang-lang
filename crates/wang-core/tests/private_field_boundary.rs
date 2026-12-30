use std::sync::Arc;
use wang_core::{driver::build_sources,BufferHost,CheckedProject,Diagnostic,Vm,Value};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};

const OWNER:&str=include_str!("../../../tests/fixtures/PrivateFieldBoundary/Owner.wang");
const MAIN:&str=r#"
import "Owner.wang" as Owner;
class Other { secret:int32; visible:int32; serial:int32; }
pub fn Probe()->int32 {
    const vault=Owner.Create(7);
    return vault.visible;
}
pub fn Mutate()->int32 {
    var vault=Owner.Create(7);
    vault.visible=11;
    vault.Change(8);
    const inspector=new Owner.Inspector {factor:1};
    return Owner.Read(vault)+inspector.Inspect(vault);
}
fn privateFieldName()->string {return "secret";}
fn privateClassName()->string {return "Vault";}
pub fn DynamicWrite()->int32 {
    var vault=Owner.Create(7);
    Assert(!Reflect.FieldSet(vault,privateFieldName(),99));
    return Owner.Read(vault);
}
pub fn DynamicConstruct()->bool {
    const object=Reflect.New(privateClassName());
    return Reflect.IsType(object,"Vault");
}
pub fn Lookalike()->int32 {
    const other=new Other {secret:99,visible:22,serial:44};
    return other.secret;
}
fn main(){}
"#;
fn checked(main:&str,owner:&str)->Result<Arc<CheckedProject>,Vec<Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),main.into()),("Owner.wang".into(),owner.into())])
}
#[test]
fn ordinary_module_private_field_boundary(){
    let p=checked(MAIN,OWNER).unwrap();
    let mut vm=Vm::new(BufferHost::default());
    vm.load(p.clone(),false).unwrap();
    assert!(matches!(vm.run_function(0,"Probe",vec![]).unwrap(),Value::Int(3)));
    assert!(matches!(vm.run_function(0,"Mutate",vec![]).unwrap(),Value::Int(34)));
    assert!(matches!(vm.run_function(0,"Lookalike",vec![]).unwrap(),Value::Int(99)));
    assert!(matches!(vm.run_function(0,"DynamicWrite",vec![]).unwrap(),Value::Int(24)));
    assert!(vm.run_function(0,"DynamicConstruct",vec![]).is_err());
    let (_,bytes,report)=build_lib2_project(p,"private-field-test").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(image.encode().unwrap(),bytes);
    let mut registry=HybridRegistry::new();
    registry.load(&bytes).unwrap();
    for (suffix,expected) in [(".Probe",3),(".Mutate",34),(".Lookalike",99),(".DynamicWrite",24)]{
        let name=registry.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
        assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I32(expected));
    }
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".DynamicConstruct")).unwrap();
    assert!(registry.call_export(&name,&[]).is_err());
}

#[test]
fn external_private_access_construction_and_reflection_rejected(){
    for fragment in [
        "const value=Owner.Create(7); Io.Println(value.secret);",
        "var value=Owner.Create(7); value.secret=99;",
        "const value=new Owner.Vault {secret:1,serial:2,visible:3}; Io.Println(value.visible);",
        r#"const value=Owner.Create(7); Reflect.FieldSet(value,"secret",99);"#,
        r#"const value=Reflect.New("Vault");"#,
    ]{
        let source=format!(r#"import "Owner.wang" as Owner;fn main(){{{fragment}}}"#);
        let error=checked(&source,OWNER).unwrap_err();
        assert!(error.iter().any(|d|d.message.contains("private")),"{fragment}: {error:?}");
    }
}

#[test]
fn forged_archive_field_dispatch_cannot_reach_private_slot(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN,OWNER).unwrap(),"private-field-forged").unwrap();
    let image=Lib2Image::decode(&bytes).unwrap();
    // Obtain field handles through real emitted instructions, avoiding raw
    // table-order assumptions. Owner module reads secret before serial.
    let owner_id=image.image.methods.iter().find(|m|m.name=="Read").unwrap().code.unwrap().method as usize;
    let private=image.code.methods[owner_id].code.iter().find(|i|i.op==Op::GetField).unwrap().imm;
    let lookalike_id=image.image.methods.iter().find(|m|m.name=="Lookalike").unwrap().code.unwrap().method as usize;
    let foreign=image.code.methods[lookalike_id].code.iter().find(|i|i.op==Op::GetField).unwrap().imm;
    for replacement in [private,foreign] {
        let mut forged=Lib2Image::decode(&bytes).unwrap();
        let caller=forged.image.methods.iter().find(|m|m.name=="Probe").unwrap().code.unwrap().method as usize;
        forged.code.methods[caller].code.iter_mut().find(|i|i.op==Op::GetField).unwrap().imm=replacement;
        let mut registry=HybridRegistry::new();
        let encoded=forged.encode().unwrap();
        if registry.load(&encoded).is_ok(){
            let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
            assert!(registry.call_export(&name,&[]).is_err(),"forged public field spelling or private field handle must fail closed");
        }
    }
}

#[test]
fn forged_private_class_program_module_and_required_section(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN,OWNER).unwrap(),"private-field-module-forged").unwrap();
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let method=forged.image.methods.iter().find(|m|m.name=="Probe").unwrap().handle.0;
    let program=forged.program.as_mut().unwrap();
    let owner=program.modules.iter().find(|m|m.name.ends_with("Owner.wang")).unwrap().id;
    program.functions.iter_mut().find(|f|f.id==method).unwrap().module=owner;
    // Not a trusted method-owner relocation; modified program table alone
    // must be refused by encode or loader.
    if let Ok(encoded)=forged.encode(){assert!(HybridRegistry::new().load(&encoded).is_err());}
    use sha2::{Digest,Sha256};
    let body=&bytes[..bytes.len()-32];
    let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    let mut marker=None;
    while offset<body.len(){
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;
        let end=offset+37+len;
        if body[offset]==22{marker=Some((offset,end));}
        offset=end;
    }
    let (start,end)=marker.expect("required private field provenance section22");
    let mut missing=body[..start].to_vec();
    missing.extend_from_slice(&body[end..]);
    let digest=Sha256::digest(&missing);
    missing.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&missing).is_err());
    let mut changed=body.to_vec();changed[end-1]^=1;
    let digest=Sha256::digest(&changed[start+37..end]);changed[start+5..start+37].copy_from_slice(&digest);
    let digest=Sha256::digest(&changed);changed.extend_from_slice(&digest);
    assert!(Lib2Image::decode(&changed).is_err());
}

#[test]
fn unsupported_private_fields_and_readonly_remain_rejected(){
    for source in [
        "struct Record {private value:int32;}fn main(){}",
        "class Generic<T> {private value:T;}fn main(){}",
        r#"@WangRecord("vault") class Persisted {private value:int32;}fn main(){}"#,
        "class Vault {private readonly serial:int32;}fn main(){var vault=new Vault {serial:1};vault.serial=2;}",
        "class Vault {private serial:int32;}var Global:Vault=new Vault {serial:1};fn main(){}",
    ]{
        assert!(checked(source,OWNER).is_err(),"{source}");
    }
    let legacy=checked("class Legacy {private:int32;lowercase:int32;}pub fn Probe()->int32{const v=new Legacy {private:3,lowercase:4};return v.private+v.lowercase;}fn main(){}",OWNER).unwrap();
    let (_,bytes,_)=build_lib2_project(legacy,"private-field-legacy").unwrap();
    let body=&bytes[..bytes.len()-32];let mut offset=16+u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;
    while offset<body.len(){
        assert_ne!(body[offset],22,"unrelated public archive must not carry private feature");
        let len=u32::from_le_bytes(body[offset+1..offset+5].try_into().unwrap()) as usize;offset+=37+len;
    }
    let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
    let name=registry.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
    assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I32(7));
}
#[test]
fn forged_external_private_set_and_constructor_are_refused(){
    let (_,bytes,_)=build_lib2_project(checked(MAIN,OWNER).unwrap(),"private-field-set-forged").unwrap();
    let image=Lib2Image::decode(&bytes).unwrap();
    let owner_id=image.image.methods.iter().find(|m|m.name=="Read").unwrap().code.unwrap().method as usize;
    let private=image.code.methods[owner_id].code.iter().find(|i|i.op==Op::GetField).unwrap().imm;
    let factory=image.image.methods.iter().find(|m|m.name=="Create").unwrap().code.unwrap().method as usize;
    let vault=image.code.methods[factory].code.iter().find(|i|i.op==Op::NewObj).unwrap().imm;
    for (name,op,replacement) in [("Mutate",Op::SetField,private),("Lookalike",Op::NewObj,vault)]{
        let mut forged=Lib2Image::decode(&bytes).unwrap();
        let method=forged.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method as usize;
        forged.code.methods[method].code.iter_mut().find(|i|i.op==op).unwrap().imm=replacement;
        let mut registry=HybridRegistry::new();
        if let Ok(bytes)=forged.encode(){if registry.load(&bytes).is_ok(){
            let export=registry.export_names().into_iter().find(|n|n.ends_with(&format!(".{name}"))).unwrap();
            assert!(registry.call_export(&export,&[]).is_err());
        }}
    }
}

#[test]
fn contextual_private_formatter_ast_and_public_symbol_contract(){
    use wang_core::{ast::Item,formatter::{format_source,validate_syntax},parser::parse_file,SourceFile};
    use std::path::{Path,PathBuf};
    let source="class Example {\nprivate secret:int32;\nprivate readonly serial:int32;\nprivate:int32;\nlegacy_lowercase:int32;\n}\nfn main(){const private=3; Io.Println(private);}\n";
    validate_syntax(Path::new("Example.wang"),source).unwrap();
    let formatted=format_source(source);
    assert!(formatted.changed);
    assert!(!format_source(&formatted.text).changed);
    validate_syntax(Path::new("Example.wang"),&formatted.text).unwrap();
    let (ast,errors)=parse_file(SourceFile::new(PathBuf::from("Example.wang"),formatted.text));
    assert!(errors.is_empty(),"{errors:?}");
    let Item::Struct(class)=&ast.items[0] else{panic!("expected class declaration");};
    assert_eq!(class.fields.iter().map(|f|(f.name.as_str(),f.is_private,f.readonly)).collect::<Vec<_>>(),
        [("secret",true,false),("serial",true,true),("private",false,false),("legacy_lowercase",false,false)]);
    let source=r#"@WangSymbol(id="owner") pub class Owner {
        @WangSymbol(id="secret") private secret:int32;
    }fn main(){}"#;
    let issues=checked(source,OWNER).unwrap_err();
    assert!(issues.iter().any(|d|d.message.contains("requires a public member")),"{issues:?}");
}

#[test]
fn forged_reflection_constructor_table_cannot_rename_private_class(){
    use wang_core::hybrid::{bytecode::PoolConst,program::ProgramConst};
    let (_,bytes,_)=build_lib2_project(checked(MAIN,OWNER).unwrap(),"private-reflect-table-forged").unwrap();
    let mut forged=Lib2Image::decode(&bytes).unwrap();
    let get_name=forged.image.methods.iter().find(|m|m.name=="privateClassName").unwrap().code.unwrap().method as usize;
    let construct=forged.image.methods.iter().find(|m|m.name=="DynamicConstruct").unwrap().code.unwrap().method as usize;
    let name=forged.code.methods[get_name].pool.iter_mut().find_map(|constant|match constant{PoolConst::Str(name) if name=="Vault"=>Some(name),_=>None}).unwrap();
    *name="Alias".into();
    let table=forged.code.methods[construct].pool.iter_mut().find_map(|constant|match constant{PoolConst::Str(text) if text.contains("\"classes\"")=>Some(text),_=>None}).unwrap();
    let original=table.clone();
    let mut json:serde_json::Value=serde_json::from_str(table).unwrap();
    json["classes"]["Alias"]=serde_json::json!({"ok":true,"name":"Vault","key":"m1::Vault","fields":[["secret","signed"],["serial","signed"],["visible","signed"]]});
    *table=serde_json::to_string(&json).unwrap();
    let updated=table.clone();
    for constant in &mut forged.program.as_mut().unwrap().constants{
        if let ProgramConst::String(text)=constant{
            if *text==original{*text=updated.clone();}
        }
    }
    forged.program.as_mut().unwrap().constants.push(ProgramConst::String("Alias".into()));
    let encoded=forged.encode().unwrap();
    let mut registry=HybridRegistry::new();
    registry.load(&encoded).unwrap();
    let export=registry.export_names().into_iter().find(|n|n.ends_with(".DynamicConstruct")).unwrap();
    let error=registry.call_export(&export,&[]).unwrap_err().to_string();
    assert!(error.contains("PRIVATE_FIELD_SCOPE"),"{error}");
}
