use wang_core::{driver::build_sources, BufferHost, Vm};
const SOURCE:&str=include_str!("../../../tests/PrivateFieldByteReborrow.test.wang");
#[test]
fn private_field_byte_reborrow_is_real_and_private() {
    let project=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let (lib,_,_)=wang_core::hybrid::build::build_lib2_project(project.clone(),"private-field-bytes").unwrap();
    for name in ["patch","fill","pair"] {
        let method=lib.image.methods.iter().find(|m|m.name==name).unwrap();
        assert!(method.flags.contains(wang_core::hybrid::image::MethodFlags::SOURCE_ONLY));
        assert!(method.code.is_some());
        assert!(!lib.image.exports.iter().any(|e|e.handle==method.handle.0 && e.kind==wang_core::hybrid::image::ExportKind::Method));
    }
    let mut vm=Vm::new(BufferHost::default());
    vm.load(project,false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"private field bytes reborrow passed\n");
}
#[test]
fn private_field_byte_reborrow_refuses_unproven_and_overlapping_owner() {
    let prefix="class Holder { private readonly data:bytes; marker:int32; } fn patch(var data:bytes) { data[0]=7; } fn pair(var a:bytes,var b:bytes) {} fn two(var a:bytes,m:int32) {} fn exposure(data:bytes) {} ";
    let cases=[
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; const alias=h; patch(h.data);}", "E_VAR_OWNER"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; const alias=h.data; patch(h.data);}", "E_VAR_OWNER"),
        ("fn main(){const data=Bytes.New(16); const h=new Holder{data:data,marker:0}; patch(h.data);}", "E_VAR_OWNER"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; exposure(h.data); patch(h.data);}", "E_VAR_OWNER"),
        ("var published:bytes=Bytes.New(1); fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; published=h.data; patch(h.data);}", "E_VAR_OWNER"),
        ("fn branch(flag:bool){const h=new Holder{data:Bytes.New(16),marker:0}; if(flag){const alias=h.data;} patch(h.data);} fn main(){branch(true);}", "E_VAR_OWNER"),
        ("fn two2(a:bytes,var b:bytes){} fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; two2(h.data,h.data);}", "E_VAR_OWNER"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; pair(h.data,h.data);}", "E_VAR_EXCLUSIVE"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; two(h.data,h.marker);}", "E_VAR_EXCLUSIVE"),
        ("fn borrowed(h:Holder){patch(h.data);} fn main(){}", "E_VAR_OWNER"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; const a=h as any; patch(h.data);}", "E_VAR_OWNER"),
        ("fn main(){const h=new Holder{data:Bytes.New(16),marker:0}; Reflect.FieldSet(h,\"marker\",1); patch(h.data);}", "E_VAR_OWNER"),
        ("async fn worker(){const h=new Holder{data:Bytes.New(16),marker:0}; patch(h.data);} fn main(){}", "E_VAR_OWNER"),
        ("class PublicHolder { readonly data:bytes; } fn main(){const h=new PublicHolder{data:Bytes.New(16)}; patch(h.data);}", "E_VAR_OWNER"),
        ("class MutableHolder { private data:bytes; } fn main(){const h=new MutableHolder{data:Bytes.New(16)}; patch(h.data);}", "E_VAR_OWNER"),
        ("class DoubleHolder { private readonly data:bytes; private readonly other:bytes; } fn main(){const h=new DoubleHolder{data:Bytes.New(16),other:Bytes.New(16)}; patch(h.data);}", "E_VAR_OWNER"),
    ];
    for (source,code) in cases {
        let errors=build_sources("Main.wang",&[("Main.wang".into(),format!("{prefix}{source}"))]).unwrap_err();
        assert!(errors.iter().any(|d|d.code.as_deref()==Some(code)),"{source}: {errors:?}");
    }
}

#[test]
fn private_field_byte_reborrow_refuses_task_and_deferred_capture() {
    let prefix="class Holder { private readonly data:bytes; } fn patch(var data:bytes){data[0]=7;} fn worker(data:bytes) {} ";
    for suffix in [
        "fn main(){const h=new Holder{data:Bytes.New(16)}; Task.Launch(worker,h.data); patch(h.data);}",
        "fn main(){const h=new Holder{data:Bytes.New(16)}; const deferred=()=>h.data.Get(0); patch(h.data);}",
        "fn main(){const h=new Holder{data:Bytes.New(16)}; Task.LaunchScoped(()=>h.data.Get(0)); patch(h.data);}",
    ] {
        assert!(build_sources("Main.wang",&[("Main.wang".into(),format!("{prefix}{suffix}"))]).is_err(),"{suffix}");
    }
}
