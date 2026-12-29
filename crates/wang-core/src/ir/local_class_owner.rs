//! Scalar replacement for a checked fresh nonescaping local class with one
//! Option<Rc<T>> field. No allocation, class owner handle, or new wire opcode.
use crate::{ast::{self, Block, Expr, ExprId, ExprKind, MatchPattern, Stmt}, checker::{CheckedProject, FnDef, Res}, Type, Span};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
struct Candidate { id: ExprId, field: String, key: String, ty: Type, local: String }

fn statements(block: &Block, f: &mut impl FnMut(&Stmt)) {
    for stmt in &block.stmts {
        f(stmt);
        match stmt {
            Stmt::If { then_block, else_block, .. } => { statements(then_block,f); if let Some(b)=else_block { statements(b,f); } },
            Stmt::While { body,.. } | Stmt::For { body,.. } | Stmt::Block(body) => statements(body,f),
            _=>{}
        }
    }
}
fn pattern_names(pattern:&MatchPattern, seen:&mut impl FnMut(&str)) {
    match pattern {
        MatchPattern::InlineSum{binding:Some((name,_)),..}=>seen(name),
        MatchPattern::Sequence{items,..}=>for item in items { pattern_names(item,seen); },
        _=>{}
    }
}

fn rewrite_bindings(block:&mut Block,candidates:&HashMap<String,Candidate>){
    for stmt in &mut block.stmts {
        match stmt {
            Stmt::Let { name,init,ty,.. } => {
                if let Some(c)=candidates.get(name).filter(|c|c.id==init.id) {
                    let ExprKind::StructLit{fields,..}=&mut init.kind else { unreachable!("certified constructor"); };
                    let (_,field)=fields.pop().expect("certified one field");
                    *init=field; *name=c.local.clone(); *ty=None;
                }
            },
            Stmt::If {then_block,else_block,..}=>{rewrite_bindings(then_block,candidates);if let Some(b)=else_block{rewrite_bindings(b,candidates);}},
            Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>rewrite_bindings(body,candidates),
            _=>{}
        }
    }
}

/// Only a backend-owned body uses this pass. The source VM keeps its original
/// body. All checked expression IDs/types/resolutions of surviving expressions
/// are preserved. No type or source name alone authorizes field rewriting.
pub(crate) fn lower(project:&CheckedProject,function:&FnDef,source:&Block)->Result<Option<Block>,(Span,&'static str)> {
    let mut candidates=HashMap::<String,Candidate>::new();
    let mut names=HashSet::<String>::new();
    let mut duplicates=HashSet::<String>::new();
    let mut note=|name:&str|{if !names.insert(name.to_owned()){duplicates.insert(name.to_owned());}};
    for (name,_) in &function.params {note(name);}
    statements(source,&mut |stmt|match stmt {
        Stmt::Let{name,mutable,using_resource,init,..}=>{
            note(name);
            if *mutable||*using_resource {return;}
            let Some(Type::Struct(key))=project.types.get(init.id as usize) else{return;};
            let Some(def)=project.structs.get(key)else{return;};
            let [(field,ty,_)]=def.fields.as_slice()else{return;};
            if def.is_value||!def.type_params.is_empty()||def.generic_instance.is_some()||!matches!(ty,Type::RcOption(_)){return;}
            let ExprKind::StructLit{fields,..}=&init.kind else{return;};
            let [(actual,value)]=fields.as_slice()else{return;};
            if actual!=field||project.types.get(value.id as usize)!=Some(ty)||!matches!(project.resolutions.get(init.id as usize),Some(Res::StructCtor{key:owner}) if owner==key){return;}
            let local=format!("\0local-class-field:{}",init.id);
            candidates.insert(name.clone(),Candidate{id:init.id,field:field.clone(),key:key.clone(),ty:ty.clone(),local});
        },
        Stmt::For{var,..}=>note(var),
        _=>{}
    });
    drop(note);
    if candidates.is_empty(){return Ok(None);}
    if function.is_async {return Ok(None);}
    // Reject all ambiguous names and callbacks conservatively. The source
    // checker already resolved locals under lexical scopes; the proof adds
    // uniqueness to avoid attributing a shadowed identifier to the owner.
    let mut bad:HashSet<String>=duplicates;
    let mut allowed=HashSet::<ExprId>::new();
    let mut transformed=source.clone();
    ast::visit_block_mut(&mut transformed,&mut |e|{
        match &e.kind {
            ExprKind::Field{base,name}=>if let ExprKind::Ident(binding)=&base.kind {
                if let Some(c)=candidates.get(binding) {
                    if name==&c.field&&project.types.get(base.id as usize)==Some(&Type::Struct(c.key.clone()))
                        &&project.types.get(e.id as usize)==Some(&c.ty)
                        &&matches!(project.resolutions.get(base.id as usize),Some(Res::None))
                        &&matches!(project.resolutions.get(e.id as usize),Some(Res::None)) {
                        allowed.insert(base.id);
                    }else{bad.insert(binding.clone());}
                }
            },
            ExprKind::Ident(name)=>if candidates.contains_key(name)&&!allowed.remove(&e.id){bad.insert(name.clone());},
            ExprKind::Lambda{param,..}=>{bad.extend(candidates.keys().cloned());bad.insert(param.clone());},
            ExprKind::Await(_)=>bad.extend(candidates.keys().cloned()),
            ExprKind::Match{arms,..}=>for arm in arms { pattern_names(&arm.pattern,&mut |name|{bad.insert(name.to_owned());}); },
            _=>{}
        }
    });
    if !allowed.is_empty(){return Err((source.span,"invalid checked class-field receiver certificate"));}
    candidates.retain(|name,_|!bad.contains(name));
    if candidates.is_empty(){return Ok(None);}
    ast::visit_block_mut(&mut transformed,&mut |e|{
        if let ExprKind::Field{base,..}=&e.kind {
            if let ExprKind::Ident(binding)=&base.kind {
                if let Some(c)=candidates.get(binding){e.kind=ExprKind::Ident(c.local.clone());}
            }
        }
    });
    rewrite_bindings(&mut transformed,&candidates);
    Ok(Some(transformed))
}
