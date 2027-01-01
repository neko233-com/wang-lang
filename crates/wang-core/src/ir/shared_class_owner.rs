//! Conservative closed cohort of checked Rc payload class nominals.
//! One linear project pass; unrelated class projects retain their existing path.
use crate::{ast::{Block,Expr,ExprKind,Stmt,StrSeg,AssignOp,BinOp},checker::{CheckedProject,Res},Type};
use std::collections::{HashMap,HashSet};

fn class_key(ty:&Type)->Option<&str>{if let Type::Struct(key)=ty{Some(key)}else{None}}
// Exact managed container shapes: one admitted heap-class element/value,
// with canonical scalar or copied string keys. No opaque or nested carrier.
fn collection_key(ty:&Type)->Option<&str>{match ty{
 Type::List(inner)=>class_key(inner),
 Type::Map(key,inner) if matches!(key.as_ref(),Type::Str|Type::Bool|Type::Int(_)|Type::UInt(_))=>class_key(inner),
 _=>None,
}}
// Until native/WBC global mutable container custody is proved across task
// executors, only synchronous projects may own these global roots. Do not
// let an unrelated spawned helper race a merely local Rc container.
fn has_spawn(body:&Block)->bool{let mut todo=vec![body];while let Some(b)=todo.pop(){for stmt in &b.stmts{match stmt{
 Stmt::Spawn{..}=>return true,
 Stmt::If{then_block,else_block,..}=>{todo.push(then_block);if let Some(b)=else_block{todo.push(b);}},
 Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>todo.push(body),_=>{},
 }}}false}
fn concurrent_project(project:&CheckedProject)->bool{project.functions.values().any(|f|f.is_async||f.body.as_ref().is_some_and(has_spawn))||project.resolutions.iter().any(|r|matches!(r,Res::Builtin{name} if name.starts_with("Task.Launch")))}
fn collection_method(ty:&Type,name:&str)->bool{match ty{
 Type::List(_)=>matches!(name,"Push"|"Add"|"Get"|"Set"|"Insert"|"Remove"|"RemoveAt"|"Pop"|"Clear"|"Len"|"IsEmpty"|"Last"|"Swap"|"Reverse"),
 Type::Map(_,_)=>matches!(name,"Set"|"Get"|"Remove"|"Clear"|"Has"|"Len"|"IsEmpty"),
 _=>false,
}}
const MAX_COHORT_NODES:usize=1<<20;
const MAX_TYPE_WALK:usize=1<<16;
fn collect_candidates(ty:&Type,keys:&HashSet<String>,out:&mut HashSet<String>){
 let mut todo=vec![ty];let mut count=0usize;
 while let Some(ty)=todo.pop(){count+=1;if count>MAX_TYPE_WALK||todo.len()>MAX_TYPE_WALK{out.extend(keys.iter().cloned());return;}
  match ty{
   Type::Struct(key)=>{if keys.contains(key){out.insert(key.clone());}},
   Type::Rc(inner)|Type::Weak(inner)|Type::RcOption(inner)|Type::Arc(inner)|Type::Array(inner)|Type::List(inner)|Type::Set(inner)|Type::Queue(inner)|Type::ReadOnlyList(inner)|Type::ReadOnlySet(inner)|Type::Channel(inner)|Type::ArenaRef(inner)|Type::TaskResult(inner)|Type::AsyncTask(inner)=>todo.push(inner),
   Type::Map(k,v)|Type::ReadOnlyMap(k,v)=>{todo.push(k);todo.push(v);},
   Type::Fn(args,ret)=>{if args.len().checked_add(todo.len()).is_none_or(|n|n>=MAX_TYPE_WALK){out.extend(keys.iter().cloned());return;}todo.extend(args);todo.push(ret);},
   Type::ScopedCallable(inner)|Type::OwnedCallable(inner)=>todo.push(inner),
   _=>{}
  }
 }
}
#[derive(Default)]struct Cohorts{ids:HashMap<String,usize>,parent:Vec<usize>,rank:Vec<u8>}
impl Cohorts{
 fn id(&mut self,key:&str)->usize{if let Some(&id)=self.ids.get(key){return id;}let id=self.parent.len();self.parent.push(id);self.rank.push(0);self.ids.insert(key.to_owned(),id);id}
 fn root(&mut self,mut id:usize)->usize{while self.parent[id]!=id{let grand=self.parent[self.parent[id]];self.parent[id]=grand;id=grand;}id}
 fn unite(&mut self,a:usize,b:usize){let mut a=self.root(a);let mut b=self.root(b);if a==b{return;}if self.rank[a]<self.rank[b]{std::mem::swap(&mut a,&mut b);}self.parent[b]=a;if self.rank[a]==self.rank[b]{self.rank[a]=self.rank[a].saturating_add(1);}}
 fn add(&mut self,keys:&HashSet<String>){let mut first=None;for key in keys{let id=self.id(key);if let Some(root)=first{self.unite(root,id);}else{first=Some(id);}}}
 fn remove_blocked(&mut self,keys:&mut HashSet<String>,blocked:&HashSet<String>){let mut roots=HashSet::new();for key in blocked{if let Some(&id)=self.ids.get(key){roots.insert(self.root(id));}}keys.retain(|key|{let Some(id)=self.ids.get(key).copied()else{return false;};!roots.contains(&self.root(id))});}
}
fn shape(project:&CheckedProject,key:&str,depth:usize,path:&mut HashSet<String>,nodes:&mut usize,fields:&mut usize,cohort:&mut HashSet<String>)->bool{
 if depth>8||!path.insert(key.to_owned()){return false;}
 let Some(def)=project.structs.get(key)else{return false;};
 if def.is_value||!def.type_params.is_empty()||def.generic_instance.is_some()||def.fields.is_empty()||def.fields.len()>16{return false;}
 *nodes=match nodes.checked_add(1){Some(n)=>n,None=>return false};*fields=match fields.checked_add(def.fields.len()){Some(n)=>n,None=>return false};if *nodes>64||*fields>256{return false;}
 cohort.insert(key.to_owned());
 for (_,ty,_) in &def.fields{match ty{
  Type::Int(_)|Type::UInt(_)|Type::Float(_)|Type::Bool=>{},
  Type::Struct(child)=>if !shape(project,child,depth+1,path,nodes,fields,cohort){return false;},
  Type::RcOption(payload)=>{let Type::Rc(inner)=payload.as_ref()else{return false;};
   if let Some(child)=class_key(inner){if !cohort.contains(child)&&!shape(project,child,depth+1,path,nodes,fields,cohort){return false;}}
  },
  _=>return false,
 }}
 path.remove(key);true
}
struct Walk<'a>{native:bool,direct_scalar_local:bool,v2_owners:Option<&'a HashSet<String>>,result_ty:&'a Type,project:&'a CheckedProject,keys:&'a HashSet<String>,borrowed_formals:&'a HashSet<String>,seen:usize,used:HashSet<String>,unsupported:bool}
fn v2_scalar_type(ty:&Type)->bool{matches!(ty,Type::Bool|Type::Int(crate::types::IntTy::I32|crate::types::IntTy::I64))}
fn v2_scalar_method(def:&crate::checker::FnDef)->bool{
 !def.is_async&&!def.is_extern&&def.body.is_some()&&def.type_params.is_empty()&&def.generic_instance.is_none()
 &&def.take_params.is_empty()&&def.mutable_params.is_empty()&&def.annotations.is_empty()
 &&(def.ret==Type::Void||v2_scalar_type(&def.ret))&&def.params.iter().all(|(_,ty)|v2_scalar_type(ty))
}
impl Walk<'_>{
 fn key(&self,e:&Expr)->Option<&str>{let key=class_key(self.project.types.get(e.id as usize)?)?;self.keys.contains(key).then_some(key)}
 fn resolution(&self,e:&Expr)->Option<&Res>{self.project.resolutions.get(e.id as usize)}
 // Existing native logical codegen branches before the right operand, but
 // its owner cleanup stack is shared across the two CFG edges. Only permit
 // expressions proved to need no owner, allocation, calls or failure path.
 // A small explicit integral/bool tree is sufficient; fields/globals,
 // calls, casts, arithmetic (including division), floats and all other
 // carriers retain the previous conservative admission refusal.
 fn pure_native_scalar_condition(&self,e:&Expr,depth:usize,budget:&mut usize)->bool{
  if depth>24||*budget==0{return false;}*budget-=1;
  let Some(ty)=self.project.types.get(e.id as usize)else{return false;};
  if !matches!(ty,Type::Bool|Type::Int(_)|Type::UInt(_)|Type::LitInt(_)){return false;}
  match &e.kind{
   ExprKind::Ident(_)|ExprKind::Int(_)|ExprKind::WideInt(_)|ExprKind::Bool(_)=>matches!(self.resolution(e),Some(Res::None)),
   ExprKind::Binary{op,left,right} if *ty==Type::Bool=>{
    let expected=match op{
     BinOp::And=>crate::ir::Code::StopOn(false),
     BinOp::Or=>crate::ir::Code::StopOn(true),
     BinOp::Eq|BinOp::Ne|BinOp::Lt|BinOp::Le|BinOp::Gt|BinOp::Ge=>crate::ir::Code::Binary(*op),
     _=>return false,
    };
    let Some(Res::Compute{op:checked})=self.resolution(e)else{return false;};
    if checked.code!=expected||checked.integer.is_some()||Some(*checked)!=crate::ir::Compute::lower(e,ty,&self.project.types,&self.project.resolutions){return false;}
    self.pure_native_scalar_condition(left,depth+1,budget)&&self.pure_native_scalar_condition(right,depth+1,budget)
   },
   _=>false,
  }
 }
 fn managed_collection(&self,e:&Expr)->bool{self.native&&self.project.types.get(e.id as usize).and_then(collection_key).is_some_and(|key|self.keys.contains(key))}
 fn collection_call(&self,callee:&Expr,call:&Expr)->bool{
  let ExprKind::Field{base,..}=&callee.kind else{return false;};let Some(Res::Method{name})=self.resolution(call)else{return false;};
  self.managed_collection(base)&&self.project.types.get(base.id as usize).is_some_and(|ty|collection_method(ty,name))
   &&(!self.direct_scalar_local||matches!(name.as_str(),"Push"|"Set"|"Get"|"Len"|"IsEmpty"))
 }
 fn v2_owner(&self,e:&Expr)->bool{self.key(e).is_some_and(|key|self.v2_owners.is_some_and(|owners|owners.contains(key)))}
 // The pilot proves receiver custody only for a checked lexical local or
 // implicit self, never for temporary constructors or factory results.
 fn v2_local_owner(&self,e:&Expr)->bool{
  self.v2_owner(e)&&matches!((&e.kind,self.resolution(e)),(ExprKind::Ident(_),Some(Res::None)))
 }
 fn v2_list_field(&self,e:&Expr)->bool{
  let ExprKind::Field{base,name}=&e.kind else{return false;};
  self.v2_local_owner(base)&&self.managed_collection(e)&&matches!(self.resolution(e),Some(Res::None))
   &&self.key(base).and_then(|key|self.project.structs.get(key)).is_some_and(|def|def.fields.len()==1&&&def.fields[0].0==name&&self.project.types.get(e.id as usize)==Some(&def.fields[0].1))
 }
 fn v2_empty_list(&self,e:&Expr)->bool{
  self.managed_collection(e)&&matches!((&e.kind,self.resolution(e)),(ExprKind::Call{args,..},Some(Res::Builtin{name})) if args.is_empty()&&name=="List.New")
 }
 fn v2_owner_call(&self,callee:&Expr,call:&Expr,args:&[Expr])->bool{
  let ExprKind::Field{base,name}=&callee.kind else{return false;};let Some(key)=self.key(base)else{return false;};
  if !self.v2_local_owner(base){return false;}
  let Some(Res::UserMethod{key:method,owner})=self.resolution(call)else{return false;};
  owner==key&&method==&format!("{key}::{name}")&&self.project.functions.get(method).is_some_and(|def|
   v2_scalar_method(def)&&args.len()==def.params.len()&&args.iter().zip(&def.params).all(|(arg,(_,ty))|self.project.types.get(arg.id as usize)==Some(ty))
   &&self.project.types.get(call.id as usize)==Some(&def.ret))
 }
 fn v2_self_list_store(&self,target:&Expr,value:&Expr,op:AssignOp)->bool{
  let ExprKind::Field{base,name}=&target.kind else{return false;};
  self.v2_list_field(target)&&op==AssignOp::Set&&matches!(&base.kind,ExprKind::Ident(n) if n=="self")
   &&self.project.types.get(target.id as usize)==self.project.types.get(value.id as usize)
   &&(self.v2_empty_list(value)||(self.v2_list_field(value)&&matches!(&value.kind,ExprKind::Field{base,name:n} if n==name&&matches!(&base.kind,ExprKind::Ident(n) if n=="self"))))
 }
 fn expr(&mut self,e:&Expr,depth:usize){self.expr_with_observer(e,depth,false,false)}
 // Permission is local to the immediate checked zero-argument observer
 // receiver. It is never inherited by children, raw field values or calls.
 fn expr_with_observer(&mut self,e:&Expr,depth:usize,observer:bool,collection_receiver:bool){
  self.seen+=1;if depth>256||self.seen>1<<24{self.unsupported=true;return;}
  if self.native {
   if let Some(key)=match self.resolution(e){Some(Res::StructCtor{key})=>Some(key.clone()),_=>None}{if self.keys.contains(&key)&&self.key(e)!=Some(key.as_str()){self.used.insert(key);self.unsupported=true;}}
   if let Some(Res::Fn{module,name,..})=self.resolution(e){if let Some(def)=self.project.functions.get(&format!("m{module}::{name}")){let mut found=HashSet::new();collect_candidates(&def.ret,self.keys,&mut found);if !found.is_empty()&&self.project.types.get(e.id as usize)!=Some(&def.ret){self.used.extend(found);self.unsupported=true;}}}
   if let Some(Res::ScopedCallableRef{captures,..})=self.resolution(e){let mut found=HashSet::new();for(_,ty)in captures{collect_candidates(ty,self.keys,&mut found);}if !found.is_empty(){self.used.extend(found);self.unsupported=true;}}
   if let Some(ty)=self.project.types.get(e.id as usize){
    let mut contained=HashSet::new();collect_candidates(ty,self.keys,&mut contained);
    if !contained.is_empty(){self.used.extend(contained);
     let direct=match ty{
      Type::Struct(key)=>self.keys.contains(key),
      Type::Rc(inner)|Type::Weak(inner)=>class_key(inner).is_some_and(|key|self.keys.contains(key)),
      Type::RcOption(inner)=>matches!(inner.as_ref(),Type::Rc(payload) if class_key(payload).is_some_and(|key|self.keys.contains(key))),
      _=>self.managed_collection(e)&&match (&e.kind,self.resolution(e)){
       (ExprKind::Ident(_),Some(Res::None|Res::Global{..}))=>true,
       (ExprKind::Call{args,..},Some(Res::Builtin{name}))=>args.is_empty()&&matches!((ty,name.as_str()),(Type::List(_),"List.New")|(Type::Map(_,_),"Map.New")),
       (ExprKind::Call{..},Some(Res::Fn{is_extern:false,..}))=>true,
       (ExprKind::Field{..},Some(Res::None))=>self.v2_list_field(e)&&collection_receiver,
       _=>false,
      },
     };
     if !direct{self.unsupported=true;}
    }
   }
  }
  if let Some(key)=self.key(e).map(str::to_owned){self.used.insert(key);
   match (&e.kind,self.resolution(e)){
    (ExprKind::Ident(_),Some(Res::None))|(ExprKind::StructLit{..},Some(Res::StructCtor{..}))=>{},
    (ExprKind::Field{base,..},Some(Res::None)) if self.key(base).is_some()=>{},
    (ExprKind::Call{..},Some(Res::Fn{is_extern:false,..}))=>{},
    (ExprKind::Call{callee,args},Some(Res::Method{name})) if name=="Get"&&args.is_empty()&&matches!(&callee.kind,ExprKind::Field{base,..} if matches!(self.project.types.get(base.id as usize),Some(Type::Rc(inner)) if class_key(inner).is_some_and(|k|self.keys.contains(k))))=>{},
    (ExprKind::Call{callee,..},Some(Res::Method{..})) if self.collection_call(callee,e)=>{},
    (ExprKind::Index{base,..},Some(Res::None)) if self.managed_collection(base)&&matches!(self.project.types.get(base.id as usize),Some(Type::List(_)))=>{},
    _=>self.unsupported=true,
   }
  }
  match &e.kind{
   ExprKind::Call{callee,args}=>{
    let collection_use=self.collection_call(callee,e);
    let v2_method=self.v2_owner_call(callee,e,args);
    if args.iter().any(|a|self.key(a).is_some()){
     let allowed=match self.resolution(e){
      Some(Res::Builtin{name})=>name=="Rc.New"&&args.len()==1,
      Some(Res::Fn{module,name,is_extern:false,take_params,mutable_params,..})=>take_params.is_empty()&&mutable_params.is_empty()&&self.project.functions.get(&format!("m{module}::{name}")).is_some_and(|f|!f.is_async&&args.iter().zip(&f.params).all(|(arg,(_,ty))|self.key(arg).is_none_or(|key|class_key(ty)==Some(key)))),
      Some(Res::Method{..})=>collection_use,
      _=>false,
     };if !allowed{self.unsupported=true;}
    }
    if let ExprKind::Field{base,..}=&callee.kind{if self.key(base).is_some()&&!v2_method{self.unsupported=true;}}
    if self.native {
     let touches=|arg:&Expr|{let mut found=HashSet::new();if let Some(ty)=self.project.types.get(arg.id as usize){collect_candidates(ty,self.keys,&mut found);}!found.is_empty()};
     let carrier=touches(e)||args.iter().any(|arg|touches(arg))||match &callee.kind{ExprKind::Field{base,..}=>touches(base),_=>false};
     if carrier{
      let allowed=match self.resolution(e){
       Some(Res::Builtin{name})=>matches!(name.as_str(),"Rc.New"|"Weak.New"|"Option.Some"|"Option.None")||self.managed_collection(e)&&args.is_empty()&&matches!(name.as_str(),"List.New"|"Map.New"),
       Some(Res::InlineSum{variant:crate::types::InlineVariant::None,layout:crate::types::InlineSum::RcOptionI64})=>args.is_empty()&&matches!(self.project.types.get(e.id as usize),Some(Type::RcOption(handle)) if matches!(handle.as_ref(),Type::Rc(inner) if class_key(inner).is_some_and(|key|self.keys.contains(key)))),
       Some(Res::Method{name})=>collection_use||matches!(name.as_str(),"Get"|"Clone"|"Downgrade"|"Upgrade"|"StrongCount")&&matches!(&callee.kind,ExprKind::Field{base,..} if matches!(self.project.types.get(base.id as usize),Some(Type::Rc(_)|Type::Weak(_)))),
       Some(Res::UserMethod{..})=>v2_method,
       Some(Res::Fn{module,name,is_extern:false,take_params,mutable_params,..})=>take_params.is_empty()&&mutable_params.is_empty()&&self.project.functions.get(&format!("m{module}::{name}")).is_some_and(|f|!f.is_async&&args.len()==f.params.len()&&args.iter().zip(&f.params).all(|(arg,(_,ty))|!touches(arg)||self.project.types.get(arg.id as usize)==Some(ty))),
       _=>false,
      };if !allowed{self.unsupported=true;}
     }
     // Direct call names are not first-class function values. Traverse only
     // the real receiver/operands; opaque callable values remain refused.
     match &callee.kind{
      ExprKind::Field{base,..}=>{
       let observer=self.direct_scalar_local&&args.is_empty()
        &&matches!(self.resolution(e),Some(Res::Method{name}) if matches!(name.as_str(),"Get"|"Downgrade"|"StrongCount"));
       self.expr_with_observer(base,depth+1,observer,collection_use);
      },ExprKind::Ident(_)=>{},_=>self.expr(callee,depth+1)
     }
    }else{self.expr(callee,depth+1);}
    for arg in args{self.expr(arg,depth+1);}
   },
   ExprKind::Field{base,..}=>{
    if self.direct_scalar_local&&self.key(base).is_some()&&!(collection_receiver&&self.v2_list_field(e))&&(!observer||!matches!(self.resolution(e),Some(Res::None))||!matches!(self.project.types.get(e.id as usize),Some(Type::Rc(inner)) if matches!(inner.as_ref(),Type::Int(crate::types::IntTy::I64)))){self.unsupported=true;}
    self.expr(base,depth+1);
   },
   ExprKind::Index{base,index}=>{if self.direct_scalar_local&&self.managed_collection(base)||self.key(base).is_some()||self.key(index).is_some(){self.unsupported=true;}self.expr(base,depth+1);self.expr(index,depth+1);},
   ExprKind::StructLit{fields,..}=>{
    let v2_constructor=self.v2_owner(e)&&fields.len()==1&&self.key(e).and_then(|key|self.project.structs.get(key)).is_some_and(|def|def.fields.len()==1&&def.fields[0].0==fields[0].0&&self.project.types.get(fields[0].1.id as usize)==Some(&def.fields[0].1))&&self.v2_empty_list(&fields[0].1);
    if self.direct_scalar_local&&self.key(e).is_some(){
     let valid=v2_constructor||!self.v2_owner(e)&&fields.len()==1&&self.key(e).and_then(|key|self.project.structs.get(key)).is_some_and(|def|def.fields.len()==1&&def.fields[0].0==fields[0].0)
      &&matches!(&fields[0].1.kind,ExprKind::Call{args,..} if args.len()==1
        &&matches!(self.resolution(&fields[0].1),Some(Res::Builtin{name}) if name=="Rc.New")
        &&matches!(self.project.types.get(fields[0].1.id as usize),Some(Type::Rc(inner)) if matches!(inner.as_ref(),Type::Int(crate::types::IntTy::I64)))
        &&matches!(self.project.types.get(args[0].id as usize),Some(Type::Int(crate::types::IntTy::I64)|Type::LitInt(_)))
        &&matches!(self.resolution(&args[0]),Some(Res::None))
        &&matches!(&args[0].kind,ExprKind::Int(_)|ExprKind::Ident(_)));
     if !valid{self.unsupported=true;}
    }
    if !v2_constructor&&fields.iter().any(|(_,v)|self.managed_collection(v))||fields.iter().any(|(_,v)|self.key(v).is_some())&&self.key(e).is_none(){self.unsupported=true;}for(_,v)in fields{self.expr(v,depth+1);}},
   ExprKind::Array(items)=>{if items.iter().any(|v|self.key(v).is_some()||self.managed_collection(v)){self.unsupported=true;}for v in items{self.expr(v,depth+1);}},
   ExprKind::Binary{op,left,right}=>{if self.managed_collection(left)||self.managed_collection(right)||self.native&&matches!(op,BinOp::And|BinOp::Or)&&!self.pure_native_scalar_condition(e,0,&mut 128){self.unsupported=true;}if (self.key(left).is_some()||self.key(right).is_some())&&(self.native||!matches!(op,BinOp::Eq|BinOp::Ne)){self.unsupported=true;}self.expr(left,depth+1);self.expr(right,depth+1);},
   ExprKind::Range{start,end}=>{self.expr(start,depth+1);self.expr(end,depth+1);},
   ExprKind::Cast{expr,..}|ExprKind::Unary{expr,..}|ExprKind::TypeApply{callee:expr,..}=>{if self.key(expr).is_some()||self.managed_collection(expr){self.unsupported=true;}self.expr(expr,depth+1);},
   ExprKind::Await(inner)|ExprKind::Lambda{body:inner,..}=>{self.unsupported=true;self.expr(inner,depth+1);},
   ExprKind::Match{subject,arms}=>{if self.managed_collection(subject){self.unsupported=true;}self.expr(subject,depth+1);for arm in arms{if let Some(guard)=&arm.guard{self.expr(guard,depth+1);}self.expr(&arm.result,depth+1);}},
   ExprKind::Str(segments)=>{for seg in segments{if let StrSeg::Expr(expr)=seg{if self.key(expr).is_some()||self.managed_collection(expr){self.unsupported=true;}self.expr(expr,depth+1);}}},
   _=>{},
  }
 }
 fn block(&mut self,block:&Block,depth:usize){
  if depth>256{self.unsupported=true;return;}
  for stmt in &block.stmts{self.seen+=1;if self.seen>1<<24{self.unsupported=true;return;}match stmt{
   Stmt::Let{name,init,ty,..}=>{
    if self.direct_scalar_local&&self.managed_collection(init)&&!matches!((&init.kind,self.resolution(init)),(ExprKind::Call{args,..},Some(Res::Builtin{name})) if args.is_empty()&&name=="List.New"){self.unsupported=true;}
    if self.native&&ty.is_some()&&!self.managed_collection(init){let mut found=HashSet::new();if let Some(ty)=self.project.types.get(init.id as usize){collect_candidates(ty,self.keys,&mut found);}if !found.is_empty(){self.used.extend(found);self.unsupported=true;}}if self.borrowed_formals.contains(name){self.unsupported=true;}if self.key(init).is_some()&&matches!(&init.kind,ExprKind::Ident(source) if !self.borrowed_formals.contains(source))&&!self.project.source_class_moves.by_expr.contains_key(&init.id){self.unsupported=true;}self.expr(init,depth+1);},
   Stmt::Assign{target,value,op,..}=>{
    let v2_store=self.v2_self_list_store(target,value,*op);
    if self.direct_scalar_local&&!v2_store&&(self.managed_collection(value)||self.managed_collection(target)||matches!(&target.kind,ExprKind::Field{base,..} if self.key(base).is_some())||matches!(&target.kind,ExprKind::Index{base,..} if self.managed_collection(base))){self.unsupported=true;}
    if self.managed_collection(value)&&!v2_store&&(*op!=AssignOp::Set||!matches!(&target.kind,ExprKind::Ident(_))){self.unsupported=true;}if self.native{let mut found=HashSet::new();if let Some(ty)=self.project.types.get(value.id as usize){collect_candidates(ty,self.keys,&mut found);}if !found.is_empty()&&self.project.types.get(value.id as usize)!=self.project.types.get(target.id as usize){self.used.extend(found);self.unsupported=true;}}if self.key(value).is_some(){
    let allowed=*op==AssignOp::Set&&!matches!(self.resolution(target),Some(Res::Global{..}))&&match (&target.kind,&value.kind){
      (ExprKind::Ident(dst),ExprKind::Ident(src))=>dst==src,
      (ExprKind::Ident(_),_)=>true,
      (ExprKind::Field{base,..},_)=>self.key(base).is_some(),
      (ExprKind::Index{base,..},_)=>self.managed_collection(base)&&matches!(self.project.types.get(base.id as usize),Some(Type::List(_))),
      _=>false,
    };if !allowed{self.unsupported=true;}
   }self.expr_with_observer(target,depth+1,false,v2_store);self.expr_with_observer(value,depth+1,false,v2_store);},
   Stmt::Expr(e)=>self.expr(e,depth+1),
   Stmt::If{cond,then_block,else_block,..}=>{self.expr(cond,depth+1);self.block(then_block,depth+1);if let Some(b)=else_block{self.block(b,depth+1);}},
   Stmt::While{cond,body,..}=>{self.expr(cond,depth+1);self.block(body,depth+1);},
   Stmt::For{start,end,body,..}=>{self.expr(start,depth+1);self.expr(end,depth+1);self.block(body,depth+1);},
   Stmt::Return{value,..}=>{if let Some(e)=value{if self.v2_owner(e)&&!matches!(e.kind,ExprKind::StructLit{..}){self.unsupported=true;}if self.native{let mut found=HashSet::new();if let Some(ty)=self.project.types.get(e.id as usize){collect_candidates(ty,self.keys,&mut found);}if !found.is_empty()&&self.project.types.get(e.id as usize)!=Some(self.result_ty){self.used.extend(found);self.unsupported=true;}}self.expr(e,depth+1);}},
   Stmt::Spawn{call,..}=>{self.unsupported=true;self.expr(call,depth+1);},
   Stmt::Block(b)=>self.block(b,depth+1),
   Stmt::Break(_)|Stmt::Continue(_)=>{}
  }}
 }
}
pub(crate) fn candidates(project:&CheckedProject)->Result<HashSet<String>,String>{
 let mut ordinary=candidates_mode(project,false).0;
 let (native,typed)=candidates_mode(project,true);
 if let Some(key)=typed.iter().filter(|key|!native.contains(*key)).min(){return Err(format!("E_WBC_CLASS_COLLECTION_OWNER: unproved typed class collection owner {key}"));}
 if !typed.is_empty(){ordinary.extend(native);}
 Ok(ordinary)
}
/// Initial native heap RC cohort: only actual owning class payload trees,
/// no scoped stack-move cohort or opaque class/wrapper boundary.
pub fn native_heap_class_candidates(project:&CheckedProject)->HashSet<String>{
 let mut keys=candidates_mode(project,true).0;
 keys.extend(native_direct_scalar_local_lists(project));keys
}
/// Any overlapping owning class collection with an unproved escape must not
/// silently fall back to ordinary pointer slots (that would leak child owners).
pub fn native_heap_class_admission(project:&CheckedProject)->Result<HashSet<String>,String>{
 let (mut keys,typed)=candidates_mode(project,true);
 if let Some(key)=typed.iter().filter(|key|!keys.contains(*key)).min(){return Err(format!("E_NATIVE_CLASS_COLLECTION_OWNER: unproved typed class collection owner {key}"));}
 keys.extend(native_direct_scalar_local_lists(project));Ok(keys)
}
// Native-only pilot: one exact non-generic class field Rc<int64>, created
// from a fresh checked scalar Rc.New, and a lexically local List of that
// class. Existing WBC candidate authority and ordinary native fallback are
// untouched. No nested container field, owner method, external/async
// signature, global, raw value, field mutation or list alias admission.
fn native_direct_scalar_local_lists(project:&CheckedProject)->HashSet<String>{
 let mut keys=HashSet::new();
 for ty in &project.types{
  let Type::List(inner)=ty else{continue;};
  let Some(key)=class_key(inner)else{continue;};
  let Some(def)=project.structs.get(key)else{continue;};
  if !def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none()&&def.fields.len()==1
   &&matches!(&def.fields[0].1,Type::Rc(inner) if matches!(inner.as_ref(),Type::Int(crate::types::IntTy::I64))){
   keys.insert(key.to_owned());if keys.len()>MAX_COHORT_NODES{return HashSet::new();}
  }
 }
 if keys.is_empty(){return keys;}
 let mut blocked=HashSet::new();
 for ty in &project.types{
  // A direct builtin callee can have a function-shaped checked type
  // without being a first-class value; Walk validates actual expression
  // uses. Only forbidden container/wrapper carriers are blocked here.
  if matches!(ty,Type::Rc(_)|Type::Weak(_)|Type::RcOption(_)|Type::Arc(_)|Type::Array(_)|Type::List(_)|Type::Map(_,_)|Type::Set(_)|Type::Queue(_)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(_,_)|Type::ReadOnlySet(_)|Type::Channel(_)|Type::ArenaRef(_)|Type::TaskResult(_)|Type::AsyncTask(_))
   &&!matches!(ty,Type::List(inner) if class_key(inner).is_some_and(|key|keys.contains(key))){
   collect_candidates(ty,&keys,&mut blocked);
  }
 }
 for g in project.globals.values(){collect_candidates(&g.ty,&keys,&mut blocked);}
 for def in project.structs.values(){for(_,ty,_)in &def.fields{collect_candidates(ty,&keys,&mut blocked);}}
 for plan in project.source_class_moves.by_expr.values(){if keys.contains(&plan.owner){blocked.insert(plan.owner.clone());}}
 let none=HashSet::new();
 for def in project.functions.values(){
  let mut used=HashSet::new();collect_candidates(&def.ret,&keys,&mut used);for(_,ty)in &def.params{collect_candidates(ty,&keys,&mut used);}
  // No value of the pilot class or its collection crosses a function ABI.
  blocked.extend(used.iter().cloned());
  let named=def.key.rsplit_once("::").and_then(|(owner,_)|keys.contains(owner).then(||owner.to_owned()));
  if let Some(owner)=named.as_ref(){used.insert(owner.clone());blocked.insert(owner.clone());}
  let unsupported=def.is_async||def.is_extern||named.is_some()||!def.take_params.is_empty()||!def.mutable_params.is_empty()||project.may_unwind_fallible_task(&def.key);
  if let Some(body)=&def.body{
   let mut walk=Walk{native:true,direct_scalar_local:true,v2_owners:None,result_ty:&def.ret,project,keys:&keys,borrowed_formals:&none,seen:0,used,unsupported};
   walk.block(body,0);if walk.unsupported{blocked.extend(walk.used);}
  }
 }
 keys.retain(|key|!blocked.contains(key));keys
}
// Separate dormant proof for the first descriptor ABI2 receiver cohort.
// Never union this into default V1 or WBC authority. The verified provider
// must select this exact proof explicitly before code generation.
// Internal handoff to object-only/native provider codegen. This object is
// bound to the exact checked project and cannot be constructed from raw rows.
#[doc(hidden)]
pub struct NativeReceiverListV2ScalarProof<'a> {
 project:&'a CheckedProject,
 owner:String,
 element:String,
}
impl<'a> NativeReceiverListV2ScalarProof<'a> {
 pub fn checked(project:&'a CheckedProject)->Result<Self,String>{
  let owners=native_receiver_list_v2_scalar_admission(project);
  if owners.len()!=1{return Err("E_NATIVE_RECEIVER_LIST_V2: exact singleton checked cohort required".into());}
  let (owner,element)=owners.into_iter().next().ok_or("missing checked V2 owner")?;
  Ok(Self{project,owner,element})
 }
 pub fn matches_project(&self,project:&CheckedProject)->bool{std::ptr::eq(self.project,project)}
 pub fn owner(&self,key:&str)->bool{self.owner==key}
 pub fn element(&self,key:&str)->bool{self.element==key}
 pub fn field(&self,key:&str,index:usize,name:&str,ty:&Type)->bool{
  self.owner(key)&&index==0&&matches!(ty,Type::List(inner) if class_key(inner)==Some(self.element.as_str()))
   &&self.project.structs.get(key).is_some_and(|def|def.fields.len()==1&&def.fields[0].0==name&&&def.fields[0].1==ty)
 }
 pub fn local_receiver(&self,expr:&Expr,key:&str)->bool{
  self.owner(key)&&matches!((&expr.kind,self.project.resolutions.get(expr.id as usize)),(ExprKind::Ident(_),Some(Res::None)))
   &&self.project.types.get(expr.id as usize).is_some_and(|ty|class_key(ty)==Some(key))
 }
 pub fn empty_list(&self,expr:&Expr)->bool{
  matches!((self.project.types.get(expr.id as usize),&expr.kind,self.project.resolutions.get(expr.id as usize)),
    (Some(Type::List(inner)),ExprKind::Call{args,..},Some(Res::Builtin{name})) if class_key(inner)==Some(self.element.as_str())&&args.is_empty()&&name=="List.New")
 }
}
fn native_receiver_list_v2_scalar_admission(project:&CheckedProject)->HashMap<String,String>{
 let exact=|def:&crate::checker::StructDef|!def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none()
  &&def.implements.is_empty()&&def.annotations.is_empty()&&def.fields.len()==1&&def.fields[0].2.is_empty();
 let mut owners=HashMap::new();let mut elements=HashSet::new();
 for (key,def) in &project.structs{
  if !exact(def)||!def.readonly_fields.is_empty(){continue;}
  let Type::List(inner)=&def.fields[0].1 else{continue;};
  let Some(element)=class_key(inner)else{continue;};
  let Some(pin)=project.structs.get(element)else{continue;};
  if key==element||!exact(pin)||!matches!(&pin.fields[0].1,Type::Rc(inner) if matches!(inner.as_ref(),Type::Int(crate::types::IntTy::I64))){continue;}
  // First cohort: one distinct receiver owner per element nominal.
  // A wider shared cohort needs explicit union/escape accounting.
  if !elements.insert(element.to_owned()){return HashMap::new();}
  owners.insert(key.clone(),element.to_owned());
  if owners.len()>MAX_COHORT_NODES/2{return HashMap::new();}
 }
 if owners.is_empty(){return owners;}
 let owner_keys:HashSet<String>=owners.keys().cloned().collect();
 let keys:HashSet<String>=owner_keys.union(&elements).cloned().collect();
 let mut blocked=HashSet::new();
 for ty in &project.types{
  if matches!(ty,Type::Rc(_)|Type::Weak(_)|Type::RcOption(_)|Type::Arc(_)|Type::Array(_)|Type::List(_)|Type::Map(_,_)|Type::Set(_)|Type::Queue(_)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(_,_)|Type::ReadOnlySet(_)|Type::Channel(_)|Type::ArenaRef(_)|Type::TaskResult(_)|Type::AsyncTask(_))
   &&!matches!(ty,Type::List(inner) if class_key(inner).is_some_and(|key|elements.contains(key))){
    collect_candidates(ty,&keys,&mut blocked);
  }
 }
 for g in project.globals.values(){collect_candidates(&g.ty,&keys,&mut blocked);}
 for (key,def) in &project.structs{
  for(_,ty,_) in &def.fields{
   // The only admitted owning collection field is the exact owner/element
   // pair discovered above. Every other containing class is a refusal.
   if owners.get(key).is_some_and(|element|matches!(ty,Type::List(inner) if class_key(inner)==Some(element.as_str()))){continue;}
   collect_candidates(ty,&keys,&mut blocked);
  }
 }
 for plan in project.source_class_moves.by_expr.values(){if keys.contains(&plan.owner){blocked.insert(plan.owner.clone());}}
 let none=HashSet::new();
 for def in project.functions.values(){
  let mut used=HashSet::new();collect_candidates(&def.ret,&keys,&mut used);
  let mut formal_keys=HashSet::new();for(_,ty) in &def.params{collect_candidates(ty,&keys,&mut formal_keys);}
  blocked.extend(formal_keys.iter().cloned());used.extend(formal_keys);
  let method=def.key.rsplit_once("::").and_then(|(owner,_)|keys.contains(owner).then(||owner.to_owned()));
  if let Some(owner)=method.as_ref(){used.insert(owner.clone());}
  let returns=class_key(&def.ret).is_some_and(|key|owner_keys.contains(key));
  let unsupported=def.is_async||def.is_extern||!def.type_params.is_empty()||def.generic_instance.is_some()||!def.take_params.is_empty()||!def.mutable_params.is_empty()||project.may_unwind_fallible_task(&def.key)
   ||method.as_ref().is_some_and(|key|!owner_keys.contains(key)||!v2_scalar_method(def))
   ||(!returns&&def.ret!=Type::Void&&!v2_scalar_type(&def.ret)&&!used.is_empty())
   ||returns&&(method.is_some()||!def.params.is_empty());
  if let Some(body)=&def.body{
   let mut walk=Walk{native:true,direct_scalar_local:true,v2_owners:Some(&owner_keys),result_ty:&def.ret,project,keys:&keys,borrowed_formals:&none,seen:0,used,unsupported};
   walk.block(body,0);if walk.unsupported{blocked.extend(walk.used);}
  }else if !used.is_empty(){blocked.extend(used);}
 }
 owners.retain(|owner,element|!blocked.contains(owner)&&!blocked.contains(element));owners
}
fn candidates_mode(project:&CheckedProject,native:bool)->(HashSet<String>,HashSet<String>){
 let mut seen=HashSet::new();let mut keys=HashSet::new();let mut components=Cohorts::default();
 for ty in &project.types{if let Type::Rc(inner)=ty{if let Some(key)=class_key(inner){if seen.insert(key.to_owned()){let mut one=HashSet::new();if shape(project,key,0,&mut HashSet::new(),&mut 0,&mut 0,&mut one)&&(!native||one.iter().any(|k|project.structs.get(k).is_some_and(|d|d.fields.iter().any(|(_,ty,_)|matches!(ty,Type::RcOption(_)))))){if keys.len().checked_add(one.len()).is_none_or(|n|n>MAX_COHORT_NODES){return (HashSet::new(),HashSet::new());}components.add(&one);keys.extend(one);}}}}}
 if !native{for plan in project.source_class_moves.by_expr.values(){if seen.insert(plan.owner.clone()){let mut one=HashSet::new();if shape(project,&plan.owner,0,&mut HashSet::new(),&mut 0,&mut 0,&mut one){if keys.len().checked_add(one.len()).is_none_or(|n|n>MAX_COHORT_NODES){return (HashSet::new(),HashSet::new());}components.add(&one);keys.extend(one);}}}}
 if keys.is_empty(){return (keys,HashSet::new());}
 // Unproved uses block only their overlapping nominal dependency cohort,
 // not independent Rc payloads elsewhere in a large checked project.
 let mut blocked=HashSet::new();
 let mut typed=HashSet::new();
 if native{for plan in project.source_class_moves.by_expr.values(){blocked.insert(plan.owner.clone());}}
 for ty in &project.types{if matches!(ty,Type::Array(_)|Type::List(_)|Type::Map(_,_)|Type::Set(_)|Type::Queue(_)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(_,_)|Type::ReadOnlySet(_)|Type::Channel(_)|Type::ArenaRef(_)|Type::Arc(_)|Type::TaskResult(_)|Type::AsyncTask(_)){
  if native{if let Some(key)=collection_key(ty).filter(|key|keys.contains(*key)){typed.insert(key.to_owned());}}
  if !native||collection_key(ty).is_none(){collect_candidates(ty,&keys,&mut blocked);}
 }}
 let concurrent=native&&project.globals.values().any(|g|collection_key(&g.ty).is_some())&&concurrent_project(project);
 for g in project.globals.values(){
  // Admit only exact default/new managed collection roots; arbitrary class
  // globals and initializer escape graphs remain outside this cohort.
  let empty=native&&!concurrent&&!g.hot&&collection_key(&g.ty).is_some()&&g.init.as_ref().is_none_or(|e|matches!((&g.ty,project.resolutions.get(e.id as usize)),(Type::List(_),Some(Res::Builtin{name})) if name=="List.New")||matches!((&g.ty,project.resolutions.get(e.id as usize)),(Type::Map(_,_),Some(Res::Builtin{name})) if name=="Map.New"))&&g.init.as_ref().is_none_or(|e|matches!(&e.kind,ExprKind::Call{args,..} if args.is_empty()));
  if !empty{collect_candidates(&g.ty,&keys,&mut blocked);}
 }
 for def in project.functions.values(){
  let mut used=HashSet::new();collect_candidates(&def.ret,&keys,&mut used);for(_,ty)in &def.params{collect_candidates(ty,&keys,&mut used);}
  let named_method=def.key.rsplit_once("::").and_then(|(owner,_)|keys.contains(owner).then(||owner.to_owned()));
  if let Some(owner)=named_method.as_ref(){used.insert(owner.clone());}
  let unsupported=def.is_async||def.is_extern||named_method.is_some()||!def.take_params.is_empty()||!def.mutable_params.is_empty()||(native&&project.may_unwind_fallible_task(&def.key));
  if let Some(body)=&def.body{let borrowed_formals:HashSet<String>=def.params.iter().enumerate().filter(|(i,(_,ty))|!def.take_params.contains(i)&&!def.mutable_params.contains(i)&&class_key(ty).is_some_and(|k|keys.contains(k))).map(|(_, (name,_))|name.clone()).collect();let mut walk=Walk{native,direct_scalar_local:false,v2_owners:None,result_ty:&def.ret,project,keys:&keys,borrowed_formals:&borrowed_formals,seen:0,used,unsupported};walk.block(body,0);if walk.unsupported{blocked.extend(walk.used);}}
  else if unsupported{blocked.extend(used);}
 }
 components.remove_blocked(&mut keys,&blocked);(keys,typed)
}

#[cfg(test)]
mod native_heap_tests {
 use super::*;
 #[test]
 fn receiver_list_v2_scalar_authority_is_separate_and_closed(){
  let source=r#"
// Private ABI2 receiver-owner scalar cohort. No WBC claim.
class ScalarPin { owner:Rc<int64>; }
class PinTable {
    rows:List<ScalarPin>;
    fn Add(value:int64) { self.rows.Push(new ScalarPin{owner:Rc.New(value)}); }
    fn Replace(index:int32,value:int64) { self.rows.Set(index,new ScalarPin{owner:Rc.New(value)}); }
    fn Reset() { self.rows=List.New(); }
    fn SelfAssign() { self.rows=self.rows; }
}
fn NewTable()->PinTable {return new PinTable{rows:List.New()};}
@Test fn ReceiverOwnedScalarListRetiresAndPreservesAlias(){
    const table=NewTable();const first:int64=4000000001;const second:int64=4000000002;const zero:int32=0;table.Add(first);
    const old=table.rows.Get(0).owner.Downgrade();AssertEq(old.StrongCount(),1);
    {
        const kept=table.rows.Get(0);
        table.Replace(zero,second);AssertEq(old.StrongCount(),1);
        AssertEq(kept.owner.Get(),4000000001);
    }
    AssertEq(old.StrongCount(),0);
    const now=table.rows.Get(0).owner.Downgrade();AssertEq(now.StrongCount(),1);
    table.SelfAssign();AssertEq(now.StrongCount(),1);
    AssertEq(table.rows.Get(0).owner.Get(),4000000002);
    table.Reset();AssertEq(now.StrongCount(),0);AssertEq(table.rows.Len(),0);
}
"#;
  let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
  let owners=native_receiver_list_v2_scalar_admission(&project);
  assert_eq!(owners.len(),1);
  let (owner,pin)=owners.iter().next().unwrap();assert!(owner.ends_with("::PinTable")&&pin.ends_with("::ScalarPin"));
  let old=native_heap_class_admission(&project).unwrap();
  assert!(!old.contains(owner)&&!old.contains(pin),"must not activate ABI2 through old native authority");
  assert!(!candidates(&project).unwrap().contains(owner),"must not activate ABI2 through WBC authority");
  let admitted=|body:&str|crate::driver::build_sources("Main.wang",&[("Main.wang".into(),body.into())])
   .ok().is_some_and(|p|!native_receiver_list_v2_scalar_admission(&p).is_empty());
  // Negative rows may be refused by the existing checker first; no
  // rejected source can mint this additional native-only authority.
  assert!(!admitted(&format!("{source}\nvar GlobalRows:List<ScalarPin> = List.New();\n")));
  assert!(!admitted(&format!("{source}\nclass Other {{ owner:PinTable; }}\n")));
  assert!(!admitted(&source.replace("table.Reset();AssertEq(now.StrongCount(),0);", "const raw=table.rows;AssertEq(raw.Len(),1);table.Reset();AssertEq(now.StrongCount(),0);")));
  assert!(!admitted(&source.replace("table.Reset();AssertEq(now.StrongCount(),0);", "const raw=table.rows.Get(0).owner.Clone();AssertEq(raw.Get(),4000000002);table.Reset();AssertEq(now.StrongCount(),0);")));
  assert!(!admitted(&source.replace("table.Reset();AssertEq(now.StrongCount(),0);", "AssertEq(table.rows[0].owner.Get(),4000000002);table.Reset();AssertEq(now.StrongCount(),0);")));
  assert!(!admitted(&source.replace("table.Reset();AssertEq(now.StrongCount(),0);", "table.rows.Clear();table.Reset();AssertEq(now.StrongCount(),0);")));
  assert!(!admitted(&source.replace("table.Add(first);", "NewTable().Add(first);table.Add(first);")));
  assert!(!admitted(&source.replace("table.Add(first);", "AssertEq(NewTable().rows.Len(),0);table.Add(first);")));
 }

 #[test]
 fn native_managed_collection_admits_returns_aliases_and_global_roots(){
  let source=include_str!("../../../../tests/fixtures/ManagedClassContainers.test.wang.txt");
  let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
  let keys=native_heap_class_admission(&project).expect("closed typed collection cohort");
  for name in ["Child","Holder"]{assert!(keys.iter().any(|key|key.ends_with(&format!("::{name}"))),"missing managed class {name}: {keys:?}");}
 }

 #[test]
 fn actual_heap_class_fixture_requires_closed_native_cohort(){
  let source=include_str!("../../../../tests/fixtures/ClassStrongOwnershipV2.test.wang.txt");
  let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
  let keys=native_heap_class_candidates(&project);
  for name in ["Child","Holder","Parent"]{assert!(keys.iter().any(|key|key.ends_with(&format!("::{name}"))),"missing exact native owning class {name}: {keys:?}");}
 }
 #[test]
 fn native_heap_scalar_short_circuit_is_strictly_pure(){
  let source=include_str!("../../../../tests/RcOwnerScalarBranchAnd.test.wang");
  let admitted=|body:&str|{
   let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),body.into())]).unwrap();
   native_heap_class_candidates(&project).iter().any(|key|key.ends_with("::Parent"))
  };
  let branch="if (observed==7 && observed>0) { branch=1; }";
  assert_eq!(source.matches(branch).count(),1);
  assert!(admitted(&source.replace(branch,"if (observed==7) { if (observed>0) { branch=1; } }")));
  assert!(admitted(source));
  let old="observed==7 && observed>0";
  assert_eq!(source.matches(old).count(),1);
  assert!(admitted(&source.replace(old,"observed==0 || observed==7")));
  assert!(!admitted(&source.replace(old,"ReadChild(alias.holder)==7 && observed>0")));
  assert!(!admitted(&source.replace(old,"observed==7 && observed/observed>0")));
 }

 #[test]
 fn native_direct_scalar_rc_local_list_admission_is_closed(){
  let source=include_str!("../../../../tests/CanvasNestedScalarRcListSet.test.wang");
  let retained=include_str!("../../../../tests/CanvasNestedScalarRcRetainedAlias.test.wang");
  let admitted=|body:&str|{
   let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),body.into())]).unwrap();
   let native=native_heap_class_admission(&project).unwrap();
   let ordinary=candidates(&project).unwrap();
   assert!(!ordinary.iter().any(|key|key.ends_with("::ScalarPin")),"pilot must not alter WBC authority");
   native.iter().any(|key|key.ends_with("::ScalarPin"))
  };
  assert!(admitted(source));assert!(admitted(retained));
  assert!(!admitted(&format!("{source}\nvar GlobalRows:List<ScalarPin> = List.New();\n")));
  assert!(!admitted(&format!("{source}\nclass TableWithRows {{ rows:List<ScalarPin>; }}\n")));
  assert!(!admitted(&source.replace("    AssertEq(rows.Get(0).owner.Get(),4000000002);","    AssertEq(rows.Get(0).owner.Get(),4000000002);rows.Clear();")));
  assert!(!admitted(&source.replace("    AssertEq(rows.Get(0).owner.Get(),4000000002);","    const raw=rows.Get(0).owner;AssertEq(raw.Get(),4000000002);")));
  assert!(!admitted(&source.replace("    AssertEq(rows.Get(0).owner.Get(),4000000002);","    const raw=rows.Get(0).owner.Clone();AssertEq(raw.Get(),4000000002);")));
  assert!(!admitted(&source.replace("    AssertEq(rows.Get(0).owner.Get(),4000000002);","    AssertEq(rows[0].owner.Get(),4000000002);")));
  assert!(!admitted(&source.replace("    AssertEq(rows.Get(0).owner.Get(),4000000002);","    rows[0]=new ScalarPin{owner:Rc.New(4000000003)};")));

 }
 #[test]
 fn native_heap_cohort_excludes_overlapping_opaque_collection(){
  let source=r#"
  class Leaf { value:int32; }
  class Holder { child:Option<Rc<Leaf>>; }
  class OtherLeaf { value:int32; }
  class OtherHolder { child:Option<Rc<OtherLeaf>>; }
  pub fn Good()->int32{const root=Rc.New(new Holder{child:Option.None()});return 1;}
  pub fn Blocked()->int32{const root=Rc.New(new OtherHolder{child:Option.None()});const values:List<OtherHolder> = List.New();values.Push(root.Get());if(values.Contains(root.Get())){return 2;}return 3;}
  "#;
  let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
  let keys=native_heap_class_candidates(&project);
  assert!(keys.iter().any(|key|key.ends_with("::Holder")));
  assert!(!keys.iter().any(|key|key.ends_with("::OtherHolder")||key.ends_with("::OtherLeaf")));
  assert!(native_heap_class_admission(&project).is_err());
 }
}
