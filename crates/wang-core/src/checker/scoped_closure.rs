//! Bounded local scalar expression closures. No runtime delegate carrier:
//! snapshot scalar captures at definition, expand only direct zero-arg calls.
//! The ordinary checker and all backends still own every scalar operation.
use super::ModuleUnit;
use crate::{
    ast::{Block,Expr,ExprKind,FnDecl,Item,MatchPattern,ParamMode,Stmt,TypeRef,TypeRefKind},
    source::{Diagnostic,SourceFile,Span},
    types::Type,
};
use std::{collections::HashMap,sync::Arc};

const PREFIX:&str="$wang-scoped-closure-capture$";
const RESULT:&str="$wang-scoped-closure-result";
const MAX_CAPTURES:usize=4;
const MAX_EXPR_NODES:usize=128;
const MAX_EXPANDED_NODES:usize=4096;

pub(super) fn is_capture(name:&str)->bool { name.starts_with(PREFIX) }
pub(super) fn is_result(ty:&TypeRef)->bool {
    matches!(&ty.kind,TypeRefKind::Named{module:None,name,args} if name==RESULT&&args.is_empty())
}
pub(super) fn scalar(ty:&Type)->bool {
    matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::Float(_))
}
fn local_closure(block:&Block)->bool {
    block.stmts.iter().any(|stmt| match stmt {
        Stmt::Let{init,ty,..}=>!ty.as_ref().is_some_and(super::scoped_callable::explicit_annotation)&&matches!(&init.kind,ExprKind::Lambda{param,..} if param.is_empty()),
        Stmt::If{then_block,else_block,..}=>local_closure(then_block)||else_block.as_ref().is_some_and(local_closure),
        Stmt::For{body,..}|Stmt::While{body,..}|Stmt::Block(body)=>local_closure(body),
        _=>false,
    })
}
pub(super) fn expand(modules:&mut [ModuleUnit])->Result<(),Vec<Diagnostic>> {
    for module in modules {
        let mut counter=0usize;
        for item in &mut module.ast.items {
            let Item::Fn(f)=item else { continue; };
            if !f.body.as_ref().is_some_and(local_closure) { continue; }
            let mut expander=Expander {
                source:module.source.clone(),scopes:vec![HashMap::new()],closures:Vec::new(),
                counter:&mut counter,expanded:0,
            };
            expander.function(f).map_err(|d|vec![d])?;
        }
    }
    Ok(())
}
#[derive(Clone,Copy)]
enum Binding { Local,Closure(usize) }
struct Closure { expression:Expr,span:Span,uses:usize,nodes:usize }
struct Expander<'a> {
    source:Arc<SourceFile>,
    scopes:Vec<HashMap<String,Binding>>,
    closures:Vec<Closure>,
    counter:&'a mut usize,
    expanded:usize,
}
type Check<T> = Result<T,Diagnostic>;
impl Expander<'_> {
    fn error(&self,span:Span,code:&'static str,message:impl Into<String>)->Diagnostic {
        Diagnostic::error_code(Some(self.source.clone()),span,code,message.into())
    }
    fn binding(&self,name:&str)->Option<Binding> {
        self.scopes.iter().rev().find_map(|scope|scope.get(name).copied())
    }
    fn declare(&mut self,name:&str,binding:Binding,span:Span)->Check<()> {
        let scope=self.scopes.last_mut().expect("lexical scope");
        if scope.contains_key(name) {
            return Err(self.error(span,"E_SCOPED_CLOSURE_CONTEXT",format!("variable `{name}` already declared in this scope")));
        }
        scope.insert(name.to_owned(),binding);
        Ok(())
    }
    fn function(&mut self,f:&mut FnDecl)->Check<()> {
        if f.is_async||!f.type_params.is_empty()||f.params.iter().any(|p|p.mode!=ParamMode::Borrow)
            ||f.annotations.iter().any(|a|a.name!="Test") {
            return Err(self.error(f.span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure requires an ordinary synchronous non-generic function"));
        }
        for p in &f.params { self.declare(&p.name,Binding::Local,p.span)?; }
        self.block(f.body.as_mut().expect("source function"))?;
        for closure in &self.closures {
            if closure.uses==0 {
                return Err(self.error(closure.span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure must have at least one checked direct invocation"));
            }
        }
        Ok(())
    }
    fn block(&mut self,block:&mut Block)->Check<()> {
        self.scopes.push(HashMap::new());
        let mut next=Vec::new();
        for mut stmt in std::mem::take(&mut block.stmts) {
            if let Stmt::Let{name,mutable,ty,init,span,using_resource:false}=&mut stmt {
                if let ExprKind::Lambda{param,body}=&init.kind {
                    if param.is_empty() {
                        if ty.as_ref().is_some_and(super::scoped_callable::explicit_annotation){self.declare(name,Binding::Local,*span)?;next.push(stmt);continue;}
                        if *mutable||ty.is_some() {
                            return Err(self.error(*span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure requires an inferred const binding"));
                        }
                        let mut body=(**body).clone();
                        let mut captures=Vec::new();
                        let mut nodes=0;
                        self.capture(&mut body,&mut captures,&mut nodes)?;
                        if captures.is_empty() {
                            return Err(self.error(*span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure must snapshot at least one lexical scalar"));
                        }
                        for (original,snapshot,location) in captures {
                            next.push(Stmt::Let{name:snapshot,mutable:false,using_resource:false,ty:None,init:Expr{
                                id:0,kind:ExprKind::Ident(original),span:location,
                            },span:*span});
                        }
                        let id=self.closures.len();
                        self.closures.push(Closure{expression:body,span:*span,uses:0,nodes});
                        self.declare(name,Binding::Closure(id),*span)?;
                        continue;
                    }
                }
            }
            self.statement(&mut stmt)?;
            next.push(stmt);
        }
        block.stmts=next;
        self.scopes.pop();
        Ok(())
    }
    fn capture(&mut self,expr:&mut Expr,captures:&mut Vec<(String,String,Span)>,nodes:&mut usize)->Check<()> {
        *nodes+=1;
        if *nodes>MAX_EXPR_NODES {
            return Err(self.error(expr.span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure expression exceeds 128 nodes"));
        }
        match &mut expr.kind {
            ExprKind::Ident(name)=>{
                if !matches!(self.binding(name),Some(Binding::Local)) {
                    return Err(self.error(expr.span,"E_SCOPED_CLOSURE_CAPTURE","scoped closure may capture only lexical scalar locals or parameters"));
                }
                if let Some((_,snapshot,_))=captures.iter().find(|(original,_,_)|original==name) {
                    *name=snapshot.clone();
                } else {
                    if captures.len()==MAX_CAPTURES {
                        return Err(self.error(expr.span,"E_SCOPED_CLOSURE_CAPTURE","scoped closure supports at most four scalar captures"));
                    }
                    let snapshot=format!("{PREFIX}{}",*self.counter);
                    *self.counter+=1;
                    captures.push((name.clone(),snapshot.clone(),expr.span));
                    *name=snapshot;
                }
                Ok(())
            }
            ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Float(_)|ExprKind::Bool(_)=>Ok(()),
            ExprKind::Unary{expr,..}=>self.capture(expr,captures,nodes),
            ExprKind::Cast{expr,ty}=>{
                let allowed=matches!(&ty.kind,TypeRefKind::Named{module:None,name,args}
                    if args.is_empty()&&Type::from_name(name).as_ref().is_some_and(scalar));
                if !allowed { return Err(self.error(ty.span,"E_SCOPED_CLOSURE_CAPTURE","scoped closure casts require a numeric or bool target")); }
                self.capture(expr,captures,nodes)
            }
            ExprKind::Binary{left,right,..}=>{
                self.capture(left,captures,nodes)?;
                self.capture(right,captures,nodes)
            }
            _=>Err(self.error(expr.span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure body supports pure scalar literals, captures, unary/binary operators and scalar casts only")),
        }
    }
    fn statement(&mut self,stmt:&mut Stmt)->Check<()> {
        match stmt {
            Stmt::Let{name,init,span,..}=>{
                self.expression(init,true)?;
                self.declare(name,Binding::Local,*span)
            }
            Stmt::Assign{target,value,..}=>{
                self.expression(target,false)?;
                self.expression(value,true)
            }
            Stmt::Expr(e)=>self.expression(e,true),
            Stmt::If{cond,then_block,else_block,..}=>{
                self.expression(cond,true)?;self.block(then_block)?;
                if let Some(block)=else_block { self.block(block)?; }
                Ok(())
            }
            Stmt::While{cond,body,..}=>{ self.expression(cond,true)?;self.block(body) }
            Stmt::For{var,start,end,body,span}=>{
                self.expression(start,true)?; self.expression(end,true)?;
                self.scopes.push(HashMap::new());
                self.declare(var,Binding::Local,*span)?;
                self.block(body)?;
                self.scopes.pop();
                Ok(())
            }
            Stmt::Return{value,..}=>{ if let Some(value)=value { self.expression(value,true)?; } Ok(()) }
            Stmt::Spawn{call,..}=>self.expression(call,false),
            Stmt::Block(block)=>self.block(block),
            Stmt::Break(_)|Stmt::Continue(_)=>Ok(()),
        }
    }
    fn pattern(&mut self,pattern:&mut MatchPattern)->Check<()> {
        match pattern {
            MatchPattern::Any=>Ok(()),
            MatchPattern::InlineSum{binding:Some((name,span)),..}=>self.declare(name,Binding::Local,*span),
            MatchPattern::InlineSum{binding:None,..}=>Ok(()),
            MatchPattern::Constant(e)=>self.expression(e,false),
            MatchPattern::Sequence{items,..}=>{ for item in items { self.pattern(item)?; } Ok(()) }
        }
    }
    fn expression(&mut self,expr:&mut Expr,allow_invoke:bool)->Check<()> {
        if let ExprKind::Call{callee,args}=&expr.kind {
            if let ExprKind::Ident(name)=&callee.kind {
                if let Some(Binding::Closure(id))=self.binding(name) {
                    if !allow_invoke||!args.is_empty() {
                        return Err(self.error(expr.span,"E_SCOPED_CLOSURE_ESCAPE","scoped closure requires direct zero-argument invocation in its owning function"));
                    }
                    let closure=&mut self.closures[id];
                    self.expanded+=closure.nodes;
                    if self.expanded>MAX_EXPANDED_NODES {
                        return Err(self.error(expr.span,"E_SCOPED_CLOSURE_CONTEXT","scoped closure expansion exceeds 4096 scalar nodes per function"));
                    }
                    closure.uses+=1;
                    let expression=closure.expression.clone();
                    // A synthetic cast freezes the scalar result's own type
                    // before surrounding context can widen or infer it.
                    expr.kind=ExprKind::Cast{expr:Box::new(expression),ty:TypeRef::named(RESULT,expr.span)};
                    return Ok(());
                }
            }
        }
        match &mut expr.kind {
            ExprKind::Ident(name) if matches!(self.binding(name),Some(Binding::Closure(_)))=>
                Err(self.error(expr.span,"E_SCOPED_CLOSURE_ESCAPE","scoped closure cannot escape, alias or be reassigned")),
            ExprKind::Ident(_)|ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Float(_)|ExprKind::Bool(_)|ExprKind::BytesLit(_)|ExprKind::EnumVariant{..}=>Ok(()),
            ExprKind::Unary{expr,..}|ExprKind::Cast{expr,..}=>self.expression(expr,allow_invoke),
            ExprKind::Await(expr)=>self.expression(expr,false),
            ExprKind::Lambda{param,body}=>{
                self.scopes.push(HashMap::new());
                if !param.is_empty(){self.declare(param,Binding::Local,expr.span)?;}
                self.expression(body,false)?; self.scopes.pop(); Ok(())
            }
            ExprKind::Match{subject,arms}=>{
                self.expression(subject,allow_invoke)?;
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.pattern(&mut arm.pattern)?;
                    if let Some(guard)=&mut arm.guard {self.expression(guard,allow_invoke)?;}
                    self.expression(&mut arm.result,allow_invoke)?;self.scopes.pop();
                }
                Ok(())
            }
            ExprKind::Str(parts)=>{
                for part in parts {if let crate::ast::StrSeg::Expr(e)=part {self.expression(e,allow_invoke)?;}}
                Ok(())
            }
            ExprKind::Binary{left,right,..}|ExprKind::Range{start:left,end:right}|ExprKind::Index{base:left,index:right}=>{
                self.expression(left,allow_invoke)?;self.expression(right,allow_invoke)
            }
            ExprKind::Call{callee,args}=>{
                self.expression(callee,allow_invoke)?;
                for arg in args {self.expression(arg,allow_invoke)?;}
                Ok(())
            }
            ExprKind::TypeApply{callee,..}|ExprKind::Field{base:callee,..}=>self.expression(callee,false),
            ExprKind::Array(items)=>{for item in items {self.expression(item,allow_invoke)?;}Ok(())}
            ExprKind::StructLit{fields,..}=>{for (_,value) in fields {self.expression(value,allow_invoke)?;}Ok(())}
        }
    }
}
