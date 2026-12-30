//! Private slot-level ownership of ordinary shared class cells. No raw object frees.
use super::*;
use super::super::typed_collection_wire::{self as collection,Descriptor,Action,Key};
use super::typed_class_collection::{KeyValue,Operands,ResultValue};
use std::collections::{BTreeMap,BTreeSet};
const MAX_FRAME_SLOTS:usize=4096;
const MAX_GRAPH_NODES:usize=4096;
fn invalid(message:&str)->VmError{VmError::Native(format!("E_WBC_SHARED_CLASS: {message}"))}
#[derive(Debug,Clone)]struct Slot{depth:usize,bound:bool,origin:Option<(usize,usize)>,nominal:TypeHandle,namespace:Arc<()>,cell:Identity}
#[derive(Debug,Clone)]enum Identity{Class(std::rc::Weak<crate::value::ObjectCell>),Collection(std::rc::Weak<WbcClassCollection>)}
impl Identity{fn matches(&self,value:&HostValue)->bool{match(self,value){(Self::Class(weak),HostValue::Obj(cell))=>weak.upgrade().is_some_and(|actual|Rc::ptr_eq(&actual,cell)),(Self::Collection(weak),HostValue::WbcClassCollection(cell))=>weak.upgrade().is_some_and(|actual|Rc::ptr_eq(&actual,cell)),_=>false}}fn from_value(value:&HostValue)->Option<Self>{Some(match value{HostValue::Obj(cell)=>Self::Class(Rc::downgrade(cell)),HostValue::WbcClassCollection(cell)=>Self::Collection(Rc::downgrade(cell)),_=>return None})}}
#[derive(Debug,Clone,Default)]pub(super) struct SharedSlots{tags:BTreeMap<u64,Slot>,local_count:usize}
impl SharedSlots{
 pub(super) fn active(&self)->bool{self.local_count!=0}
 pub(super) fn any(&self)->bool{!self.tags.is_empty()}
 pub(super) fn contains(&self,h:u64)->bool{self.tags.contains_key(&h)}
 pub(super) fn is_collection(&self,h:u64)->bool{self.tags.get(&h).is_some_and(|tag|collection::owner_descriptor(tag.nominal.0).is_some())}
 pub(super) fn local(&self,h:u64)->bool{self.tags.get(&h).is_some_and(|tag|tag.depth!=0)}
}
impl HostHandleTable{
 fn exact_shared_cell(&self,h:u64,ty:TypeHandle,namespace:&Arc<()>)->Result<Rc<crate::value::ObjectCell>,VmError>{
  let Some(HostValue::Obj(cell))=self.resolve(h)else{return Err(invalid("missing or stale class slot"));};
  if cell.class_lease.try_borrow().map_or(true,|stamp|stamp.is_some())||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,namespace)&&*id==ty.0){return Err(invalid("foreign, confined or wrong nominal class cell"));}
  let init=cell.shared_class_init.try_borrow().map_err(|_|invalid("borrowed shared class initialization stamp"))?;
  if !init.as_ref().is_some_and(|stamp|stamp.nominal==ty.0&&Arc::ptr_eq(&stamp.namespace,namespace)){return Err(invalid("missing exact shared class initialization provenance"));}
  drop(init);
  if let Some(tag)=self.shared_classes.tags.get(&h){if tag.nominal!=ty||!Arc::ptr_eq(&tag.namespace,namespace)||tag.depth>self.owner_depth||!tag.cell.matches(&HostValue::Obj(cell.clone()))||self.type_of(h)!=Some(ty){return Err(invalid("wrong generational owner provenance"));}}
  Ok(cell.clone())
 }
 fn exact_shared_value(&self,h:u64,ty:TypeHandle,ns:&Arc<()>)->Result<HostValue,VmError>{
  if let Some(d)=collection::owner_descriptor(ty.0){let Some(HostValue::WbcClassCollection(cell))=self.resolve(h)else{return Err(invalid("missing typed collection slot"));};if !cell.exact(d,ns)||self.type_of(h)!=Some(ty){return Err(invalid("foreign or wrong typed collection descriptor"));}if let Some(tag)=self.shared_classes.tags.get(&h){if tag.nominal!=ty||!Arc::ptr_eq(&tag.namespace,ns)||tag.depth>self.owner_depth||!tag.cell.matches(&HostValue::WbcClassCollection(cell.clone())){return Err(invalid("wrong collection slot generation"));}}return Ok(HostValue::WbcClassCollection(cell.clone()));}
  self.exact_shared_cell(h,ty,ns).map(HostValue::Obj)
 }
 fn exact_collection(&self,h:u64,ty:TypeHandle,ns:&Arc<()>)->Result<Rc<WbcClassCollection>,VmError>{if !self.shared_classes.contains(h){return Err(invalid("unproved typed collection handle"));}match self.exact_shared_value(h,ty,ns)?{HostValue::WbcClassCollection(cell)=>Ok(cell),_=>Err(invalid("typed collection expected"))}}
 fn new_shared_value(&mut self,value:HostValue,ty:TypeHandle,ns:Arc<()>)->Result<u64,VmError>{let h=self.insert_slot(value,ty,false);if let Err(e)=self.mark_shared_slot(h,ty,ns){self.remove(h);return Err(e);}Ok(h)}
 fn new_collection_root(&mut self,cell:Rc<WbcClassCollection>,ty:TypeHandle,ns:Arc<()>)->Result<u64,VmError>{
  if !collection::owner_descriptor(ty.0).is_some_and(|d|cell.exact(d,&ns)){return Err(invalid("foreign typed global root"));}let h=self.insert_slot(HostValue::WbcClassCollection(cell.clone()),ty,false);self.shared_classes.tags.insert(h,Slot{depth:0,bound:false,origin:None,nominal:ty,namespace:ns,cell:Identity::Collection(Rc::downgrade(&cell))});Ok(h)
 }
 fn mark_shared_slot(&mut self,h:u64,ty:TypeHandle,ns:Arc<()>)->Result<(),VmError>{
  let depth=self.owner_depth;if depth==0||self.is_pinned(h)||self.shared_classes.contains(h)||self.type_of(h)!=Some(ty){return Err(invalid("invalid fresh class slot"));}
  if self.active_owners().temps.len().checked_add(self.active_owners().locals.len()).is_none_or(|n|n>=MAX_FRAME_SLOTS){return Err(invalid("bounded shared class frame exceeded"));}
  let value=self.exact_shared_value(h,ty,&ns)?;let cell=Identity::from_value(&value).ok_or_else(||invalid("invalid shared owner carrier"))?;
  self.shared_classes.local_count=self.shared_classes.local_count.checked_add(1).ok_or_else(||invalid("shared slot count overflow"))?;self.shared_classes.tags.insert(h,Slot{depth,bound:false,origin:None,nominal:ty,namespace:ns,cell});self.active_owners().temps.insert(h);Ok(())
 }
 fn new_shared_alias(&mut self,cell:Rc<crate::value::ObjectCell>,ty:TypeHandle,ns:Arc<()>)->Result<u64,VmError>{
  let h=self.insert_slot(HostValue::Obj(cell),ty,false);
  if let Err(e)=self.mark_shared_slot(h,ty,ns){self.remove(h);return Err(e);}Ok(h)
 }
 pub(super) fn retire_shared_slot(&mut self,h:u64,depth:usize)->Result<bool,VmError>{
  let Some(tag)=self.shared_classes.tags.get(&h)else{return Ok(false)};
  // Existing leave_owner_frame decrements owner_depth before dropping its slots.
  if tag.depth!=depth||self.is_pinned(h)||self.process_roots.contains_key(&h){return Err(invalid("wrong shared slot retirement owner"));}
  let (index,generation)=unpack_handle(h);let slot=self.slots.get_mut(index as usize).ok_or_else(||invalid("missing shared slot"))?;
  if !slot.occupied||slot.generation!=generation||slot.ty!=tag.nominal||slot.delegate.is_some()||!tag.cell.matches(&slot.value){return Err(invalid("stale or mismatched shared slot"));}
  if depth!=0{self.shared_classes.local_count=self.shared_classes.local_count.checked_sub(1).ok_or_else(||invalid("shared slot count underflow"))?;}self.shared_classes.tags.remove(&h);slot.occupied=false;slot.value=HostValue::Void;self.free.push(index);self.live-=1;Ok(true)
 }
 pub(super) fn transfer_shared_slot(&mut self,h:u64,from:usize,to:usize)->Result<(),VmError>{
  if let Some(tag)=self.shared_classes.tags.get_mut(&h){if tag.depth!=from||from.checked_sub(1)!=Some(to){return Err(invalid("wrong shared slot transfer"));}if to==0{self.shared_classes.local_count=self.shared_classes.local_count.checked_sub(1).ok_or_else(||invalid("shared slot count underflow"))?;}tag.depth=to;tag.bound=false;tag.origin=None;}Ok(())
 }
}
impl HybridHost<'_>{
 fn shared_site(&self,method:usize,pc:usize,op:super::super::bytecode::Op,imm:u32)->Result<(TypeHandle,Arc<()>),VmError>{
  let symbols=self.symbols.ok_or_else(||invalid("missing pinned shared class authority"))?;
  let authority=symbols.shared_class_owner.as_ref().ok_or_else(||invalid("missing shared class marker"))?;
  let nominal=authority.site(method,pc,op,imm).ok_or_else(||invalid("unverified shared class operation"))?;
  Ok((TypeHandle(nominal),symbols.nominal_namespace.clone()))
 }
 fn complete_shared_cell(&self,root:&Rc<crate::value::ObjectCell>,ns:&Arc<()>)->Result<(),VmError>{
  use super::super::class_lease::FieldKind;
  let symbols=self.symbols.ok_or_else(||invalid("missing shared class symbols"))?;let auth=symbols.shared_class_owner.as_ref().ok_or_else(||invalid("missing shared class authority"))?;
  let mut todo=vec![root.clone()];let mut seen=BTreeSet::new();let mut fields=0usize;
  while let Some(cell)=todo.pop(){if !seen.insert(Rc::as_ptr(&cell) as usize){continue;}if seen.len()>64{return Err(invalid("bounded initialized class tree"));}
   let stamp=cell.shared_class_init.try_borrow().map_err(|_|invalid("borrowed class initialization stamp"))?;let stamp=stamp.as_ref().ok_or_else(||invalid("missing initialized class provenance"))?;
   if !Arc::ptr_eq(&stamp.namespace,ns)||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,ns)&&*id==stamp.nominal)||!auth.nominals.contains(&stamp.nominal){return Err(invalid("foreign initialized class provenance"));}
   let data=cell.try_borrow().map_err(|_|invalid("borrowed initialized class fields"))?;
   for (&(_,field),kind) in auth.fields.range((stamp.nominal,0)..=(stamp.nominal,u32::MAX)){fields=fields.checked_add(1).ok_or_else(||invalid("class field count overflow"))?;if fields>256||!stamp.initialized.contains(&field){return Err(invalid("shared class publication before complete initialization"));}
    let(owner,name)=symbols.field_name(FieldHandle(field)).ok_or_else(||invalid("missing shared field definition"))?;if owner.0!=stamp.nominal{return Err(invalid("foreign initialized field"));}
    let value=data.get(name).ok_or_else(||invalid("missing initialized shared field"))?;
    match kind{
     FieldKind::Scalar if matches!(value,HostValue::Bool(_)|HostValue::Int(_)|HostValue::UInt(_)|HostValue::Float(_))=>{},
     FieldKind::OptionRc if matches!(value,HostValue::LocalRcOption(_))=>{},
     FieldKind::Child(ty)=>{let HostValue::Obj(child)=value else{return Err(invalid("wrong initialized child carrier"));};if !child.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,ns)&&*id==*ty){return Err(invalid("foreign initialized child nominal"));}todo.push(child.clone());},
     _=>return Err(invalid("invalid initialized shared field carrier")),
    }
   }
  }Ok(())
 }
 pub(super) fn validate_shared_field_read(&self,parent:u64,field:FieldHandle)->Result<(),VmError>{
  let Some(HostValue::Obj(cell))=self.handles.resolve(parent)else{return Ok(())};
  let stamp=cell.shared_class_init.try_borrow().map_err(|_|invalid("borrowed shared class init stamp"))?;
  if let Some(stamp)=stamp.as_ref(){if !stamp.initialized.contains(&field.0){return Err(invalid("shared class field read before initialization"));}}Ok(())
 }
 pub(super) fn mark_shared_initialized(&self,parent:u64,field:FieldHandle)->Result<(),VmError>{
  let Some(HostValue::Obj(cell))=self.handles.resolve(parent)else{return Ok(());};
  let mut stamp=cell.shared_class_init.try_borrow_mut().map_err(|_|invalid("borrowed shared class initialization stamp"))?;
  if let Some(stamp)=stamp.as_mut(){let auth=self.symbols.and_then(|s|s.shared_class_owner.as_ref()).ok_or_else(||invalid("missing shared class field authority"))?;if !auth.fields.contains_key(&(stamp.nominal,field.0)){return Err(invalid("foreign shared class initialized field"));}stamp.initialized.insert(field.0);}
  Ok(())
 }
 pub(super) fn finish_shared_class_frame(&mut self,result:Result<BcValue,VmError>)->Result<BcValue,VmError>{
  let depth=self.handles.owner_depth;
  let result=if matches!(result,Err(VmError::Suspend(_)))&&self.handles.shared_classes.active(){Err(invalid("shared class suspension not admitted"))}else{result};
  let escape=match &result{Ok(BcValue::Ref(h))|Err(VmError::Thrown(BcValue::Ref(h)))=>Some(*h),_=>None};
  let Some(frame)=self.handles.owner_frames.last().filter(|f|f.depth==depth)else{return result;};
  let owned:Vec<u64>=frame.locals.iter().chain(&frame.temps).copied().filter(|h|self.handles.shared_classes.contains(*h)).collect();
  // Validate entire set before altering any slot.
  for &h in &owned{let tag=self.handles.shared_classes.tags.get(&h).ok_or_else(||invalid("missing shared frame tag"))?;
   if tag.depth!=depth||self.handles.is_pinned(h)||self.handles.process_roots.contains_key(&h){return Err(invalid("invalid shared frame retirement"));}
   self.handles.exact_shared_value(h,tag.nominal,&tag.namespace)?;
  }
  for h in owned{let frame=self.handles.owner_frames.last_mut().ok_or_else(||invalid("missing shared owner frame"))?;frame.locals.remove(&h);frame.temps.remove(&h);
   if Some(h)==escape{let parent=depth.checked_sub(1).ok_or_else(||invalid("shared caller depth"))?;self.handles.transfer_shared_slot(h,depth,parent)?;
    if parent!=0{let current=self.handles.owner_frames.len()-1;
     if current==0||self.handles.owner_frames[current-1].depth!=parent{self.handles.owner_frames.insert(current,OwnerFrame{depth:parent,..Default::default()});}
     let parent_index=self.handles.owner_frames.len()-2;self.handles.owner_frames[parent_index].temps.insert(h);
    }
   }else if !self.handles.retire_shared_slot(h,depth)?{return Err(invalid("missing shared retirement"));}
  }result
 }
 fn exact_shared_publish(&self,h:u64,ty:TypeHandle,ns:&Arc<()>)->Result<HostValue,VmError>{let value=self.handles.exact_shared_value(h,ty,ns)?;if let HostValue::Obj(cell)=&value{self.complete_shared_cell(cell,ns)?;}else if !self.handles.shared_classes.contains(h){return Err(invalid("unproved typed collection publication"));}Ok(value)}
 pub(super) fn validate_shared_args(&self,method:usize,args:&[BcValue])->Result<(),VmError>{
  let Some(symbols)=self.symbols else{if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.shared_classes.contains(*h))){return Err(invalid("missing shared class call authority"));}return Ok(());};
  for(i,arg)in args.iter().enumerate(){let expected=symbols.shared_class_owner.as_ref().and_then(|a|a.parameters.get(&(method,i))).copied();if let BcValue::Ref(h)=*arg{if let Some(tag)=self.handles.shared_classes.tags.get(&h){if expected!=Some(tag.nominal.0){return Err(invalid("unproved shared class argument"));}self.exact_shared_publish(h,tag.nominal,&symbols.nominal_namespace)?;continue;}}if expected.is_some_and(|ty|collection::owner_descriptor(ty).is_some()){return Err(invalid("typed collection argument missing authority"));}}Ok(())
 }
 pub(super) fn validate_shared_return(&self,method:usize,value:BcValue)->Result<(),VmError>{
  if let BcValue::Ref(h)=value{if let Some(tag)=self.handles.shared_classes.tags.get(&h){let symbols=self.symbols.ok_or_else(||invalid("missing shared class return authority"))?;if symbols.shared_class_owner.as_ref().and_then(|a|a.results.get(&method))!=Some(&tag.nominal.0){return Err(invalid("unproved shared class return"));}self.exact_shared_publish(h,tag.nominal,&symbols.nominal_namespace)?;return Ok(());}}
  if self.symbols.and_then(|symbols|symbols.shared_class_owner.as_ref()).and_then(|a|a.results.get(&method)).is_some_and(|ty|collection::owner_descriptor(*ty).is_some()){return Err(invalid("typed collection return missing authority"));}
  Ok(())
 }
 pub(super) fn reject_shared_escape_args(&self,args:&[BcValue])->Result<(),VmError>{if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.shared_classes.contains(*h))){Err(invalid("unproved shared class boundary"))}else{Ok(())}}
 pub(super) fn validate_shared_builtin(&self,builtin:u32,args:&[BcValue])->Result<(),VmError>{
  if !self.handles.shared_classes.any()&&self.symbols.is_none_or(|symbols|symbols.shared_class_owner.is_none()){return Ok(());}
  use super::super::bytecode::{BUILTIN_REF_EQUALS,BUILTIN_OWNERSHIP_REF};
  if builtin==BUILTIN_OWNERSHIP_REF&&args.len()==2&&matches!(args[0],BcValue::Ref(h) if matches!(self.handles.resolve(h),Some(HostValue::Str(name)) if name.as_ref()=="Rc.New")){
   if let BcValue::Ref(h)=args[1]{if let Some(HostValue::Obj(cell))=self.handles.resolve(h){if let Some(symbols)=self.symbols{if cell.wbc_nominal.as_ref().is_some_and(|(ns,id)|Arc::ptr_eq(ns,&symbols.nominal_namespace)&&symbols.shared_class_owner.as_ref().is_some_and(|auth|auth.nominals.contains(id)))&&!self.handles.shared_classes.contains(h){return Err(invalid("unproved ordinary slot entering shared Rc.New"));}}}}
  }
  if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.shared_classes.is_collection(*h))){return Err(invalid("typed class collection in ordinary builtin"));}
  if !args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.shared_classes.contains(*h))){return Ok(());}
  if builtin==BUILTIN_REF_EQUALS{for value in args{if let BcValue::Ref(h)=*value{if let Some(tag)=self.handles.shared_classes.tags.get(&h){let cell=self.handles.exact_shared_cell(h,tag.nominal,&tag.namespace)?;self.complete_shared_cell(&cell,&tag.namespace)?;}}}return Ok(());}
  if builtin==BUILTIN_OWNERSHIP_REF&&args.len()==2&&matches!(args[0],BcValue::Ref(h) if matches!(self.handles.resolve(h),Some(HostValue::Str(name)) if name.as_ref()=="Rc.New")){if let BcValue::Ref(h)=args[1]{if let Some(tag)=self.handles.shared_classes.tags.get(&h){let cell=self.handles.exact_shared_cell(h,tag.nominal,&tag.namespace)?;self.complete_shared_cell(&cell,&tag.namespace)?;return Ok(());}}}
  Err(invalid("unproved shared class builtin"))
 }
 pub(super) fn shared_new(&mut self,method:usize,pc:usize,ty:TypeHandle)->Result<u64,VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::NewSharedClass,ty.0)?;
  let h=self.new_object(ty)?;
  let Some(HostValue::Obj(cell))=self.handles.resolve(h)else{self.handles.remove(h);return Err(invalid("shared constructor did not produce class"));};
  *cell.shared_class_init.try_borrow_mut().map_err(|_|invalid("borrowed new shared initialization stamp"))?=Some(crate::value::SharedClassInit{namespace:ns.clone(),nominal:ty.0,initialized:BTreeSet::new()});
  if let Err(e)=self.handles.mark_shared_slot(h,ty,ns){self.handles.remove(h);return Err(e);}Ok(h)
 }
 pub(super) fn shared_bind(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<u64,VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::BindSharedClass,ty.0)?;
  let value=self.exact_shared_publish(source,ty,&ns)?;let depth=self.handles.owner_depth;
  let take=self.handles.shared_classes.tags.get(&source).is_some_and(|tag|tag.depth==depth&&!tag.bound)&&self.handles.owner_frames.last().is_some_and(|f|f.depth==depth&&f.temps.contains(&source));
  let h=if take{source}else{self.handles.new_shared_value(value,ty,ns)?};
  let tag=self.handles.shared_classes.tags.get_mut(&h).ok_or_else(||invalid("missing shared bind tag"))?;
  if tag.depth!=depth||tag.bound{return Err(invalid("invalid shared bind owner"));}
  tag.bound=true;tag.origin=Some((method,pc));let frame=self.handles.active_owners();frame.temps.remove(&h);frame.locals.insert(h);Ok(h)
 }
 fn shared_binding_origin(&self,method:usize,pc:usize)->Result<(usize,usize),VmError>{let origin=self.symbols.and_then(|s|s.shared_class_owner.as_ref()).and_then(|a|a.binding_origin(method,pc)).ok_or_else(||invalid("missing exact shared binding origin"))?;Ok((method,origin))}
 pub(super) fn shared_move(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<u64,VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::MoveSharedClass,ty.0)?;
  let origin=self.shared_binding_origin(method,pc)?;let depth=self.handles.owner_depth;
  let value=self.exact_shared_publish(source,ty,&ns)?;
  if !self.handles.shared_classes.tags.get(&source).is_some_and(|tag|tag.depth==depth&&tag.bound&&tag.origin==Some(origin))||!self.handles.owner_frames.last().is_some_and(|f|f.depth==depth&&f.locals.contains(&source)&&!f.shared_move_tickets.contains(&origin)){return Err(invalid("invalid or already moved class binding"));}
  let destination=self.handles.new_shared_value(value,ty,ns)?;
  let retired=self.handles.retire_shared_slot(source,depth);
  if !matches!(retired,Ok(true)){self.handles.active_owners().temps.remove(&destination);self.handles.retire_shared_slot(destination,depth)?;return Err(invalid("failed exact class move source retirement"));}
  let tag=self.handles.shared_classes.tags.get_mut(&destination).ok_or_else(||invalid("missing class move destination"))?;tag.bound=true;tag.origin=Some((method,pc));
  let frame=self.handles.active_owners();frame.locals.remove(&source);frame.temps.remove(&destination);frame.locals.insert(destination);frame.shared_move_tickets.insert(origin);Ok(destination)
 }
 pub(super) fn shared_release_maybe(&mut self,method:usize,pc:usize,h:u64,ty:TypeHandle)->Result<(),VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::ReleaseMaybeMovedClass,ty.0)?;
  let origin=self.shared_binding_origin(method,pc)?;let depth=self.handles.owner_depth;
  if h==0{if !self.handles.owner_frames.last_mut().is_some_and(|frame|frame.depth==depth&&frame.shared_move_tickets.remove(&origin)){return Err(invalid("missing exact moved cleanup ticket"));}return Ok(());}
  self.handles.exact_shared_value(h,ty,&ns)?;
  if !self.handles.shared_classes.tags.get(&h).is_some_and(|tag|tag.depth==depth&&tag.bound&&tag.origin==Some(origin))||!self.handles.owner_frames.last().is_some_and(|frame|frame.depth==depth&&frame.locals.contains(&h)&&!frame.shared_move_tickets.contains(&origin)){return Err(invalid("invalid maybe-moved class cleanup origin"));}
  if !self.handles.retire_shared_slot(h,depth)?{return Err(invalid("missing maybe-moved class owner"));}
  self.handles.active_owners().locals.remove(&h);Ok(())
 }
 pub(super) fn shared_release(&mut self,method:usize,pc:usize,h:u64,ty:TypeHandle)->Result<(),VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::ReleaseSharedClass,ty.0)?;
  self.handles.exact_shared_value(h,ty,&ns)?;let depth=self.handles.owner_depth;let origin=self.shared_binding_origin(method,pc)?;
  if !self.handles.shared_classes.tags.get(&h).is_some_and(|tag|tag.depth==depth&&tag.bound&&tag.origin==Some(origin))||!self.handles.owner_frames.last().is_some_and(|f|f.depth==depth&&f.locals.contains(&h)&&!f.shared_move_tickets.contains(&origin)){return Err(invalid("borrowed, temporary, foreign-origin or duplicate release"));}
  if !self.handles.retire_shared_slot(h,depth)?{return Err(invalid("missing shared owner"));}self.handles.active_owners().locals.remove(&h);Ok(())
 }
 pub(super) fn shared_get_field(&mut self,method:usize,pc:usize,h:u64,field:FieldHandle)->Result<u64,VmError>{
  let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::GetSharedClassField,field.0)?;
  if self.handles.class_scope.contains(h){return match self.get_field(h,field)?{BcValue::Ref(child)=>Ok(child),_=>Err(invalid("confined class child carrier"))};}
  let symbols=self.symbols.ok_or_else(||invalid("missing field symbols"))?;let(owner,name)=symbols.field_name(field).ok_or_else(||invalid("missing shared field definition"))?;
  let parent=self.handles.exact_shared_cell(h,*owner,&ns)?;self.complete_shared_cell(&parent,&ns)?;
  let cell={let inner=parent.try_borrow().map_err(|_|invalid("borrowed shared parent"))?;let Some(HostValue::Obj(cell))=inner.get(name)else{return Err(invalid("uninitialized shared child field"));};cell.clone()};
  if cell.class_lease.try_borrow().map_or(true,|tag|tag.is_some())||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,&ns)&&*id==ty.0){return Err(invalid("foreign or wrong nominal shared child"));}
  self.complete_shared_cell(&cell,&ns)?;self.handles.new_shared_alias(cell,ty,ns)
 }
 pub(super) fn shared_get_rc(&mut self,method:usize,pc:usize,h:u64,ty:TypeHandle)->Result<u64,VmError>{
  let(_,ns)=self.shared_site(method,pc,super::super::bytecode::Op::GetSharedClassRc,ty.0)?;
  let Some(HostValue::Rc(wrapper))=self.handles.resolve(h)else{return Err(invalid("expected local Rc class wrapper"))};
  let cell={let value=wrapper.try_borrow().map_err(|_|invalid("borrowed Rc class payload"))?;let HostValue::Obj(cell)=&*value else{return Err(invalid("Rc payload is not class"));};cell.clone()};
  if cell.class_lease.try_borrow().map_or(true,|tag|tag.is_some())||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,&ns)&&*id==ty.0){return Err(invalid("foreign or wrong nominal Rc class payload"));}
  self.complete_shared_cell(&cell,&ns)?;self.handles.new_shared_alias(cell,ty,ns)
 }
 pub(super) fn shared_collection_new(&mut self,method:usize,pc:usize,imm:u32)->Result<u64,VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::NewSharedCollection,imm)?;let d=collection::owner_descriptor(ty.0).ok_or_else(||invalid("typed new descriptor"))?;self.handles.new_shared_value(HostValue::WbcClassCollection(WbcClassCollection::new(d,ns.clone())),ty,ns)}
 pub(super) fn shared_collection_param_checked(&self,method:usize,pc:usize,imm:u32,h:u64)->Result<(),VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::SharedCollectionParam,imm)?;self.handles.exact_collection(h,ty,&ns)?;Ok(())}
 pub(super) fn shared_collection_return_checked(&mut self,method:usize,pc:usize,imm:u32,h:u64)->Result<u64,VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::SharedCollectionReturn,imm)?;let cell=self.handles.exact_collection(h,ty,&ns)?;self.handles.new_shared_value(HostValue::WbcClassCollection(cell),ty,ns)}
 pub(super) fn shared_collection_global_type_checked(&self,method:usize,pc:usize,imm:u32,h:u64)->Result<(),VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::SharedCollectionGlobalType,imm)?;self.handles.exact_collection(h,ty,&ns)?;Ok(())}
 pub(super) fn shared_collection_global_read(&mut self,method:usize,pc:usize,slot:u32)->Result<u64,VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::SharedCollectionGlobalGet,slot)?;let globals=self.globals.as_ref().ok_or_else(||invalid("missing typed global storage"))?;let value=globals.lock().map_err(|_|invalid("typed global storage lock"))?.get(slot,super::super::bytecode::RegType::Ref)?;let BcValue::Ref(h)=value else{return Err(invalid("wrong typed global carrier"));};let cell=self.handles.exact_collection(h,ty,&ns)?;if !self.handles.shared_classes.tags.get(&h).is_some_and(|t|t.depth==0){return Err(invalid("typed global missing process root"));}self.handles.new_shared_value(HostValue::WbcClassCollection(cell),ty,ns)}
 pub(super) fn shared_collection_global_write(&mut self,method:usize,pc:usize,slot:u32,h:u64)->Result<(),VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::SharedCollectionGlobalSet,slot)?;let cell=self.handles.exact_collection(h,ty,&ns)?;let globals=self.globals.as_ref().ok_or_else(||invalid("missing typed global storage"))?.clone();let mut store=globals.lock().map_err(|_|invalid("typed global storage lock"))?;let BcValue::Ref(old)=store.get(slot,super::super::bytecode::RegType::Ref)? else{return Err(invalid("wrong typed global carrier"));};if old!=0 {self.handles.exact_collection(old,ty,&ns)?;if !self.handles.shared_classes.tags.get(&old).is_some_and(|t|t.depth==0){return Err(invalid("wrong old global process root"));}}
  let root=self.handles.new_collection_root(cell,ty,ns)?;if let Err(error)=store.set(slot,BcValue::Ref(root)){self.handles.retire_shared_slot(root,0)?;return Err(error);}drop(store);if old!=0&&!self.handles.retire_shared_slot(old,0)?{return Err(invalid("missing displaced typed global owner"));}Ok(())
 }
 pub(super) fn shared_collection_call(&mut self,method:usize,pc:usize,imm:u32,args:&[BcValue])->Result<BcValue,VmError>{let(ty,ns)=self.shared_site(method,pc,super::super::bytecode::Op::CallSharedCollection,imm)?;let(a,d)=Action::descriptor(imm).ok_or_else(||invalid("typed collection action descriptor"))?;if collection::owner_code(d)!=Some(ty.0)||a.arity(d).map(usize::from)!=Some(args.len()){return Err(invalid("typed collection call arity or descriptor"));}let Some(BcValue::Ref(h))=args.first().copied()else{return Err(invalid("missing typed receiver"));};let cell=self.handles.exact_collection(h,ty,&ns)?;
  if a.class_result(){if self.handles.owner_depth==0||self.handles.owner_frames.last().is_some_and(|f|f.depth==self.handles.owner_depth&&f.temps.len().checked_add(f.locals.len()).is_none_or(|n|n>=MAX_FRAME_SLOTS)){return Err(invalid("bounded typed collection output owner"));}}
  let mut operands=Operands::default();for(i,&value)in args.iter().enumerate().skip(1){if Some(i as u8)==a.class_arg(d){let BcValue::Ref(h)=value else{return Err(invalid("wrong typed element carrier"));};if !self.handles.shared_classes.contains(h){return Err(invalid("unproved typed class collection element"));}let item=self.handles.exact_shared_cell(h,TypeHandle(d.element),&ns)?;self.complete_shared_cell(&item,&ns)?;operands.class=Some(item);continue;}
    match d.key{Key::Index=>{let BcValue::I32(v)=value else{return Err(invalid("wrong typed list index"));};if i==1{operands.index=Some(v as i64);}else{operands.second=Some(v as i64);}},Key::I32=>{let BcValue::I32(v)=value else{return Err(invalid("wrong Int32 map key"));};operands.key=Some(KeyValue::I(v as i64));},Key::U32=>{let BcValue::I32(v)=value else{return Err(invalid("wrong UInt32 map key"));};operands.key=Some(KeyValue::U(v as u32 as u64));},Key::I64=>{let BcValue::I64(v)=value else{return Err(invalid("wrong Int64 map key"));};operands.key=Some(KeyValue::I(v));},Key::U64=>{let BcValue::I64(v)=value else{return Err(invalid("wrong UInt64 map key"));};operands.key=Some(KeyValue::U(v as u64));},Key::Bool=>{let BcValue::I64(v@0..=1)=value else{return Err(invalid("wrong bool map key"));};operands.key=Some(KeyValue::Bool(v==1));},Key::String=>{let BcValue::Ref(h)=value else{return Err(invalid("wrong string map key"));};let Some(HostValue::Str(text))=self.handles.resolve(h)else{return Err(invalid("missing string map key"));};let mut key=String::new();key.try_reserve(text.len()).map_err(|_|invalid("map key allocation failed"))?;key.push_str(text);operands.key=Some(KeyValue::Text(key));}}
  }
  match cell.invoke(a,operands).map_err(invalid)?{ResultValue::Void=>Ok(BcValue::I64(0)),ResultValue::Length(n)=>Ok(BcValue::I32(n)),ResultValue::Bool(b)=>Ok(BcValue::I64(i64::from(b))),ResultValue::Class(item)=>{self.complete_shared_cell(&item,&ns)?;Ok(BcValue::Ref(self.handles.new_shared_alias(item,TypeHandle(d.element),ns)?))}}
 }
 // Check strong edges before modifying an admitted shared class. An explicit
 // Rc edge has ordinary reference-counting semantics, including intentional
 // strong cycles; direct class-child cycles remain refused. Retain the exact
 // initialized namespace and bounded foreign-carrier validation.
 pub(super) fn check_shared_field_cycle(&self,parent:u64,field:FieldHandle,value:BcValue)->Result<(),VmError>{
  let Some(symbols)=self.symbols else{return Ok(())};let Some(auth)=symbols.shared_class_owner.as_ref()else{return Ok(())};
  let Some(HostValue::Obj(dest))=self.handles.resolve(parent)else{return Ok(())};
  let Some((namespace,nominal))=dest.wbc_nominal.as_ref()else{return Ok(())};
  if !Arc::ptr_eq(namespace,&symbols.nominal_namespace)||!auth.nominals.contains(nominal){return Ok(());}
  let stamp=dest.shared_class_init.try_borrow().map_err(|_|invalid("borrowed shared class init stamp"))?;
  if stamp.is_none(){return Ok(());}drop(stamp);
  let kind=auth.fields.get(&(*nominal,field.0)).ok_or_else(||invalid("foreign shared class field"))?;
  use super::super::class_lease::FieldKind;
  let explicit_rc=matches!(kind,FieldKind::OptionRc);
  match kind{
   FieldKind::Scalar=>{if matches!(value,BcValue::Ref(_)){return Err(invalid("reference in shared scalar field"));}return Ok(());},
   FieldKind::OptionRc=>{if !matches!(value,BcValue::Ref(h) if matches!(self.handles.resolve(h),Some(HostValue::LocalRcOption(_)))){return Err(invalid("wrong shared optional Rc field carrier"));}},
   FieldKind::Child(ty)=>{let BcValue::Ref(h)=value else{return Err(invalid("wrong shared class field carrier"));};let cell=self.handles.exact_shared_cell(h,TypeHandle(*ty),namespace)?;self.complete_shared_cell(&cell,namespace)?;},
  }
  let BcValue::Ref(h)=value else{return Ok(())};let Some(initial)=self.handles.resolve(h)else{if h==0{return Ok(())}return Err(invalid("stale class field value"));};
  let mut todo=vec![(initial.clone(),explicit_rc)];let mut visited=BTreeSet::new();let mut work=0usize;
  while let Some((v,through_rc))=todo.pop(){work=work.checked_add(1).ok_or_else(||invalid("strong graph work overflow"))?;if work>MAX_GRAPH_NODES{return Err(invalid("bounded strong graph exceeded"));}
   match v{
    HostValue::Obj(cell)=>{if Rc::ptr_eq(&cell,dest)&&!through_rc{return Err(invalid("direct class child cycle requires an explicit Rc edge"));}let key=(0u8,Rc::as_ptr(&cell)as usize,through_rc);if !visited.insert(key){continue;}
     if !cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,namespace)&&auth.nominals.contains(id)){return Err(invalid("unproved strong class edge"));}
     self.complete_shared_cell(&cell,namespace)?;
     let fields=cell.try_borrow().map_err(|_|invalid("borrowed strong graph"))?;if fields.fields.len()>16{return Err(invalid("bounded class fields"));}
     todo.extend(fields.fields.iter().map(|(_,v)|(v.clone(),through_rc)));
    },
    HostValue::Rc(wrapper)=>{if visited.insert((1,Rc::as_ptr(&wrapper)as usize,true)){todo.push((wrapper.try_borrow().map_err(|_|invalid("borrowed strong Rc graph"))?.clone(),true));}},
    HostValue::LocalRcOption(LocalRcOption::Local(wrapper))=>todo.push((HostValue::Rc(wrapper),true)),
    HostValue::LocalRcOption(LocalRcOption::None|LocalRcOption::Shared(_))|HostValue::Void|HostValue::Bool(_)|HostValue::Int(_)|HostValue::UInt(_)|HostValue::Float(_)|HostValue::WeakRc(_)|HostValue::WeakArc(_)=>{},
    _=>return Err(invalid("unproved strong class field carrier")),
   }
  }Ok(())
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 use crate::{driver::build_sources,hybrid::{build::build_lib2_project,container::Lib2Image,bytecode::{Op,BUILTIN_OWNERSHIP_REF,BUILTIN_COLLECTION_LEN,VmHost}}};
 #[test]
 fn shared_class_direct_builtin_refuses_uninitialized_payload_before_mutation(){
  let source="class Child{value:int32;} pub fn Root()->Rc<Child>{return Rc.New(new Child{value:7});}";
  let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
  let(_,bytes,report)=build_lib2_project(project,"direct-shared-class").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");
  let lib=Lib2Image::decode(&bytes).unwrap();let mut symbols=LoadedSymbols::from_image(&lib.image);
  symbols.shared_class_owner=lib.validate_shared_class_owners().unwrap();
  let(method,pc,ty)=lib.code.methods.iter().enumerate().find_map(|(m,body)|body.code.iter().enumerate().find_map(|(pc,i)|(i.op==Op::NewSharedClass).then_some((m,pc,TypeHandle(i.imm))))).expect("actual shared class constructor");
  let field=*symbols.field_names.iter().find(|(_, (owner,name))|*owner==ty&&name=="value").unwrap().0;
  let mut handles=HostHandleTable::new();let mut host=HybridHost::new(&mut handles,None,Some(&symbols));host.enter_owner_frame(false);
  let h=host.shared_new(method,pc,ty).unwrap();let name=host.handles.intern_string("Rc.New");
  let before=host.handles.live();let args=[BcValue::Ref(name),BcValue::Ref(h)];
  let error=host.call_builtin(BUILTIN_OWNERSHIP_REF,&args).unwrap_err();
  assert!(matches!(error,VmError::Native(text) if text.contains("publication before complete initialization")));
  assert_eq!(host.handles.live(),before,"no wrapper/slot created before admission");
  host.set_field(h,field,BcValue::I32(7)).unwrap();
  let BcValue::Ref(wrapper)=host.call_builtin(BUILTIN_OWNERSHIP_REF,&args).unwrap()else{panic!("expected local Rc wrapper")};
  assert!(matches!(host.handles.resolve(wrapper),Some(HostValue::Rc(_))));
  assert!(matches!(host.call_builtin(BUILTIN_COLLECTION_LEN,&[BcValue::Ref(h)]),Err(VmError::Native(text)) if text.contains("unproved shared class builtin")));
  let result=host.finish_using_owner_frame(Ok(BcValue::I64(0)));assert!(result.is_ok());host.leave_owner_frame(&result);
  assert_eq!(host.handles.live(),1,"only interned operation name remains");
 }
}

#[cfg(test)]
#[test]
fn class_move_wrong_origin_and_one_shot_cleanup_ticket(){
 use crate::{driver::build_sources,hybrid::{build::build_lib2_project,container::Lib2Image,bytecode::{Op,VmHost}}};
 let source=r#"
 class Child { value:int32; }
 class Holder { child:Option<Rc<Child>>; }
 fn Read(h:Holder)->int32{return match(h.child){Option.Some(x)=>x.Get().value,Option.None()=>-1};}
 pub fn MoveProof(w:Weak<Child>)->int32{
  const wrapper=Rc.New(new Holder{child:Option.None()});const other=wrapper.Get();
  {const a=new Holder{child:w.Upgrade()};
   {const b=a;AssertEq(Read(b),7);}}
  return Read(other);
 }
 "#;
 let project=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();let(_,bytes,report)=build_lib2_project(project,"direct-shared-move").unwrap();assert!(report.aot_only.is_empty(),"{report:?}");
 let lib=Lib2Image::decode(&bytes).unwrap();let mut symbols=LoadedSymbols::from_image(&lib.image);symbols.shared_class_owner=lib.validate_shared_class_owners().unwrap();
 let method=lib.image.methods.iter().find(|m|m.name=="MoveProof").unwrap().code.unwrap().method as usize;let body=&lib.code.methods[method].code;
 let(move_pc,move_ins)=body.iter().enumerate().find(|(_,i)|i.op==Op::MoveSharedClass).unwrap();let ty=TypeHandle(move_ins.imm);let origin=symbols.shared_class_owner.as_ref().unwrap().binding_origin(method,move_pc).unwrap();
 let other_bind=body.iter().enumerate().find(|(pc,i)|*pc!=origin&&i.op==Op::BindSharedClass&&i.imm==ty.0).unwrap().0;
 let new_pc=body.iter().enumerate().find(|(_,i)|i.op==Op::NewSharedClass&&i.imm==ty.0).unwrap().0;
 let release_pc=body.iter().enumerate().find(|(_,i)|i.op==Op::ReleaseMaybeMovedClass&&i.imm==ty.0).unwrap().0;
 let field=*symbols.field_names.iter().find(|(_, (owner,name))|*owner==ty&&name=="child").unwrap().0;
 let mut handles=HostHandleTable::new();let mut host=HybridHost::new(&mut handles,None,Some(&symbols));host.enter_owner_frame(false);
 let none=host.handles.insert(HostValue::LocalRcOption(LocalRcOption::None),TypeHandle(0));
 let first=host.shared_new(method,new_pc,ty).unwrap();host.set_field(first,field,BcValue::Ref(none)).unwrap();let first=host.shared_bind(method,origin,first,ty).unwrap();
 let other=host.shared_new(method,new_pc,ty).unwrap();host.set_field(other,field,BcValue::Ref(none)).unwrap();let other=host.shared_bind(method,other_bind,other,ty).unwrap();
 let live=host.handles.live();assert!(matches!(host.shared_move(method,move_pc,other,ty),Err(VmError::Native(text)) if text.contains("invalid or already moved")));assert_eq!(host.handles.live(),live);
 assert!(host.shared_release_maybe(method,release_pc,0,ty).is_err(),"arbitrary null is not a move ticket");
 let moved=host.shared_move(method,move_pc,first,ty).unwrap();assert_ne!(moved,first);assert!(host.handles.resolve(first).is_none());assert!(host.handles.resolve(moved).is_some());assert_eq!(host.handles.live(),live);
 assert!(host.shared_release_maybe(method,release_pc,other,ty).is_err(),"different same-nominal bound slot cannot satisfy origin");
 host.shared_release_maybe(method,release_pc,0,ty).unwrap();assert!(host.shared_release_maybe(method,release_pc,0,ty).is_err(),"ticket consumed exactly once");
 let result=host.finish_using_owner_frame(Ok(BcValue::I64(0)));assert!(result.is_ok());host.leave_owner_frame(&result);assert_eq!(host.handles.live(),0);
}
