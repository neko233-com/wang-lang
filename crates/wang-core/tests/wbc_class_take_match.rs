//! Exact conditional last-take on a fresh scalar-only lexical root.
use wang_core::{driver::build_sources,hybrid::{build::build_lib2_project,bytecode::{Instruction,Op,Value},container::Lib2Image,vm::HybridRegistry},ir::ScopedClassPlan};
const SOURCE:&str=r#"
class Cell{value:int32;}
var trace:int32=0;
fn pick(present:bool,payload:bool)->Option<bool>{trace=trace*10+1;if(present){return Option.Some(payload);}return Option.None();}
fn guard(value:bool)->bool{trace=trace*10+2;return value;}
fn sink(take cell:Cell)->int32{trace=trace*10+3;return cell.value;}
fn failing(take cell:Cell)->int32{trace=trace*10+4;Panic("conditional-take-failed");return 0;}
fn choose(present:bool,payload:bool)->int32{
    trace=0;
    const handle=new Cell{value:6};
    const option=pick(present,payload);
    const number:int32=match(option){
        Option.Some(flag) if (guard(flag))=>1,
        Option.Some(_)=>sink(handle),
        Option.None()=>3,
    };
    return number;
}
fn choose_fail()->int32{
    trace=0;
    const handle=new Cell{value:8};
    const option=pick(true,false);
    const number:int32=match(option){
        Option.Some(flag) if (guard(flag))=>1,
        Option.Some(_)=>failing(handle),
        Option.None()=>3,
    };
    return number;
}
pub fn TrueBranch()->int32{return choose(true,true);}
pub fn FalseBranch()->int32{return choose(true,false);}
pub fn NoneBranch()->int32{return choose(false,true);}
pub fn Failure()->int32{return choose_fail();}
pub fn Trace()->int32{return trace;}
fn main(){}
"#;
fn archive()->(Lib2Image,Vec<u8>){
    let checked=build_sources("Main.wang",&[("Main.wang".into(),SOURCE.into())]).unwrap();
    let plan=ScopedClassPlan::checked(&checked,checked.functions.get("m0::choose").unwrap());
    assert_eq!(plan.take_matches.len(),1);assert_eq!(plan.roots.len(),1);assert_eq!(plan.take_calls.len(),1);
    let (image,bytes,report)=build_lib2_project(checked,"private-conditional-take").unwrap();
    assert_eq!(report.skipped_functions,0,"{report:?}");assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{report:?}");(image,bytes)
}
#[test]
fn conditional_take_selected_arm_order_and_exact_retirement(){
    let (_,bytes)=archive();let mut r=HybridRegistry::new();r.load(&bytes).unwrap();
    let name=|r:&HybridRegistry,suffix:&str|r.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
    let a=name(&r,".TrueBranch");let b=name(&r,".FalseBranch");let c=name(&r,".NoneBranch");let f=name(&r,".Failure");let trace=name(&r,".Trace");
    let mut cached=None;
    for _ in 0..4{
        for (method,result,effects) in [(&a,1,12),(&b,6,123),(&c,3,1)]{
            assert_eq!(r.call_export(method,&[]).unwrap(),Value::I32(result));
            assert_eq!(r.call_export(&trace,&[]).unwrap(),Value::I32(effects));
            assert!(r.handles().live_handles().iter().all(|h|matches!(r.resolve_handle(*h),Some(wang_core::Value::Str(_)))));
        }
        assert!(format!("{:?}",r.call_export(&f,&[]).unwrap_err()).contains("conditional-take-failed"));
        assert_eq!(r.call_export(&trace,&[]).unwrap(),Value::I32(124));
        let mut live=r.handles().live_handles();live.sort_unstable();
        assert!(live.iter().all(|h|matches!(r.resolve_handle(*h),Some(wang_core::Value::Str(_)))));
        if let Some(prior)=&cached{assert_eq!(prior,&live);}else{cached=Some(live);}
    }
}
#[test]
fn missing_success_arm_release_and_backward_take_edge_refused(){
    let (image,_)=archive();let code=image.image.methods.iter().find(|m|m.name=="choose").unwrap().code.unwrap().method as usize;
    let n=image.code.methods[code].code.iter().filter(|i|i.op==Op::ReleaseOwnedObj).count();assert_eq!(n,2);
    for pc in image.code.methods[code].code.iter().enumerate().filter_map(|(pc,i)|(i.op==Op::ReleaseOwnedObj).then_some(pc)){
        let mut bad=image.clone();bad.code.methods[code].code[pc]=Instruction::new(Op::Nop,0,0,0,0);
        assert!(bad.encode().is_err(),"missing success-arm release at {pc}");
    }
    let mut bad=image.clone();let op=bad.code.methods[code].code.iter_mut().find(|i|matches!(i.op,Op::Jmp|Op::Jz|Op::Jnz)).unwrap();op.imm=0;
    assert!(bad.encode().is_err(),"backward edge");
}
#[test]
fn source_alias_post_use_reinitialization_or_guard_move_cannot_mint_conditional_proof(){
    let variants=[
        SOURCE.replacen("const option=pick(present,payload);","const alias=handle;const option=pick(present,payload);",1),
        SOURCE.replacen("return number;","return number+handle.value;",1),
        SOURCE.replacen("const handle=new Cell{value:6};","var handle=new Cell{value:6};",1).replacen("return number;","handle=new Cell{value:9};return number+handle.value;",1),
        SOURCE.replacen("guard(flag)","sink(handle)>0",1),
    ];
    for (case,source) in variants.into_iter().enumerate(){
        if let Ok(checked)=build_sources("Main.wang",&[("Main.wang".into(),source)]){
            let plan=ScopedClassPlan::checked(&checked,checked.functions.get("m0::choose").unwrap());
            assert!(plan.take_matches.is_empty(),"unexpected conditional proof in case {case}");
        }
    }
}
