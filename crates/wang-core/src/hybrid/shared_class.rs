//! Required slot-level shared-class owner wire authority. Actual cell identity
//! and frame ownership are independently verified by the host at every op.
use std::collections::{BTreeMap,BTreeSet,VecDeque};
use super::{bytecode::{CodeUnit,Op},image::{WangImage,TypeDef,TypeKind,TypeRef,MethodFlags},abi::TypeHandle,program::WbcProgram};
use super::typed_collection_wire::{self as collection,Descriptor,Action};
type Result<T>=std::result::Result<T,&'static str>;
const MAX_SITES:usize=1<<20; const MAX_NODES:usize=64;const MAX_FIELDS:usize=256;const MAX_DEPTH:usize=8;
#[derive(Clone,Copy,Debug)]struct Site{op:Op,imm:u32,nominal:u32,a:u8,b:u8,c:u8}
#[derive(Clone,Debug,Default)]pub(crate) struct Authority{sites:BTreeMap<(usize,usize),Site>,pub(crate) nominals:BTreeSet<u32>,pub(crate) parameters:BTreeMap<(usize,usize),u32>,pub(crate) results:BTreeMap<usize,u32>,pub(crate) fields:BTreeMap<(u32,u32),super::class_lease::FieldKind>,origins:BTreeMap<(usize,usize),usize>,pub(crate) globals:BTreeMap<u32,u32>,initialized_globals:BTreeSet<u32>}
impl Authority{pub(crate) fn binding_origin(&self,method:usize,pc:usize)->Option<usize>{self.origins.get(&(method,pc)).copied()}pub(crate) fn site(&self,method:usize,pc:usize,op:Op,imm:u32)->Option<u32>{let site=self.sites.get(&(method,pc))?;(site.op==op&&site.imm==imm).then_some(site.nominal)}}
fn shared(op:Op)->bool{matches!(op,Op::NewSharedClass|Op::BindSharedClass|Op::ReleaseSharedClass|Op::GetSharedClassField|Op::GetSharedClassRc|Op::MoveSharedClass|Op::ReleaseMaybeMovedClass|Op::NewSharedCollection|Op::CallSharedCollection|Op::SharedCollectionParam|Op::SharedCollectionReturn|Op::SharedCollectionGlobalType|Op::SharedCollectionGlobalGet|Op::SharedCollectionGlobalSet)}
fn shape(ty:u32,types:&BTreeMap<u32,&TypeDef>,depth:usize,path:&mut BTreeSet<u32>,nodes:&mut usize,fields:&mut usize,out:&mut BTreeSet<u32>)->Result<()>{
 if ty==0||depth>MAX_DEPTH||!path.insert(ty){return Err("recursive/oversized shared class shape");}
 let def=types.get(&ty).ok_or("unknown shared class nominal")?;
 if def.kind!=TypeKind::Class||def.generic_params!=0||def.fields.is_empty()||def.fields.len()>16{return Err("ineligible shared class shape");}
 *nodes=nodes.checked_add(1).ok_or("shape nodes overflow")?;*fields=fields.checked_add(def.fields.len()).ok_or("shape fields overflow")?;
 if *nodes>MAX_NODES||*fields>MAX_FIELDS{return Err("bounded shared class shape exceeded");}
 out.insert(ty);
 for field in &def.fields{match field.ty{
  TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64|TypeRef::Ref(TypeHandle(0))=>{},
  TypeRef::Ref(TypeHandle(child))=>shape(child,types,depth+1,path,nodes,fields,out)?,
  _=>return Err("unsupported shared class field carrier"),
 }}
 path.remove(&ty);Ok(())
}
pub(crate) fn inspect(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Authority>>{
 if !code.methods.iter().flat_map(|m|&m.code).any(|i|shared(i.op)){return Ok(None);}
 let program=program.ok_or("missing checked shared class program")?;
 let mut types=BTreeMap::new();let mut fields=BTreeMap::new();let mut fid=0u32;
 for def in &image.types{if types.insert(def.id.0,def).is_some(){return Err("duplicate nominal type");}for field in &def.fields{fields.insert(fid,(def.id.0,field));fid=fid.checked_add(1).ok_or("field index overflow")?;}}
 let mut defs=BTreeMap::new();for def in &image.methods{if let Some(c)=def.code.filter(|c|c.unit==0){defs.entry(c.method as usize).and_modify(|v|*v=None).or_insert(Some(def));}}
 let mut authority=Authority::default();let mut shapes=BTreeSet::new();
 for (method,body) in code.methods.iter().enumerate(){if !body.code.iter().any(|i|shared(i.op)){continue;}
  let def=defs.get(&method).copied().flatten().ok_or("missing exact shared method")?;
  if !def.flags.contains(MethodFlags::STATIC)||def.flags.contains(MethodFlags::NATIVE)||def.flags.contains(MethodFlags::VIRTUAL)||def.flags.contains(MethodFlags::SOURCE_ONLY){return Err("unsupported shared class method");}
  let f=program.functions.get(def.handle.0 as usize).ok_or("missing checked shared function")?;if f.id!=def.handle.0||f.module!=def.owner.0||f.code_index as usize!=method||f.num_regs!=body.num_regs||program.resumes.iter().any(|r|r.function==f.id){return Err("unproved shared class method frame");}
  let mut declared_globals=BTreeSet::new();
  for(pc,i)in body.code.iter().enumerate(){if !shared(i.op){continue;}
   if authority.sites.len()>=MAX_SITES||i.a as usize>=body.num_regs as usize{return Err("shared class site bounds");}
   if i.op==Op::CallSharedCollection{let(action,d)=Action::descriptor(i.imm).ok_or("typed collection action")?;if action.arity(d)!=Some(i.c)||proof_window(i.b,i.c,body.num_regs as usize)?.is_empty(){return Err("typed collection call bounds");}}
   else{if i.c!=0{return Err("shared class extra operand");}if matches!(i.op,Op::NewSharedClass|Op::ReleaseSharedClass|Op::ReleaseMaybeMovedClass|Op::NewSharedCollection|Op::SharedCollectionParam|Op::SharedCollectionGlobalType|Op::SharedCollectionGlobalGet|Op::SharedCollectionGlobalSet){if i.b!=0{return Err("shared class extra operand");}}else if i.b as usize>=body.num_regs as usize{return Err("shared class input bounds");}}
   let nominal=match i.op{
    Op::GetSharedClassField=>{let(owner,field)=fields.get(&i.imm).ok_or("unknown shared class field")?;shapes.insert(*owner);match field.ty{TypeRef::Ref(TypeHandle(ty)) if ty!=0=>ty,_=>return Err("shared projection requires exact class field")}},
    Op::NewSharedCollection|Op::SharedCollectionParam|Op::SharedCollectionReturn|Op::SharedCollectionGlobalType=>collection::owner_code(Descriptor::decode(i.imm).ok_or("typed collection descriptor")?).ok_or("typed collection descriptor")?,
    Op::CallSharedCollection=>collection::owner_code(Action::descriptor(i.imm).ok_or("typed collection call")?.1).ok_or("typed collection descriptor")?,
    Op::SharedCollectionGlobalGet|Op::SharedCollectionGlobalSet=>{let pair=if i.op==Op::SharedCollectionGlobalGet{body.code.get(pc+1)}else{pc.checked_sub(1).and_then(|p|body.code.get(p))}.ok_or("missing typed global descriptor")?;
     if pair.op!=Op::SharedCollectionGlobalType||pair.a!=i.a{return Err("mismatched typed global descriptor");}let d=collection::owner_code(Descriptor::decode(pair.imm).ok_or("typed global descriptor")?).ok_or("typed global descriptor")?;
     let g=program.globals.get(i.imm as usize).filter(|g|g.slot==i.imm&&g.reg_type==3&&!g.hot).ok_or("unproved typed global slot")?;
     if i.op==Op::SharedCollectionGlobalSet&&def.handle.0!=program.global_init&&!g.mutable{return Err("typed global write to immutable declaration");}
     if authority.globals.insert(i.imm,d).is_some_and(|prior|prior!=d){return Err("conflicting typed global descriptor");}
     if i.op==Op::SharedCollectionGlobalSet&&def.handle.0==program.global_init{declared_globals.insert(i.imm);}
     d},
    _=>i.imm,
   };
   if i.op==Op::SharedCollectionGlobalType{let previous=pc.checked_sub(1).and_then(|p|body.code.get(p)).is_some_and(|p|p.op==Op::SharedCollectionGlobalGet&&p.a==i.a);let after=body.code.get(pc+1).is_some_and(|p|p.op==Op::SharedCollectionGlobalSet&&p.a==i.a);if previous==after{return Err("typed global descriptor must pair exactly once");}}
   if i.op==Op::SharedCollectionParam{if body.code[..pc].iter().any(|p|p.op!=Op::SharedCollectionParam){return Err("typed parameter proof must precede all effects");}let index=f.param_regs.iter().position(|r|*r==i.a).ok_or("typed parameter register")?;if def.params.get(index)!=Some(&TypeRef::Ref(TypeHandle(0)))||authority.parameters.insert((method,index),nominal).is_some(){return Err("typed parameter signature");}}
   if i.op==Op::SharedCollectionReturn{if def.ret!=TypeRef::Ref(TypeHandle(0))||authority.results.insert(method,nominal).is_some_and(|old|old!=nominal){return Err("typed collection return signature");}}
   if let Some(d)=collection::owner_descriptor(nominal){if matches!(i.op,Op::NewSharedClass|Op::GetSharedClassField|Op::GetSharedClassRc){return Err("typed collection encoded as ordinary class");}shapes.insert(d.element);}else{shapes.insert(nominal);}
   authority.sites.insert((method,pc),Site{op:i.op,imm:i.imm,nominal,a:i.a,b:i.b,c:i.c});
  }
  if def.handle.0==program.global_init {authority.initialized_globals.extend(declared_globals);}

 }
 if authority.globals.keys().any(|slot|!authority.initialized_globals.contains(slot)){return Err("typed global lacks exact initializer");}
 if !authority.globals.is_empty()&&(!program.resumes.is_empty()||code.methods.iter().flat_map(|m|&m.code).any(|i|matches!(i.op,Op::TaskLaunch|Op::TaskLaunchWith|Op::TaskLaunchAsync))){return Err("typed global collection cannot cross task execution");}
 for ty in shapes{shape(ty,&types,0,&mut BTreeSet::new(),&mut 0,&mut 0,&mut authority.nominals)?;}
 for (&fid,(owner,field)) in &fields{if authority.nominals.contains(owner){let kind=match field.ty{TypeRef::Ref(TypeHandle(0))=>super::class_lease::FieldKind::OptionRc,TypeRef::Ref(TypeHandle(ty))=>super::class_lease::FieldKind::Child(ty),_=>super::class_lease::FieldKind::Scalar};authority.fields.insert((*owner,fid),kind);}}
 for(&method,def)in &defs{let Some(def)=def else{continue;};for(i,ty)in def.params.iter().enumerate(){if let TypeRef::Ref(TypeHandle(ty))=ty{if authority.nominals.contains(ty){authority.parameters.insert((method,i),*ty);}}}if let TypeRef::Ref(TypeHandle(ty))=def.ret{if authority.nominals.contains(&ty){authority.results.insert(method,ty);}}}
 let mut work=0usize;let methods:BTreeSet<usize>=authority.sites.keys().map(|(method,_)|*method).collect();
 let mut origins=BTreeMap::new();for method in methods{prove_flow(method,image,code,&authority,&mut work,&mut origins)?;}authority.origins=origins;
 Ok(Some(authority))
}
pub(crate) fn section(authority:&Authority)->Result<Vec<u8>>{
 let mut out=b"wang.shared-class-slot-owner/2".to_vec();fn word(out:&mut Vec<u8>,n:usize)->Result<()>{out.extend_from_slice(&u32::try_from(n).map_err(|_|"shared class marker range")?.to_le_bytes());Ok(())}
 word(&mut out,authority.sites.len())?;for(&(method,pc),site)in &authority.sites{word(&mut out,method)?;word(&mut out,pc)?;out.push(site.op as u8);out.push(site.a);out.push(site.b);word(&mut out,site.imm as usize)?;word(&mut out,site.nominal as usize)?;}
 word(&mut out,authority.nominals.len())?;for ty in &authority.nominals{word(&mut out,*ty as usize)?;}
 word(&mut out,authority.parameters.len())?;for(&(method,param),&ty)in &authority.parameters{word(&mut out,method)?;word(&mut out,param)?;word(&mut out,ty as usize)?;}
 word(&mut out,authority.results.len())?;for(&method,&ty)in &authority.results{word(&mut out,method)?;word(&mut out,ty as usize)?;}
 word(&mut out,authority.origins.len())?;for(&(method,pc),&origin)in &authority.origins{word(&mut out,method)?;word(&mut out,pc)?;word(&mut out,origin)?;}
 word(&mut out,authority.fields.len())?;for(&(owner,field),kind)in &authority.fields{word(&mut out,owner as usize)?;word(&mut out,field as usize)?;match kind{super::class_lease::FieldKind::Scalar=>out.push(0),super::class_lease::FieldKind::OptionRc=>out.push(1),super::class_lease::FieldKind::Child(ty)=>{out.push(2);word(&mut out,*ty as usize)?;}}}Ok(out)
}

pub(crate) fn collection_section(authority:&Authority)->Result<Option<Vec<u8>>>{
 let sites:Vec<_>=authority.sites.iter().filter(|(_,site)|collection::owner_descriptor(site.nominal).is_some()).collect();if sites.is_empty(){return Ok(None);}
 let mut out=b"wang.typed-class-collection-owner/1".to_vec();fn word(out:&mut Vec<u8>,n:usize)->Result<()>{out.extend_from_slice(&u32::try_from(n).map_err(|_|"typed collection marker range")?.to_le_bytes());Ok(())}
 word(&mut out,sites.len())?;for(&(method,pc),site)in sites{word(&mut out,method)?;word(&mut out,pc)?;out.extend([site.op as u8,site.a,site.b,site.c]);word(&mut out,site.imm as usize)?;word(&mut out,site.nominal as usize)?;}
 word(&mut out,authority.globals.len())?;for(&slot,&desc)in &authority.globals{word(&mut out,slot as usize)?;word(&mut out,desc as usize)?;}
 Ok(Some(out))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum Role{Temp,Bound,Borrowed,Result}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum Mark{Live{site:usize,ty:u32,role:Role},Moved{site:usize,ty:u32},MaybeMoved{site:usize,ty:u32},Dead,Poison}
type State=BTreeMap<u8,Mark>;
fn read(s:&State,r:u8)->Result<Option<Mark>>{match s.get(&r){Some(Mark::Dead|Mark::Poison|Mark::Moved{..}|Mark::MaybeMoved{..})=>Err("stale, moved or ambiguous shared class register"),other=>Ok(other.copied())}}
fn put(s:&mut State,r:u8,m:Option<Mark>){if let Some(m)=m{s.insert(r,m);}else{s.remove(&r);}}
fn end_site(s:&mut State,site:usize){for m in s.values_mut(){if matches!(m,Mark::Live{site:id,..} if *id==site){*m=Mark::Dead;}}}
fn record_origin(origins:&mut BTreeMap<(usize,usize),usize>,method:usize,pc:usize,origin:usize)->Result<()>{if origins.insert((method,pc),origin).is_some_and(|old|old!=origin){return Err("ambiguous shared binding origin");}Ok(())}
fn merge_mark(a:Option<Mark>,b:Option<Mark>)->Option<Mark>{
 if a==b{return a;}
 fn source(m:Option<Mark>)->Option<(usize,u32,bool)>{match m?{Mark::Live{site,ty,role:Role::Bound}=>Some((site,ty,false)),Mark::Moved{site,ty}|Mark::MaybeMoved{site,ty}=>Some((site,ty,true)),_=>None}}
 if let (Some((site,ty,moved_a)),Some((other,other_ty,moved_b)))=(source(a),source(b)){if site==other&&ty==other_ty&&(moved_a||moved_b){return Some(Mark::MaybeMoved{site,ty});}}
 Some(Mark::Poison)
}
fn is_terminal(op:Op)->bool{matches!(op,Op::Ret|Op::Halt|Op::Throw|Op::Rethrow|Op::FinallyEnd)}
fn proof_window(base:u8,count:u8,regs:usize)->Result<Vec<u8>>{let end=(base as usize).checked_add(count as usize).ok_or("shared argument window overflow")?;if end>regs||end>256{return Err("shared argument window bounds");}Ok((base as usize..end).map(|r|r as u8).collect())}
fn prove_flow(method:usize,image:&WangImage,code:&CodeUnit,auth:&Authority,work:&mut usize,origins:&mut BTreeMap<(usize,usize),usize>)->Result<()>{
 let body=code.methods.get(method).ok_or("missing shared method")?;
 if !body.handlers.is_empty(){return Err("shared class exception handler transfer not yet admitted");}
 let n=body.code.len();if n==0||n>1<<24{return Err("shared class method instruction budget");}let regs=body.num_regs as usize;
 let mut start=State::new();for(&(m,param),&ty)in auth.parameters.range((method,0)..=(method,usize::MAX)){if m!=method||param>=regs||param>=256{return Err("shared parameter range");}start.insert(param as u8,Mark::Live{site:n+param,ty,role:Role::Borrowed});}
 let mut leaders=BTreeSet::from([0usize]);for(pc,i)in body.code.iter().enumerate(){if matches!(i.op,Op::Jmp|Op::Jz|Op::Jnz){let to=i.imm as usize;if to>=n{return Err("shared jump bounds");}if body.code[to].op==Op::SharedCollectionGlobalSet||body.code[to].op==Op::SharedCollectionGlobalType&&to>0&&body.code[to-1].op==Op::SharedCollectionGlobalGet{return Err("jump bypasses exact typed global pair");}leaders.insert(to);if pc+1<n{leaders.insert(pc+1);}}else if is_terminal(i.op)&&pc+1<n{leaders.insert(pc+1);}}
 let mut states=BTreeMap::from([(0usize,start)]);let mut queue=VecDeque::from([0usize]);let mut scheduled=BTreeSet::from([0usize]);let mut rows=states[&0].len();let mut reached=BTreeSet::new();
 while let Some(begin)=queue.pop_front(){scheduled.remove(&begin);let mut state=states[&begin].clone();let end=leaders.range((begin+1)..).next().copied().unwrap_or(n);
  for pc in begin..end{*work=work.checked_add(1).ok_or("shared flow work overflow")?;if *work>1<<26{return Err("shared flow work limit");}let i=body.code[pc];
   if let Some(site)=auth.sites.get(&(method,pc)){reached.insert(pc);let ty=site.nominal;
    match i.op{
     Op::NewSharedClass|Op::NewSharedCollection|Op::SharedCollectionGlobalGet=>put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Temp})),
     Op::SharedCollectionParam=>{if !matches!(read(&state,i.a)?,Some(Mark::Live{ty:actual,role:Role::Borrowed,..}) if actual==ty){return Err("typed collection parameter provenance");}},
     Op::SharedCollectionReturn=>{if !matches!(read(&state,i.b)?,Some(Mark::Live{ty:actual,..}) if actual==ty){return Err("typed collection return provenance");}put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Result}));},
     Op::SharedCollectionGlobalType|Op::SharedCollectionGlobalSet=>{if !matches!(read(&state,i.a)?,Some(Mark::Live{ty:actual,..}) if actual==ty){return Err("typed global collection owner provenance");}},
     Op::CallSharedCollection=>{let(action,d)=Action::descriptor(i.imm).ok_or("typed collection call")?;if !matches!(read(&state,i.b)?,Some(Mark::Live{ty:actual,..}) if actual==ty){return Err("typed collection receiver provenance");}for(offset,r)in proof_window(i.b,i.c,regs)?.into_iter().enumerate().skip(1){let mark=read(&state,r)?;if Some(offset as u8)==action.class_arg(d){if !matches!(mark,Some(Mark::Live{ty:actual,..}) if actual==d.element){return Err("typed collection class element provenance");}}else if mark.is_some(){return Err("typed collection ordinary key has managed reference");}}
       if action.class_result(){put(&mut state,i.a,Some(Mark::Live{site:pc,ty:d.element,role:Role::Temp}));}else if action.scalar_result(){put(&mut state,i.a,None);}},
     Op::GetSharedClassRc=>{if read(&state,i.b)?.is_some(){return Err("shared Rc.Get requires wrapper");}put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Temp}));},
     Op::GetSharedClassField=>{read(&state,i.b)?;put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Result}));},
     Op::BindSharedClass=>{if collection::owner_descriptor(ty).is_some()&&read(&state,i.b)?.is_none(){return Err("typed collection bind missing exact owner");}if let Some(Mark::Live{site:old,ty:actual,role})=read(&state,i.b)?{if actual!=ty{return Err("wrong shared bind nominal");}if role==Role::Temp{for m in state.values_mut(){if matches!(m,Mark::Live{site,..} if *site==old){*m=Mark::Live{site:pc,ty,role:Role::Bound};}}}}put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Bound}));},
     Op::MoveSharedClass=>{if i.a==i.b{return Err("shared move destination equals source");}let Some(Mark::Live{site:old,ty:actual,role:Role::Bound})=read(&state,i.b)? else{return Err("shared move requires exact local binding");};if actual!=ty{return Err("wrong shared move nominal");}record_origin(origins,method,pc,old)?;end_site(&mut state,old);put(&mut state,i.b,Some(Mark::Moved{site:old,ty}));put(&mut state,i.a,Some(Mark::Live{site:pc,ty,role:Role::Bound}));},
     Op::ReleaseSharedClass=>{let Some(Mark::Live{site:old,ty:actual,role:Role::Bound})=read(&state,i.a)? else{return Err("shared release requires exact local binding");};if actual!=ty{return Err("wrong shared release nominal");}record_origin(origins,method,pc,old)?;end_site(&mut state,old);},
     Op::ReleaseMaybeMovedClass=>{let (old,actual)=match state.get(&i.a){Some(Mark::Live{site,ty,role:Role::Bound}|Mark::Moved{site,ty}|Mark::MaybeMoved{site,ty})=>(*site,*ty),_=>return Err("maybe-moved release requires exact source binding")};if actual!=ty{return Err("wrong maybe-moved release nominal");}record_origin(origins,method,pc,old)?;end_site(&mut state,old);put(&mut state,i.a,Some(Mark::Dead));},
     _=>return Err("invalid shared class site opcode"),
    }continue;
   }
   match i.op{
    Op::NewOwnedObj=>put(&mut state,i.a,None),
    Op::ReleaseOwnedObj=>{if read(&state,i.a)?.is_some(){return Err("shared class in confined release");}},
    Op::Mov=>{let mark=read(&state,i.b)?;put(&mut state,i.a,mark);},
    Op::GetField=>{if matches!(read(&state,i.b)?,Some(Mark::Live{ty,..}) if collection::owner_descriptor(ty).is_some()){return Err("ordinary field access on typed collection");}put(&mut state,i.a,None);},
    Op::SetField=>{let base=read(&state,i.a)?;let value=read(&state,i.b)?;if value.is_some()&&base.is_none()||[base,value].into_iter().flatten().any(|m|matches!(m,Mark::Live{ty,..} if collection::owner_descriptor(ty).is_some())){return Err("shared class enters unproved ordinary field");}},
    Op::CallLocal=>{let callee=i.imm as usize;for(index,r)in proof_window(i.b,i.c,regs)?.into_iter().enumerate(){let mark=read(&state,r)?;let expected=auth.parameters.get(&(callee,index));if let Some(Mark::Live{ty,..})=mark{if expected!=Some(&ty){return Err("shared class enters unproved local argument");}}else if expected.is_some_and(|ty|collection::owner_descriptor(*ty).is_some()){return Err("typed collection argument lacks checked provenance");}}
     if code.methods.get(callee).ok_or("missing local callee")?.sig.ret!=super::bytecode::RegType::Void{put(&mut state,i.a,auth.results.get(&callee).map(|&ty|Mark::Live{site:pc,ty,role:Role::Result}));}},
    Op::CallBuiltin=>{use super::bytecode::*;let mut any=false;for r in proof_window(i.b,i.c,regs)?{let mark=read(&state,r)?;if matches!(mark,Some(Mark::Live{ty,..}) if collection::owner_descriptor(ty).is_some()){return Err("typed collection enters ordinary builtin");}any|=mark.is_some();}
     if any&&!matches!(i.imm,BUILTIN_OWNERSHIP_REF|BUILTIN_REF_EQUALS){return Err("shared class enters unproved builtin");}
     if matches!(i.imm,BUILTIN_OWNER_END_TEMPS|BUILTIN_SCALAR_SUM_END_TEMPS){for mark in state.values_mut(){if matches!(mark,Mark::Live{role:Role::Temp|Role::Result,..}){*mark=Mark::Dead;}}}
     if builtin_sig(i.imm).is_none_or(|sig|sig.ret!=RegType::Void){put(&mut state,i.a,None);}
    },
    Op::Ret=>{if i.b==1{let mark=read(&state,i.a)?;if let Some(Mark::Live{ty,..})=mark{if auth.results.get(&method)!=Some(&ty){return Err("shared class enters unproved return");}}else if auth.results.get(&method).is_some_and(|ty|collection::owner_descriptor(*ty).is_some()){return Err("typed collection return lacks checked provenance");}}},
    Op::GetGlobalRef|Op::SetGlobalRef if auth.globals.contains_key(&i.imm)=>return Err("typed global accessed through ordinary opcode"),
    _=>{let (reads,dst,_)=super::class_lease::reads_and_write(i,regs,image)?;for r in reads{if read(&state,r)?.is_some(){return Err("shared class enters unproved generic operand");}}if let Some(dst)=dst{put(&mut state,dst,None);}}
   }
  }
  let last=body.code[end-1];let next=match last.op{Op::Jmp=>vec![last.imm as usize],Op::Jz|Op::Jnz=>vec![last.imm as usize,end],op if is_terminal(op)=>vec![],_=>vec![end]};
  for to in next{if to>=n||!leaders.contains(&to){return Err("shared flow edge bounds");}
   let changed=if let Some(old)=states.get_mut(&to){let prior=old.len();let keys:BTreeSet<u8>=old.keys().chain(state.keys()).copied().collect();let mut changed=false;for r in keys{let before=old.get(&r).copied();let after=merge_mark(before,state.get(&r).copied());if before!=after{put(old,r,after);changed=true;}}
    rows=rows.checked_sub(prior).and_then(|n|n.checked_add(old.len())).ok_or("shared flow row overflow")?;changed
   }else{rows=rows.checked_add(state.len()).ok_or("shared flow row overflow")?;states.insert(to,state.clone());true};
   if rows>1<<20{return Err("shared flow row budget");}if changed&&scheduled.insert(to){queue.push_back(to);}
  }
 }
 if auth.sites.range((method,0)..=(method,usize::MAX)).any(|(&(_,pc),_)|!reached.contains(&pc)){return Err("unreachable shared class operation");}Ok(())
}
