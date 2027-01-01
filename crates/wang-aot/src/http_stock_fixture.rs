//! Private libtest-only HTTP provider qualification. Never enabled by CLI or normal compiler.
use super::*;
use object::{Object,ObjectSymbol};
use sha2::{Digest,Sha256};
pub(super) const IMPORT:&str="wang_http_fetch_h1_checked";
const TARGET:&str="x86_64-unknown-linux-musl";
impl AotCompiler<'_> {
    pub(super) fn private_http_fixture_call(&mut self,builder:&mut FunctionBuilder,state:&mut FnState,call_site:&Expr,args:&[Expr])->Result<Value,String>{
        if !self.private_http_fixture || !self.stock_no_external_ffi || !targets::is_stock_linux(self.module.isa().triple()) || self.module.isa().triple().to_string()!=TARGET {
            return Err("private HTTP fixture requires exact CWANG=0 Linux x64 musl".into());
        }
        if args.len()!=2 || self.expr_type(args[0].id)?!=Type::Str || self.expr_type(call_site.id)?!=Type::Json {
            return Err("private HTTP fixture checked signature mismatch".into());
        }
        let url=literal_string(&args[0]).ok_or("private HTTP fixture requires literal URL")?;
        let plan=self.program.resolutions.get(args[1].id as usize).and_then(|r|Call::lower(&args[1],r)).ok_or("private HTTP fixture requires exact Json.Parse")?;
        if !matches!(plan.target,CallTarget::Builtin("Json.Parse")) {return Err("private HTTP fixture requires exact Json.Parse".into());}
        let operands:Vec<_>=plan.operands().collect();
        let [one]=operands.as_slice() else{return Err("private HTTP fixture option arity".into());};
        let raw=literal_string(one).ok_or("private HTTP fixture requires literal options")?;
        let opts:serde_json::Value=serde_json::from_str(&raw).map_err(|_|"private HTTP fixture JSON")?;
        let map=opts.as_object().ok_or("private HTTP fixture object")?;
        if serde_json::to_string(&opts).map_err(|_|"private HTTP fixture JSON")?!=raw ||
           map.len()!=5 || opts["privateFixture"]!="wang-http-stock-local-v1" {return Err("private HTTP fixture exact option shape".into());}
        let port=opts["port"].as_u64().filter(|p|(1..=65535).contains(p)).ok_or("private HTTP fixture port")?;
        let timeout=opts["timeoutMs"].as_u64().filter(|n|(1..=60000).contains(n)).ok_or("private HTTP fixture timeout")?;
        let limit=opts["maxResponseBytes"].as_u64().filter(|n|(1..=4194304).contains(n)).ok_or("private HTTP fixture limit")?;
        let ca=opts["caDerHex"].as_str().filter(|s|s.len()<=32768&&s.len()%2==0&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))).ok_or("private HTTP fixture DER hex")?;
        let expected=format!("{}://127.0.0.1:{port}/binary",if ca.is_empty(){"http"}else{"https"});
        if url!=expected {return Err("private HTTP fixture local endpoint mismatch".into());}
        let url_value=self.make_string(builder,url.as_bytes())?;
        let ca_value=self.make_string(builder,ca.as_bytes())?;
        let port=builder.ins().iconst(types::I64,port as i64);
        let timeout=builder.ins().iconst(types::I64,timeout as i64);
        let limit=builder.ins().iconst(types::I64,limit as i64);
        let entry=self.hosted_import(IMPORT,&[types::I64;5],&[types::I64])?;
        let result=self.call_runtime(builder,entry,&[url_value,port,ca_value,timeout,limit]).ok_or("private HTTP fixture result missing")?;
        self.free_rt(builder,ca_value);self.free_rt(builder,url_value);
        Ok(result)
    }
}
fn digest(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn program(port:u64,ca:&str)->String{
    let opts=serde_json::json!({"privateFixture":"wang-http-stock-local-v1","port":port,"caDerHex":ca,"timeoutMs":2000,"maxResponseBytes":1024});
    let url=format!("{}://127.0.0.1:{port}/binary",if ca.is_empty(){"http"}else{"https"});
    let opts=serde_json::to_string(&opts).unwrap();
    assert!(!opts.contains("\"#"));
    format!("fn main(){{const r=Net.HttpFetch({},Json.Parse(r#\"{}\"#));Io.Println(Json.Stringify(r));}}",serde_json::to_string(&url).unwrap(),opts)
}
fn mark(stage:&str){println!("WANG_HTTP_FIXTURE_STAGE {stage}");}
fn diagnostic(stage:&str,err:&str){
    let safe=err.len()<=120&&!err.is_empty()&&err.bytes().all(|b|b.is_ascii_alphanumeric()||b" ._+:-".contains(&b));
    if safe{println!("WANG_HTTP_FIXTURE_DIAG {stage} {}",err);}
    else{println!("WANG_HTTP_FIXTURE_DIAG {stage} detail-sha256-{}",digest(err.as_bytes()));}
}
fn compile(source:&str,stock:bool,enabled:bool,target:&str,phase:&str)->Result<Vec<u8>,String>{
    mark(&format!("{phase}-source-check"));
    let checked=wang_core::driver::build_sources("main.wang",&[("main.wang".into(),source.into())]).unwrap_or_else(|ds|{
        for d in ds.iter().take(8){
            let code=d.code.as_deref().unwrap_or("no-code");
            if code.len()<=64&&code.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){diagnostic(&format!("{phase}-source-check"),code);}
            diagnostic(&format!("{phase}-source-check"),&d.message);
        }
        panic!("private HTTP fixture source check failed")
    });
    mark(&format!("{phase}-source-checked"));
    let build=Build::from_checked(checked,PathBuf::new(),"registers","0.1.0");
    mark(&format!("{phase}-compiler-init"));
    let mut compiler=AotCompiler::new(&build,false,Some(target),Vec::new(),false).map_err(|e|{diagnostic(&format!("{phase}-compiler-init"),&e);e})?;
    compiler.stock_no_external_ffi=stock;compiler.private_http_fixture=enabled;
    mark(&format!("{phase}-lower"));
    let obj=compiler.compile().map_err(|e|{diagnostic(&format!("{phase}-lower"),&e);e})?.0;
    mark(&format!("{phase}-lowered"));
    Ok(obj)
}
#[test]
fn private_http_typed_stock_fixture(){
    mark("entry");
    assert_eq!(std::env::var("CWANG").as_deref(),Ok("0"));
    mark("cwang0");
    let root=std::path::PathBuf::from(std::env::var("WANG_PRIVATE_HTTP_FIXTURE_ROOT").expect("owned fixture root"));
    assert!(root.is_absolute()&&root.is_dir()&&!root.is_symlink());
    mark("root-ready");
    let read=|n:&str,cap:u64|{let p=root.join(n);let m=std::fs::symlink_metadata(&p).unwrap();assert!(m.file_type().is_file()&&m.len()>0&&m.len()<=cap);std::fs::read(p).unwrap()};
    let template=read("template.elf",16*1024*1024);
    let notices=read("notices.txt",4*1024*1024);
    let receipt:serde_json::Value=serde_json::from_slice(&read("provider.json",64*1024)).unwrap();
    assert_eq!(receipt["format"],"wang-stock-linux-http-local-diagnostic/1");
    assert_eq!(receipt["provider_abi"],"wang-http-local-typed-v1");
    assert_eq!(receipt["runtime_execution"],false);assert_eq!(receipt["repeat_link_equal"],true);
    assert_eq!(receipt["image_sha256"],digest(&template));assert_eq!(receipt["notice_sha256"],digest(&notices));
    assert_eq!(receipt["image_bytes"].as_u64(),Some(template.len() as u64));
    mark("provider-receipt-verified");
    let fixture:serde_json::Value=serde_json::from_slice(&read("cases.json",131072)).unwrap();
    let rows=fixture.as_array().unwrap();assert_eq!(rows.len(),4);
    let first=program(rows[0]["port"].as_u64().unwrap(),rows[0]["caDerHex"].as_str().unwrap());
    mark("cases-verified");
    assert!(compile(&first,false,true,TARGET,"hosted").is_err());
    mark("hosted-refused");
    assert!(compile(&first,true,false,TARGET,"default").is_err());
    mark("default-refused");
    for (i,row) in rows.iter().enumerate(){
        let source=program(row["port"].as_u64().unwrap(),row["caDerHex"].as_str().unwrap());
        let phase=format!("case-{i}");
        let obj=compile(&source,true,true,TARGET,&phase).unwrap();
        mark(&format!("{phase}-object-import"));
        let file=object::File::parse(&*obj).unwrap();
        assert_eq!(file.symbols().filter(|s|s.is_undefined()&&s.name().ok()==Some(IMPORT)).count(),1);
        mark(&format!("{phase}-ordinary-refusal"));
        assert!(elf_stock::prepare(&obj).is_err(),"ordinary stock must refuse private dispatcher");
        mark(&format!("{phase}-strong-prepare"));
        let image=elf_stock::prepare_http_fixture(&template,&obj,&notices).map_err(|e|{diagnostic(&format!("{phase}-strong-prepare"),&e);e}).unwrap();
        mark(&format!("{phase}-strong-prepared"));
        let same=elf_stock::prepare_http_fixture(&template,&obj,&notices).map_err(|e|{diagnostic(&format!("{phase}-repeat-prepare"),&e);e}).unwrap();assert_eq!(image,same);
        mark(&format!("{phase}-repeat-equal"));
        let name=root.join(format!("case-{i}.elf"));assert!(!name.exists()&&!name.is_symlink());
        use std::os::unix::fs::OpenOptionsExt;
        use std::io::Write;
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).mode(0o700).open(&name).unwrap();
        f.write_all(&image).unwrap();drop(f);
        mark(&format!("{phase}-image-written"));
        println!("private HTTP typed case {i} image {}",digest(&image));
    }
    mark("complete");
}
