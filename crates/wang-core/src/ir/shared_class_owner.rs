//! Conservative closed cohort of checked Rc payload class nominals.
//! One linear project pass; unrelated class projects retain their existing path.
use crate::{ast::{Block,Expr,ExprKind,Stmt,StrSeg,AssignOp,BinOp},checker::{CheckedProject,Res},Type};
use std::collections::{HashMap,HashSet};

fn class_key(ty:&Type)->Option<&str>{if let Type::Struct(key)=ty{Some(key)}else{None}}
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
struct Walk<'a>{project:&'a CheckedProject,keys:&'a HashSet<String>,borrowed_formals:&'a HashSet<String>,seen:usize,used:HashSet<String>,unsupported:bool}
impl Walk<'_>{
 fn key(&self,e:&Expr)->Option<&str>{let key=class_key(self.project.types.get(e.id as usize)?)?;self.keys.contains(key).then_some(key)}
 fn resolution(&self,e:&Expr)->Option<&Res>{self.project.resolutions.get(e.id as usize)}
 fn expr(&mut self,e:&Expr,depth:usize){
  self.seen+=1;if depth>256||self.seen>1<<24{self.unsupported=true;return;}
  if let Some(key)=self.key(e).map(str::to_owned){self.used.insert(key);
   match (&e.kind,self.resolution(e)){
    (ExprKind::Ident(_),Some(Res::None))|(ExprKind::StructLit{..},Some(Res::StructCtor{..}))=>{},
    (ExprKind::Field{base,..},Some(Res::None)) if self.key(base).is_some()=>{},
    (ExprKind::Call{..},Some(Res::Fn{is_extern:false,..}))=>{},
    (ExprKind::Call{callee,args},Some(Res::Method{name})) if name=="Get"&&args.is_empty()&&matches!(&callee.kind,ExprKind::Field{base,..} if matches!(self.project.types.get(base.id as usize),Some(Type::Rc(inner)) if class_key(inner).is_some_and(|k|self.keys.contains(k))))=>{},
    _=>self.unsupported=true,
   }
  }
  match &e.kind{
   ExprKind::Call{callee,args}=>{
    if args.iter().any(|a|self.key(a).is_some()){
     let allowed=match self.resolution(e){
      Some(Res::Builtin{name})=>name=="Rc.New"&&args.len()==1,
      Some(Res::Fn{module,name,is_extern:false,take_params,mutable_params,..})=>take_params.is_empty()&&mutable_params.is_empty()&&self.project.functions.get(&format!("m{module}::{name}")).is_some_and(|f|!f.is_async&&args.iter().zip(&f.params).all(|(arg,(_,ty))|self.key(arg).is_none_or(|key|class_key(ty)==Some(key)))),
      _=>false,
     };if !allowed{self.unsupported=true;}
    }
    if let ExprKind::Field{base,..}=&callee.kind{if self.key(base).is_some(){self.unsupported=true;}}
    self.expr(callee,depth+1);for arg in args{self.expr(arg,depth+1);}
   },
   ExprKind::Field{base,..}=>self.expr(base,depth+1),
   ExprKind::Index{base,index}=>{if self.key(base).is_some()||self.key(index).is_some(){self.unsupported=true;}self.expr(base,depth+1);self.expr(index,depth+1);},
   ExprKind::StructLit{fields,..}=>{if fields.iter().any(|(_,v)|self.key(v).is_some())&&self.key(e).is_none(){self.unsupported=true;}for(_,v)in fields{self.expr(v,depth+1);}},
   ExprKind::Array(items)=>{if items.iter().any(|v|self.key(v).is_some()){self.unsupported=true;}for v in items{self.expr(v,depth+1);}},
   ExprKind::Binary{op,left,right}=>{if (self.key(left).is_some()||self.key(right).is_some())&&!matches!(op,BinOp::Eq|BinOp::Ne){self.unsupported=true;}self.expr(left,depth+1);self.expr(right,depth+1);},
   ExprKind::Range{start,end}=>{self.expr(start,depth+1);self.expr(end,depth+1);},
   ExprKind::Cast{expr,..}|ExprKind::Unary{expr,..}|ExprKind::TypeApply{callee:expr,..}=>{if self.key(expr).is_some(){self.unsupported=true;}self.expr(expr,depth+1);},
   ExprKind::Await(inner)|ExprKind::Lambda{body:inner,..}=>{self.unsupported=true;self.expr(inner,depth+1);},
   ExprKind::Match{subject,arms}=>{self.expr(subject,depth+1);for arm in arms{if let Some(guard)=&arm.guard{self.expr(guard,depth+1);}self.expr(&arm.result,depth+1);}},
   ExprKind::Str(segments)=>{for seg in segments{if let StrSeg::Expr(expr)=seg{if self.key(expr).is_some(){self.unsupported=true;}self.expr(expr,depth+1);}}},
   _=>{},
  }
 }
 fn block(&mut self,block:&Block,depth:usize){
  if depth>256{self.unsupported=true;return;}
  for stmt in &block.stmts{self.seen+=1;if self.seen>1<<24{self.unsupported=true;return;}match stmt{
   Stmt::Let{name,init,..}=>{if self.borrowed_formals.contains(name){self.unsupported=true;}if self.key(init).is_some()&&matches!(&init.kind,ExprKind::Ident(source) if !self.borrowed_formals.contains(source))&&!self.project.source_class_moves.by_expr.contains_key(&init.id){self.unsupported=true;}self.expr(init,depth+1);},
   Stmt::Assign{target,value,op,..}=>{if self.key(value).is_some(){
    let allowed=*op==AssignOp::Set&&!matches!(self.resolution(target),Some(Res::Global{..}))&&match (&target.kind,&value.kind){
      (ExprKind::Ident(dst),ExprKind::Ident(src))=>dst==src,
      (ExprKind::Ident(_),_)=>true,
      (ExprKind::Field{base,..},_)=>self.key(base).is_some(),
      _=>false,
    };if !allowed{self.unsupported=true;}
   }self.expr(target,depth+1);self.expr(value,depth+1);},
   Stmt::Expr(e)=>self.expr(e,depth+1),
   Stmt::If{cond,then_block,else_block,..}=>{self.expr(cond,depth+1);self.block(then_block,depth+1);if let Some(b)=else_block{self.block(b,depth+1);}},
   Stmt::While{cond,body,..}=>{self.expr(cond,depth+1);self.block(body,depth+1);},
   Stmt::For{start,end,body,..}=>{self.expr(start,depth+1);self.expr(end,depth+1);self.block(body,depth+1);},
   Stmt::Return{value,..}=>{if let Some(e)=value{self.expr(e,depth+1);}},
   Stmt::Spawn{call,..}=>{self.unsupported=true;self.expr(call,depth+1);},
   Stmt::Block(b)=>self.block(b,depth+1),
   Stmt::Break(_)|Stmt::Continue(_)=>{}
  }}
 }
}
pub(crate) fn candidates(project:&CheckedProject)->HashSet<String>{
 let mut seen=HashSet::new();let mut keys=HashSet::new();let mut components=Cohorts::default();
 for ty in &project.types{if let Type::Rc(inner)=ty{if let Some(key)=class_key(inner){if seen.insert(key.to_owned()){let mut one=HashSet::new();if shape(project,key,0,&mut HashSet::new(),&mut 0,&mut 0,&mut one){if keys.len().checked_add(one.len()).is_none_or(|n|n>MAX_COHORT_NODES){return HashSet::new();}components.add(&one);keys.extend(one);}}}}}
 for plan in project.source_class_moves.by_expr.values(){if seen.insert(plan.owner.clone()){let mut one=HashSet::new();if shape(project,&plan.owner,0,&mut HashSet::new(),&mut 0,&mut 0,&mut one){if keys.len().checked_add(one.len()).is_none_or(|n|n>MAX_COHORT_NODES){return HashSet::new();}components.add(&one);keys.extend(one);}}}
 if keys.is_empty(){return keys;}
 // Unproved uses block only their overlapping nominal dependency cohort,
 // not independent Rc payloads elsewhere in a large checked project.
 let mut blocked=HashSet::new();
 for ty in &project.types{if matches!(ty,Type::Array(_)|Type::List(_)|Type::Map(_,_)|Type::Set(_)|Type::Queue(_)|Type::ReadOnlyList(_)|Type::ReadOnlyMap(_,_)|Type::ReadOnlySet(_)|Type::Channel(_)|Type::ArenaRef(_)|Type::Arc(_)|Type::TaskResult(_)|Type::AsyncTask(_)){collect_candidates(ty,&keys,&mut blocked);}}
 for g in project.globals.values(){collect_candidates(&g.ty,&keys,&mut blocked);}
 for def in project.functions.values(){
  let mut used=HashSet::new();collect_candidates(&def.ret,&keys,&mut used);for(_,ty)in &def.params{collect_candidates(ty,&keys,&mut used);}
  let named_method=def.key.rsplit_once("::").and_then(|(owner,_)|keys.contains(owner).then(||owner.to_owned()));
  if let Some(owner)=named_method.as_ref(){used.insert(owner.clone());}
  let unsupported=def.is_async||def.is_extern||named_method.is_some()||!def.take_params.is_empty()||!def.mutable_params.is_empty();
  if let Some(body)=&def.body{let borrowed_formals:HashSet<String>=def.params.iter().enumerate().filter(|(i,(_,ty))|!def.take_params.contains(i)&&!def.mutable_params.contains(i)&&class_key(ty).is_some_and(|k|keys.contains(k))).map(|(_, (name,_))|name.clone()).collect();let mut walk=Walk{project,keys:&keys,borrowed_formals:&borrowed_formals,seen:0,used,unsupported};walk.block(body,0);if walk.unsupported{blocked.extend(walk.used);}}
  else if unsupported{blocked.extend(used);}
 }
 components.remove_blocked(&mut keys,&blocked);keys
}
