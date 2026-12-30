//! Required private lexical class owner authority, derived from actual WBC.
use std::collections::{BTreeMap,BTreeSet,VecDeque};
const MAX_ROOTS:usize=64; const MAX_PATH:usize=8; const MAX_STEPS:usize=1<<26; const MAX_JOIN_ROWS:usize=1<<20;
type Reg=u8; type Nominal=u32; type Field=u32; type Method=u32;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]enum Root{Local(u32),Borrowed(u8)}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]struct Place{root:Root,nominal:Nominal,path:Vec<Field>}
#[derive(Clone,Debug,PartialEq,Eq)]enum Mark{Live(Place),Dead,Poison}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum FieldKind{Scalar,OptionRc,Child(Nominal)}
#[derive(Clone,Debug,Default,PartialEq,Eq)]struct State{regs:BTreeMap<Reg,Mark>,roots:BTreeMap<u32,Nominal>,children:BTreeSet<(Root,Vec<Field>)>,initialized:BTreeSet<(Root,Vec<Field>)>}
#[derive(Clone,Debug)]enum Ins{
 New{site:u32,dst:Reg,ty:Nominal}, Release(Reg), Copy{dst:Reg,src:Reg},
 Get{dst:Reg,base:Reg,field:Field},Set{base:Reg,field:Field,input:Reg},
 Call{dst:Option<Reg>,method:Method,args:Vec<Reg>},Plain{dst:Option<Reg>,reads:Vec<Reg>},
 Return(Option<Reg>),
}
#[derive(Debug,Clone,Default)]pub(crate) struct Authority{pub(crate) fields:BTreeMap<(Nominal,Field),FieldKind>,pub(crate) borrows:BTreeMap<(Method,usize),Nominal>,pub(crate) mutables:BTreeMap<(Method,usize),Nominal>,pub(crate) takes:BTreeMap<(Method,usize),Nominal>,pub(crate) take_calls:BTreeSet<(usize,usize,usize)>,pub(crate) var_calls:BTreeSet<(usize,usize,usize)>,pub(crate) sites:BTreeMap<(usize,usize),Nominal>,destinations:BTreeMap<(usize,usize),Reg>,releases:BTreeSet<(usize,usize,Reg)>}
type Result<T>=std::result::Result<T,&'static str>;
impl State{
 fn read(&self,r:Reg)->Result<Option<Place>>{match self.regs.get(&r){Some(Mark::Live(p))=>Ok(Some(p.clone())),Some(Mark::Dead|Mark::Poison)=>Err("stale or ambiguous class register"),None=>Ok(None)}}
 fn write(&mut self,r:Reg,mark:Option<Mark>){if let Some(mark)=mark{self.regs.insert(r,mark);}else{self.regs.remove(&r);}}
 fn plain(&self,r:Reg)->Result<()>{if self.read(r)?.is_some(){Err("class owner may not enter generic operand")}else{Ok(())}}
 fn live(&self,p:&Place)->bool{match p.root{Root::Borrowed(_)=>true,Root::Local(site)=>self.roots.contains_key(&site)}}
 fn child_path(base:&Place,field:Field)->Result<Vec<Field>>{if base.path.len()>=MAX_PATH{return Err("bounded path limit");}let mut path=base.path.clone();path.push(field);Ok(path)}
 fn complete(&self,p:&Place,auth:&Authority)->Result<()> {
  if matches!(p.root,Root::Borrowed(_)){return Ok(());}
  let mut todo=vec![p.clone()];let mut count=0usize;
  while let Some(place)=todo.pop(){for (&(_,field),kind) in auth.fields.range((place.nominal,0)..=(place.nominal,u32::MAX)){
   count=count.checked_add(1).ok_or("initialized field count overflow")?;if count>256{return Err("bounded initialized class shape exceeded");}
   let path=Self::child_path(&place,field)?;
   if !self.initialized.contains(&(place.root,path.clone())){return Err("class borrow before full initialization");}
   if let FieldKind::Child(ty)=kind{todo.push(Place{root:place.root,nominal:*ty,path});}
  }}Ok(())
 }
 fn transform_child(&mut self,parent:&Place,field:Field,child:&Place)->Result<()> {
  let Root::Local(child_site)=child.root else{return Err("borrowed child cannot transfer");};
  let Root::Local(_)=parent.root else{return Err("borrowed parent cannot acquire child");};
  if !child.path.is_empty()||child.root==parent.root||!self.live(child)||!self.live(parent){return Err("invalid root/cycle/second parent");}
  let prefix=Self::child_path(parent,field)?;
  if self.children.contains(&(parent.root,prefix.clone())){return Err("class child replacement unsupported");}
  for mark in self.regs.values(){if let Mark::Live(p)=mark{if p.root==child.root&&prefix.len().checked_add(p.path.len()).is_none_or(|n|n>MAX_PATH){return Err("nested path limit");}}}
  let mut attached=Vec::new();let mut initialized=Vec::new();
  for (root,path) in &self.children{if *root==child.root{let mut next=prefix.clone();next.extend(path);if next.len()>MAX_PATH{return Err("nested attachment limit");}attached.push((parent.root,next));}}
  for (root,path) in &self.initialized{if *root==child.root{let mut next=prefix.clone();next.extend(path);if next.len()>MAX_PATH{return Err("nested initialization limit");}initialized.push((parent.root,next));}}
  for mark in self.regs.values_mut(){if let Mark::Live(p)=mark{if p.root==child.root{let mut next=prefix.clone();next.extend(&p.path);p.root=parent.root;p.path=next;}}}
  self.children.retain(|(root,_)|*root!=child.root);self.children.extend(attached);self.children.insert((parent.root,prefix.clone()));self.initialized.retain(|(root,_)|*root!=child.root);self.initialized.extend(initialized);self.initialized.insert((parent.root,prefix));self.roots.remove(&child_site);Ok(())
 }
 fn step(&mut self,ins:&Ins,auth:&Authority)->Result<()> {
   match ins{
    Ins::New{site,dst,ty}=>{if self.roots.contains_key(site)||self.roots.len().checked_add(self.children.len()).is_none_or(|n|n>=MAX_ROOTS){return Err("duplicate/excess root");}if auth.fields.range((*ty,0)..=(*ty,u32::MAX)).next().is_none(){return Err("unknown owner class shape");}self.roots.insert(*site,*ty);self.write(*dst,Some(Mark::Live(Place{root:Root::Local(*site),nominal:*ty,path:vec![]})));},
    Ins::Release(r)=>{let p=self.read(*r)?.ok_or("release nonowner")?;let Root::Local(site)=p.root else{return Err("release borrowed owner");};if !p.path.is_empty()||self.roots.remove(&site).is_none(){return Err("release child or stale owner");}self.children.retain(|(root,_)|*root!=p.root);self.initialized.retain(|(root,_)|*root!=p.root);for mark in self.regs.values_mut(){if matches!(mark,Mark::Live(other) if other.root==p.root){*mark=Mark::Dead;}}},
    Ins::Copy{dst,src}=>{let p=self.read(*src)?;self.write(*dst,p.map(Mark::Live));},
    Ins::Get{dst,base,field}=>{let p=self.read(*base)?;let result=if let Some(p)=p{if !self.live(&p){return Err("stale class root");}if matches!(p.root,Root::Local(_))&&!self.initialized.contains(&(p.root,Self::child_path(&p,*field)?)){return Err("class field read before initialization");}match auth.fields.get(&(p.nominal,*field)).ok_or("foreign field")?{FieldKind::Scalar|FieldKind::OptionRc=>None,FieldKind::Child(ty)=>{let path=Self::child_path(&p,*field)?;if matches!(p.root,Root::Local(_))&&!self.children.contains(&(p.root,path.clone())){return Err("class child read before initialization");}Some(Mark::Live(Place{root:p.root,nominal:*ty,path}))}}}else{None};self.write(*dst,result);},
    Ins::Set{base,field,input}=>{let p=self.read(*base)?;let child=self.read(*input)?;match p{Some(p)=>{if !self.live(&p){return Err("stale class root");}match auth.fields.get(&(p.nominal,*field)).ok_or("foreign field")?{FieldKind::Scalar|FieldKind::OptionRc=>{if child.is_some(){return Err("class in ordinary owned field");}if matches!(p.root,Root::Local(_)){self.initialized.insert((p.root,Self::child_path(&p,*field)?));}},FieldKind::Child(ty)=>{let child=child.ok_or("unproved class child")?;if child.nominal!=*ty{return Err("foreign nominal child");}self.transform_child(&p,*field,&child)?;}}},None=>if child.is_some(){return Err("escape into ordinary object");}}},
    Ins::Call{dst,method,args}=>{for(i,r)in args.iter().enumerate(){if let Some(p)=self.read(*r)?{if !self.live(&p)||auth.borrows.get(&(*method,i))!=Some(&p.nominal){return Err("unproved direct callee borrow");}self.complete(&p,auth)?;}}if let Some(dst)=dst{self.write(*dst,None);}},
    Ins::Plain{dst,reads}=>{for r in reads{self.plain(*r)?;}if let Some(dst)=dst{self.write(*dst,None);}},
    Ins::Return(r)=>{if let Some(r)=r{self.plain(*r)?;}/* Remaining local roots retire at the mandatory owner-frame exit. */},
   }Ok(())
 }
 fn merge(&mut self,other:&Self)->Result<bool>{
   if self.roots!=other.roots||self.children!=other.children{return Err("mismatched owner/attachment CFG join");}
   let old_init=self.initialized.len();self.initialized.retain(|field|other.initialized.contains(field));
   let keys:BTreeSet<Reg>=self.regs.keys().chain(other.regs.keys()).copied().collect();let mut changed=self.initialized.len()!=old_init;
   for key in keys{let old=self.regs.get(&key).cloned();let new=if old.as_ref()==other.regs.get(&key){old.clone()}else{Some(Mark::Poison)};if old!=new{self.write(key,new);changed=true;}}
   Ok(changed)
 }
}

use crate::hybrid::{bytecode::{CodeUnit,Instruction,Op,RegType,builtin_sig},image::{WangImage,MethodDef,MethodFlags,TypeKind,TypeRef},program::WbcProgram};
use crate::types::InlineSum;
use crate::hybrid::abi::{TypeHandle,MethodHandle,AbiType};

const MAX_SUMMARY_ROWS:usize=65536;const MAX_TYPES:usize=1<<20;const MAX_FIELDS:usize=1<<20;
fn is_new(i:Instruction)->bool{i.op==Op::NewOwnedObj}
fn is_release(i:Instruction)->bool{i.op==Op::ReleaseOwnedObj}
fn terminal(op:Op)->bool{matches!(op,Op::Ret|Op::Halt|Op::Throw|Op::Rethrow|Op::FinallyEnd)}
fn window(base:usize,count:usize,regs:usize)->Result<Vec<Reg>>{let end=base.checked_add(count).ok_or("argument window overflow")?;if end>regs||end>256{return Err("argument window range");}(base..end).map(|r|u8::try_from(r).map_err(|_|"compact register range")).collect()}
pub(super) fn reads_and_write(i:Instruction,regs:usize,image:&WangImage)->Result<(Vec<Reg>,Option<Reg>,bool)>{
 use Op::*;
 let (reads,writes,definite)=match i.op{
  Nop|Jmp|Halt|FinallyEnd|SpillClear=>(vec![],None,true),
  SpillLoad=>(vec![],Some(i.a),true),
  SpillStore=>(vec![i.a],None,true),
  Const32|Const64|NewObj|NewSharedClass|NewLocalRcList|NewSharedCollection|SharedCollectionGlobalGet|GetGlobalI32|GetGlobalI64|GetGlobalF64|GetGlobalRef|MakeFn|MakeDelegate=>(vec![],Some(i.a),true),
  Mov|BindSharedClass|GetSharedClassRc|MoveSharedClass|SharedCollectionReturn|NegI32|WrapI32|TruncI64ToI32|WidenI32ToI64|NegF64|ConvertI32ToF64|ConvertI64ToF64|ConvertF64ToI32|ConvertF64ToI64|ConvertU32ToF64|ConvertU64ToF64|ConvertF64ToU32|ConvertF64ToU64|NegI64|NotI64|WrapI64|IsNull|SumVariant|SumPayload=>(vec![i.b],Some(i.a),true),
  IncI32|IncI64=>(vec![i.a],None,true),
  AddI32|SubI32|MulI32|DivI32|ModI32|DivU32|RemU32|AddI64|SubI64|MulI64|DivI64|ModI64|DivU64|RemU64|AndI64|OrI64|AddF64|SubF64|MulF64|DivF64|RemF64|EqF64|NeF64|LtF64|LeF64|GtF64|GeF64|EqI64|NeI64|LtI64|LeI64|GtI64|GeI64|EqI32|NeI32|LtI32|LeI32|GtI32|GeI32|LtU32|LeU32|GtU32|GeU32|LtU64|LeU64|GtU64|GeU64|XorI64|ShlI64|ShrSI64|ShrUI64|XorI32|ShlI32|ShrSI32|ShrUI32|EqRef|NeRef|SumEquals=>(vec![i.b,i.c],Some(i.a),true),
  ReleaseSharedClass|ReleaseMaybeMovedClass|SharedCollectionParam|SharedCollectionGlobalType|SharedCollectionGlobalSet|Jz|Jnz|SetGlobalI32|SetGlobalI64|SetGlobalF64|SetGlobalRef|Throw|Rethrow=>(vec![i.a],None,true),
  CallNative|CallVirtual=>{let def=image.method_by_handle(MethodHandle(i.imm)).ok_or("unknown external/virtual signature")?;(window(i.b as usize,i.c as usize,regs)?,(!matches!(def.ret,TypeRef::Void)).then_some(i.a),true)},
  CallSharedCollection=>{let(action,_)=super::typed_collection_wire::Action::descriptor(i.imm).ok_or("typed collection descriptor")?;(window(i.b as usize,i.c as usize,regs)?,action.result().map(|_|i.a),true)},
  CallBuiltin=>{let sig=builtin_sig(i.imm);(window(i.b as usize,i.c as usize,regs)?,(sig.is_none_or(|s|s.ret!=RegType::Void)).then_some(i.a),sig.is_some())},
  CallIndirect=>{let mut r=vec![i.b];r.extend(window(i.c as usize,i.imm as usize,regs)?);(r,Some(i.a),false)},
  MakeScopedCallable=>(window(i.b as usize,i.c as usize,regs)?,Some(i.a),true),
  CallScopedCallable=>(vec![i.b],Some(i.a),false),
  CallDelegate=>{let (_,base)=crate::ir::delegate::DelegateSig::decode_call(i.imm,i.c).ok_or("invalid delegate shape")?;let mut r=vec![i.b];r.extend(window(base as usize,i.c as usize,regs)?);(r,Some(i.a),false)},
  TaskLaunch|TaskLaunchAsync|TaskLaunchWith=>{let mut r=vec![i.b];let base=(if matches!(i.op,TaskLaunch|TaskLaunchWith){i.imm&0x7fff_ffff}else{i.imm})as usize;r.extend(window(base,i.c as usize,regs)?);(r,Some(i.a),true)},
  SumMake=>{let layout=InlineSum::from_code(i.imm).ok_or("unknown sum layout")?;let variant=*layout.family().variants().get(i.c as usize).ok_or("sum variant")?;(if layout.payload(variant).is_some(){vec![i.b]}else{vec![]},Some(i.a),true)},
  Ret=>(if i.b==1{vec![i.a]}else{vec![]},None,true),
  CallLocal|GetField|SetField=>return Err("special class proof operation"),
  #[allow(unreachable_patterns)] _=>return Err("unknown class proof instruction"),
 };
 if reads.iter().any(|&r|r as usize>=regs)||writes.is_some_and(|r|r as usize>=regs){return Err("class proof register range");}Ok((reads,writes,definite))
}

#[derive(Clone,Copy)]enum Summary{Visiting,Done}
struct Check<'a>{image:&'a WangImage,program:&'a WbcProgram,code:&'a CodeUnit,defs:BTreeMap<usize,Option<&'a MethodDef>>,types:BTreeMap<u32,(u32,&'a crate::hybrid::image::TypeDef)>,auth:Authority,summary:BTreeMap<(usize,Vec<(u8,u32)>),Summary>,steps:usize,step_budget:usize}
impl Check<'_>{
 fn shape(&mut self,ty:u32,depth:usize,visiting:&mut BTreeSet<u32>,local_count:&mut usize,local_fields:&mut usize)->Result<()> {
  if depth>MAX_PATH||!visiting.insert(ty){return Err("recursive/oversized class shape");}
  let (first,def)=self.types.get(&ty).copied().ok_or("unknown class shape")?;
  if ty==0||def.kind!=TypeKind::Class||def.generic_params!=0||def.fields.is_empty()||def.fields.len()>16{return Err("ineligible class shape");}
  *local_count=local_count.checked_add(1).ok_or("shape count overflow")?;*local_fields=local_fields.checked_add(def.fields.len()).ok_or("shape fields overflow")?;if *local_count>MAX_ROOTS||*local_fields>256{return Err("bounded class shape exceeded");}
  for (index,field) in def.fields.iter().enumerate(){let fid=first.checked_add(index as u32).ok_or("field handle overflow")?;let kind=match field.ty{
   TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64=>FieldKind::Scalar,
   TypeRef::Ref(TypeHandle(0))=>FieldKind::OptionRc,
   TypeRef::Ref(TypeHandle(child))=>{self.shape(child,depth+1,visiting,local_count,local_fields)?;FieldKind::Child(child)},
   _=>return Err("unsupported scoped class field carrier"),
  };if let Some(old)=self.auth.fields.insert((ty,fid),kind){if old!=kind{return Err("contradictory shape");}}if self.auth.fields.len()>MAX_FIELDS{return Err("shape table limit");}}
  visiting.remove(&ty);Ok(())
 }
 fn method_def(&self,method:usize)->Result<&MethodDef>{let def=self.defs.get(&method).copied().flatten().ok_or("missing or ambiguous exact method")?;let body=def.code.ok_or("no bytecode body")?;
  if body.unit!=0||body.method as usize!=method||!def.flags.contains(MethodFlags::STATIC)||def.flags.contains(MethodFlags::NATIVE)||def.flags.contains(MethodFlags::SOURCE_ONLY)||def.flags.contains(MethodFlags::VIRTUAL){return Err("unsupported lexical class method");}
  let f=self.program.functions.get(def.handle.0 as usize).ok_or("missing exact program method")?;if f.id!=def.handle.0||f.module!=def.owner.0||f.code_index!=body.method||!self.program.modules.iter().any(|m|m.id==f.module){return Err("mismatched program method");}
  let mc=self.code.methods.get(method).ok_or("missing code method")?;
  if !mc.handlers.is_empty()||self.program.exceptions.iter().any(|e|e.function==def.handle.0&&!e.handlers.is_empty())||self.program.resumes.iter().any(|r|r.function==def.handle.0){return Err("class exception/resume CFG not yet admitted");}
  if def.params.len()!=mc.sig.params.len()||f.param_regs.len()!=def.params.len()||f.param_regs.iter().copied().enumerate().any(|(i,r)|i!=r as usize)||f.num_regs!=mc.num_regs{return Err("method parameter layout mismatch");}Ok(def)
 }
 fn prove(&mut self,method:usize,params:Vec<(u8,u32)>)->Result<()> {
  let key=(method,params.clone());if let Some(s)=self.summary.get(&key){return match s{Summary::Done=>Ok(()),Summary::Visiting=>Err("recursive class borrow summary")};}if self.summary.len()>=MAX_SUMMARY_ROWS{return Err("bounded class summaries exceeded");}
  let def=self.method_def(method)?;let unit=self.code;let code=unit.methods.get(method).ok_or("missing code")?;let regs=code.num_regs as usize;if !(1..=256).contains(&regs)||code.code.is_empty(){return Err("invalid class method register layout");}
  let index=u32::try_from(method).map_err(|_|"take method index")?;
  if !self.auth.takes.is_empty(){
   let takes_formal=self.auth.takes.range((index,0)..=(index,usize::MAX)).next().is_some();
   let take_calls=code.code.iter().filter(|i|i.op==Op::CallLocal&&self.auth.takes.range((i.imm,0)..=(i.imm,usize::MAX)).next().is_some()).count();
   if takes_formal||take_calls!=0{
    if code.code.iter().any(|i|matches!(i.op,Op::TaskLaunch|Op::TaskLaunchAsync|Op::TaskLaunchWith|Op::CallIndirect|Op::CallNative|Op::CallVirtual|Op::CallDelegate|Op::CallScopedCallable|Op::MakeFn|Op::MakeDelegate|Op::MakeScopedCallable)){return Err("take CFG is not direct");}
    let mut branches=0usize;
    for (pc,i) in code.code.iter().enumerate(){if matches!(i.op,Op::Jmp|Op::Jz|Op::Jnz){
     branches+=1;if takes_formal||take_calls!=1||!params.is_empty()||branches>32||i.imm as usize<=pc{return Err("take CFG requires bounded forward local branches");}
    }}
    // The ordinary dataflow below still requires identical live root and
    // attachment sets at each join. Missing arm retirement is a hard error.
   }
  }
  let mut start=State::default();for (slot,ty) in params{if def.params.get(slot as usize)!=Some(&TypeRef::Ref(TypeHandle(ty)))||code.sig.params.get(slot as usize)!=Some(&RegType::Ref){return Err("borrow parameter nominal mismatch");}
   let root=if self.auth.takes.contains_key(&(u32::try_from(method).map_err(|_|"take method index")?,slot as usize)){
     let site=u32::MAX-u32::from(slot);if code.code.len()>=site as usize{return Err("take root site space");}start.roots.insert(site,ty);let root=Root::Local(site);
     for (&(_,field),kind) in self.auth.fields.range((ty,0)..=(ty,u32::MAX)){if *kind!=FieldKind::Scalar{return Err("take requires scalar shape");}start.initialized.insert((root,vec![field]));}root
   }else{Root::Borrowed(slot)};start.regs.insert(slot,Mark::Live(Place{root,nominal:ty,path:vec![]}));}
  self.summary.insert(key.clone(),Summary::Visiting);
  let n=code.code.len();let mut leaders=BTreeSet::from([0usize]);for(pc,i)in code.code.iter().enumerate(){if matches!(i.op,Op::Jmp|Op::Jz|Op::Jnz){let target=i.imm as usize;if target>=n{return Err("class jump bounds");}leaders.insert(target);if pc+1<n{leaders.insert(pc+1);}}else if terminal(i.op)&&pc+1<n{leaders.insert(pc+1);}}
  let mut states=BTreeMap::from([(0usize,start)]);let mut pending=VecDeque::from([0usize]);let mut queued=BTreeSet::from([0usize]);let mut visited_sites=BTreeSet::new();let mut visited_releases=BTreeSet::new();let rows=|s:&State|s.regs.len()+s.roots.len()+s.children.len()+s.initialized.len();let mut total=states.values().map(rows).sum::<usize>();
  while let Some(begin)=pending.pop_front(){queued.remove(&begin);let mut state=states.get(&begin).ok_or("missing class block state")?.clone();let end=leaders.range((begin+1)..).next().copied().unwrap_or(n);if begin>=end{return Err("empty class block");}
   for pc in begin..end{self.steps=self.steps.checked_add(1).ok_or("class proof steps overflow")?;if self.steps>self.step_budget{return Err("bounded class proof work exceeded");}let i=code.code[pc];
    if is_new(i){if i.b!=0||i.c!=0||i.a as usize>=regs||self.auth.sites.get(&(method,pc))!=Some(&i.imm)||self.auth.destinations.get(&(method,pc))!=Some(&i.a){return Err("unverified class constructor site");}state.step(&Ins::New{site:pc.try_into().map_err(|_|"site overflow")?,dst:i.a,ty:i.imm},&self.auth)?;visited_sites.insert(pc);continue;}
    if is_release(i){if i.b!=0||i.c!=0||i.imm!=0||i.a as usize>=regs{return Err("invalid class release fields");}state.step(&Ins::Release(i.a),&self.auth)?;visited_releases.insert((method,pc,i.a));continue;}
    match i.op{
     Op::Mov if i.a as usize>=regs||i.b as usize>=regs=>return Err("class move register bounds"),
     Op::Mov=>state.step(&Ins::Copy{dst:i.a,src:i.b},&self.auth)?,
     Op::GetField|Op::GetSharedClassField|Op::SetField if i.a as usize>=regs||i.b as usize>=regs=>return Err("class field register bounds"),
     Op::GetField|Op::GetSharedClassField=>state.step(&Ins::Get{dst:i.a,base:i.b,field:i.imm},&self.auth)?,
     Op::SetField=>state.step(&Ins::Set{base:i.a,field:i.imm,input:i.b},&self.auth)?,
     Op::CallLocal=>{let args=window(i.b as usize,i.c as usize,regs)?;let target=i.imm as usize;let callee=unit.methods.get(target).ok_or("unknown local callee")?;if i.a as usize>=regs||args.len()!=callee.sig.params.len(){return Err("class call operands");}
      let places=args.iter().map(|&r|state.read(r)).collect::<Result<Vec<_>>>()?;
      let caller=u32::try_from(method).map_err(|_|"caller index overflow")?;
      let mut summary=Vec::new();let mut has_var=false;let mut take_root=None;
      for (index,place) in places.iter().enumerate(){
       let taking=self.auth.takes.get(&(i.imm,index));
       if let Some(&nominal)=self.auth.mutables.get(&(i.imm,index)).or(taking){
        has_var|=taking.is_none();
        let p=place.as_ref().ok_or("mutable class argument missing certified root")?;
        if !matches!(p.root,Root::Local(_))||!p.path.is_empty()||p.nominal!=nominal||!state.live(p){return Err("mutable class argument must be current complete whole root");}
        state.complete(p,&self.auth)?;
        if places.iter().enumerate().any(|(other,candidate)|other!=index&&candidate.as_ref().is_some_and(|q|q.root==p.root)){return Err("overlapping mutable class arguments");}
        if taking.is_some(){if index+1!=places.len()||take_root.replace(p.root).is_some(){return Err("invalid last take slot");}}
       }
       if let Some(p)=place{
        if matches!(p.root,Root::Borrowed(slot) if self.auth.mutables.contains_key(&(caller,slot as usize))){return Err("mutable class formal cannot forward");}
        let slot=u8::try_from(index).map_err(|_|"borrow param overflow")?;
        summary.push((slot,p.nominal));
        if self.auth.borrows.insert((i.imm,index),p.nominal).is_some_and(|old|old!=p.nominal){return Err("conflicting class borrow nominal");}
       }
      }
      if has_var{self.auth.var_calls.insert((method,pc,target));}if take_root.is_some(){self.auth.take_calls.insert((method,pc,target));}
      if has_var||take_root.is_some(){self.prove(target,summary)?;}else{for param in summary{self.prove(target,vec![param])?;}}
      state.step(&Ins::Call{dst:(callee.sig.ret!=RegType::Void).then_some(i.a),method:i.imm,args},&self.auth)?;
      if let Some(root)=take_root{let Root::Local(site)=root else{return Err("take of borrowed root");};
        if state.roots.remove(&site).is_none(){return Err("take of stale root");}
        state.children.retain(|(owner,_)|*owner!=root);state.initialized.retain(|(owner,_)|*owner!=root);
        for mark in state.regs.values_mut(){if matches!(mark,Mark::Live(p) if p.root==root){*mark=Mark::Dead;}}
      }
     },
     Op::Ret=>state.step(&Ins::Return((i.b==1).then_some(i.a)),&self.auth)?,
     _=>{let (reads,dst,definite)=reads_and_write(i,regs,self.image)?;for r in reads{state.plain(r)?;}if let Some(dst)=dst{if definite{state.write(dst,None);}else if state.regs.contains_key(&dst){state.write(dst,Some(Mark::Poison));}}}
    }
   }
   let last=code.code[end-1];let next=match last.op{Op::Jmp=>vec![last.imm as usize],Op::Jz|Op::Jnz=>vec![last.imm as usize,end],op if terminal(op)=>vec![],_=>vec![end]};
   for id in next{if id>=n||!leaders.contains(&id){return Err("invalid class proof edge");}let(changed,prior,new)=if let Some(old)=states.get_mut(&id){let prior=rows(old);let changed=old.merge(&state)?;(changed,prior,rows(old))}else{let new=rows(&state);states.insert(id,state.clone());(true,0,new)};total=total.checked_sub(prior).and_then(|n|n.checked_add(new)).ok_or("class join rows overflow")?;if total>MAX_JOIN_ROWS{return Err("bounded class join rows exceeded");}if changed&&queued.insert(id){pending.push_back(id);}}
  }
  if self.auth.sites.iter().any(|(&(m,pc),_)|m==method&&!visited_sites.contains(&pc))||self.auth.releases.iter().any(|&(m,pc,r)|m==method&&!visited_releases.contains(&(m,pc,r))){return Err("unreachable class owner site");}
  self.summary.insert(key,Summary::Done);Ok(())
 }
}

pub(crate) fn inspect(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Authority>>{
 let mut sites=BTreeMap::new();let mut destinations=BTreeMap::new();let mut releases=BTreeSet::new();let mut owners=BTreeSet::new();for(method,body)in code.methods.iter().enumerate(){for(pc,i)in body.code.iter().copied().enumerate(){if is_new(i){if sites.insert((method,pc),i.imm).is_some(){return Err("duplicate class site");}destinations.insert((method,pc),i.a);owners.insert(method);}else if is_release(i){releases.insert((method,pc,i.a));owners.insert(method);}}}
 let mut mutables=BTreeMap::new();let mut takes=BTreeMap::new();let mut direct_only=BTreeSet::new();let mut var_targets=BTreeSet::new();let mut take_targets=BTreeSet::new();let mut expected_var_calls=BTreeSet::new();let mut expected_take_calls=BTreeSet::new();
 for m in &image.methods{if m.has_private_class_owner_abi(){
  let code_ref=m.code.filter(|c|c.unit==0).ok_or("mutable class ABI lacks checked code")?;
  if m.flags.0!=MethodFlags::STATIC||!direct_only.insert(m.handle.0)||matches!(m.abi.ret,AbiType::PrivateClassMut(_)|AbiType::PrivateClassTake(_)){return Err("invalid private class method admission");}
  let take=m.has_private_class_take_abi();if !(if take{take_targets.insert(code_ref.method)}else{var_targets.insert(code_ref.method)}){return Err("duplicate class method admission");}
  owners.insert(code_ref.method as usize);
  for (slot,abi) in m.abi.params.iter().enumerate(){if let AbiType::PrivateClassMut(nominal)|AbiType::PrivateClassTake(nominal)=abi{
   let rows=if matches!(abi,AbiType::PrivateClassTake(_)){if !take||slot+1!=m.params.len(){return Err("invalid last take ABI slot");}&mut takes}else{if take{return Err("mixed var/take ABI");}&mut mutables};
   if m.params.get(slot)!=Some(&TypeRef::Ref(*nominal))||rows.insert((code_ref.method,slot),nominal.0).is_some(){return Err("invalid private class ABI slot");}
   if rows.len()>MAX_SUMMARY_ROWS{return Err("private class formal budget");}
  }}
 }}
 if !direct_only.is_empty(){for(method,body)in code.methods.iter().enumerate(){for (pc,ins) in body.code.iter().enumerate(){
  if matches!(ins.op,Op::MakeFn|Op::MakeDelegate|Op::MakeScopedCallable|Op::CallNative|Op::CallVirtual)&&direct_only.contains(&ins.imm){return Err("mutable class target cannot escape direct call");}
  if ins.op==Op::CallLocal&&var_targets.contains(&ins.imm){owners.insert(method);expected_var_calls.insert((method,pc,ins.imm as usize));}
  if ins.op==Op::CallLocal&&take_targets.contains(&ins.imm){owners.insert(method);expected_take_calls.insert((method,pc,ins.imm as usize));}
 }}}
 if owners.is_empty(){return Ok(None);}if image.methods.iter().any(|m|m.flags.contains(MethodFlags::NATIVE)){return Err("lexical class feature cannot share a native callback image");}if sites.len()>MAX_FIELDS||sites.is_empty()&&mutables.is_empty()&&takes.is_empty(){return Err("missing/excess class owner sites");}
 let program=program.ok_or("missing checked class program metadata")?;let mut defs=BTreeMap::new();for m in &image.methods{if let Some(c)=m.code.filter(|c|c.unit==0){defs.entry(c.method as usize).and_modify(|row|*row=None).or_insert(Some(m));}}
 let mut types=BTreeMap::new();let mut first=0u32;for t in &image.types{if types.insert(t.id.0,(first,t)).is_some(){return Err("duplicate class type");}first=first.checked_add(t.fields.len().try_into().map_err(|_|"field count overflow")?).ok_or("field handle overflow")?;}if types.len()>MAX_TYPES{return Err("bounded class type table exceeded");}
 let instructions=code.methods.iter().try_fold(0usize,|n,body|n.checked_add(body.code.len())).ok_or("class instruction count overflow")?;let step_budget=instructions.checked_mul(64).ok_or("class proof budget overflow")?.max(1024).min(MAX_STEPS);let mut borrows=mutables.clone();borrows.extend(takes.iter().map(|(k,v)|(*k,*v)));let mut check=Check{image,program,code,defs,types,auth:Authority{sites,destinations,releases,borrows,mutables,takes,..Default::default()},summary:BTreeMap::new(),steps:0,step_budget};
 let shapes:BTreeSet<u32>=check.auth.sites.values().chain(check.auth.mutables.values()).chain(check.auth.takes.values()).copied().collect();for ty in shapes{check.shape(ty,0,&mut BTreeSet::new(),&mut 0,&mut 0)?;}
 for &ty in check.auth.mutables.values().chain(check.auth.takes.values()){
  let (_,def)=check.types.get(&ty).copied().ok_or("unknown mutable class nominal")?;
  if !def.interfaces.is_empty()||def.fields.iter().any(|f|f.access!=super::image::FieldAccess::Writable||!matches!(f.ty,TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64)){return Err("mutable class requires exact writable scalar shape");}
 }
 for method in owners{
  let index=u32::try_from(method).map_err(|_|"method index overflow")?;
  let params=check.auth.mutables.range((index,0)..=(index,usize::MAX)).chain(check.auth.takes.range((index,0)..=(index,usize::MAX))).map(|(&(_,slot),&ty)|Ok((u8::try_from(slot).map_err(|_|"mutable slot overflow")?,ty))).collect::<Result<Vec<_>>>()?;
  check.prove(method,params)?;
 }if check.auth.var_calls!=expected_var_calls||check.auth.take_calls!=expected_take_calls{return Err("missing or unverified mutable class direct site");}Ok(Some(check.auth))
}

pub(crate) fn section(authority:&Authority)->Result<Vec<u8>>{
 let mut bytes=if !authority.takes.is_empty(){b"wang.lexical-class-owner/3".to_vec()}else if authority.mutables.is_empty(){b"wang.lexical-class-owner/1".to_vec()}else{b"wang.lexical-class-owner/2".to_vec()};
 fn word(bytes:&mut Vec<u8>,n:usize)->Result<()>{bytes.extend_from_slice(&u32::try_from(n).map_err(|_|"class marker count/offset")?.to_le_bytes());Ok(())}
 word(&mut bytes,authority.sites.len())?;for (&(method,pc),&ty)in &authority.sites{word(&mut bytes,method)?;word(&mut bytes,pc)?;word(&mut bytes,ty as usize)?;bytes.push(*authority.destinations.get(&(method,pc)).ok_or("missing class site register")?);}
 word(&mut bytes,authority.releases.len())?;for &(method,pc,r)in &authority.releases{word(&mut bytes,method)?;word(&mut bytes,pc)?;bytes.push(r);}
 word(&mut bytes,authority.fields.len())?;for (&(ty,field),kind)in &authority.fields{word(&mut bytes,ty as usize)?;word(&mut bytes,field as usize)?;match kind{FieldKind::Scalar=>bytes.push(0),FieldKind::OptionRc=>bytes.push(1),FieldKind::Child(ty)=>{bytes.push(2);word(&mut bytes,*ty as usize)?;}}}
 word(&mut bytes,authority.borrows.len())?;for (&(method,param),&ty)in &authority.borrows{word(&mut bytes,method as usize)?;word(&mut bytes,param)?;word(&mut bytes,ty as usize)?;}
 if !authority.mutables.is_empty()||!authority.takes.is_empty(){word(&mut bytes,authority.mutables.len())?;for (&(method,slot),&ty)in &authority.mutables{word(&mut bytes,method as usize)?;word(&mut bytes,slot)?;word(&mut bytes,ty as usize)?;}
 word(&mut bytes,authority.var_calls.len())?;for &(method,pc,target)in &authority.var_calls{word(&mut bytes,method)?;word(&mut bytes,pc)?;word(&mut bytes,target)?;}}
 if !authority.takes.is_empty(){word(&mut bytes,authority.takes.len())?;for (&(method,slot),&ty) in &authority.takes{word(&mut bytes,method as usize)?;word(&mut bytes,slot)?;word(&mut bytes,ty as usize)?;}
 word(&mut bytes,authority.take_calls.len())?;for &(method,pc,target) in &authority.take_calls{word(&mut bytes,method)?;word(&mut bytes,pc)?;word(&mut bytes,target)?;}}
 Ok(bytes)
}
