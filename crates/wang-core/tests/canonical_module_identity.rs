use std::collections::{BTreeSet,HashMap};
use wang_core::{driver::{build_sources,build_sources_with_links,build_script}, manifest::{Manifest,ModulePolicy,Project},parser::ScriptInput,BufferHost,Vm};
fn build(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>>{
    build_sources("Main.wang",&[("Main.wang".into(),source.into())])
}
#[test]
fn lexical_duplicate_namespace_first_and_later_spans_once(){
    for (first,later) in [
        ("class Cell{value:int32;}","struct Cell{value:int32;}"),
        ("class Cell{value:int32;}","enum Cell{A=1}"),
        ("interface Cell{fn Read()->int32;}","class Cell{value:int32;}"),
        ("interface Cell{fn Read()->int32;}","enum Cell{A=1}"),
        ("class Cell{value:int32;}","class Cell{other:int32;}"),
    ]{
        let source=format!("{first}\n{later}\nfn main(){{}}");
        let diagnostics=build(&source).err().expect("must reject");
        let duplicates=diagnostics.iter().filter(|d|d.code.as_deref()==Some("E_DUPLICATE_TYPE")).collect::<Vec<_>>();
        assert_eq!(duplicates.len(),1,"{diagnostics:?}");
        let diagnostic=duplicates[0];
        assert_eq!(diagnostic.span.unwrap().start as usize,first.len()+1);
        assert!(diagnostic.notes.iter().any(|note|note.contains("Main.wang:1:1")&&note.contains("bytes 0..")),"{diagnostic:?}");
    }
    let diagnostics=build("package Example; fn main(){}").err().expect("must reject");
    assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_SOURCE_PACKAGE_DECLARATION")));
    assert!(build("class Cell{value:int32;} class CELL{value:int32;} fn package(){} fn main(){package();}").is_ok());
}
#[test]
fn qualified_same_short_types_are_distinct_without_global_uniqueness(){
    let left="pub class Cell{value:int32;}";
    let right="pub class Cell{value:int32;}";
    let source=r#"import "East.wang"; import "West.wang";
        fn Keep(value:East.Cell)->East.Cell{return value;}
        fn Other(value:West.Cell)->West.Cell{return value;}
        fn main(){const a=new East.Cell{value:3};const b=new West.Cell{value:4};AssertEq(Keep(a).value,3);AssertEq(Other(b).value,4);}
    "#;
    let project=build_sources("Main.wang",&[("Main.wang".into(),source.into()),("East.wang".into(),left.into()),("West.wang".into(),right.into())]).unwrap();
    let east=project.modules[project.entry].aliases["East"];let west=project.modules[project.entry].aliases["West"];assert_ne!(east,west);
    let mut vm=Vm::new(BufferHost::new());vm.load(project,false).unwrap();assert_eq!(vm.run().unwrap(),0);
    let source=r#"import "East.wang"; import "West.wang"; fn Wrong(value:East.Cell)->West.Cell{return value;} fn main(){}"#;
    let diagnostics=build_sources("Main.wang",&[("Main.wang".into(),source.into()),("East.wang".into(),left.into()),("West.wang".into(),right.into())]).err().expect("must reject");
    assert!(diagnostics.iter().any(|d|d.message.contains("expected `West.Cell")&&d.message.contains("found `East.Cell")&&d.message.contains("West.wang")&&d.message.contains("East.wang")),"{diagnostics:?}");
    let source=r#"import "East.wang"; import "West.wang"; fn Wrong(value:List<East.Cell>)->List<West.Cell>{return value;} fn main(){}"#;
    let diagnostics=build_sources("Main.wang",&[("Main.wang".into(),source.into()),("East.wang".into(),left.into()),("West.wang".into(),right.into())]).err().expect("must reject nested nominal mismatch");
    assert!(diagnostics.iter().any(|d|d.message.contains("List<West.Cell")&&d.message.contains("List<East.Cell")),"{diagnostics:?}");

}
#[test]
fn canonical_aliases_are_one_exact_nominal_module_and_retired_spelling_refuses(){
    let src="import IoStreams as Current; import IoStreams as Other; fn Same(value:Current.Handle)->Other.Handle{return value;} fn main(){}";
    let project=build(src).unwrap();
    let root=&project.modules[project.entry];
    assert_eq!(root.aliases["Current"],root.aliases["Other"]);
    assert_eq!(project.modules.iter().filter(|m|m.source.path.ends_with("IoStreams")).count(),1);
    let disk=policy_source(src,&[]).unwrap();
    let root=&disk.program.modules[disk.program.entry];
    assert_eq!(root.aliases["Current"],root.aliases["Other"]);
    assert!(disk.program.modules[root.aliases["Current"]].source.path.ends_with("IoStreams.wang"));
    assert!(build("import Iostreams; fn main(){}").is_err());
    let retired="import io as Legacy; fn main(){}";
    for diagnostics in [build(retired).err().unwrap(),policy_source(retired,&[]).err().unwrap()]{
        assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_LEGACY_MODULE_NAME")),"{diagnostics:?}");
    }

    for source in ["import IoStreams as streams; fn main(){}","import IoStreams as Io; fn main(){}"]{
        let diagnostics=build(source).err().expect("must reject");
        assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_MODULE_ALIAS_CASE")),"{diagnostics:?}");
    }
    // Explicit canonical source links cannot substitute another module's bytes.
    let sources=[("Main.wang".into(),"import IoStreams; fn main(){}".into()),("Other.wang".into(),"pub fn Make(){}".into())];
    let links=HashMap::from([(("Main.wang".into(),"IoStreams".into()),"Other.wang".into())]);
    let diagnostics=build_sources_with_links("Main.wang",&sources,&links).err().expect("must reject");
    assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_MODULE_NAME_RESERVED")));
}
fn policy_source(source:&str,allow:&[&str])->Result<wang_core::Build,Vec<wang_core::Diagnostic>>{
    let root=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest=Manifest::synthetic("policy","probe.wang");
    manifest.modules.allow=allow.iter().map(|name|(*name).to_owned()).collect();
    let project=Project{entry:root.join("probe.wang"),root,manifest,single_file:true};
    build_script(&project,None,source.into(),ScriptInput::None).map(|v|v.0)
}
#[test]
fn imported_module_authority_never_grants_native_namespace_or_reverse(){
    for (retired,canonical,intrinsic) in [("io","IoStreams","Io"),("fs","FileSystem","Fs"),("os","OperatingSystem","Os")]{
        let key=format!("package:{canonical}");
        let policy=ModulePolicy{allow:vec![key.clone()],..Default::default()};
        assert_eq!(policy.effective_allow(None),BTreeSet::from([key.clone()]));
        assert!(policy.is_allowed(canonical,None));assert!(!policy.is_allowed(intrinsic,None));
        let policy=ModulePolicy{allow:vec![intrinsic.into()],..Default::default()};
        assert!(policy.is_allowed(intrinsic,None));assert!(!policy.is_allowed(canonical,None));
        let policy=ModulePolicy{allow:vec![key.clone(),intrinsic.into()],deny:vec![retired.into()],..Default::default()};
        assert!(policy.validate_canonical().is_err());assert!(policy.effective_allow(None).is_empty());
        assert!(!policy.is_allowed(canonical,None));assert!(!policy.is_allowed(intrinsic,None));
        let policy=ModulePolicy{allow:vec![key.clone(),intrinsic.into()],deny:vec![intrinsic.into()],..Default::default()};
        assert!(policy.is_allowed(canonical,None));assert!(!policy.is_allowed(intrinsic,None));
    }
    let diagnostics=policy_source("fn main(){Io.Println(1);}",&["io"]).err().expect("must reject");
    assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_MODULE_POLICY_NAME")));
    let diagnostics=policy_source("import IoStreams; fn main(){}",&["Io"]).err().expect("must reject");
    assert!(diagnostics.iter().any(|d|d.code.as_deref()==Some("E_MODULE_DENIED")&&d.message.contains("IoStreams")));
}
#[test]
fn only_exact_nonowned_same_layout_sum_cast_is_admitted(){
    assert!(build("fn main(){const x:Option<int32> = Option.Some(1);const y=x as Option<int32>;AssertEq(Option.UnwrapOr(y,0),1);}").is_ok());
    assert!(build("fn main(){const x:Option<int32> = Option.Some(1);const y=x as Option<int64>;}").is_err());
}

#[test]
fn wbc_capability_metadata_uses_one_canonical_package_authority(){
    use wang_core::hybrid::{build::build_lib2_project,container::Lib2Image};
    let project=build(r#"import BigInt as Current; import BigInt as Other; pub fn Probe()->bool{return Current.compare("1",Other.add("0","1"))==0;} fn main(){}"#).unwrap();
    let(_,bytes,_)=build_lib2_project(project,"canonical-capability").unwrap();
    let mut image=Lib2Image::decode(&bytes).unwrap();
    assert_eq!(image.required_capabilities.iter().filter(|cap|cap.as_str()=="package:BigInt").count(),1);
    assert!(!image.required_capabilities.iter().any(|cap|cap=="bigint"||cap=="BigInt"));
    let allowed=image.required_capabilities.iter().cloned().collect::<BTreeSet<_>>();
    // Canonical image executes under exact raw package authority, never a
    // retired alias. The independent boundary fixture also reframes old bytes.
    let mut vm=Vm::new(BufferHost::new());vm.set_allowed_modules(Some(&allowed)).unwrap();vm.load_hybrid_module(&bytes).unwrap();
    let denied=allowed.into_iter().filter(|cap|cap!="package:BigInt").collect();
    let mut vm=Vm::new(BufferHost::new());vm.set_allowed_modules(Some(&denied)).unwrap();
    let error=vm.load_hybrid_module(&bytes).err().expect("package denied");
    assert!(error.message.contains("package:BigInt"));
    for cap in &mut image.required_capabilities{if cap=="package:BigInt"{*cap="bigint".into();}}
    assert!(image.encode().is_err());
}

#[test]
fn declared_external_canonical_aliases_remain_exact_and_legacy_refuses(){
    let sources=[
        ("Main.wang".into(),"import Tone as A; import OtherTone as B; fn main(){AssertEq(A.Probe(),B.Probe());}".into()),
        ("vendor/Lib.wang".into(),"pub fn Probe()->int32{return 7;}".into()),
    ];
    let links=HashMap::from([
        (("Main.wang".into(),"Tone".into()),"vendor/Lib.wang".into()),
        (("Main.wang".into(),"OtherTone".into()),"vendor/Lib.wang".into()),
    ]);
    let project=build_sources_with_links("Main.wang",&sources,&links).unwrap();
    let entry=&project.modules[project.entry];
    assert_eq!(entry.aliases["A"],entry.aliases["B"]);
    let mut vm=Vm::new(BufferHost::new());vm.load(project,false).unwrap();assert_eq!(vm.run().unwrap(),0);
    let retired=[("Main.wang".into(),"import Tone as a; fn main(){}".into()),("vendor/Lib.wang".into(),"pub fn Probe()->int32{return 7;}".into())];
    assert!(build_sources_with_links("Main.wang",&retired,&links).err().unwrap().iter().any(|d|d.code.as_deref()==Some("E_MODULE_ALIAS_CASE")));

}

#[test]
fn explicit_administrative_native_prune_does_not_turn_into_package_policy(){
    use std::collections::HashSet;
    let fresh=||wang_core::Build::from_checked(build("fn main(){}").unwrap(),std::path::PathBuf::new(),"probe","0.0.0");
    let mut raw=fresh();raw.prune_modules(&HashSet::from(["io".into()]));
    assert!(raw.pruned_modules.contains("io"));assert!(!raw.pruned_modules.contains("package:IoStreams"));
    assert!(raw.explicitly_prunes_module("Io"));assert!(!raw.explicitly_prunes_module("package:IoStreams"));
    let mut invalid=fresh();invalid.prune_modules(&HashSet::from(["package:io".into()]));
    assert!(invalid.pruned_modules.contains("package:io"));assert!(wang_core::manifest::validate_authority_key("package:io").is_err());
    let mut package=fresh();package.prune_modules(&HashSet::from(["package:IoStreams".into()]));
    assert_eq!(package.pruned_modules,BTreeSet::from(["package:IoStreams".into()]));
    assert!(!package.explicitly_prunes_module("Io"));assert!(package.explicitly_prunes_module("package:IoStreams"));
}
