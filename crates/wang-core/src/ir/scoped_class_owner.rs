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
#[derive(Clone,Debug,Default)]
pub struct ScopedClassPlan { pub constructors:BTreeMap<ExprId,ClassLayout>, pub roots:Vec<ExprId>, pub borrow_params:BTreeMap<(String,usize),String> }

fn scalar(project:&CheckedProject,ty:&Type)->bool{
    match ty {
        Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Bool=>true,
        Type::Enum(key)=>project.enums.get(key).is_some_and(|def|def.variants.iter().all(|v|v.case_signature.is_none())),
        _=>false,
    }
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
struct Proof<'p>{project:&'p CheckedProject, memo:HashMap<(String,usize),Status>, visits:usize}
impl Proof<'_>{
    fn tick(&mut self)->bool{if self.visits>=MAX_VISITS{return false;}self.visits+=1;true}
    fn summary(&mut self,callee:&FnDef,slot:usize)->bool{
        let key=(callee.key.clone(),slot);
        if let Some(status)=self.memo.get(&key){return matches!(status,Status::Accepted);}
        if self.memo.len()>=MAX_SUMMARIES||callee.is_async||callee.is_extern||!callee.type_params.is_empty()||callee.generic_instance.is_some()||!callee.take_params.is_empty()||!callee.mutable_params.is_empty(){return false;}
        let Some((name,Type::Struct(owner)))=callee.params.get(slot)else{return false;};
        if callee.params.iter().enumerate().any(|(i,(n,_))|i!=slot&&n==name){return false;}
        self.memo.insert(key.clone(),Status::Visiting);
        let accepted=callee.body.as_ref().is_some_and(|body|self.block(body,name,owner,None));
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
    fn checked_field_receiver(&self,expr:&Expr,base:&Expr,field:&str,name:&str,owner:&str)->bool{
        let Some(parent)=self.origin(base,name,owner,0)else{return false;};
        if !matches!(self.project.resolutions.get(expr.id as usize),Some(Res::None)){return false;}
        self.project.structs.get(parent).is_some_and(|def|!def.is_value&&def.field_type(field)==self.project.types.get(expr.id as usize))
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
        if self.origin(expr,name,owner,0).is_some()&&!allowed{return false;}
        match &expr.kind{
            ExprKind::Ident(binding) if binding==name=>allowed&&self.origin(expr,name,owner,0).is_some(),
            ExprKind::Ident(_)|ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Float(_)|ExprKind::Bool(_)|ExprKind::BytesLit(_)|ExprKind::EnumVariant{..}=>true,
            ExprKind::Field{base,name:field}=>{
                let field_ok=self.checked_field_receiver(expr,base,field,name,owner);
                self.expr(base,name,owner,field_ok)
            },
            ExprKind::Call{callee,args}=>{
                if !self.expr(callee,name,owner,false){return false;}
                for (i,arg) in args.iter().enumerate(){
                    let key=self.origin(arg,name,owner,0).map(str::to_owned);
                    let permit=if let Some(key)=key{
                        let Some(Res::Fn{module,name:target,is_extern:false,take_params,mutable_params,..})=self.project.resolutions.get(expr.id as usize)else{return false;};
                        if !take_params.is_empty()||!mutable_params.is_empty(){return false;}
                        let target=format!("m{module}::{target}");
                        let project=self.project;
                        let Some(def)=project.functions.get(&target)else{return false;};
                        if def.params.len()!=args.len()||!def.params.get(i).is_some_and(|(_,ty)|ty==&Type::Struct(key)){return false;}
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
                Stmt::Let{name:binding,init,..}=>(binding!=name||declaration==Some(init.id))&&self.expr(init,name,owner,false),
                Stmt::Assign{target,value,..}=>self.origin(target,name,owner,0).is_none()&&self.expr(target,name,owner,false)&&self.expr(value,name,owner,false),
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

impl ScopedClassPlan{
    pub fn checked(project:&CheckedProject,function:&FnDef)->Self{
        let mut result=Self::default();
        if function.is_async||function.is_extern||!function.type_params.is_empty()||function.generic_instance.is_some(){return result;}
        let Some(body)=&function.body else{return result;};
        let mut candidates=Vec::new();let mut limit=MAX_VISITS;
        if declaration_candidates(body,&mut candidates,&mut limit).is_none(){return result;}
        let mut proof=Proof{project,memo:HashMap::new(),visits:MAX_VISITS-limit};
        for (name,init) in candidates{
            if function.params.iter().any(|(n,_)|n==name){continue;}
            let Some(Type::Struct(owner))=project.types.get(init.id as usize)else{continue;};
            let mut rows=BTreeMap::new();let mut fields=0;
            if constructor_tree(project,init,0,&mut rows,&mut fields)!=Some(true){continue;}
            if result.constructors.len().checked_add(rows.len()).is_none_or(|n|n>MAX_NODES){continue;}
            let used_fields:usize=result.constructors.values().map(|v|v.field_count).sum();
            if used_fields.checked_add(fields).is_none_or(|n|n>MAX_FIELDS){continue;}
            if proof.block(body,name,owner,Some(init.id)){
                result.roots.push(init.id);result.constructors.extend(rows);
            }
        }
        for ((key,slot),status) in proof.memo{if matches!(status,Status::Accepted){if let Some((_,Type::Struct(owner)))=project.functions.get(&key).and_then(|f|f.params.get(slot)){result.borrow_params.insert((key,slot),owner.clone());}}}
        result
    }
}
