use wang_core::{driver::build_sources,ir::ScopedClassPlan};
const PROBE:&str=include_str!("../../../tests/fixtures/GeneralClassOwner.test.wang.txt");
#[test]
fn checked_scoped_class_borrows_and_explicit_child_tree(){
    let source=format!("{PROBE}\nfn main(){{}}\n");
    let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
    for (name,constructors,owned) in [
        ("BorrowedReturnAndScope",1,1),("ReturnEarly",1,1),
        ("MultipleOwnedFieldsAndBranch",1,2),("NestedTopLevelClassOwner",2,1),
    ]{
        let f=project.functions.values().find(|f|f.name==name).unwrap();
        let plan=ScopedClassPlan::checked(&project,f);
        assert_eq!(plan.roots.len(),1,"{name}");
        assert_eq!(plan.constructors.len(),constructors,"{name}");
        assert_eq!(plan.constructors.values().map(|row|row.owned_fields.len()).sum::<usize>(),owned,"{name}");
        assert!(!plan.borrow_params.is_empty(),"{name}");
    }
}
#[test]
fn scoped_class_proof_refuses_escape_and_shadow(){
    let prefix="class Child{value:int32;} class Holder{child:Option<Rc<Child>>;} class OuterHolder{inner:Holder;} fn ReadChild(h:Holder)->int32{return match(h.child){Option.Some(x)=>x.Get().value,Option.None()=>-1};} ";
    for body in [
        "fn main(){const a=Rc.New(new Child{value:7});const w=a.Downgrade();const h=new Holder{child:w.Upgrade()};const alias=h;Io.Println(ReadChild(alias));}",
        "fn Escape(w:Weak<Child>)->Holder{const h=new Holder{child:w.Upgrade()};return h;} fn main(){}",
        "fn ReturnAlias(h:Holder)->Holder{return h;} fn main(){const a=Rc.New(new Child{value:7});const w=a.Downgrade();const h=new Holder{child:w.Upgrade()};const escaped=ReturnAlias(h);}",
        "fn main(){const a=Rc.New(new Child{value:7});const w=a.Downgrade();const h=new Holder{child:w.Upgrade()};{const h=new Holder{child:w.Upgrade()};Io.Println(ReadChild(h));}Io.Println(ReadChild(h));}",
        "fn main(){const a=Rc.New(new Child{value:7});const w=a.Downgrade();const h=new OuterHolder{inner:new Holder{child:w.Upgrade()}};h.inner=new Holder{child:w.Upgrade()};Io.Println(ReadChild(h.inner));}",
        "fn Relay(h:Holder,n:int32)->int32{if(n>0){return Relay(h,n-1);}return ReadChild(h);} fn main(){const a=Rc.New(new Child{value:7});const w=a.Downgrade();const h=new Holder{child:w.Upgrade()};Io.Println(Relay(h,2));}",
    ]{
        let source=format!("{prefix}{body}");
        // Some escape forms may already be disallowed by the source checker.
        // A successful check must never mint a confined stack-class proof.
        if let Ok(project)=build_sources("Main.wang",&[("Main.wang".into(),source)]){
            for f in project.functions.values(){assert!(ScopedClassPlan::checked(&project,f).roots.is_empty(),"{body}");}
        }
    }
}
