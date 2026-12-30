use std::{collections::BTreeSet,path::Path};
use sha2::{Digest,Sha256};
use wang_core::{driver::build_sources,manifest::{Manifest,ModulePolicy,ModuleProfile,validate_authority_key},hybrid::{Lib2Image,Lib2Error,build::build_lib2_project,vm::LoadedLib},BufferHost,Vm};

#[test]
fn every_raw_policy_scope_is_canonical_and_native_authority_is_distinct(){
    for key in ["SomeExternal","Io","Fs","Os","Json","List","Ffi","NativePointer","package:IoStreams","package:FileSystem","package:OperatingSystem","package:TimerWheel"] {
        assert!(validate_authority_key(key).is_ok(),"{key}");
    }
    for key in ["io","fs","os","json","unknown","External_Module","IoStreams","FileSystem","OperatingSystem","package:io","package:fs","package:os","TimerWheel","package:timerwheel","package:Unknown"]{
        assert!(validate_authority_key(key).is_err(),"{key}");
    }
    assert!(!ModulePolicy::default().is_allowed("lowerExternal",None));
    let mut p=ModulePolicy{allow:vec!["package:IoStreams".into(),"Fs".into()],..Default::default()};
    assert!(p.is_allowed("IoStreams",None));assert!(!p.is_allowed("Io",None));
    assert!(p.is_allowed("Fs",None));assert!(!p.is_allowed("FileSystem",None));
    p.profiles.insert("Unselected".into(),ModuleProfile{deny:vec!["fs".into()],..Default::default()});
    assert!(p.validate_canonical().is_err());assert!(!p.is_allowed("IoStreams",None));
    assert!(p.effective_allow(None).is_empty());
    assert!(Manifest::parse(Path::new("wang.toml"),"[package]\nname='scope'\nentry='Main.wang'\n[modules.profiles.unselected]\ndeny=['io']\n").is_err());
}

// Construct the exact old wire form independently: new encoder refuses
// retired tokens, so do not use it to manufacture a supposedly legacy image.
// This is a synthetic unsigned container integrity fixture, not a signature.
fn replace_section(bytes:&[u8],tag:u8,payload:&[u8])->Vec<u8>{
    assert_eq!(&bytes[..8],b"WANGWBC1");
    let end=bytes.len()-32;
    let target_len=u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut at=16+target_len;let mut out=bytes[..at].to_vec();let mut found=false;
    while at<end{
        let section_tag=bytes[at];let n=u32::from_le_bytes(bytes[at+1..at+5].try_into().unwrap()) as usize;
        let next=at+37+n;
        assert!(next<=end);
        if section_tag==tag{
            assert!(!found);found=true;out.push(tag);out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&Sha256::digest(payload));out.extend_from_slice(payload);
        }else{out.extend_from_slice(&bytes[at..next]);}
        at=next;
    }
    assert_eq!(at,end);
    if !found {
        out.push(tag);out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&Sha256::digest(payload));out.extend_from_slice(payload);
    }
    let digest=Sha256::digest(&out);out.extend_from_slice(&digest);out
}

#[test]
fn normal_archive_intake_refuses_old_tokens_even_with_open_host(){
    let project=build_sources("Main.wang",&[("Main.wang".into(),"import BigInt; pub fn Probe()->int32{return 7;} fn main(){}".into())]).unwrap();
    let (_,bytes,_)=build_lib2_project(project,"canonical-policy").unwrap();
    let valid=Lib2Image::decode(&bytes).unwrap();
    assert!(valid.required_capabilities.iter().any(|key|key=="package:BigInt"));
    let mut modified=valid.clone();
    for cap in &mut modified.required_capabilities{if cap=="package:BigInt"{*cap="bigint".into();}}
    assert!(matches!(modified.encode(),Err(Lib2Error::InvalidCapabilities(_))));
    assert!(LoadedLib::from_image(modified.clone()).is_err());
    let mut cap=Vec::new();cap.extend_from_slice(&(modified.required_capabilities.len() as u32).to_le_bytes());
    for key in &modified.required_capabilities{cap.extend_from_slice(&(key.len() as u32).to_le_bytes());cap.extend_from_slice(key.as_bytes());}
    let old=replace_section(&bytes,9,&cap);
    assert!(matches!(Lib2Image::decode(&old),Err(Lib2Error::InvalidCapabilities(_))));
    let mut vm=Vm::new(BufferHost::new());assert!(vm.load_hybrid_module(&old).is_err());
    let policy=br#"{"allow":[],"deny":[],"profiles":{"unselected":{"allow":[],"deny":["bigint"]}}}"#;
    let old_policy=replace_section(&bytes,10,policy);
    assert!(matches!(Lib2Image::decode(&old_policy),Err(Lib2Error::InvalidPolicy(_))));
    assert!(vm.load_hybrid_module(&old_policy).is_err());
    assert!(vm.set_allowed_modules(Some(&BTreeSet::from(["bigint".to_owned()]))).is_err());
    assert!(vm.load_hybrid_module(&bytes).is_err());
    vm.set_allowed_modules(None).unwrap();
    vm.load_hybrid_module(&bytes).unwrap();
}

#[test]
fn declared_retired_or_noncanonical_dependency_refuses_before_acquisition() {
    use wang_core::manifest::{Dependency,Project,resolve_all,resolve_dependency_locked,install_git_member_source};
    for (name,code) in [("bigint","E_LEGACY_MODULE_NAME"),("BigInt","E_MODULE_NAME_RESERVED"),("local_dep","E_MODULE_ALIAS_CASE"),("Io","E_MODULE_ALIAS_CASE")] {
        let text=format!("[package]\nname='scope'\nentry='Main.wang'\n[dependencies]\n{name}={{path='never-exists'}}\n");
        let error=Manifest::parse(Path::new("wang.toml"),&text).err().unwrap();
        assert!(error.contains(code),"{name}: {error}");
        let dep=Dependency{path:Some("never-exists".into()),..Dependency::default()};
        let root=std::path::PathBuf::from("never-exists");
        let mut manifest=Manifest::synthetic("Scope","Main.wang");
        manifest.dependencies.insert(name.into(),dep.clone());
        let project=Project{entry:root.join("Main.wang"),root:root.clone(),manifest,single_file:false};
        assert!(resolve_all(&project,true).err().unwrap().contains(code));
        assert!(resolve_dependency_locked(&root,name,&dep,true).err().unwrap().contains(code));
        assert!(install_git_member_source(&project,name,&"a".repeat(40)).err().unwrap().contains(code));
    }
    assert!(Manifest::parse(Path::new("wang.toml"),"[package]\nname='scope'\nentry='Main.wang'\n[dependencies]\nExternalBigInt={path='never-exists'}\n").is_ok());
}

#[test]
fn rejected_raw_reload_policy_cannot_replace_open_generation() {
    use std::sync::Arc;
    let old=build_sources("Main.wang",&[("Main.wang".into(),"fn main(){Io.Println(7);}".into())]).unwrap();
    let candidate=build_sources("Main.wang",&[("Main.wang".into(),"fn main(){Io.Println(9);}".into())]).unwrap();
    let mut vm=Vm::new(BufferHost::new());vm.load(old.clone(),false).unwrap();
    Vm::<BufferHost>::publish_source_reload(&vm.reload_slot(),candidate,Some(BTreeSet::from(["io".to_owned()])));
    assert_eq!(vm.run().unwrap(),0);assert!(Arc::ptr_eq(vm.project().unwrap(),&old));
    assert_eq!(vm.reload_count,0);assert_eq!(vm.host().take_out(),"7\n");
}
