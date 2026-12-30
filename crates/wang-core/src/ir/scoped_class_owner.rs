//! Bounded checked lexical class ownership and direct nonescaping borrow proof.
use crate::{ast::{Block, Expr, ExprId, ExprKind, MatchPattern, Stmt, StrSeg}, checker::{CheckedProject, FnDef, Res}, ir::ConstructorPlan, Type};
use std::collections::{BTreeMap, HashMap};

const MAX_NODES:usize=64;
const MAX_CANDIDATES:usize=256;
const MAX_FIELDS:usize=256;
const MAX_DEPTH:usize=8;
const MAX_SUMMARIES:usize=128;
const MAX_VISITS:usize=1_048_576;

#[derive(Clone,Debug)]
pub struct ClassLayout { pub key:String, pub field_count:usize, pub owned_fields:Vec<usize> }
#[derive(Clone,Debug)]pub struct ClassMoveLayout{pub source:String,pub owner:String,pub root:ExprId,pub constructors:Vec<ExprId>}
#[derive(Clone,Debug)]pub struct TakeMatchPlan{pub binding:String,pub root:ExprId,pub take_arm:ExprId}
#[derive(Clone,Debug,Default)]
pub struct ScopedClassPlan { pub constructors:BTreeMap<ExprId,ClassLayout>, pub roots:Vec<ExprId>, pub borrow_params:BTreeMap<(String,usize),String>,pub moves:BTreeMap<ExprId,ClassMoveLayout>,pub move_nodes:std::collections::BTreeSet<ExprId>,pub take_calls:std::collections::BTreeSet<ExprId>,pub take_reinit:std::collections::BTreeSet<ExprId>,pub take_formals:std::collections::BTreeSet<usize>,pub take_matches:BTreeMap<ExprId,TakeMatchPlan> }

fn scalar(project:&CheckedProject,ty:&Type)->bool{
    match ty {
        Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Bool=>true,
        Type::Enum(key)=>project.enums.get(key).is_some_and(|def|def.variants.iter().all(|v|v.case_signature.is_none())),
        _=>false,
    }
}

/// Exact first stage: private synchronous direct scalar-class var formals.
pub(crate) fn wbc_class_mut_formals(project:&CheckedProject,f:&FnDef)->bool{
    !f.mutable_params.is_empty()&&f.take_params.is_empty()&&f.key==format!("m{}::{}",f.module,f.name)
        &&!f.is_pub&&!f.is_extern&&!f.is_async&&f.body.is_some()&&f.type_params.is_empty()
        &&f.generic_instance.is_none()&&f.annotations.is_empty()&&f.name!="main"
        &&(f.ret==Type::Void||scalar(project,&f.ret))
        &&f.mutable_params.iter().all(|&i|matches!(f.params.get(i),Some((_,Type::Struct(key))) if
            project.structs.get(key).is_some_and(|d|!d.is_value&&d.type_params.is_empty()
                &&d.generic_instance.is_none()&&d.implements.is_empty()&&d.annotations.is_empty()
                &&!d.fields.is_empty()&&d.fields.len()<=16&&d.readonly_fields.is_empty()
                &&d.private_fields.is_empty()&&d.fields.iter().all(|(_,ty,annotations)|annotations.is_empty()&&scalar(project,ty)))))
}
/// One last taken scalar class, preceded only by scalar values. No owned
/// return, mixed var/take, public/dynamic or arbitrary Ref ABI.
pub(crate) fn wbc_class_take_formals(project:&CheckedProject,f:&FnDef)->bool{
    let Some(last)=f.params.len().checked_sub(1)else{return false;};
    f.take_params.as_ref()==[last]&&f.mutable_params.is_empty()&&f.key==format!("m{}::{}",f.module,f.name)
        &&!f.is_pub&&!f.is_extern&&!f.is_async&&f.body.is_some()&&f.type_params.is_empty()
        &&f.generic_instance.is_none()&&f.annotations.is_empty()&&f.name!="main"
        &&(f.ret==Type::Void||scalar(project,&f.ret))
        &&f.params[..last].iter().all(|(_,ty)|scalar(project,ty))
        &&matches!(&f.params[last].1,Type::Struct(key) if scalar_class(project,key))
}
fn scalar_class(project:&CheckedProject,key:&str)->bool{
    project.structs.get(key).is_some_and(|d|!d.is_value&&d.type_params.is_empty()
        &&d.generic_instance.is_none()&&d.implements.is_empty()&&d.annotations.is_empty()
        &&!d.fields.is_empty()&&d.fields.len()<=16&&d.readonly_fields.is_empty()
        &&d.private_fields.is_empty()&&d.fields.iter().all(|(_,ty,annotations)|annotations.is_empty()&&scalar(project,ty)))
}
fn constructor_tree(project:&CheckedProject,expr:&Expr,depth:usize,rows:&mut BTreeMap<ExprId,ClassLayout>,fields:&mut usize)->Option<bool>{
    if depth>MAX_DEPTH||rows.len()>=MAX_NODES{return None;}
    let plan=ConstructorPlan::lower(project,expr).ok()?;
    let def=plan.definition;
    if def.is_value||!def.type_params.is_empty()||def.generic_instance.is_some()||def.fields.is_empty()||def.fields.len()>16{return None;}
    *fields=fields.checked_add(def.fields.len())?;if *fields>MAX_FIELDS{return None;}
    let mut owned_fields=Vec::new();let mut owning=false;
    for field in plan.initializers(){
        let field=field.ok()?;
        if project.types.get(field.expression.id as usize)!=Some(field.ty){return None;}
        match field.ty {
            Type::RcOption(_)=>{owned_fields.push(field.index);owning=true;},
            Type::Struct(_) => {owning|=constructor_tree(project,field.expression,depth+1,rows,fields)?;},
            ty if scalar(project,ty)=>{},
            _=>return None,
        }
    }
    if rows.insert(expr.id,ClassLayout{key:def.key.clone(),field_count:def.fields.len(),owned_fields}).is_some(){return None;}
    Some(owning)
}

fn declaration_candidates<'a>(block:&'a Block,out:&mut Vec<(&'a str,&'a Expr)>,limit:&mut usize)->Option<()> {
    for stmt in &block.stmts{
        *limit=limit.checked_sub(1)?;
        match stmt{
            Stmt::Let{name,mutable:false,using_resource:false,init,..} if matches!(init.kind,ExprKind::StructLit{..})=>{if out.len()>=MAX_CANDIDATES{return None;}out.push((name,init));},
            Stmt::If{then_block,else_block,..}=>{declaration_candidates(then_block,out,limit)?;if let Some(b)=else_block{declaration_candidates(b,out,limit)?;}},
            Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>declaration_candidates(body,out,limit)?,
            _=>{}
        }
    }Some(())
}

#[derive(Clone,Copy)]
enum Status { Visiting, Accepted, Rejected }
struct Proof<'p>{project:&'p CheckedProject, memo:HashMap<(String,usize),Status>, visits:usize, source_move:Option<(ExprId,u32)>,native_borrow_alias:bool,allow_var:bool,var_seen:bool}
impl Proof<'_>{
    fn tick(&mut self)->bool{if self.visits>=MAX_VISITS{return false;}self.visits+=1;true}
    fn summary(&mut self,callee:&FnDef,slot:usize)->bool{
        let key=(callee.key.clone(),slot);
        if let Some(status)=self.memo.get(&key){return matches!(status,Status::Accepted);}
        if self.memo.len()>=MAX_SUMMARIES||callee.is_async||callee.is_extern||!callee.type_params.is_empty()||callee.generic_instance.is_some()||!callee.take_params.is_empty()||(!callee.mutable_params.is_empty()&&!(self.allow_var&&wbc_class_mut_formals(self.project,callee))){return false;}
        let Some((name,Type::Struct(owner)))=callee.params.get(slot)else{return false;};
        if callee.params.iter().enumerate().any(|(i,(n,_))|i!=slot&&n==name){return false;}
        self.memo.insert(key.clone(),Status::Visiting);
        // A lexical source move belongs to its own frame, never a callee parameter.
        let source_move=self.source_move.take();
        let accepted=callee.body.as_ref().is_some_and(|body|self.block(body,name,owner,None));
        self.source_move=source_move;
        self.memo.insert(key,if accepted{Status::Accepted}else{Status::Rejected});accepted
    }
    // Return the exact class key only for a direct checked class path derived
    // from the uniquely named root/parameter. A nonclass field is a value.
    fn origin<'e>(&self,expr:&'e Expr,name:&str,owner:&str,depth:usize)->Option<&str>{
        if depth>MAX_DEPTH||!matches!(self.project.resolutions.get(expr.id as usize),Some(Res::None)){return None;}
        let Type::Struct(key)=self.project.types.get(expr.id as usize)? else{return None;};
        match &expr.kind{
            ExprKind::Ident(binding) if binding==name&&key==owner=>Some(key),
            ExprKind::Field{base,name:field}=>{
                let parent=self.origin(base,name,owner,depth+1)?;
                let def=self.project.structs.get(parent)?;
                (!def.is_value&&def.field_type(field)==Some(&Type::Struct(key.clone()))).then_some(key.as_str())
            },
            _=>None,
        }
    }
    fn checked_field_receiver(&self,expr:&Expr,base:&Expr,field:&str,name:&str,owner:&str,read:bool)->bool{
        let Some(parent)=self.origin(base,name,owner,0)else{return false;};
        if !matches!(self.project.resolutions.get(expr.id as usize),Some(Res::None)){return false;}
        let Ok(crate::ir::FieldPlan::Instance(member))=crate::ir::FieldPlan::lower(self.project,expr)else{return false;};
        if member.receiver.id!=base.id||member.name!=field||member.definition.key!=parent||member.definition.is_value{return false;}
        let Some(slot)=member.slot()else{return false;};
        let Some(actual)=self.project.types.get(expr.id as usize)else{return false;};
        // Contextual widening changes the checked expression carrier, not
        // the nominal field. The existing WBC emitter reads the declared
        // signed I32 slot then performs the checked I32-to-I64 widening.
        // No new class owner, erased reference or mutation proof is granted.
        slot.ty==actual || (read&&self.allow_var&&matches!((slot.ty,actual),
            (Type::Int(crate::types::IntTy::I32),Type::Int(crate::types::IntTy::I64))))
    }
    fn exact_assignment_target(&self,expr:&Expr,name:&str,owner:&str)->bool{
        if let ExprKind::Field{base,name:field}=&expr.kind {
            if self.origin(base,name,owner,0).is_some(){
                return self.checked_field_receiver(expr,base,field,name,owner,false);
            }
        }
        true
    }
    fn pattern(&mut self,pattern:&MatchPattern,name:&str,owner:&str)->bool{
        match pattern{
            MatchPattern::Any=>true,
            MatchPattern::InlineSum{binding,..}=>binding.as_ref().is_none_or(|(n,_)|n!=name),
            MatchPattern::Constant(e)=>self.expr(e,name,owner,false),
            MatchPattern::Sequence{items,..}=>items.iter().all(|p|self.pattern(p,name,owner)),
        }
    }
    fn expr(&mut self,expr:&Expr,name:&str,owner:&str,allowed:bool)->bool{
        if !self.tick(){return false;}
        if let Some((site,end))=self.source_move{
            if matches!(&expr.kind,ExprKind::Ident(binding) if binding==name){
                if expr.id==site{return self.origin(expr,name,owner,0).is_some();}
                if expr.span.start>=end{return false;}
            }
        }
        if self.origin(expr,name,owner,0).is_some()&&!allowed{return false;}
        match &expr.kind{
            ExprKind::Ident(binding) if binding==name=>allowed&&self.origin(expr,name,owner,0).is_some(),
            ExprKind::Ident(_)|ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Float(_)|ExprKind::Bool(_)|ExprKind::BytesLit(_)|ExprKind::EnumVariant{..}=>true,
            ExprKind::Field{base,name:field}=>{
                let field_ok=self.checked_field_receiver(expr,base,field,name,owner,true);
                self.expr(base,name,owner,field_ok)
            },
            ExprKind::Call{callee,args}=>{
                if !self.expr(callee,name,owner,false){return false;}
                for (i,arg) in args.iter().enumerate(){
                    let key=self.origin(arg,name,owner,0).map(str::to_owned);
                    let permit=if let Some(key)=key{
                        let Some(Res::Fn{module,name:target,is_extern:false,take_params,mutable_params,..})=self.project.resolutions.get(expr.id as usize)else{return false;};
                        if !take_params.is_empty(){return false;}
                        let target=format!("m{module}::{target}");
                        let project=self.project;
                        let Some(def)=project.functions.get(&target)else{return false;};
                        if def.params.len()!=args.len()||!def.params.get(i).is_some_and(|(_,ty)|ty==&Type::Struct(key)){return false;}
                        if !mutable_params.is_empty(){
                            if !self.allow_var||!wbc_class_mut_formals(project,def){return false;}
                            if mutable_params.binary_search(&i).is_ok(){
                                if !matches!(&arg.kind,ExprKind::Ident(binding) if binding==name){return false;}
                                self.var_seen=true;
                            }
                        }
                        if !self.summary(def,i){return false;}true
                    }else{false};
                    if !self.expr(arg,name,owner,permit){return false;}
                }true
            },
            ExprKind::Unary{expr,..}|ExprKind::Cast{expr,..}=>self.expr(expr,name,owner,false),
            ExprKind::Await(_)|ExprKind::Lambda{..}=>false,
            ExprKind::TypeApply{callee,..}=>self.expr(callee,name,owner,false),
            ExprKind::Binary{left,right,..}|ExprKind::Range{start:left,end:right}|ExprKind::Index{base:left,index:right}=>self.expr(left,name,owner,false)&&self.expr(right,name,owner,false),
            ExprKind::Str(parts)=>parts.iter().all(|part|match part{StrSeg::Text(_)=>true,StrSeg::Expr(e)=>self.expr(e,name,owner,false)}),
            ExprKind::Array(items)=>items.iter().all(|e|self.expr(e,name,owner,false)),
            ExprKind::StructLit{fields,..}=>fields.iter().all(|(_,e)|self.expr(e,name,owner,false)),
            ExprKind::Match{subject,arms}=>self.expr(subject,name,owner,false)&&arms.iter().all(|arm|self.pattern(&arm.pattern,name,owner)&&arm.guard.as_ref().is_none_or(|e|self.expr(e,name,owner,false))&&self.expr(&arm.result,name,owner,false)),
        }
    }
    fn block(&mut self,body:&Block,name:&str,owner:&str,declaration:Option<ExprId>)->bool{
        for stmt in &body.stmts{
            if !self.tick(){return false;}
            let ok=match stmt{
                Stmt::Let{name:binding,init,..}=>{
                    if self.native_borrow_alias&&declaration.is_none()&&binding!=name&&matches!(&init.kind,ExprKind::Ident(source) if source==name)&&self.origin(init,name,owner,0)==Some(owner){
                        // This is a borrowed formal, never a local owner move.
                        // Prove the exact alias lexical suffix independently;
                        // no field/return/container/capture escape or overwrite.
                        self.block(body,binding,owner,Some(init.id))
                    }else{(binding!=name||declaration==Some(init.id))&&self.expr(init,name,owner,false)}
                },
                Stmt::Assign{target,value,..}=>self.origin(target,name,owner,0).is_none()&&self.exact_assignment_target(target,name,owner)&&self.expr(target,name,owner,false)&&self.expr(value,name,owner,false),
                Stmt::Expr(e)=>self.expr(e,name,owner,false),
                Stmt::If{cond,then_block,else_block,..}=>self.expr(cond,name,owner,false)&&self.block(then_block,name,owner,declaration)&&else_block.as_ref().is_none_or(|b|self.block(b,name,owner,declaration)),
                Stmt::While{cond,body,..}=>self.expr(cond,name,owner,false)&&self.block(body,name,owner,declaration),
                Stmt::For{var,start,end,body,..}=>var!=name&&self.expr(start,name,owner,false)&&self.expr(end,name,owner,false)&&self.block(body,name,owner,declaration),
                Stmt::Return{value,..}=>value.as_ref().is_none_or(|e|self.expr(e,name,owner,false)),
                Stmt::Block(body)=>self.block(body,name,owner,declaration),
                Stmt::Break(_)|Stmt::Continue(_)=>true,
                Stmt::Spawn{..}=>false,
            };if !ok{return false;}
        }true
    }
}

// Each entry is one lexical generation, never a project-wide class whitelist.
// The verifier separately proves every actual WBC use of selected roots.
#[derive(Clone,Copy)] enum ScalarOrigin { Fresh(ExprId), TakenFormal, Consumed, ConditionalConsumed, Other }
struct ScalarFlow<'p>{project:&'p CheckedProject,scopes:Vec<HashMap<String,ScalarOrigin>>,constructors:BTreeMap<ExprId,ClassLayout>,chosen:std::collections::BTreeSet<ExprId>,take_calls:std::collections::BTreeSet<ExprId>,reinit:std::collections::BTreeSet<ExprId>,seen_fresh:std::collections::BTreeSet<ExprId>,take_matches:BTreeMap<ExprId,TakeMatchPlan>,visits:usize}
impl ScalarFlow<'_>{
    fn tick(&mut self)->Option<()>{self.visits=self.visits.checked_add(1)?;(self.visits<=MAX_VISITS).then_some(())}
    fn binding(&self,name:&str)->Option<ScalarOrigin>{self.scopes.iter().rev().find_map(|scope|scope.get(name).copied())}
    fn binding_mut(&mut self,name:&str)->Option<&mut ScalarOrigin>{self.scopes.iter_mut().rev().find_map(|scope|scope.get_mut(name))}
    fn fresh(&mut self,expr:&Expr)->Option<ScalarOrigin>{
        let Some(Type::Struct(key))=self.project.types.get(expr.id as usize)else{return Some(ScalarOrigin::Other);};
        if !matches!(expr.kind,ExprKind::StructLit{..})||!scalar_class(self.project,key){return Some(ScalarOrigin::Other);}
        let mut rows=BTreeMap::new();let mut fields=0;
        if constructor_tree(self.project,expr,0,&mut rows,&mut fields)!=Some(false)||rows.len()!=1{return None;}
        if self.constructors.len()>=MAX_CANDIDATES{return None;}
        self.constructors.insert(expr.id,rows.remove(&expr.id)?);Some(ScalarOrigin::Fresh(expr.id))
    }
    fn operand(&mut self,arg:&Expr,nominal:&str,take:bool)->Option<()>{
        if self.project.types.get(arg.id as usize)!=Some(&Type::Struct(nominal.to_owned())){return None;}
        let origin=match &arg.kind{
            ExprKind::Ident(name) if matches!(self.project.resolutions.get(arg.id as usize),Some(Res::None))=>self.binding(name)?,
            ExprKind::StructLit{..} if take=>self.fresh(arg)?,
            _=>return None,
        };
        match origin{ScalarOrigin::Fresh(id)=>{self.chosen.insert(id);},ScalarOrigin::TakenFormal=>{},_=>return None}
        if take{if let ExprKind::Ident(name)=&arg.kind{*self.binding_mut(name)?=ScalarOrigin::Consumed;}}
        Some(())
    }
    // Initial branch cohort: one guarded Some, one unguarded Some, then
    // None. Exactly one successful scalar arm calls the checked take target.
    // The outer scalar class is fresh, untouched, unaliased, and inaccessible
    // after the join on EVERY path; non-taking successful arms retire it.
    fn conditional_match(&mut self,e:&Expr,subject:&Expr,arms:&[crate::ast::MatchArm],depth:usize)->Option<()>{
        use crate::types::{InlineSum,InlineVariant,SumPayload};
        if !self.take_matches.is_empty()||!self.take_calls.is_empty()
            ||self.project.types.get(subject.id as usize)!=Some(&Type::InlineSum(InlineSum::Option(SumPayload::Bool)))
            ||!scalar(self.project,self.project.types.get(e.id as usize)?)||arms.len()!=3{return None;}
        let [first,second,last]=arms else{return None;};
        if !matches!(first.pattern,MatchPattern::InlineSum{variant:InlineVariant::Some,..})||first.guard.is_none()
            ||!matches!(second.pattern,MatchPattern::InlineSum{variant:InlineVariant::Some,..})||second.guard.is_some()
            ||!matches!(last.pattern,MatchPattern::InlineSum{variant:InlineVariant::None,binding:None})||last.guard.is_some(){return None;}
        let mut candidate=None;
        for arm in arms{
            let ExprKind::Call{args,..}=&arm.result.kind else{continue;};
            let Some(Res::Fn{module,name,is_extern:false,..})=self.project.resolutions.get(arm.result.id as usize)else{continue;};
            let f=self.project.functions.get(&format!("m{module}::{name}"))?;
            if !wbc_class_take_formals(self.project,f){continue;}
            if candidate.is_some()||args.len()!=f.params.len(){return None;}
            let arg=args.last()?;let ExprKind::Ident(binding)=&arg.kind else{return None;};
            let ScalarOrigin::Fresh(root)=self.binding(binding)? else{return None;};
            if self.seen_fresh.contains(&root)||!matches!(self.project.resolutions.get(arg.id as usize),Some(Res::None))
                ||self.project.types.get(arg.id as usize)!=Some(&f.params.last()?.1){return None;}
            candidate=Some((arm.result.id,binding.clone(),root));
        }
        let (take_arm,binding,root)=candidate?;
        // Block all uses of this lexical generation in the subject, guards,
        // other results and later expressions (including assignment/reinit).
        *self.binding_mut(&binding)?=ScalarOrigin::ConditionalConsumed;
        let chosen=self.chosen.clone();
        self.expr(subject,depth)?;
        for arm in arms{
            let pattern_binding=match &arm.pattern{MatchPattern::InlineSum{binding,..}=>binding.as_ref().map(|(n,_)|n),_=>return None};
            if pattern_binding.is_some_and(|n|n==&binding){return None;}
            self.scopes.push(HashMap::new());
            if let Some(name)=pattern_binding{self.scopes.last_mut()?.insert(name.clone(),ScalarOrigin::Other);}
            if let Some(guard)=&arm.guard{self.expr(guard,depth)?;}
            if !scalar(self.project,self.project.types.get(arm.result.id as usize)?){return None;}
            if arm.result.id==take_arm{
                let ExprKind::Call{callee,args}=&arm.result.kind else{return None;};
                self.expr(callee,depth)?;
                for arg in &args[..args.len()-1]{self.expr(arg,depth)?;}
            }else{self.expr(&arm.result,depth)?;}
            self.scopes.pop()?;
            if !self.take_calls.is_empty()||!self.take_matches.is_empty()||self.chosen!=chosen{return None;}
        }
        self.chosen.insert(root);self.take_calls.insert(take_arm);
        self.take_matches.insert(e.id,TakeMatchPlan{binding,root,take_arm});Some(())
    }
    fn expr(&mut self,e:&Expr,depth:usize)->Option<()>{
        self.tick()?;if depth>128{return None;}
        let d=depth+1;
        match &e.kind{
            ExprKind::Call{callee,args}=>{
                self.expr(callee,d)?;
                for a in args{self.expr(a,d)?;}
                let project=self.project;
                if matches!(project.resolutions.get(e.id as usize),Some(Res::Builtin{name}) if name.starts_with("Task.")){return None;}
                if let Some(Res::Fn{module,name,is_extern:false,take_params,mutable_params,..})=project.resolutions.get(e.id as usize){
                    if !take_params.is_empty()||!mutable_params.is_empty(){
                        let f=project.functions.get(&format!("m{module}::{name}"))?;
                        if wbc_class_take_formals(self.project,f){
                            if !self.take_matches.is_empty(){return None;}
                            let slot=*take_params.first()?;let Type::Struct(key)=&f.params.get(slot)?.1 else{return None;};self.operand(args.get(slot)?,key,true)?;self.take_calls.insert(e.id);
                        }else if wbc_class_mut_formals(self.project,f){
                            for &slot in mutable_params.iter(){let Type::Struct(key)=&f.params.get(slot)?.1 else{return None;};self.operand(args.get(slot)?,key,false)?;}
                        }else if take_params.iter().any(|i|matches!(f.params.get(*i),Some((_,Type::Struct(_)))))||mutable_params.iter().any(|i|matches!(f.params.get(*i),Some((_,Type::Struct(_))))){return None;}
                    }
                }Some(())
            },
            ExprKind::Unary{expr,..}|ExprKind::Cast{expr,..}|ExprKind::Field{base:expr,..}|ExprKind::TypeApply{callee:expr,..}=>self.expr(expr,d),
            ExprKind::Binary{op:crate::ast::BinOp::And|crate::ast::BinOp::Or,..}=>None,
            ExprKind::Binary{left,right,..}|ExprKind::Range{start:left,end:right}|ExprKind::Index{base:left,index:right}=>{self.expr(left,d)?;self.expr(right,d)},
            ExprKind::Str(parts)=>{for part in parts{if let StrSeg::Expr(e)=part{self.expr(e,d)?;}}Some(())},
            ExprKind::Array(values)=>{for value in values{self.expr(value,d)?;}Some(())},
            ExprKind::StructLit{fields,..}=>{for (_,value) in fields{self.expr(value,d)?;}Some(())},
            ExprKind::Ident(name) if matches!(self.project.resolutions.get(e.id as usize),Some(Res::None))=>{
                match self.binding(name){Some(ScalarOrigin::Fresh(root))=>{self.seen_fresh.insert(root);},Some(ScalarOrigin::ConditionalConsumed)=>return None,_=>{}}Some(())
            },
            ExprKind::Match{subject,arms}=>self.conditional_match(e,subject,arms,d),
            ExprKind::Await(_)|ExprKind::Lambda{..}=>None,
            _=>Some(())
        }
    }
    fn block(&mut self,body:&Block,depth:usize)->Option<()>{
        if depth>128{return None;}self.scopes.push(HashMap::new());
        for stmt in &body.stmts{self.tick()?;match stmt{
            Stmt::Let{name,init,..}=>{self.expr(init,0)?;let origin=self.fresh(init)?;if self.scopes.last_mut()?.insert(name.clone(),origin).is_some(){return None;}},
            Stmt::Assign{target,op,value,..}=>{
                self.expr(target,0)?;self.expr(value,0)?;
                if let ExprKind::Ident(name)=&target.kind{if self.binding(name).is_some_and(|o|matches!(o,ScalarOrigin::Consumed)){
                    if *op!=crate::ast::AssignOp::Set{return None;}let ScalarOrigin::Fresh(id)=self.fresh(value)? else{return None;};self.chosen.insert(id);self.reinit.insert(id);*self.binding_mut(name)?=ScalarOrigin::Fresh(id);
                }else if self.binding(name).is_some_and(|o|matches!(o,ScalarOrigin::Fresh(_)|ScalarOrigin::TakenFormal)){return None;}}
            },
            Stmt::Expr(e)=>self.expr(e,0)?,
            Stmt::Return{value,..}=>{if let Some(e)=value{self.expr(e,0)?;}},
            Stmt::Block(b)=>self.block(b,depth+1)?,
            _=>return None,
        }}self.scopes.pop()?;Some(())
    }
}
fn scalar_flow(project:&CheckedProject,f:&FnDef)->Option<ScopedClassPlan>{
    let mut flow=ScalarFlow{project,scopes:vec![HashMap::new()],constructors:BTreeMap::new(),chosen:Default::default(),take_calls:Default::default(),reinit:Default::default(),seen_fresh:Default::default(),take_matches:Default::default(),visits:0};
    for(i,(name,_))in f.params.iter().enumerate(){let origin=if wbc_class_take_formals(project,f)&&f.take_params.binary_search(&i).is_ok(){ScalarOrigin::TakenFormal}else{ScalarOrigin::Other};flow.scopes[0].insert(name.clone(),origin);}
    flow.block(f.body.as_ref()?,0)?;
    if flow.chosen.len()>MAX_NODES||flow.take_calls.is_empty()&&!wbc_class_take_formals(project,f){return None;}
    let mut result=ScopedClassPlan::default();result.take_calls=flow.take_calls;result.take_reinit=flow.reinit;result.take_matches=flow.take_matches;if wbc_class_take_formals(project,f){result.take_formals.extend(f.take_params.iter().copied());}
    for id in flow.chosen{result.roots.push(id);result.constructors.insert(id,flow.constructors.remove(&id)?);}
    Some(result)
}

impl ScopedClassPlan{
    pub fn has_checked_native_move(project:&CheckedProject,function:&FnDef)->bool{project.source_class_moves.by_function.contains_key(&function.key)}
    pub fn checked_native(project:&CheckedProject,function:&FnDef)->Result<Self,&'static str>{
        let mut result=Self::checked_mode(project,function,true);
        let Some(moves)=project.source_class_moves.by_function.get(&function.key)else{return Ok(result);};
        for &site in moves{let movement=project.source_class_moves.by_expr.get(&site).ok_or("missing checked native class move")?;
            if movement.module!=function.module||!movement.constructors.contains_key(&movement.root)||movement.constructors.keys().any(|id|result.constructors.contains_key(id)){return Err("ambiguous native class move constructor");}
            let nodes=result.constructors.len().checked_add(movement.constructors.len()).ok_or("native class move node overflow")?;
            let fields=result.constructors.values().chain(movement.constructors.values()).try_fold(0usize,|n,row|n.checked_add(row.field_count)).ok_or("native class move fields overflow")?;
            if nodes>MAX_NODES||fields>MAX_FIELDS{return Err("bounded native class move shape exceeded");}
            let constructors:Vec<_>=movement.constructors.keys().copied().collect();
            result.move_nodes.extend(constructors.iter().copied());result.roots.push(movement.root);result.constructors.extend(movement.constructors.clone());
            result.moves.insert(site,ClassMoveLayout{source:movement.source.clone(),owner:movement.owner.clone(),root:movement.root,constructors});
        }Ok(result)
    }
    pub fn checked(project:&CheckedProject,function:&FnDef)->Self{Self::checked_mode(project,function,false)}
    fn checked_mode(project:&CheckedProject,function:&FnDef,native_borrow_alias:bool)->Self{
        let mut result=Self::default();
        if function.is_async||function.is_extern||!function.type_params.is_empty()||function.generic_instance.is_some(){return result;}
        let Some(body)=&function.body else{return result;};
        let mut candidates=Vec::new();let mut limit=MAX_VISITS;
        if declaration_candidates(body,&mut candidates,&mut limit).is_none(){return result;}
        let mut proof=Proof{project,memo:HashMap::new(),visits:MAX_VISITS-limit,source_move:None,native_borrow_alias,allow_var:!native_borrow_alias,var_seen:false};
        for (name,init) in candidates{
            if function.params.iter().any(|(n,_)|n==name){continue;}
            let Some(Type::Struct(owner))=project.types.get(init.id as usize)else{continue;};
            let mut rows=BTreeMap::new();let mut fields=0;
            let Some(owning)=constructor_tree(project,init,0,&mut rows,&mut fields)else{continue;};
            if !owning&&!proof.allow_var{continue;}
            if result.constructors.len().checked_add(rows.len()).is_none_or(|n|n>MAX_NODES){continue;}
            let used_fields:usize=result.constructors.values().map(|v|v.field_count).sum();
            if used_fields.checked_add(fields).is_none_or(|n|n>MAX_FIELDS){continue;}
            proof.var_seen=false;
            if proof.block(body,name,owner,Some(init.id))&&(owning||proof.var_seen){
                result.roots.push(init.id);result.constructors.extend(rows);
            }
        }
        for ((key,slot),status) in proof.memo{if matches!(status,Status::Accepted){if let Some((_,Type::Struct(owner)))=project.functions.get(&key).and_then(|f|f.params.get(slot)){result.borrow_params.insert((key,slot),owner.clone());}}}
        if !native_borrow_alias{if let Some(flow)=scalar_flow(project,function){
            let combined=result.constructors.keys().chain(flow.constructors.keys()).collect::<std::collections::BTreeSet<_>>();
            let fields:usize=combined.iter().map(|id|result.constructors.get(*id).or_else(||flow.constructors.get(*id)).map_or(0,|row|row.field_count)).sum();
            if combined.len()<=MAX_NODES&&fields<=MAX_FIELDS{result.roots.extend(flow.roots);result.roots.sort_unstable();result.roots.dedup();result.constructors.extend(flow.constructors);result.take_calls=flow.take_calls;result.take_reinit=flow.take_reinit;result.take_formals=flow.take_formals;result.take_matches=flow.take_matches;}
        }}
        result
    }
}

// Source-only proof: one direct lexical move from a freshly constructed,
// otherwise confined class tree into a new local owner. No general alias,
// return/assignment escape, loop-carried transfer or coroutine admission.
#[derive(Clone,Debug)]
pub(crate) struct SourceClassMove { pub module:usize, pub source:String, pub owner:String,pub root:ExprId,pub constructors:BTreeMap<ExprId,ClassLayout> }
#[derive(Clone,Debug,Default)]
pub(crate) struct SourceClassMoves { pub by_expr:BTreeMap<ExprId,SourceClassMove>, pub frames:std::collections::BTreeSet<String>,pub by_function:BTreeMap<String,Vec<ExprId>> }

// Do not admit a root or a move under a loop: one syntax site can be
// executed many times, and source liveness must not be inferred from order.
fn source_declarations<'a>(block:&'a Block,out:&mut Vec<(&'a str,&'a Expr,Option<ExprId>)>,scopes:&mut Vec<HashMap<&'a str,ExprId>>,limit:&mut usize)->Option<()> {
    scopes.push(HashMap::new());
    for stmt in &block.stmts {
        *limit=limit.checked_sub(1)?;
        match stmt {
            Stmt::Let{name,using_resource,init,..}=>{
                let origin=if let ExprKind::Ident(source)=&init.kind { scopes.iter().rev().find_map(|scope|scope.get(source.as_str())).copied() }else{None};
                if !using_resource{if out.len()>=MAX_CANDIDATES{return None;}out.push((name,init,origin));}
                scopes.last_mut()?.insert(name,init.id);
            },
            Stmt::If{then_block,else_block,..}=>{source_declarations(then_block,out,scopes,limit)?;if let Some(b)=else_block{source_declarations(b,out,scopes,limit)?;}},
            Stmt::Block(b)=>source_declarations(b,out,scopes,limit)?,
            _=>{}
        }
    }scopes.pop();Some(())
}

impl SourceClassMoves {
    pub(crate) fn checked(project:&CheckedProject)->Self {
        let mut result=Self::default();
        let mut keys:Vec<_>=project.functions.keys().collect();keys.sort();
        for key in keys {
            let f=&project.functions[key];
            if f.is_async||f.is_extern||!f.type_params.is_empty()||f.generic_instance.is_some(){continue;}
            let Some(body)=&f.body else{continue;};
            let mut declarations=Vec::new();let mut limit=MAX_VISITS;
            if source_declarations(body,&mut declarations,&mut Vec::new(),&mut limit).is_none(){continue;}
            let mut proof=Proof{project,memo:HashMap::new(),visits:MAX_VISITS-limit,source_move:None,native_borrow_alias:false,allow_var:false,var_seen:false};
            for (source,root,_) in &declarations {
                if !matches!(root.kind,ExprKind::StructLit{..})||*source=="self"||f.params.iter().any(|(n,_)|n==*source){continue;}
                let Some(Type::Struct(owner))=project.types.get(root.id as usize) else{continue;};
                let mut tree=BTreeMap::new();let mut fields=0;
                if constructor_tree(project,root,0,&mut tree,&mut fields)!=Some(true){continue;}
                for (destination,moved,origin) in &declarations {
                    if *source==*destination||*destination=="self"||f.params.iter().any(|(n,_)|n==*destination)
                        || *origin!=Some(root.id)||root.span.end>moved.span.start {continue;}
                    if !matches!(&moved.kind,ExprKind::Ident(name) if name==*source)
                        || project.types.get(moved.id as usize)!=Some(&Type::Struct(owner.clone()))
                        || !matches!(project.resolutions.get(moved.id as usize),Some(Res::None)){continue;}
                    // Each name has exactly one declaration. The ordinary
                    // confined proof rejects shadows, class stores, captures,
                    // unknown callees and other owner uses; this one allows
                    // only the exact move read, and no syntactically later use.
                    proof.source_move=Some((moved.id,moved.span.end));
                    let source_ok=proof.block(body,source,owner,Some(root.id));
                    proof.source_move=None;
                    if !source_ok||!proof.block(body,destination,owner,Some(moved.id)){continue;}
                    if result.by_expr.contains_key(&moved.id){return Self::default();}
                    result.by_expr.insert(moved.id,SourceClassMove{module:f.module,source:(*source).to_owned(),owner:owner.clone(),root:root.id,constructors:tree.clone()});
                    result.by_function.entry(f.key.clone()).or_default().push(moved.id);
                    result.frames.insert(f.key.clone());
                }
            }
        }result
    }
}

#[cfg(test)]
mod source_move_tests {
    use super::*;
    use crate::driver::build_sources;
    const PREFIX:&str="class Child{value:int32;} class Holder{child:Option<Rc<Child>>;} class Boxed{item:Holder;} fn ReadChild(h:Holder)->int32{return match(h.child){Option.Some(x)=>x.Get().value,Option.None()=>-1};}";
    const FRESH:&str="const r=Rc.New(new Child{value:7});const w=r.Downgrade();";
    fn count(body:&str)->usize {
        let source=format!("{PREFIX}{body}");
        let project=build_sources("Main.wang",&[("Main.wang".into(),source)]).unwrap();
        project.source_class_moves.by_expr.len()
    }
    #[test]
    fn source_move_is_exact_fresh_lexical_binding() {
        for body in [
            "const a=new Holder{child:w.Upgrade()};{const b=a;AssertEq(ReadChild(b),7);}",
            "var a=new Holder{child:w.Upgrade()};if(true){var b=a;AssertEq(ReadChild(b),7);}",
        ] { assert_eq!(count(&format!("fn main(){{{FRESH}{body}}}")),1,"{body}"); }
    }
    #[test]
    fn source_move_refuses_alias_escape_return_store_shadow_and_loop() {
        for body in [
            "const a=new Holder{child:w.Upgrade()};const b=a;AssertEq(ReadChild(a),7);AssertEq(ReadChild(b),7);",
            "const a=new Holder{child:w.Upgrade()};{const a=new Holder{child:w.Upgrade()};const b=a;AssertEq(ReadChild(b),7);}",
            "const a=new Holder{child:w.Upgrade()};const b=a;const boxed=new Boxed{item:b};AssertEq(ReadChild(boxed.item),7);",
            "const a=new Holder{child:w.Upgrade()};var b=new Holder{child:Option.None()};b=a;AssertEq(ReadChild(b),7);",
            "const a=new Holder{child:w.Upgrade()};for i in 0..1 {const b=a;AssertEq(ReadChild(b),7);}",
        ] { assert_eq!(count(&format!("fn main(){{{FRESH}{body}}}")),0,"{body}"); }
        assert_eq!(count("fn Borrowed(a:Holder){const b=a;AssertEq(ReadChild(b),7);} fn main(){}"),0);
        assert_eq!(count(&format!("fn Escape()->Holder{{{FRESH}const a=new Holder{{child:w.Upgrade()}};const b=a;return b;}}fn main(){{}}")),0);
    }
}
