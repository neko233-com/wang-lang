//! One or two independently inferred/explicit nominal bounds on ordinary synchronous free functions.
//! Template bodies are checked with the declared interface; only separately
//! checked class instances are executable. These rows never enter archives.
use super::{CheckedProject, Checker, FnDef, Res};
use crate::ast::{Block, Expr, ExprId, ExprKind, FnDecl, Stmt, TypeRef, TypeRefKind};
use crate::{Span, Type};
use std::collections::{HashMap, HashSet};

const DECL: &str = "E_GENERIC_BOUND_DECL";
const BODY: &str = "E_GENERIC_BOUND_BODY";
const ARG: &str = "E_GENERIC_BOUND_ARGUMENT";
const TARGET: &str = "E_GENERIC_TARGET";
const NODE_LIMIT: usize = 1024;

#[derive(Default)]
pub(super) struct NominalBounds {
    templates: HashMap<String, Template>,
    calls: HashMap<ExprId, ConcreteCall>,
}

#[derive(Clone)]
struct BoundSlot {
    interfaces:Vec<String>,
    body_interface:String,
}
struct Template {
    slots:Vec<BoundSlot>,
    sites:Vec<(ExprId,usize)>,
    proven:bool,
}

#[derive(Clone)]
struct ConcreteCall {
    template: String,
    interface: String,
    receiver: Type,
    method: String,
}

impl NominalBounds {
    pub(super) fn interface(&self, key: &str) -> Option<&str> {
        self.body_interface(key,0)
    }
    pub(super) fn body_interface(&self,key:&str,ordinal:usize)->Option<&str>{
        self.templates.get(key)?.slots.get(ordinal).map(|s|s.body_interface.as_str())
    }
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_))
}

fn scalar_spelling(ty: &TypeRef) -> bool {
    matches!(&ty.kind, TypeRefKind::Named { module: None, name, args } if args.is_empty()
        && Type::from_name(name).is_some_and(|ty| scalar(&ty)))
}

fn slot(key:&str,ty:&Type)->Option<usize>{
    match ty{Type::GenericSlot{declaration,ordinal} if declaration==key=>Some(*ordinal),_=>None}
}

fn contract_method(method: &FnDef) -> bool {
    method.type_params.is_empty() && method.annotations.is_empty()
        && method.take_params.is_empty() && method.mutable_params.is_empty()
        && method.params.iter().all(|(_, ty)| scalar(ty)) && scalar(&method.ret)
}

// This is the admitted *language* of the first bounded body, not a runtime
// recognizer. The ordinary checker still checks every value and all branches.
// Constrained objects can only be receivers of calls on the declared bound.
struct BodyShape<'a> {
    receivers: HashMap<&'a str,usize>,
    sites: Vec<(ExprId,usize,String,Span)>,
    remaining: usize,
}

impl<'a> BodyShape<'a> {
    fn inspect(key: &str, params: &'a [(String, Type)], block: &Block)
        -> Result<Vec<(ExprId,usize,String,Span)>, Span>
    {
        let mut receivers = HashMap::new();
        let mut scalars = HashSet::new();
        for (name, ty) in params {
            if let Some(ordinal)=slot(key,ty){receivers.insert(name.as_str(),ordinal); }
            else { scalars.insert(name.clone()); }
        }
        let mut shape = Self { receivers, sites: Vec::new(), remaining: NODE_LIMIT };
        shape.block(block, &mut scalars)?;
        Ok(shape.sites)
    }

    fn node(&mut self, span: Span) -> Result<(), Span> {
        self.remaining = self.remaining.checked_sub(1).ok_or(span)?;
        Ok(())
    }

    fn block(&mut self, block: &Block, names: &mut HashSet<String>) -> Result<(), Span> {
        for stmt in &block.stmts {
            self.node(block.span)?;
            match stmt {
                Stmt::Let { name, mutable: false, ty, init, .. }
                    if !self.receivers.contains_key(name.as_str()) && !names.contains(name)
                        && ty.as_ref().is_none_or(scalar_spelling) =>
                {
                    self.expr(init, names)?;
                    names.insert(name.clone());
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    self.expr(cond, names)?;
                    self.block(then_block, &mut names.clone())?;
                    if let Some(other) = else_block { self.block(other, &mut names.clone())?; }
                }
                Stmt::Block(inner) => self.block(inner, &mut names.clone())?,
                Stmt::Return { value: Some(value), .. } => self.expr(value, names)?,
                Stmt::Let { span, .. } | Stmt::Return { span, .. } => return Err(*span),
                _ => return Err(block.span),
            }
        }
        Ok(())
    }

    fn expr(&mut self, expr: &Expr, names: &HashSet<String>) -> Result<(), Span> {
        self.node(expr.span)?;
        match &expr.kind {
            ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => Ok(()),
            ExprKind::Ident(name) if names.contains(name) => Ok(()),
            ExprKind::Unary { expr, .. } => self.expr(expr, names),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left, names)?;
                self.expr(right, names)
            }
            ExprKind::Cast { expr, ty } if scalar_spelling(ty) => self.expr(expr, names),
            ExprKind::Call { callee, args } => {
                let ExprKind::Field { base, name } = &callee.kind else { return Err(callee.span) };
                let ExprKind::Ident(receiver)=&base.kind else{return Err(base.span);};
                let Some(ordinal)=self.receivers.get(receiver.as_str()) else{return Err(base.span);};
                self.sites.push((expr.id,*ordinal,name.clone(),callee.span));
                for arg in args { self.expr(arg, names)?; }
                Ok(())
            }
            _ => Err(expr.span),
        }
    }
}

impl Checker {
    pub(super) fn declare_nominal_bound(
        &mut self, module: usize, key: &str, decl: &FnDecl,
        params: &[(String, Type)], result: &Type,
    ) -> bool {
        let count=decl.type_params.len();
        if !(1..=2).contains(&count)||decl.type_bounds.is_empty()
            || decl.type_bounds.iter().any(|(index,bound)|*index>=count
                ||!matches!(&bound.kind,TypeRefKind::Named{args,..} if args.is_empty())){
            self.error_code(module,decl.span,DECL,
                "interface bounds require one or two independently bounded type parameters with exact interface names");
            return false;
        }
        if !self.ordinary_nominal_bounds||decl.is_async||decl.name=="main"
            ||!decl.annotations.is_empty()||decl.body.is_none()
            ||decl.params.iter().any(|p|p.mode!=crate::ast::ParamMode::Borrow)
            ||!scalar(result)||!(0..count).all(|ordinal|params.iter().any(|(_,ty)|slot(key,ty)==Some(ordinal)))
            ||!params.iter().all(|(_,ty)|slot(key,ty).is_some_and(|ordinal|ordinal<count)||scalar(ty)){
            self.error_code(module,decl.span,DECL,
                "an interface-bounded function needs a synchronous ordinary body, every bare bounded input and otherwise concrete scalar signature");
            return false;
        }
        let mut all_interfaces=vec![Vec::new();count];
        for (ordinal,bound) in &decl.type_bounds{
            let interface=match self.resolve_type(bound,module){
                Type::Struct(interface) if self.interfaces.contains_key(&interface)=>interface,
                _=>{self.error_code(module,bound.span,DECL,"each bound must resolve to a visible nominal interface");return false;}
            };
            let interfaces=&mut all_interfaces[*ordinal];
            if interfaces.contains(&interface){self.error_code(module,bound.span,DECL,"duplicate interface bound on the same type parameter");return false;}
            interfaces.push(interface);
        }
        let mut slots=Vec::with_capacity(count);
        for (ordinal,interfaces) in all_interfaces.into_iter().enumerate(){
            if interfaces.is_empty(){self.error_code(module,decl.span,DECL,"each type parameter requires at least one interface bound");return false;}
            // Independent receiver slots may name the same method spelling.
            let body_interface=if interfaces.len()==1{interfaces[0].clone()}else{
                let mut seen=HashSet::new();
                let mut methods=Vec::new();
                for interface in &interfaces{
                    for method in &self.interfaces[interface].methods{
                        if !seen.insert(method.name.clone()){
                            self.error_code(module,decl.span,DECL,format!("bounded interfaces declare duplicate method `{}` on one type parameter",method.name));return false;
                        }
                        methods.push(method.clone());
                    }
                }
                let union_key=format!("{key}#bounds{ordinal}");
                self.interfaces.insert(union_key.clone(),crate::checker::InterfaceDef{
                    key:union_key.clone(),module,name:format!("{} bounds {ordinal}",decl.name),
                    methods,annotations:Vec::new(),span:decl.span,is_pub:false,
                });
                union_key
            };
            slots.push(BoundSlot{interfaces,body_interface});
        }
        let sites=match BodyShape::inspect(key,params,decl.body.as_ref().unwrap()){
            Ok(sites)=>sites,
            Err(span)=>{self.error_code(module,span,BODY,"bounded bodies support scalar expressions, immutable scalar locals, branches and calls on a bounded parameter");return false;}
        };
        for (_,ordinal,method,span) in &sites{
            if !self.interfaces[&slots[*ordinal].body_interface].method(method).is_some_and(contract_method){
                self.error_code(module,*span,BODY,"bounded calls must name a plain scalar method of the receiver's own declared interface");return false;
            }
        }
        let sites=sites.into_iter().map(|(id,ordinal,_,_)|(id,ordinal)).collect();
        self.nominal_bounds.templates.insert(key.to_owned(),Template{slots,sites,proven:false});
        true
    }

    pub(super) fn nominal_bound_typed_mix(&self, project: &CheckedProject) -> Option<crate::Diagnostic> {
        // This is the frontdoors' authoritative ordinary-versus-typed
        // dispatch predicate, not a syntactic approximation or a new grant.
        if !project.uses_typed_tasks() { return None; }
        let authored = self.nominal_bounds.templates.keys().filter_map(|key| self.functions.get(key))
            .min_by_key(|f| (f.module, f.span.start))?;
        Some(crate::Diagnostic::error_code(
            Some(self.file(authored.module)), authored.span, "E_GENERIC_BOUND_TYPED_TASK",
            "an ordinary nominal bound cannot coexist with a checked typed task root",
        ))
    }

    pub(super) fn prove_nominal_bound(&mut self, f: &FnDef, prior_errors: usize) {
        if self.diagnostics.len() != prior_errors { return; }
        let Some(template)=self.nominal_bounds.templates.get(&f.key) else{return;};
        let accepted=template.sites.iter().all(|(id,ordinal)|{
            let body_interface=&template.slots[*ordinal].body_interface;
            matches!(self.resolutions.get(*id as usize),
                Some(Res::InterfaceMethod{interface:resolved,method}) if resolved==body_interface
                    &&self.interfaces[body_interface].method(method).is_some_and(contract_method))
        });
        if accepted {
            self.nominal_bounds.templates.get_mut(&f.key).unwrap().proven = true;
        } else {
            self.error_code(f.module, f.span, BODY,
                "bounded calls must resolve to a plain scalar method of a declared interface");
        }
    }

    pub(super) fn specialize_nominal_bound(
        &mut self,template:&FnDef,call:ExprId,args:&[Expr],type_args:Option<&[TypeRef]>,span:Span,
    )->Type{
        if self.in_global_init||self.async_depth!=0{
            self.error_code(self.current_module,span,TARGET,"bounded generics are available only as ordinary synchronous direct calls");return Type::Error;
        }
        let Some(bound)=self.nominal_bounds.templates.get(&template.key) else{return Type::Error;};
        if !bound.proven{return Type::Error;}
        let bound_slots=bound.slots.clone();
        if args.len()!=template.params.len(){
            self.error_code(self.current_module,span,ARG,"bounded call arity differs from its declaration");return Type::Error;
        }
        let valid=|this:&Checker,ty:&Type,ordinal:usize|matches!(ty,Type::Struct(key) if this.structs.get(key).is_some_and(|class|
            !class.is_value&&class.key==*key&&class.type_params.is_empty()&&class.generic_instance.is_none()
            &&bound_slots[ordinal].interfaces.iter().all(|interface|class.implements.contains(interface))));
        let mut concrete=vec![None;bound_slots.len()];
        if let Some(types)=type_args{
            if types.len()!=bound_slots.len(){self.error_code(self.current_module,span,ARG,"explicit bounded type argument count differs from declaration");return Type::Error;}
            for (ordinal,reference) in types.iter().enumerate(){
                let ty=self.resolve_type(reference,self.current_module);
                if !valid(self,&ty,ordinal){self.error_code(self.current_module,reference.span,ARG,"explicit bounded type argument must be an exact concrete class declaring that slot's interfaces");return Type::Error;}
                concrete[ordinal]=Some(ty);
            }
        }
        let slots:Vec<_>=template.params.iter().map(|(_,ty)|slot(&template.key,ty)).collect();
        for ((arg,(_,ty)),ordinal) in args.iter().zip(&template.params).zip(&slots){
            let Some(ordinal)=*ordinal else{if self.check_expr(arg,Some(ty)).is_error(){return Type::Error;}continue;};
            let actual=self.check_expr(arg,None);
            if !valid(self,&actual,ordinal)||concrete[ordinal].as_ref().is_some_and(|other|other!=&actual){
                self.error_code(self.current_module,arg.span,ARG,
                    format!("bounded input `{}` must be its exact concrete class declaring that slot's interfaces",template.type_params[ordinal]));return Type::Error;
            }
            concrete[ordinal]=Some(actual);
        }
        let Some(concrete)=concrete.into_iter().collect::<Option<Vec<_>>>() else{return Type::Error;};
        let Some(name)=self.enqueue_specialization(template,&slots,concrete,&template.ret,span) else{return Type::Error;};
        self.set_res(call,super::specialization::direct_resolution(template.module,name));
        template.ret.clone()
    }

    pub(super) fn rebase_nominal_bound(
        &mut self, template: &FnDef, instance: &FnDef, concrete: &[Type], span: Span,
    ) -> bool {
        let Some(bound) = self.nominal_bounds.templates.get(&template.key) else { return true };
        if concrete.len()!=bound.slots.len(){return false;}
        let slots=bound.slots.clone();
        let expected=bound.sites.clone();
        // Reconstruct exact renumbered source sites and independently proven
        // receiver ordinals, never by method name or source span alone.
        let rows=BodyShape::inspect(&template.key,&template.params,instance.body.as_ref().unwrap())
            .ok().filter(|sites|sites.len()==expected.len()).and_then(|sites|{
                expected.iter().zip(sites).map(|((origin,ordinal),(fresh,source_ordinal,source_name,_))|{
                    if *ordinal!=source_ordinal{return None;}
                    let slot=&slots[*ordinal];
                    let Res::InterfaceMethod{interface,method}=self.resolutions.get(*origin as usize)? else{return None;};
                    if *interface!=slot.body_interface||*method!=source_name{return None;}
                    let real=slot.interfaces.iter().find(|interface|self.interfaces.get(*interface).and_then(|def|def.method(method)).is_some())?;
                    Some((fresh,ConcreteCall{template:template.key.clone(),interface:real.clone(),receiver:concrete[*ordinal].clone(),method:method.clone()}))
                }).collect::<Option<Vec<_>>>()
            });
        let Some(rows) = rows else {
            self.error_code(self.current_module, span, BODY, "could not reconstruct exact bounded call sites");
            return false;
        };
        self.nominal_bounds.calls.extend(rows);
        true
    }

    pub(super) fn check_nominal_bound_call(
        &mut self, call: &Expr, receiver: &Type, name: &str, args: &[Expr], span: Span,
    ) -> Option<Type> {
        let row = self.nominal_bounds.calls.get(&call.id)?.clone();
        let target = (|| {
            if *receiver != row.receiver || name != row.method.as_str() { return None; }
            let Type::Struct(owner) = receiver else { return None };
            let class = self.structs.get(owner)?;
            if class.key != *owner || class.is_value || !class.type_params.is_empty()
                || class.generic_instance.is_some() || !class.implements.contains(&row.interface) {
                return None;
            }
            let declared = self.interfaces.get(&row.interface)?.method(name)?;
            let key = format!("{owner}::{name}");
            let actual = self.functions.get(&key)?;
            let template = self.functions.get(&row.template)?;
            if template.module != self.current_module || actual.key != key || actual.module != class.module
                || (!actual.is_pub && actual.module != self.current_module)
                || actual.is_async || actual.is_extern || actual.dll.is_some() || actual.body.is_none()
                || actual.is_specialization_template() || actual.generic_instance.is_some()
                || !contract_method(declared) || !contract_method(actual)
                || !actual.params.iter().map(|(_, ty)| ty).eq(declared.params.iter().map(|(_, ty)| ty))
                || actual.ret != declared.ret {
                return None;
            }
            Some((actual.clone(), key, owner.clone()))
        })();
        let Some((actual, key, owner)) = target else {
            self.error_code(self.current_module, span, ARG,
                "bounded call must select the exact accessible class implementation and scalar signature");
            return Some(Type::Error);
        };
        self.check_call_args(&actual, args, span);
        self.set_res(call.id, Res::UserMethod { key, owner });
        Some(actual.ret)
    }
}
