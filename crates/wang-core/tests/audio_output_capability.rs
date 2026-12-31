use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Op,BUILTIN_AUDIO_OUTPUT_DEFAULT_AVAILABILITY},container::{Lib2Error,Lib2Image}}};

fn check(source:&str)->Result<std::sync::Arc<wang_core::CheckedProject>,Vec<wang_core::Diagnostic>> {
    build_sources("Main.wang",&[("Main.wang".into(),source.into())])
}

#[test]
fn audio_output_capability_exact_carrier_and_forged_missing_sys_refusal() {
    for source in [
        "fn bad(x:int64){Sys.AudioOutputDefaultAvailability(x);} fn main(){}",
        "fn bad(x:uint32){Sys.AudioOutputDefaultAvailability(x);} fn main(){}",
        "fn bad(x:string){Sys.AudioOutputDefaultAvailability(x);} fn main(){}",
        "fn main(){Sys.AudioOutputDefaultAvailability();}",
        "fn main(){Sys.AudioOutputDefaultAvailability(1,2);}",
    ] {assert!(check(source).is_err(),"{source}");}
    let source="pub fn Probe()->bool{return Result.ErrorOr(Sys.AudioOutputDefaultAvailability(1),\"\")==\"Unsupported\";} fn main(){}";
    let (_,bytes,report)=build_lib2_project(check(source).unwrap(),"audio-output-capability").unwrap();
    assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
    let mut image=Lib2Image::decode(&bytes).unwrap();
    assert!(image.required_capabilities.iter().any(|x|x=="Sys"));
    assert!(image.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_AUDIO_OUTPUT_DEFAULT_AVAILABILITY));
    image.required_capabilities.retain(|x| x!="Sys");
    // The encoder rehashes the hostile container. A valid digest is not authority.
    let forged=image.encode().unwrap();
    assert!(matches!(Lib2Image::decode(&forged),Err(Lib2Error::InvalidCapabilities(_))));
}
