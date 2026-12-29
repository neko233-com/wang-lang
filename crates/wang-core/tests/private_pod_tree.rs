use std::path::PathBuf;
use wang_core::{driver::build_sources,parser::parse_file,source::SourceFile,ast::Item,formatter::format_source};
use wang_core::hybrid::{build::build_lib2_project,bytecode::{Op,Value as BcValue},container::Lib2Image,vm::HybridRegistry};
fn checked(src:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{build_sources("Main.wang",&[("Main.wang".into(),src.into())])}
const TYPES:&str="private struct Coord{x:int64;y:float32;} private struct Pose{tag:int32;pos:Coord;flags:uint32;} ";
const FORGE:&str=r#"
private struct Coord{x:int64;y:float32;}
private struct OtherCoord{x:int64;y:float32;}
private struct OtherPose{tag:int32;pos:OtherCoord;flags:uint32;}
private struct Pose{tag:int32;pos:Coord;flags:uint32;}
fn make()->Pose{
    const wrong=new OtherCoord{x:123,y:7.0};
    const good=new Coord{x:9,y:-0.0};
    return new Pose{tag:3,pos:good,flags:4294967295};
}
pub fn Probe()->int64{return make().pos.x;}
fn main(){}
"#;
#[test]
fn private_struct_contextual_visibility_and_formatter(){
    let src="struct PublicCoord{x:int32;} private struct Coord{x:int32;} fn main(){const private=1;AssertEq(private,1);}";
    let formatted=format_source(src);let(ast,errors)=parse_file(SourceFile::new(PathBuf::from("Main.wang"),formatted.text.clone()));
    assert!(errors.is_empty(),"{errors:?}");assert!(formatted.text.contains("private struct Coord"));
    let structs=ast.items.iter().filter_map(|i|if let Item::Struct(s)=i{Some(s)}else{None}).collect::<Vec<_>>();
    assert!(structs[0].is_pub&&!structs[0].is_private);
    assert!(!structs[1].is_pub&&structs[1].is_private);
    let (_,errors)=parse_file(SourceFile::new("Bad.wang","pub private struct Clash{x:int32;}"));
    assert!(!errors.is_empty());
}
#[test]
fn nested_layout_scope_and_bounds(){
    let p=checked(&format!("{TYPES}fn main(){{}}")).unwrap();
    let l=p.value_layout("m0::Pose").unwrap();assert_eq!((l.size,l.align),(32,8));assert_eq!(l.fields.iter().map(|f|(f.offset,f.size)).collect::<Vec<_>>(),[(0,4),(8,16),(24,4)]);
    assert!(p.is_private_pod_tree("m0::Pose")&&p.is_private_pod_tree("m0::Coord"));
    for tail in [
        "pub fn Export(v:Coord)->Coord{return v;}fn main(){}",
        "var Global:Coord;fn main(){}",
        "class Holder{v:Coord;}fn main(){}",
        "fn main(){const list:List<Coord> = List.New();}",
        "private struct Over{pose:Pose;extra:int32;}fn main(){}",
        "private struct Other{v:Coord;}fn main(){}",
        "async fn worker(){const c=new Coord{x:1,y:2.0};AssertEq(c.x,1);}fn main(){}",
    ]{assert!(checked(&format!("{TYPES}{tail}")).is_err(),"{tail}");}
    for src in [
        "struct Coord{x:int64;y:float32;}private struct Pose{tag:int32;pos:Coord;flags:uint32;}fn main(){}",
        "private struct Cycle{x:Cycle;}fn main(){}",
        "private struct Node{value:int64;}private struct Bad{a:[Node;4];tag:int32;}fn main(){}",
    ]{assert!(checked(src).is_err(),"{src}");}
}
fn invoke(reg:&mut HybridRegistry)->Result<BcValue,wang_core::hybrid::vm::VmModuleError>{let name=reg.export_names().into_iter().find(|s|s.ends_with(".Probe")).unwrap();reg.call_export(&name,&[])}
#[test]
fn actual_pod_tree_archive_wrong_nominal_and_uninitialized_rejected(){
    let (_,bytes,report)=build_lib2_project(checked(FORGE).unwrap(),"private-pod-tree").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let image=Lib2Image::decode(&bytes).unwrap();assert_eq!(image.encode().unwrap(),bytes);
    let mut clean=HybridRegistry::new();clean.load(&bytes).unwrap();let n=clean.handle_count();
    for _ in 0..64{assert_eq!(invoke(&mut clean).unwrap(),BcValue::I64(9));}
    assert_eq!(clean.handle_count(),n);
    let child=image.image.types.iter().find(|t|t.name=="Coord").unwrap().id;
    let other=image.image.types.iter().find(|t|t.name=="OtherCoord").unwrap().id;
    let parent=image.image.types.iter().find(|t|t.name=="Pose").unwrap().id;
    let idx=image.image.methods.iter().find(|m|m.name=="make").unwrap().code.unwrap().method as usize;
    let code=&image.code.methods[idx].code;
    let reg=|id:u32|code.iter().find(|i|i.op==Op::NewObj&&i.imm==id).unwrap().a;
    let (_good,bad,outer)=(reg(child.0),reg(other.0),reg(parent.0));
    let field=image.image.types.iter().flat_map(|t|t.fields.iter().map(move |f|(t.id,f))).enumerate().find(|(_, (owner,f))|*owner==parent&&f.name=="pos").unwrap().0 as u32;
    let store=code.iter().position(|i|i.op==Op::SetField&&i.a==outer&&i.imm==field).expect("exact child initializer field");
    let mut forged=image.clone();forged.code.methods[idx].code[store].b=bad;
    let mut registry=HybridRegistry::new();registry.load(&forged.encode().unwrap()).unwrap();assert!(invoke(&mut registry).unwrap_err().to_string().contains("E_POD_TREE"));
    let mut missing_init=image.clone();missing_init.code.methods[idx].code[store].op=Op::Nop;
    let mut registry=HybridRegistry::new();registry.load(&missing_init.encode().unwrap()).unwrap();assert!(invoke(&mut registry).unwrap_err().to_string().contains("unsealed"));
    use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let mut at=16+u32::from_le_bytes(body[12..16].try_into().unwrap())as usize;let mut marker=None;
    while at<body.len(){let len=u32::from_le_bytes(body[at+1..at+5].try_into().unwrap())as usize;let end=at+37+len;if body[at]==33{marker=Some((at,end));}at=end;}
    let(start,end)=marker.expect("required section33");
    let mut missing=body[..start].to_vec();missing.extend_from_slice(&body[end..]);let h=Sha256::digest(&missing);missing.extend_from_slice(&h);assert!(Lib2Image::decode(&missing).is_err());
    let mut wrong=body.to_vec();wrong[end-1]^=1;let h=Sha256::digest(&wrong[start+37..end]);wrong[start+5..start+37].copy_from_slice(&h);let h=Sha256::digest(&wrong);wrong.extend_from_slice(&h);assert!(Lib2Image::decode(&wrong).is_err());
}
