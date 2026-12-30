//! Conservative direct-only test archive proof. The parent builder consumes
//! exact checked roots before assigning handles and verifies the final bytes.
use super::{global_reg_code, top_level_key};
use crate::checker::{CheckedProject, FnDef};
use crate::hybrid::bytecode::*;
use crate::ir::{ScalarRegisterGraph, ScalarRegisterOp as Op};
use crate::types::Type;
use std::collections::{BTreeMap, BTreeSet};

// Optimization eligibility only, not language limits. Ineligible graphs
// retain the ordinary whole-archive strict admission.
const MAX_ROOTS: usize = 64;
const MAX_METHODS: usize = 256;
const MAX_GRAPH_OPS: usize = 32768;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct DirectClosure {
    pub(super) selected: BTreeSet<String>,
    pub(super) methods: BTreeSet<String>,
    global_keys: Vec<String>,
    global_order: Vec<String>,
}
fn carrier(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_)
        | Type::Str | Type::Bytes | Type::Void)
}
fn exact_function(project: &CheckedProject, key: &str) -> Result<(), String> {
    let f: &FnDef = project.functions.get(key).ok_or("selected closure missing checked method")?;
    if f.key != key || !top_level_key(f) || f.is_extern || f.is_async
        || f.body.is_none() || !f.type_params.is_empty() || f.generic_instance.is_some()
        || f.is_specialization_template() || project.is_associated_backing(key)
        || f.name == "main" || crate::checker::is_nominal_bound_instance_name(&f.name)
        || crate::ir::scoped_callable::thunk_name(&f.name)
        || !f.take_params.is_empty() || !f.mutable_params.is_empty()
        || !carrier(&f.ret) || f.params.iter().any(|(_, t)| !carrier(t))
        || f.annotations.iter().any(|a| a.name != "Test")
    { return Err(format!("selected closure unsupported method {key}")); }
    Ok(())
}
// Exact method-target-free host primitives, not a global builtin admission
// or runtime dispatch waiver. All other builtins refuse this optimization.
fn closed_builtin(id: u32) -> bool {
    matches!(id,
        BUILTIN_ASSERT_BOOL | BUILTIN_ASSERT_EQ_BOOL | BUILTIN_ASSERT_EQ_I32
        | BUILTIN_ASSERT_EQ_I64 | BUILTIN_ASSERT_EQ_F64 | BUILTIN_ASSERT_EQ_REF
        | BUILTIN_ASSERT_NE_BOOL | BUILTIN_ASSERT_NE_I32 | BUILTIN_ASSERT_NE_I64
        | BUILTIN_ASSERT_NE_F64 | BUILTIN_ASSERT_NE_REF
        | BUILTIN_STRING_LEN | BUILTIN_STRING_CONCAT | BUILTIN_STRING_EQUALS
        | BUILTIN_STRING_COMPARE | BUILTIN_STRING_CONTAINS | BUILTIN_STRING_AS_BYTES
        | BUILTIN_BYTES_LEN | BUILTIN_BYTES_AS_STRING | BUILTIN_BYTES_GET
        | BUILTIN_BYTES_NEW | BUILTIN_BYTES_FROM_STRING | BUILTIN_BYTES_SET
        | BUILTIN_BYTES_SLICE | BUILTIN_BYTES_CLEAR
        | BUILTIN_CRYPTO_HEX_ENCODE | BUILTIN_CRYPTO_HEX_DECODE_BYTES
        | BUILTIN_IO_PRINT | BUILTIN_IO_PRINTLN | BUILTIN_IO_EPRINTLN
    )
}
fn graph_edges(
    graph: &ScalarRegisterGraph<'_>,
    globals: &BTreeMap<String,u32>,
    pending: &mut BTreeSet<String>,
    total_ops: &mut usize,
) -> Result<(), String> {
    *total_ops = total_ops.checked_add(graph.instructions().len()).ok_or("selected closure operation overflow")?;
    if *total_ops > MAX_GRAPH_OPS { return Err("selected test closure operation budget".into()); }
    for op in graph.instructions() {
        match op {
            Op::Call { module,name,.. } => { pending.insert(format!("m{module}::{name}")); }
            Op::GlobalGet { module,name,.. } | Op::GlobalSet { module,name,.. } => {
                if !globals.contains_key(&format!("m{module}::{name}")) {
                    return Err("selected closure unknown global identity".into());
                }
            }
            Op::Builtin { builtin,.. } if closed_builtin(*builtin) => {}
            Op::Statement(_) | Op::EndStatement | Op::Const(..) | Op::StrConst(..)
            | Op::BytesConst(..) | Op::Copy(..) | Op::CastInteger { .. }
            | Op::IntegerShift { .. } | Op::FloatWiden { .. }
            | Op::Unary { .. } | Op::Binary { .. } | Op::If { .. } | Op::Jump(_)
            | Op::RangeStart { .. } | Op::RangeCheck { .. } | Op::WhileHead { .. }
            | Op::WhileCheck { .. } | Op::LoopNext { .. } | Op::Return(_) | Op::ReturnVoid
            | Op::SpillLoad { .. } | Op::SpillStore { .. } | Op::SpillClear { .. } => {}
            // Function values, virtual/task/callback/dynamic dispatch, object
            // construction, reflection, or any new Op are not proven.
            _ => return Err("selected closure opaque or unreviewed register graph operation".into()),
        }
        if pending.len() > MAX_METHODS {
            return Err("selected test closure method budget".into());
        }
    }
    Ok(())
}
pub(super) fn selected_direct_closure(project: &CheckedProject, roots: &[String]) -> Result<DirectClosure, String> {
    if roots.is_empty() || roots.len() > MAX_ROOTS { return Err("selected test closure root budget".into()); }
    // No class/interface/nominal/generated metadata may refer to omitted
    // methods in this first cohort; later stages need an exact remap.
    if !project.structs.is_empty() || !project.interfaces.is_empty() || !project.enums.is_empty() {
        return Err("selected closure nominal metadata not proved".into());
    }
    let selected: BTreeSet<String> = roots.iter().cloned().collect();
    if selected.len() != roots.len() { return Err("duplicate selected test identity".into()); }
    for key in &selected {
        exact_function(project,key)?;
        let f=&project.functions[key];
        if !f.params.is_empty() || f.ret != Type::Void || !f.annotations.iter().any(|a|a.name=="Test") {
            return Err("selected root is not an exact checked zero-argument Test".into());
        }
    }
    let mut pending=selected.clone();
    let mut total_ops=0usize;
    let mut global_keys:Vec<String>=project.globals.keys().cloned().collect();
    global_keys.sort();
    let slots:BTreeMap<String,u32>=global_keys.iter().enumerate().map(|(i,key)|Ok((
        key.clone(),u32::try_from(i).map_err(|_|"selected global slot overflow")?
    ))).collect::<Result<_,String>>()?;
    for key in &global_keys {
        let g=&project.globals[key];
        if g.hot || !carrier(&g.ty) || global_reg_code(&g.ty).is_none() {
            return Err(format!("selected closure mandatory global slot {key} unsupported"));
        }
    }
    let mut entries=Vec::new();
    let mut seen=BTreeSet::new();
    let mut global_order=Vec::new();
    for g in project.globals_in_initialization_order() {
        if !seen.insert(g.key.clone()) { return Err("duplicate checked initializer identity".into()); }
        entries.push((*slots.get(&g.key).ok_or("selected initializer slot absent")?,g));
        global_order.push(g.key.clone());
    }
    if entries.len()!=slots.len() { return Err("selected closure mandatory global initialization order incomplete".into()); }
    if !entries.is_empty(){
        let init=crate::ir::register::compile_global_inits(project,0,&entries)
            .ok_or("selected closure mandatory global initializer cannot be lowered")?;
        graph_edges(&ScalarRegisterGraph::new(&init),&slots,&mut pending,&mut total_ops)?;
    }
    let mut methods=BTreeSet::new();
    while let Some(key)=pending.pop_first(){
        if methods.contains(&key) { continue; }
        exact_function(project,&key)?;
        if methods.len()>=MAX_METHODS{return Err("selected test closure method budget".into());}
        let graph=crate::ir::checked_scalar_register_graph_wbc(project,&project.functions[&key])
            .ok_or_else(||format!("selected closure unsupported reachable graph {key}"))?;
        graph_edges(&graph,&slots,&mut pending,&mut total_ops)?;
        methods.insert(key);
    }
    Ok(DirectClosure{selected,methods,global_keys,global_order})
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;
    fn source(text:&str)->std::sync::Arc<CheckedProject> {
        build_sources("Main.wang",&[("Main.wang".into(),text.into())]).unwrap()
    }
    #[test]
    fn direct_selection_includes_unread_global_initializer_and_recursive_callees(){
        let p=source(r#"
fn initializer()->int64 { Io.Println("INIT"); return helper(1); }
const unread:int64=initializer();
fn helper(x:int64)->int64 { if(x<1){return 0;} return helper(x-1)+1; }
fn unsupported(){ const _=Ptr.Null(); }
@Test fn chosen(){ AssertEq(helper(2),2); }
@Test fn rejected(){ unsupported(); }
fn main(){ unsupported(); }
"#);
        let s=selected_direct_closure(&p,&["m0::chosen".into()]).unwrap();
        assert_eq!(s.selected,BTreeSet::from(["m0::chosen".into()]));
        assert_eq!(s.methods,BTreeSet::from(["m0::chosen".into(),"m0::helper".into(),"m0::initializer".into()]));
        assert_eq!(s.global_keys,vec!["m0::unread"]);
        assert_eq!(s.global_order,s.global_keys);
        assert!(selected_direct_closure(&p,&["m0::rejected".into()]).is_err());
        assert!(selected_direct_closure(&p,&["m0::chosen".into(),"m0::chosen".into()]).is_err());
        assert!(selected_direct_closure(&p,&["m0::main".into()]).is_err());
    }
    #[test]
    fn every_imported_unread_initializer_roots_its_exact_private_calls() {
        let entry=r#"
import "Shared.wang" as Shared;
@Test fn selected(){ AssertEq(Shared.PublicValue(2),2); }
@Test fn second(){ Assert(true); }
"#;
        let imported=r#"
fn stamp()->int64 { Io.Println("IMPORTED-INIT"); return 7; }
const unread:int64=stamp();
pub fn PublicValue(value:int64)->int64 { return value; }
fn main(){ const _=Ptr.Null(); }
"#;
        let p=build_sources("Main.wang",&[
            ("Main.wang".into(),entry.into()),("Shared.wang".into(),imported.into())
        ]).unwrap();
        let key=|name:&str|p.functions.values().find(|f|f.name==name).unwrap().key.clone();
        let roots=vec![key("selected"),key("second")];
        let s=selected_direct_closure(&p,&roots).unwrap();
        assert_eq!(s.selected,roots.into_iter().collect());
        assert!(s.methods.contains(&key("stamp")));
        assert!(s.methods.contains(&key("PublicValue")));
        assert!(!s.methods.contains(&key("main")));
        assert_eq!(s.global_order,p.globals_in_initialization_order().map(|g|g.key.clone()).collect::<Vec<_>>());
    }
    #[test]
    fn selected_opaque_and_mandatory_init_never_disappear(){
        let pointer=source(r#"
const unused:ptr=Ptr.Null();
@Test fn chosen(){ Assert(true); }
"#);
        assert!(selected_direct_closure(&pointer,&["m0::chosen".into()]).is_err());
        let initializer=source(r#"
const unused:bool=Ptr.IsNull(Ptr.Null());
@Test fn chosen(){ Assert(true); }
"#);
        assert!(selected_direct_closure(&initializer,&["m0::chosen".into()]).is_err());
        let opaque=source(r#"
@Test fn chosen(){ const delay=Task.AfterMs(1); delay.Join(); }
"#);
        assert!(selected_direct_closure(&opaque,&["m0::chosen".into()]).is_err());
    }

    #[test]
    fn selected_artifact_exports_only_exact_roots_and_preserves_ordinary_build() {
        use crate::driver::Build;
        use crate::hybrid::{ExecutionContract, image::ExportKind};
        use crate::wanglib::ArchiveTarget;
        let p=source(r#"
fn Init()->int64 { Io.Println("INIT"); return Helper(1); }
const Unread:int64=Init();
pub fn Helper(n:int64)->int64 { if(n<1){return 0;} return Helper(n-1)+1; }
pub fn PublicSibling()->int64 { return 44; }
fn Unsupported(){ const p=Ptr.Alloc(8); Ptr.Free(p); }
@Test fn Chosen(){ AssertEq(Helper(2),2); }
@Test fn Rejected(){ Unsupported(); }
fn main(){ Unsupported(); }
"#);
        let build=Build::from_checked(p.clone(),std::path::PathBuf::from("."),"selected","0.0.0");
        let visibility=|project:&CheckedProject|project.functions.iter().map(|(key,f)|(key.clone(),f.is_pub)).collect::<BTreeMap<_,_>>();
        let before=visibility(&build.program);
        let (ordinary,bytes,report)=super::super::build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
        assert!(ExecutionContract::for_wbc_build(&report,ArchiveTarget::Server).require_strict_wbc().is_err());
        assert!(ordinary.image.methods.iter().any(|m|m.name=="PublicSibling"));
        assert!(ordinary.image.methods.iter().any(|m|m.name=="Rejected"));
        let (lib,encoded,selected_report)=super::super::build_wbc_test_executable(&build,&["m0::Chosen".into()]).unwrap();
        ExecutionContract::for_wbc_build(&selected_report,ArchiveTarget::Server).require_strict_wbc().unwrap();
        assert_eq!(selected_report.lowered.iter().cloned().collect::<BTreeSet<_>>(),
            BTreeSet::from(["m0::Chosen".into(),"m0::Helper".into(),"m0::Init".into()]));
        let names=lib.image.methods.iter().map(|m|m.name.as_str()).collect::<BTreeSet<_>>();
        assert_eq!(names,BTreeSet::from(["Chosen","Helper","Init","__wang_globals_init"]));
        assert!(lib.image.methods.iter().all(|m|m.code.is_some()));
        assert!(lib.source.is_none()&&lib.native_slab.is_none());
        let [export]=lib.image.exports.as_slice() else { panic!("selected archive must have exactly one export"); };
        assert_eq!(export.kind,ExportKind::Method);
        assert_eq!(lib.image.methods.iter().find(|m|m.handle.0==export.handle).unwrap().name,"Chosen");
        assert_eq!(lib.program.as_ref().unwrap().globals.len(),1);
        assert_ne!(lib.program.as_ref().unwrap().global_init,u32::MAX);
        crate::hybrid::vm::LoadedLib::decode(&encoded).unwrap();
        let (_,after,_)=super::super::build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
        assert_eq!(bytes,after,"test selection must not change ordinary artifact bytes");
        assert!(std::sync::Arc::ptr_eq(&p,&build.program));
        assert_eq!(visibility(&build.program),before);
        let (_,_,rejected)=super::super::build_wbc_test_executable(&build,&["m0::Rejected".into()]).unwrap();
        assert!(ExecutionContract::for_wbc_build(&rejected,ArchiveTarget::Server).require_strict_wbc().is_err());
    }
}
