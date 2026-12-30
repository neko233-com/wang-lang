//! First exact lexical List<Rc<scalar class>> cohort; no shared/erased list.
use crate::{ast::{ExprId,ExprKind,Stmt},checker::{CheckedProject,FnDef,Res},types::Type};
use std::collections::{BTreeMap,BTreeSet,HashMap,HashSet};
pub(super) fn element<'a>(project:&CheckedProject,ty:&'a Type)->Option<&'a str>{
    let Type::List(inner)=ty else{return None};let Type::Rc(item)=inner.as_ref() else{return None};
    let Type::Struct(key)=item.as_ref() else{return None};let d=project.structs.get(key)?;
    if d.is_value||d.generic_instance.is_some()||!d.type_params.is_empty()||!d.implements.is_empty()||!d.annotations.is_empty()||d.fields.is_empty()||d.fields.len()>16{return None;}
    if !d.fields.iter().all(|(_,ty,a)|a.is_empty()&&matches!(ty,Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Bool)){return None;}
    Some(key)
}
#[derive(Default)]pub(super) struct Plan{pub roots:BTreeMap<ExprId,String>,pub calls:BTreeSet<ExprId>}
pub(super) fn plan(project:&CheckedProject,f:&FnDef)->Plan{
    let empty=Plan::default;
    if f.is_pub||f.is_async||f.is_extern||f.generic_instance.is_some()||!f.annotations.is_empty()||!f.type_params.is_empty()||!f.take_params.is_empty()||!f.mutable_params.is_empty()||f.key!=format!("m{}::{}",f.module,f.name)||project.continuation(&f.key).is_some(){return empty();}
    let Some(body)=f.body.as_ref()else{return empty()};if body.stmts.len()>256||body.span.end.saturating_sub(body.span.start)>65536{return empty();}
    let mut bindings:HashSet<&str>=f.params.iter().map(|(name,_)|name.as_str()).collect();
    let mut candidates=HashMap::new();let mut roots=BTreeMap::new();
    for stmt in &body.stmts{match stmt{
        Stmt::Let{name,mutable,using_resource,init,..}=>{
            if !bindings.insert(name){return empty();}
            if !*mutable&&!*using_resource&&matches!(project.resolutions.get(init.id as usize),Some(Res::Builtin{name}) if name=="List.New")&&matches!(&init.kind,ExprKind::Call{args,..} if args.is_empty()){
                if let Some(key)=project.types.get(init.id as usize).and_then(|ty|element(project,ty)){
                    if roots.len()>=16{return empty();}candidates.insert(name.clone(),init.id);roots.insert(init.id,key.to_owned());
                }
            }
        },
        Stmt::Expr(_)|Stmt::Assign{..}|Stmt::Return{..}=>{},
        // Straight-line exact cohort only. No lexical shadow/capture/loop.
        _=>return empty(),
    }}
    if roots.is_empty(){return empty();}
    let mut body=body.clone();let mut seen=BTreeSet::new();let mut allowed=BTreeSet::new();let mut calls=BTreeSet::new();let mut invalid=false;let mut visits=0usize;
    crate::ast::visit_block_mut(&mut body,&mut |expr|{
        visits+=1;if visits>4096{invalid=true;return;}
        if matches!(expr.kind,ExprKind::Await(_)|ExprKind::Lambda{..}|ExprKind::Match{..}){invalid=true;}
        if matches!(&expr.kind,ExprKind::Ident(name) if candidates.contains_key(name))&&matches!(project.resolutions.get(expr.id as usize),Some(Res::None)){seen.insert(expr.id);}
        let ExprKind::Call{callee,args}=&expr.kind else{return;};let ExprKind::Field{base,name}=&callee.kind else{return;};
        let ExprKind::Ident(binding)=&base.kind else{return;};let Some(root)=candidates.get(binding)else{return;};
        if !matches!(project.resolutions.get(base.id as usize),Some(Res::None))||!matches!(project.resolutions.get(expr.id as usize),Some(Res::Method{name:actual}) if actual==name){invalid=true;return;}
        if project.types.get(base.id as usize).and_then(|ty|element(project,ty))!=roots.get(root).map(String::as_str){invalid=true;return;}
        let arity=match name.as_str(){"Push"|"Get"=>1,"Len"|"Clear"=>0,"Set"=>2,_=>{invalid=true;return;}};
        if args.len()!=arity{invalid=true;return;}
        allowed.insert(base.id);calls.insert(expr.id);
    });
    if invalid||seen!=allowed{return empty();}Plan{roots,calls}
}
