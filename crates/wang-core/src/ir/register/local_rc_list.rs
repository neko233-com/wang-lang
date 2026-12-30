//! First exact lexical List<Rc<scalar class>> cohort; no shared/erased list.
use crate::{ast::{ExprId,ExprKind,Stmt},checker::{CheckedProject,FnDef,Res},types::Type};
use std::collections::{BTreeMap,BTreeSet,HashMap,HashSet};
pub(crate) fn element<'a>(project:&CheckedProject,ty:&'a Type)->Option<&'a str>{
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


/// Native uses this same lexical certificate, plus exact local Rc origins.
/// No parameters, opaque inputs, mutation/rebinding or external carrier.
pub(crate) fn native_plan(project:&CheckedProject,f:&FnDef)->NativeLocalRcListPlan{
    let p=plan(project,f);let empty=NativeLocalRcListPlan::default;
    if p.roots.is_empty()||!f.params.is_empty(){return empty();}
    // First native cohort is synchronous only, including callers. Do not
    // infer worker/fallible-task owner-frame retirement from source locality.
    fn has_spawn(body:&crate::ast::Block)->bool{
        let mut pending=vec![body];let mut work=0usize;
        while let Some(block)=pending.pop(){for stmt in &block.stmts{work+=1;if work>65536{return true;}
            match stmt{Stmt::Spawn{..}=>return true,Stmt::If{then_block,else_block,..}=>{pending.push(then_block);if let Some(b)=else_block{pending.push(b);}},Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>pending.push(body),_=>{}}
        }}false
    }
    if project.functions.values().any(|f|f.is_async||f.is_extern||f.body.as_ref().is_some_and(has_spawn))
        ||project.resolutions.iter().any(|r|matches!(r,Res::Builtin{name} if name.starts_with("Task.Launch"))){return empty();}
    let Some(body)=f.body.as_ref()else{return empty()};let mut known=HashSet::<String>::new();
    fn known_rc(project:&CheckedProject,e:&crate::ast::Expr,known:&HashSet<String>,calls:&BTreeSet<ExprId>)->bool{
        if !matches!(project.types.get(e.id as usize),Some(Type::Rc(inner)) if matches!(inner.as_ref(),Type::Struct(_))){return false;}
        match &e.kind{
            ExprKind::Ident(name)=>known.contains(name)&&matches!(project.resolutions.get(e.id as usize),Some(Res::None)),
            ExprKind::Call{callee,args}=>match project.resolutions.get(e.id as usize){
                Some(Res::Builtin{name}) if name=="Rc.New"=>matches!(args.as_slice(),[v] if matches!(v.kind,ExprKind::StructLit{..})),
                Some(Res::Method{name}) if name=="Get"=>calls.contains(&e.id),
                Some(Res::Method{name}) if name=="Clone"&&args.is_empty()=>matches!(&callee.kind,ExprKind::Field{base,..} if matches!(&base.kind,ExprKind::Ident(n) if known.contains(n))),
                _=>false,
            },
            _=>false,
        }
    }
    let mut single=body.clone();single.stmts.clear();
    for stmt in &body.stmts{
        if matches!(stmt,Stmt::Assign{..}){return empty();}
        single.stmts.clear();single.stmts.push(stmt.clone());let mut valid=true;
        crate::ast::visit_block_mut(&mut single,&mut |e|{
            if !p.calls.contains(&e.id){return;}
            let ExprKind::Call{callee,args}=&e.kind else{valid=false;return;};let ExprKind::Field{name,..}=&callee.kind else{valid=false;return;};
            if matches!(name.as_str(),"Push"|"Set")&&!args.last().is_some_and(|v|known_rc(project,v,&known,&p.calls)){valid=false;}
        });
        if !valid{return empty();}
        if let Stmt::Let{name,mutable,init,..}=stmt{if !*mutable&&known_rc(project,init,&known,&p.calls){known.insert(name.clone());}}
    }
    NativeLocalRcListPlan{roots:p.roots.keys().copied().collect(),calls:p.calls}
}
#[derive(Debug,Default)]
pub struct NativeLocalRcListPlan{roots:BTreeSet<ExprId>,calls:BTreeSet<ExprId>}
impl NativeLocalRcListPlan{
    pub fn root(&self,id:ExprId)->bool{self.roots.contains(&id)}
    pub fn call(&self,id:ExprId)->bool{self.calls.contains(&id)}
}
