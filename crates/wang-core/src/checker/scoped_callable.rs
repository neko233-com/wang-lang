//! Explicit borrowed scalar closure admission. A declaration builds one real
//! private thunk and records its exact ordered lexical snapshot captures.
use super::*;
use crate::ir::{
    delegate::DelegateSig,
    scoped_callable::{ScopedCallableSig,MAX_CAPTURES,MAX_CREATOR_SITES,THUNK_PREFIX,OWNED_THUNK_PREFIX},
};

pub(super) fn has_boundary(params:&[(String,Type)],ret:&Type)->bool{
    matches!(ret,Type::ScopedCallable(_)|Type::OwnedCallable(_))||params.iter().any(|(_,t)|matches!(t,Type::ScopedCallable(_)|Type::OwnedCallable(_)))
}
pub(super) fn valid_boundary(params:&[(String,Type)],ret:&Type)->bool{
    let scalar=|t:&Type|super::scoped_closure::scalar(t);
    let owned=matches!(ret,Type::OwnedCallable(_))||params.iter().any(|(_,t)|matches!(t,Type::OwnedCallable(_)));
    if owned{
        return (*ret==Type::Void||scalar(ret)||matches!(ret,Type::OwnedCallable(t) if ScopedCallableSig::from_owned_return(t).is_some()))
            &&params.iter().filter(|(_,t)|matches!(t,Type::OwnedCallable(_))).count()<=4
            &&params.iter().all(|(_,t)|scalar(t)||matches!(t,Type::OwnedCallable(t) if ScopedCallableSig::from_owned_return(t).is_some()));
    }
    (*ret==Type::Void||scalar(ret))&&params.iter().all(|(_,t)|scalar(t)||matches!(t,Type::ScopedCallable(ret) if ScopedCallableSig::from_return(ret).is_some()))
}
pub(super) fn explicit_annotation(t:&TypeRef)->bool{
    matches!(&t.kind,TypeRefKind::Function{scoped:true,..})
}
pub(super) fn creator_body(body:&Block)->bool{
    body.stmts.iter().any(|stmt|matches!(stmt,Stmt::Let{ty:Some(t),..} if explicit_annotation(t)))
}
impl Checker{
    fn gather_callable_captures(&self,expr:&Expr,out:&mut Vec<(String,Type)>,nodes:&mut usize)->Result<(),(Span,&'static str)>{
        *nodes+=1;
        if *nodes>128{return Err((expr.span,"scoped callable expression exceeds 128 nodes"));}
        match &expr.kind{
            ExprKind::Ident(name)=>{
                let ty=self.lookup_local(name).filter(|l|l.using_resource.is_none()).map(|l|l.ty.clone()).ok_or((expr.span,"capture must be a lexical local or parameter, not a using resource owner"))?;
                if !super::scoped_closure::scalar(&ty){return Err((expr.span,"capture must have an exact concrete primitive scalar type"));}
                if !out.iter().any(|(n,_)|n==name){
                    if out.len()>=MAX_CAPTURES{return Err((expr.span,"at most four lexical scalar captures"));}
                    out.push((name.clone(),ty));
                }
                Ok(())
            }
            ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Float(_)|ExprKind::Bool(_)=>Ok(()),
            ExprKind::Unary{expr,..}=>self.gather_callable_captures(expr,out,nodes),
            ExprKind::Cast{expr,ty}=>{
                if !matches!(&ty.kind,TypeRefKind::Named{module:None,name,args} if args.is_empty()&&Type::from_name(name).as_ref().is_some_and(super::scoped_closure::scalar)){
                    return Err((ty.span,"scoped callable cast requires a concrete scalar target"));
                }
                self.gather_callable_captures(expr,out,nodes)
            }
            ExprKind::Binary{left,right,..}=>{
                self.gather_callable_captures(left,out,nodes)?;
                self.gather_callable_captures(right,out,nodes)
            }
            _=>Err((expr.span,"scoped callable thunk body supports only pure scalar operators, captures, literals and casts")),
        }
    }
    pub(super) fn check_callable_binding(&mut self,name:&str,mutable:bool,annotation:Option<&TypeRef>,init:&Expr,span:Span)->bool{
        let Some(annotation)=annotation.filter(|t|explicit_annotation(t)) else{return false};
        let ty=self.resolve_type(annotation,self.current_module);
        let (ret,owned)=match ty{Type::ScopedCallable(ret)=>(ret,false),Type::OwnedCallable(ret)=>(ret,true),_=>return true};
        let Some(signature)=(if owned{ScopedCallableSig::from_owned_return(&ret)}else{ScopedCallableSig::from_return(&ret)}) else{return true;};
        if owned&&!matches!(init.kind,ExprKind::Lambda{..}){
            let ty=Type::OwnedCallable(ret);
            self.check_owned_callable_operand(init,&ty);
            self.declare(name,ty,mutable,span);
            return true;
        }
        if (!owned&&mutable)||!self.runtime_delegate_context||self.in_global_init||self.loop_depth!=0||self.scopes.len()!=2{
            self.error_code(self.current_module,span,"E_SCOPED_CALLABLE_CONTEXT","scoped callable requires a top-level immutable declaration in an ordinary synchronous free function");
            return true;
        }
        let ExprKind::Lambda{param,body}= &init.kind else{
            self.error_code(self.current_module,init.span,"E_SCOPED_CALLABLE_CONTEXT","explicit scoped callable requires a checked zero-argument capturing lambda");return true;
        };
        if !param.is_empty()||self.scoped_callable_creations>=MAX_CREATOR_SITES{
            self.error_code(self.current_module,span,"E_SCOPED_CALLABLE_CONTEXT","scoped callable supports zero arguments and at most four static creation sites per function");return true;
        }
        let mut captures=Vec::new();let mut nodes=0;
        if let Err((at,message))=self.gather_callable_captures(body,&mut captures,&mut nodes){
            self.error_code(self.current_module,at,"E_SCOPED_CALLABLE_CAPTURE",message);return true;
        }
        let capture_types=captures.iter().map(|(_,t)|t.clone()).collect::<Vec<_>>();
        let Some(capture_signature)=signature.capture_signature(&capture_types) else{
            self.error_code(self.current_module,span,"E_SCOPED_CALLABLE_CAPTURE","scoped callable must snapshot one to four exact scalar captures");return true;
        };
        let module=self.current_module;
        let target=loop{
            let prefix=if owned{OWNED_THUNK_PREFIX}else{THUNK_PREFIX};
            let candidate=format!("{prefix}{}",self.lambda_counter);self.lambda_counter+=1;
            if !self.functions.contains_key(&format!("m{module}::{candidate}")){break candidate;}
        };
        let key=format!("m{module}::{target}");
        let thunk=FnDef{key:key.clone(),module,name:target.clone(),type_params:Vec::new(),params:captures.clone(),
            take_params:Default::default(),mutable_params:Default::default(),generic_instance:None,ret:(*ret).clone(),
            body:Some(Block{stmts:vec![Stmt::Return{value:Some((**body).clone()),span:body.span}],span:init.span}),
            statements:Default::default(),annotations:Vec::new(),span:init.span,is_pub:false,is_extern:false,is_async:false,dll:None};
        self.functions.insert(key.clone(),thunk);
        self.pending_lambdas.push(key);
        self.scoped_callable_creations+=1;
        let ty=if owned{Type::OwnedCallable(ret)}else{Type::ScopedCallable(ret)};
        self.set_type(init.id,ty.clone());
        self.set_res(init.id,Res::ScopedCallableRef{module,name:target,captures,signature,capture_signature});
        self.declare(name,ty,owned&&mutable,span);
        true
    }
    pub(super) fn check_owned_callable_operand(&mut self,arg:&Expr,want:&Type)->Type{
        if !self.runtime_delegate_context||self.in_global_init||self.loop_depth!=0
            ||self.owned_callable_sites>=32||!matches!(arg.kind,ExprKind::Ident(_)|ExprKind::Call{..}) {
            self.error_code(self.current_module,arg.span,"E_OWNED_CALLABLE_ESCAPE","owned closure requires an exact private synchronous value operand outside a loop");
            self.set_type(arg.id,Type::Error);return Type::Error;
        }
        self.owned_callable_sites+=1;
        let prior=self.scoped_callable_operand.replace(arg.id);
        let actual=self.check_expr(arg,Some(want));
        self.scoped_callable_operand=prior;
        actual
    }
    pub(super) fn check_callable_arg(&mut self,arg:&Expr,want:&Type){
        if !self.runtime_delegate_context||self.in_global_init||!matches!(&arg.kind,ExprKind::Ident(name) if self.lookup_local(name).is_some_and(|l| &l.ty==want)){
            self.error_code(self.current_module,arg.span,"E_SCOPED_CALLABLE_ESCAPE","borrowed scoped callable requires a live exact lexical local or parameter passed to an ordinary private synchronous helper");return;
        }
        let prior=self.scoped_callable_operand.replace(arg.id);
        self.check_expr(arg,Some(want));
        self.scoped_callable_operand=prior;
    }
    pub(super) fn check_callable_call(&mut self,call:&Expr,callee:&Expr,args:&[Expr])->Option<Type>{
        let ExprKind::Ident(name)=&callee.kind else{return None};
        let ty=self.lookup_local(name)?.ty.clone();
        let sig=match &ty{Type::ScopedCallable(ret)=>ScopedCallableSig::from_return(ret),Type::OwnedCallable(ret)=>ScopedCallableSig::from_owned_return(ret),_=>None}?;
        if !args.is_empty()||!self.runtime_delegate_context||self.in_global_init{
            self.error_code(self.current_module,call.span,"E_SCOPED_CALLABLE_SIGNATURE","scoped callable invocation requires zero arguments in an ordinary synchronous free function");
            return Some(Type::Error);
        }
        self.set_type(callee.id,ty);
        self.set_res(call.id,Res::ScopedCallableCall{signature:sig});
        Some(sig.result().ty())
    }
}
