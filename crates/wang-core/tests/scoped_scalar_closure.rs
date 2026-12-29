use wang_core::{driver::build_sources,BufferHost,Vm};
const SOURCE:&str=include_str!("../../../tests/ScopedScalarClosure.test.wang");
fn build(s:&str)->Result<std::sync::Arc<wang_core::checker::CheckedProject>,Vec<wang_core::Diagnostic>> {
    build_sources("Main.wang",&[("Main.wang".into(),s.into())])
}
#[test]
fn scoped_scalar_closure_snapshot_by_value_and_deferred_evaluation() {
    let project=build(SOURCE).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(project,false).unwrap();
    assert_eq!(vm.run().unwrap(),0);
    assert_eq!(vm.host().take_out(),"scoped scalar closure snapshots passed\n");
}
#[test]
fn scoped_scalar_closure_escape_and_type_fail_closed() {
    let cases=[
        ("fn main(){const x=1;const f=()=>x;const copy=f;AssertEq(f(),1);}","E_SCOPED_CLOSURE_ESCAPE"),
        ("fn main(){const x=1;const f=()=>x;f=f;AssertEq(f(),1);}","E_SCOPED_CLOSURE_ESCAPE"),
        ("fn main(){const x=1;const f=()=>x;f(2);}","E_SCOPED_CLOSURE_ESCAPE"),
        ("fn main(){const x=1;const f=()=>x;const t=Task.Launch(()=>Io.Println(f()));AssertEq(f(),1);}","E_SCOPED_CLOSURE_ESCAPE"),
        ("fn main(){const x=1;const f=()=>x;const unused=f;}","E_SCOPED_CLOSURE_ESCAPE"),
        ("fn main(){const x=1;var f=()=>x;AssertEq(f(),1);}","E_SCOPED_CLOSURE_CONTEXT"),
        ("fn main(){const x=1;const f=()=>x;}","E_SCOPED_CLOSURE_CONTEXT"),
        ("fn main(){const x=1;const f=()=>x;const f=2;}","E_SCOPED_CLOSURE_CONTEXT"),
        ("fn main(){const x=Bytes.New(1);const f=()=>x;const result=f();}","E_SCOPED_CLOSURE_CAPTURE"),
        ("fn main(){const x:string=\"owned\";const f=()=>x;const result=f();}","E_SCOPED_CLOSURE_CAPTURE"),
        ("fn main(){const x=1;const f=()=>Panic(\"side effect\");f();}","E_SCOPED_CLOSURE_CONTEXT"),
        ("var global:int32=7;fn main(){const f=()=>global;f();}","E_SCOPED_CLOSURE_CAPTURE"),
        ("async fn Worker(){const x=1;const f=()=>x;AssertEq(f(),1);}fn main(){}","E_SCOPED_CLOSURE_CONTEXT"),
        ("fn main(){const a=1;const b=2;const c=3;const d=4;const e=5;const f=()=>a+b+c+d+e;f();}","E_SCOPED_CLOSURE_CAPTURE"),
    ];
    for (source,expected) in cases {
        let errors=build(source).unwrap_err();
        assert!(errors.iter().any(|d|d.code.as_deref()==Some(expected)),"{source}: {errors:?}");
    }
}
#[test]
fn scoped_scalar_closure_preserves_existing_named_and_callback_paths() {
    let source="fn Even(n:int32)->bool{return n%2==0;}fn main(){const a=1;const scalar=()=>a+1;const named=Even;Assert(named(scalar()));const items:List<int32> = [1,2,3];Assert(items.Any(x=>x==2));}";
    let p=build(source).unwrap();
    let mut vm=Vm::new(BufferHost::default());vm.load(p,false).unwrap();assert_eq!(vm.run().unwrap(),0);
}
