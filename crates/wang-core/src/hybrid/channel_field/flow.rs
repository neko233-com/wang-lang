//! Private checker-flow prototype. Only exact checked immutable direct origins
//! can seed a String field constructor. Other channel construction is ordinary.
use crate::{ast::{self,Block,Expr,ExprId,ExprKind,MatchPattern,Stmt,AssignOp},checker::{CheckedProject,Res},types::Type};
use std::collections::{HashMap,HashSet,BTreeSet};
use super::{eligible_class,source_kind,Kind};

#[derive(Clone,Debug)]
enum Origin { Constructor(ExprId), Binding(String), Parameter(usize), Field, Unknown }
#[derive(Default)]
struct FunctionFacts { bindings:HashMap<String,Origin> }
#[derive(Default,Debug,Clone)]
pub(crate) struct Flow { pub(crate) constructors:HashSet<ExprId>, pub(crate) stores:HashSet<ExprId>,pub(crate) global_unproved:bool,pub(crate) parameters:HashSet<(String,usize)> }
struct Call { caller:String, args:Vec<Origin> }
#[derive(Default)]
struct Facts {
    functions:HashMap<String,FunctionFacts>,
    calls:HashMap<String,Vec<Call>>,
    indirect:HashSet<String>,
    stores:Vec<(String,ExprId,Origin)>,
    global_unproved:bool,
    global_targets:HashSet<String>,
    interface_targets:HashSet<String>,
    constructor_owners:HashMap<ExprId,String>,
    ambiguous_constructors:HashSet<ExprId>,
}
fn string_channel(p:&CheckedProject,e:&Expr)->bool{
    p.types.get(e.id as usize).and_then(source_kind)==Some(Kind::String)
}
fn exact_field(p:&CheckedProject,base:&Expr,name:&str)->bool{
    let Some(Type::Struct(key))=p.types.get(base.id as usize)else{return false;};
    p.structs.get(key).is_some_and(|d|eligible_class(d)&&d.field_type(name).and_then(source_kind)==Some(Kind::String))
}
fn origin(p:&CheckedProject,e:&Expr)->Origin{
    if !string_channel(p,e){return Origin::Unknown;}
    match (&e.kind,p.resolutions.get(e.id as usize)){
        (ExprKind::Call{args,..},Some(Res::Builtin{name})) if name=="Channel.Create"&&args.len()==1=>Origin::Constructor(e.id),
        (ExprKind::Ident(name),Some(Res::None))=>Origin::Binding(name.clone()),
        (ExprKind::Field{base,name},Some(Res::None)) if exact_field(p,base,name)=>Origin::Field,
        _=>Origin::Unknown,
    }
}
fn bind(f:&mut FunctionFacts,name:&str,source:Origin){
    use std::collections::hash_map::Entry;
    match f.bindings.entry(name.to_owned()){
        Entry::Vacant(v)=>{v.insert(source);},
        Entry::Occupied(mut o)=>{o.insert(Origin::Unknown);},
    }
}
fn pattern(f:&mut FunctionFacts,p:&MatchPattern){
    match p{
        MatchPattern::InlineSum{binding:Some((name,_)),..}=>bind(f,name,Origin::Unknown),
        MatchPattern::Sequence{items,..}=>for p in items{pattern(f,p);},
        _=>{}
    }
}
fn statements(p:&CheckedProject,b:&Block,key:&str,f:&mut FunctionFacts,stores:&mut Vec<(String,ExprId,Origin)>){
    for stmt in &b.stmts{
        match stmt{
            Stmt::Let{name,mutable,init,..}=>bind(f,name,if *mutable{Origin::Unknown}else{origin(p,init)}),
            Stmt::Assign{target,value,op,..}=>{
                if let ExprKind::Ident(name)=&target.kind{bind(f,name,Origin::Unknown);}
                if let ExprKind::Field{base,name}=&target.kind{
                    if *op==AssignOp::Set&&exact_field(p,base,name){stores.push((key.to_owned(),value.id,origin(p,value)));}
                }
            }
            Stmt::If{then_block,else_block,..}=>{statements(p,then_block,key,f,stores);if let Some(b)=else_block{statements(p,b,key,f,stores);}},
            Stmt::While{body,..}|Stmt::Block(body)=>statements(p,body,key,f,stores),
            Stmt::For{var,body,..}=>{bind(f,var,Origin::Unknown);statements(p,body,key,f,stores);},
            _=>{}
        }
    }
}
fn direct_target(res:&Res)->Option<String>{match res{
    Res::Fn{module,name,is_extern:false,..}=>Some(format!("m{module}::{name}")),
    Res::UserMethod{key,..}=>Some(key.clone()),
    _=>None,
}}
fn collect(p:&CheckedProject)->Facts{
    let mut facts=Facts::default();
    let mut interface_methods=HashSet::new();
    for (key,def) in &p.functions{
        // Public methods/free functions can be invoked by an embedding host,
        // even when all checked internal calls happen to be visible.
        if def.is_pub||def.is_extern{facts.indirect.insert(key.clone());}
        if key.rsplit_once("::").and_then(|(owner,_)|p.structs.get(owner)).is_some_and(|d|!d.implements.is_empty()){facts.interface_targets.insert(key.clone());}
        let Some(body)=def.body.as_ref()else{continue;};
        let mut f=FunctionFacts::default();
        for (i,(name,ty)) in def.params.iter().enumerate(){
            let source=if source_kind(ty)==Some(Kind::String)&&!def.mutable_params.contains(&i)&&!def.take_params.contains(&i)&&!def.is_async&&!def.is_extern&&def.type_params.is_empty()&&def.generic_instance.is_none(){Origin::Parameter(i)}else{Origin::Unknown};
            bind(&mut f,name,source);
        }
        statements(p,body,key,&mut f,&mut facts.stores);
        let mut copy=body.clone();
        let mut direct_callees=HashSet::new();
        ast::visit_block_mut(&mut copy,&mut |e|{
            if matches!(origin(p,e),Origin::Constructor(_)){
                if facts.constructor_owners.insert(e.id,key.clone()).is_some(){facts.ambiguous_constructors.insert(e.id);}
            }
            let Some(res)=p.resolutions.get(e.id as usize)else{return;};
            if let ExprKind::Call{callee,args}=&e.kind{
                if let Some(target)=direct_target(res){
                    direct_callees.insert(callee.id);
                    facts.calls.entry(target).or_default().push(Call{caller:key.clone(),args:args.iter().map(|a|origin(p,a)).collect()});
                }
            }
            match (&e.kind,res){
                (ExprKind::StructLit{fields,..},Res::StructCtor{key:owner})=>{
                    if let Some(def)=p.structs.get(owner).filter(|d|eligible_class(d)){
                        for (name,value) in fields{
                            if def.field_type(name).and_then(source_kind)==Some(Kind::String){
                                facts.stores.push((key.clone(),value.id,origin(p,value)));
                            }
                        }
                    }
                }
                (ExprKind::Lambda{param,..},_)=>bind(&mut f,param,Origin::Unknown),
                (ExprKind::Match{arms,..},_)=>for arm in arms{pattern(&mut f,&arm.pattern);},
                (_,Res::FnRef{module,name}|Res::DelegateRef{module,name,..}|Res::ScopedCallableRef{module,name,..}|Res::Extension{module,name}) if !direct_callees.contains(&e.id)=>{
                    facts.indirect.insert(format!("m{module}::{name}"));
                }
                (_,Res::InterfaceMethod{method,..})=>{interface_methods.insert(method.clone());}
                (_,Res::ResultCombinator{callback_module,callback_name,..}|Res::OptionCombinator{callback_module,callback_name,..})=>{
                    facts.indirect.insert(format!("m{callback_module}::{callback_name}"));
                }
                _=>{}
            }
        });
        facts.functions.insert(key.clone(),f);
    }
    // A global initializer or dynamically generated callable is not direct
    // per-function provenance in this first stage. Block any involved target.
    for global in p.globals.values(){
        if let Some(mut init)=global.init.clone(){ast::visit_expr_mut(&mut init,&mut |e|{
            if let Some(res)=p.resolutions.get(e.id as usize){
                if let Some(target)=direct_target(res){facts.global_targets.insert(target.clone());facts.indirect.insert(target);}
                match res{
                    Res::FnRef{module,name}|Res::DelegateRef{module,name,..}|Res::ScopedCallableRef{module,name,..}|Res::Extension{module,name}=>{
                        facts.global_targets.insert(format!("m{module}::{name}"));
                    }
                    Res::InterfaceMethod{method,..}=>{interface_methods.insert(method.clone());}
                    Res::ResultCombinator{callback_module,callback_name,..}|Res::OptionCombinator{callback_module,callback_name,..}=>{
                        facts.global_targets.insert(format!("m{callback_module}::{callback_name}"));
                    }
                    _=>{}
                }
            }
            if let (ExprKind::StructLit{fields,..},Some(Res::StructCtor{key}))=(&e.kind,p.resolutions.get(e.id as usize)){
                if p.structs.get(key).is_some_and(|d|eligible_class(d)&&fields.iter().any(|(name,_)|d.field_type(name).and_then(source_kind)==Some(Kind::String))){facts.global_unproved=true;}
            }
            if matches!(origin(p,e),Origin::Constructor(_)){facts.ambiguous_constructors.insert(e.id);}

        });}
    }
    for (key,def) in &p.functions{
        if def.name.rsplit_once('.').is_some_and(|(_,method)|interface_methods.contains(method)){facts.interface_targets.insert(key.clone());}
    }
    facts
}
#[derive(Clone,Hash,Eq,PartialEq)]
enum Node{Binding(String,String),Param(String,usize)}
#[derive(Clone,Default)]
struct Requirements{constructors:BTreeSet<ExprId>,parameters:BTreeSet<(String,usize)>}
impl Requirements{fn merge(&mut self,other:Self){self.constructors.extend(other.constructors);self.parameters.extend(other.parameters);}}
type Proof=Option<Requirements>;
fn solve(f:&Facts,key:&str,o:&Origin,memo:&mut HashMap<Node,Proof>,active:&mut HashSet<Node>)->Proof{
    let node=match o{
        Origin::Constructor(id)=>return (!f.ambiguous_constructors.contains(id)).then(||Requirements{constructors:BTreeSet::from([*id]),..Requirements::default()}),
        Origin::Field=>return Some(Requirements::default()),
        Origin::Unknown=>return None,
        Origin::Binding(name)=>Node::Binding(key.to_owned(),name.clone()),
        Origin::Parameter(i)=>Node::Param(key.to_owned(),*i),
    };
    if let Some(result)=memo.get(&node){return result.clone();}
    if active.len()>=64||!active.insert(node.clone()){return None;}
    let result=(||match &node{
        Node::Binding(key,name)=>solve(f,key,f.functions.get(key)?.bindings.get(name)?,memo,active),
        Node::Param(key,i)=>{
            if f.global_targets.contains(key)||f.interface_targets.contains(key){return None;}
            let mut required=Requirements::default();
            required.parameters.insert((key.clone(),*i));
            // An exported or indirectly referenced concrete method has an
            // explicit typed parameter obligation, not a closed call set.
            // All *known* direct call sites still need exact source origins.
            if let Some(calls)=f.calls.get(key){
                for call in calls{
                    required.merge(solve(f,&call.caller,call.args.get(*i)?,memo,active)?);
                }
            }else if !f.indirect.contains(key){return None;}
            Some(required)
        }
    })();
    active.remove(&node);memo.insert(node,result.clone());result
}
pub(crate) fn prove(p:&CheckedProject)->Flow{
    let f=collect(p);let mut flow=Flow{global_unproved:f.global_unproved,..Flow::default()};let mut memo=HashMap::new();
    let mut store_proofs:HashMap<ExprId,Proof>=HashMap::new();
    for (key,id,o) in &f.stores{
        let proof=solve(&f,key,o,&mut memo,&mut HashSet::new());
        store_proofs.entry(*id).and_modify(|previous|{
            *previous=previous.take().zip(proof.clone()).map(|(mut a,b)|{a.merge(b);a});
        }).or_insert(proof);
    }
    for (id,proof) in store_proofs{if let Some(required)=proof{
        flow.stores.insert(id);flow.constructors.extend(required.constructors);flow.parameters.extend(required.parameters);
    }}

    flow
}
