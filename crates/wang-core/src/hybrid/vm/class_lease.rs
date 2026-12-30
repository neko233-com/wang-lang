//! Private canonical lexical class cells, admitted only by the pinned WBC proof.
use super::*;
use std::{collections::{BTreeMap,BTreeSet},rc::Weak as RcWeak};
use crate::hybrid::class_lease::FieldKind;
const MAX_FRAME_CLASSES:usize=64;
fn invalid(message:&str)->VmError{VmError::Native(format!("E_WBC_CLASS_OWNER: {message}"))}
#[derive(Debug,Clone)]struct Tag{depth:usize,nominal:TypeHandle,parent:Option<u64>,children:BTreeMap<u32,(u64,String)>,initialized:BTreeSet<u32>,cell:RcWeak<crate::value::ObjectCell>}
#[derive(Debug,Clone,Default)]struct Frame{roots:Vec<u64>,borrows:BTreeSet<u64>}
#[derive(Debug,Clone,Default)]pub(super) struct Scope{token:Arc<()>,tags:HashMap<u64,Tag>,frames:BTreeMap<usize,Frame>}
impl Scope{
 pub(super) fn active(&self)->bool{!self.tags.is_empty()}
 pub(super) fn contains(&self,handle:u64)->bool{self.tags.contains_key(&handle)}
 fn descendant(&self,mut from:u64,root:u64)->bool{for _ in 0..MAX_FRAME_CLASSES{if from==root{return true;}let Some(parent)=self.tags.get(&from).and_then(|tag|tag.parent)else{return false;};from=parent;}false}
 fn allowed(&self,depth:usize,handle:u64)->bool{self.tags.get(&handle).is_some_and(|tag|tag.depth==depth)||self.frames.get(&depth).is_some_and(|frame|frame.borrows.iter().any(|&root|self.descendant(handle,root)))}
 fn grant_frame(&mut self,depth:usize,borrows:BTreeSet<u64>){if !borrows.is_empty(){self.frames.entry(depth).or_default().borrows=borrows;}}
}
impl HostHandleTable{
 // A persistent private cell stamp blocks all generic re-insertion, even if
 // an internal bug once retained a clone after its canonical slot retired.
 pub(super) fn reject_lexical_cell_insert(value:&HostValue)->bool{matches!(value,HostValue::Obj(cell) if cell.class_lease.try_borrow().map_or(true,|stamp|stamp.is_some()))}
 fn exact_lexical_cell(&self,handle:u64,namespace:&Arc<()>)->Result<Rc<crate::value::ObjectCell>,VmError>{
  let tag=self.class_scope.tags.get(&handle).ok_or_else(||invalid("stale or foreign lexical class handle"))?;
  if self.is_pinned(handle)||self.type_of(handle)!=Some(tag.nominal){return Err(invalid("invalid canonical slot"));}
  let Some(HostValue::Obj(cell))=self.resolve(handle)else{return Err(invalid("missing canonical object"));};
  let Some(w)=tag.cell.upgrade()else{return Err(invalid("expired canonical object"));};
  if !Rc::ptr_eq(cell,&w)||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,namespace)&&*id==tag.nominal.0){return Err(invalid("nominal/canonical identity mismatch"));}
  let stamp=cell.class_lease.try_borrow().map_err(|_|invalid("active cell stamp borrow"))?;
  if !stamp.as_ref().is_some_and(|stamp|stamp.handle==handle&&stamp.depth==tag.depth&&Arc::ptr_eq(&stamp.table,&self.class_scope.token)&&Arc::ptr_eq(&stamp.namespace,namespace)){return Err(invalid("foreign or stale cell identity"));}
  Ok(cell.clone())
 }
 fn retire_lexical_tree(&mut self,root:u64,namespace:&Arc<()>,depth:usize)->Result<(),VmError>{
  let mut rows=Vec::new();let mut todo=vec![root];let mut seen=HashSet::new();
  while let Some(handle)=todo.pop(){if !seen.insert(handle)||seen.len()>MAX_FRAME_CLASSES{return Err(invalid("invalid class tree"));}let tag=self.class_scope.tags.get(&handle).ok_or_else(||invalid("missing class tree tag"))?;if tag.depth!=depth{return Err(invalid("cross-frame class tree"));}let cell=self.exact_lexical_cell(handle,namespace)?;
   for (child,name) in tag.children.values(){let child=*child;let child_tag=self.class_scope.tags.get(&child).ok_or_else(||invalid("missing child tag"))?;if child_tag.parent!=Some(handle){return Err(invalid("contradictory child owner"));}let expected=self.exact_lexical_cell(child,namespace)?;let current=cell.try_borrow().map_err(|_|invalid("active class tree field borrow"))?;if !matches!(current.get(name),Some(HostValue::Obj(stored)) if Rc::ptr_eq(stored,&expected)){return Err(invalid("contradictory child slot identity"));}todo.push(child);}
   rows.push(handle);drop(cell);
  }
  // All entries checked before changing any slot. Parent first drops its
  // field-held child references; canonical children retain themselves until
  // their exact slot retires. No arbitrary class or pinned handle is touched.
  for handle in rows{let (index,generation)=unpack_handle(handle);let slot=self.slots.get_mut(index as usize).ok_or_else(||invalid("canonical slot vanished"))?;if !slot.occupied||slot.generation!=generation||slot.pinned||slot.delegate.is_some()||self.process_roots.contains_key(&handle){return Err(invalid("canonical slot retirement invariant"));}
   let HostValue::Obj(cell)=&slot.value else{return Err(invalid("canonical slot lost class"));};self.affine_objects.remove(&(Rc::as_ptr(cell)as usize));self.class_scope.tags.remove(&handle);slot.occupied=false;slot.value=HostValue::Void;self.free.push(index);self.live-=1;
  }
  Ok(())
 }
}
impl HybridHost<'_>{
 fn class_namespace(&self)->Result<Arc<()>,VmError>{self.symbols.map(|s|s.nominal_namespace.clone()).ok_or_else(||invalid("unbound class namespace"))}
 pub(super) fn reject_class_escape(&self,value:BcValue)->Result<(),VmError>{if matches!(value,BcValue::Ref(h) if self.handles.class_scope.contains(h)){Err(invalid("lexical class cannot enter ordinary/host/global/return boundary"))}else{Ok(())}}
 pub(super) fn reject_class_host_call(&self)->Result<(),VmError>{if self.handles.class_scope.active(){Err(invalid("native callback cannot access a live lexical class frame"))}else{Ok(())}}
 fn allowed_class_cell(&self,handle:u64)->Result<Rc<crate::value::ObjectCell>,VmError>{let ns=self.class_namespace()?;if !self.handles.class_scope.allowed(self.handles.owner_depth,handle){return Err(invalid("ungranted lexical class subtree"));}self.handles.exact_lexical_cell(handle,&ns)}
 fn validate_complete_class(&self,root:u64,ns:&Arc<()>,auth:&crate::hybrid::class_lease::Authority)->Result<(),VmError>{
  let symbols=self.symbols.ok_or_else(||invalid("missing class shape"))?;let mut todo=vec![root];let mut seen=BTreeSet::new();let mut count=0usize;
  while let Some(handle)=todo.pop(){if !seen.insert(handle)||seen.len()>MAX_FRAME_CLASSES{return Err(invalid("invalid initialized class tree"));}
   let tag=self.handles.class_scope.tags.get(&handle).ok_or_else(||invalid("missing initialized class tag"))?;
   let cell=self.handles.exact_lexical_cell(handle,ns)?;let inner=cell.try_borrow().map_err(|_|invalid("active initialized field borrow"))?;
   for (&(_,field),kind) in auth.fields.range((tag.nominal.0,0)..=(tag.nominal.0,u32::MAX)){
    count=count.checked_add(1).ok_or_else(||invalid("initialized field count overflow"))?;if count>256||!tag.initialized.contains(&field){return Err(invalid("class borrow before full initialization"));}
    let(owner,name)=symbols.field_name(FieldHandle(field)).ok_or_else(||invalid("missing initialized field definition"))?;
    if *owner!=tag.nominal{return Err(invalid("foreign initialized field"));}
    let value=inner.get(name).ok_or_else(||invalid("missing initialized field"))?;
    match kind{
     FieldKind::Scalar if !matches!(value,HostValue::Void)=>{},
     FieldKind::OptionRc if matches!(value,HostValue::LocalRcOption(_))=>{},
     FieldKind::Child(ty)=>{let(child,stored_name)=tag.children.get(&field).ok_or_else(||invalid("missing initialized child"))?;
      let child_tag=self.handles.class_scope.tags.get(child).ok_or_else(||invalid("missing initialized child tag"))?;
      let canonical=self.handles.exact_lexical_cell(*child,ns)?;
      if stored_name!=name||child_tag.parent!=Some(handle)||child_tag.nominal.0!=*ty||child_tag.depth!=tag.depth||!matches!(value,HostValue::Obj(stored) if Rc::ptr_eq(stored,&canonical)){return Err(invalid("invalid initialized child identity"));}
      todo.push(*child);
     },
     _=>return Err(invalid("invalid initialized field carrier")),
    }
   }
  }Ok(())
 }
 pub(super) fn mark_class_field_initialized(&mut self,handle:u64,field:FieldHandle){if let Some(tag)=self.handles.class_scope.tags.get_mut(&handle){tag.initialized.insert(field.0);}}
 pub(super) fn validate_class_borrows(&self,depth:usize,method:usize,args:&[BcValue])->Result<BTreeSet<u64>,VmError>{let mut roots=BTreeSet::new();let Some(symbols)=self.symbols else{for value in args{self.reject_class_escape(*value)?;}return Ok(roots);};
  // A marked borrow slot also admits an ordinary same-image nominal
  // object; the mark is not a requirement that every caller use a lease.
  // But every such slot must establish exact nominal provenance before
  // any callee effects, even if the body never reads the parameter.
  if let Some(auth)=symbols.class_owner.as_ref(){
   let method=u32::try_from(method).map_err(|_|invalid("class method index overflow"))?;
   for (&(_,slot),&nominal) in auth.borrows.range((method,0)..=(method,usize::MAX)){
    let Some(BcValue::Ref(h))=args.get(slot).copied() else{return Err(invalid("missing marked class nominal argument"));};
    if auth.mutables.contains_key(&(method,slot))||auth.takes.contains_key(&(method,slot)){
     let tag=self.handles.class_scope.tags.get(&h).ok_or_else(||invalid("mutable class parameter requires lexical root"))?;
     if depth==0||tag.depth!=depth||tag.parent.is_some()||!self.handles.class_scope.frames.get(&depth).is_some_and(|f|f.roots.contains(&h)){return Err(invalid("mutable class parameter is not current whole root"));}
     if args.iter().enumerate().any(|(other,value)|other!=slot&&matches!(*value,BcValue::Ref(v) if self.handles.class_scope.contains(v)&&(self.handles.class_scope.descendant(v,h)||self.handles.class_scope.descendant(h,v)))){return Err(invalid("overlapping mutable class parameters"));}
    }
    if self.handles.class_scope.contains(h){continue;}
    let Some(HostValue::Obj(cell))=self.handles.resolve(h)else{return Err(invalid("marked class argument is not a live object"));};
    if cell.wbc_nominal.as_ref().is_none_or(|(ns,id)|!Arc::ptr_eq(ns,&symbols.nominal_namespace)||*id!=nominal)
       || self.handles.type_of(h).is_none_or(|ty|ty.0!=0&&ty.0!=nominal)
       || cell.class_lease.try_borrow().map_or(true,|stamp|stamp.is_some())
    {return Err(invalid("foreign or stale marked class nominal argument"));}
   }
  }
  for(i,value)in args.iter().enumerate(){if let BcValue::Ref(h)=*value{if self.handles.class_scope.contains(h){let ns=self.class_namespace()?;if depth==0||!self.handles.class_scope.allowed(depth,h){return Err(invalid("ungranted class caller subtree"));}self.handles.exact_lexical_cell(h,&ns)?;let nominal=self.handles.class_scope.tags.get(&h).ok_or_else(||invalid("unknown lexical class tag"))?.nominal;if symbols.class_owner.as_ref().and_then(|auth|u32::try_from(method).ok().and_then(|method|auth.borrows.get(&(method,i))))!=Some(&nominal.0){return Err(invalid("unverified direct class borrow parameter"));}self.validate_complete_class(h,&ns,symbols.class_owner.as_ref().ok_or_else(||invalid("missing class authority"))?)?;roots.insert(h);}}}Ok(roots)
 }
 pub(super) fn install_class_borrows(&mut self,method:usize,args:&[BcValue])->Result<(),VmError>{
  let depth=self.handles.owner_depth;let caller=depth.checked_sub(1).ok_or_else(||invalid("missing class caller frame"))?;
  let mut roots=self.validate_class_borrows(caller,method,args)?;
  let index=u32::try_from(method).map_err(|_|invalid("class method index"))?;
  let take=self.symbols.and_then(|s|s.class_owner.as_ref()).and_then(|auth|auth.takes.range((index,0)..=(index,usize::MAX)).next().map(|(&(_,slot),&ty)|(slot,ty)));
  if let Some((slot,nominal))=take{
   let Some(BcValue::Ref(handle))=args.get(slot).copied()else{return Err(invalid("missing take root"));};
   if slot+1!=args.len()||!roots.contains(&handle)||self.pending_class_take!=Some((method,caller,handle)){return Err(invalid("take requires exact pending direct call"));}
   let ns=self.class_namespace()?;let cell=self.handles.exact_lexical_cell(handle,&ns)?;
   let tag=self.handles.class_scope.tags.get(&handle).ok_or_else(||invalid("take root tag"))?;
   if tag.depth!=caller||tag.parent.is_some()||!tag.children.is_empty()||tag.nominal.0!=nominal||!self.handles.class_scope.frames.get(&caller).is_some_and(|frame|frame.roots.contains(&handle)){return Err(invalid("take requires scalar current whole root"));}
   let mut stamp=cell.class_lease.try_borrow_mut().map_err(|_|invalid("active take stamp borrow"))?;
   let stamp=stamp.as_mut().ok_or_else(||invalid("missing take stamp"))?;
   if stamp.depth!=caller||stamp.handle!=handle||!Arc::ptr_eq(&stamp.namespace,&ns)||!Arc::ptr_eq(&stamp.table,&self.handles.class_scope.token){return Err(invalid("foreign take stamp"));}
   // All authority and allocation checks precede any mutation. A scalar
   // root has exactly one tag/stamp; no child ownership is transported.
   let scope=&mut self.handles.class_scope;
   let target=scope.frames.entry(depth).or_default();if target.roots.len()>=MAX_FRAME_CLASSES{return Err(invalid("take frame budget"));}target.roots.try_reserve(1).map_err(|_|invalid("take frame capacity"))?;
   stamp.depth=depth;scope.tags.get_mut(&handle).expect("validated take tag").depth=depth;
   scope.frames.get_mut(&caller).expect("validated take caller frame").roots.retain(|&h|h!=handle);
   scope.frames.get_mut(&depth).expect("reserved take frame").roots.push(handle);roots.remove(&handle);self.pending_class_take=None;
  }
  self.handles.class_scope.grant_frame(depth,roots);Ok(())
 }
 pub(super) fn clear_taken_class_registers(&self,method:usize,args:&[BcValue],regs:&mut [BcValue]){
  let Ok(index)=u32::try_from(method)else{return;};let Some(auth)=self.symbols.and_then(|s|s.class_owner.as_ref())else{return;};
  for (&(_,slot),_) in auth.takes.range((index,0)..=(index,usize::MAX)){
   let Some(BcValue::Ref(handle))=args.get(slot).copied()else{continue;};
   // A failure before transfer leaves the original root in the caller
   // frame; otherwise the callee has retired it, and no raw alias survives.
   if self.handles.class_scope.tags.get(&handle).is_some_and(|tag|tag.depth==self.handles.owner_depth){continue;}
   for reg in regs.iter_mut(){if *reg==BcValue::Ref(handle){*reg=BcValue::Ref(0);}}
  }
 }
 pub(super) fn create_class_owner(&mut self,method:usize,pc:usize,ty:TypeHandle)->Result<u64,VmError>{let symbols=self.symbols.ok_or_else(||invalid("missing pinned class authority"))?;if symbols.class_owner.as_ref().and_then(|auth|auth.sites.get(&(method,pc)))!=Some(&ty.0){return Err(invalid("unverified class constructor site"));}
  let depth=self.handles.owner_depth;if depth==0||self.handles.class_scope.tags.values().filter(|tag|tag.depth==depth).count()>=MAX_FRAME_CLASSES{return Err(invalid("class owner frame limit"));}
  let ns=symbols.nominal_namespace.clone();let handle=self.new_object(ty)?;let Some(HostValue::Obj(cell))=self.handles.resolve(handle)else{self.handles.remove(handle);return Err(invalid("constructor did not create concrete class"));};let cell=cell.clone();
  if handle==0||cell.class_lease.borrow().is_some()||!cell.wbc_nominal.as_ref().is_some_and(|(n,id)|Arc::ptr_eq(n,&ns)&&*id==ty.0){self.handles.remove(handle);return Err(invalid("invalid new class object"));}
  *cell.class_lease.borrow_mut()=Some(crate::value::ClassLeaseStamp{handle,depth,table:self.handles.class_scope.token.clone(),namespace:ns});self.handles.class_scope.tags.insert(handle,Tag{depth,nominal:ty,parent:None,children:BTreeMap::new(),initialized:BTreeSet::new(),cell:Rc::downgrade(&cell)});self.handles.class_scope.frames.entry(depth).or_default().roots.push(handle);Ok(handle)
 }
 pub(super) fn release_class_owner(&mut self,handle:u64)->Result<(),VmError>{let depth=self.handles.owner_depth;self.allowed_class_cell(handle)?;let tag=self.handles.class_scope.tags.get(&handle).ok_or_else(||invalid("missing owner tag"))?;if tag.depth!=depth||tag.parent.is_some()||!self.handles.class_scope.frames.get(&depth).is_some_and(|frame|frame.roots.contains(&handle)){return Err(invalid("borrowed or nested object cannot release root"));}let ns=self.class_namespace()?;self.handles.retire_lexical_tree(handle,&ns,depth)?;self.handles.class_scope.frames.get_mut(&depth).unwrap().roots.retain(|r|*r!=handle);Ok(())}
 pub(super) fn finish_class_owner_frame(&mut self,result:Result<BcValue,VmError>)->Result<BcValue,VmError>{let depth=self.handles.owner_depth;let result=match &result{Ok(value)|Err(VmError::Thrown(value))=>self.reject_class_escape(*value).and(result),Err(VmError::Suspend(_)) if self.handles.class_scope.active()=>Err(invalid("lexical class cannot suspend")),_=>result};let roots=self.handles.class_scope.frames.get(&depth).map(|f|f.roots.clone()).unwrap_or_default();for h in roots.into_iter().rev(){self.release_class_owner(h)?;}self.handles.class_scope.frames.remove(&depth);result}
 fn class_field_kind(&self,handle:u64,field:FieldHandle)->Result<(Rc<crate::value::ObjectCell>,FieldKind,String),VmError>{let cell=self.allowed_class_cell(handle)?;let symbols=self.symbols.ok_or_else(||invalid("missing class shape"))?;let nominal=self.handles.class_scope.tags.get(&handle).ok_or_else(||invalid("missing class tag"))?.nominal;let kind=*symbols.class_owner.as_ref().and_then(|auth|auth.fields.get(&(nominal.0,field.0))).ok_or_else(||invalid("field outside exact class shape"))?;let(owner,name)=symbols.field_name(field).ok_or_else(||invalid("missing field definition"))?;if *owner!=nominal{return Err(invalid("foreign nominal field"));}Ok((cell,kind,name.clone()))}
 pub(super) fn validate_class_get(&self,handle:u64,field:FieldHandle)->Result<Option<BcValue>,VmError>{if !self.handles.class_scope.contains(handle){return Ok(None);}let(cell,kind,name)=self.class_field_kind(handle,field)?;if !self.handles.class_scope.tags.get(&handle).is_some_and(|tag|tag.initialized.contains(&field.0)){return Err(invalid("class field read before initialization"));}let inner=cell.try_borrow().map_err(|_|invalid("active object field borrow"))?;let value=inner.get(&name).ok_or_else(||invalid("missing checked field"))?;match kind{
  FieldKind::Child(ty)=>{let child=*self.handles.class_scope.tags.get(&handle).and_then(|tag|tag.children.get(&field.0)).map(|(child,_)|child).ok_or_else(||invalid("uninitialized lexical child"))?;let canonical=self.allowed_class_cell(child)?;let HostValue::Obj(stored)=value else{return Err(invalid("malformed lexical child slot"));};if !Rc::ptr_eq(&canonical,stored)||self.handles.class_scope.tags.get(&child).is_none_or(|tag|tag.nominal.0!=ty||tag.parent!=Some(handle)){return Err(invalid("wrong lexical child identity"));}Ok(Some(BcValue::Ref(child)))},
  FieldKind::OptionRc=>{if !matches!(value,HostValue::LocalRcOption(_)){return Err(invalid("invalid or uninitialized owned option slot"));}Ok(None)},
  FieldKind::Scalar=>{if matches!(value,HostValue::Void){return Err(invalid("uninitialized scalar field"));}Ok(None)},
 }}
 fn check_class_child(&self,parent:u64,field:FieldHandle,child:u64)->Result<(),VmError>{let(_,kind,_)=self.class_field_kind(parent,field)?;let FieldKind::Child(ty)=kind else{return Err(invalid("class child into nonclass field"));};self.allowed_class_cell(child)?;let depth=self.handles.owner_depth;let p=self.handles.class_scope.tags.get(&parent).ok_or_else(||invalid("missing parent"))?;let c=self.handles.class_scope.tags.get(&child).ok_or_else(||invalid("missing child"))?;if p.depth!=depth||c.depth!=depth||c.nominal.0!=ty||c.parent.is_some()||p.children.contains_key(&field.0)||self.handles.class_scope.descendant(parent,child)||!self.handles.class_scope.frames.get(&depth).is_some_and(|f|f.roots.contains(&child)){return Err(invalid("foreign/cyclic/duplicate/replaced child"));}Ok(())}
 pub(super) fn validate_class_field_input(&mut self,parent:u64,field:FieldHandle,value:BcValue)->Result<(),VmError>{if let BcValue::Ref(child)=value{if self.handles.class_scope.contains(child){return self.check_class_child(parent,field,child);}}self.reject_callable_escape_args(&[value])}
 pub(super) fn class_set_field(&mut self,parent:u64,field:FieldHandle,value:BcValue)->Result<bool,VmError>{if !self.handles.class_scope.contains(parent){self.reject_class_escape(value)?;return Ok(false);}let(cell,kind,name)=self.class_field_kind(parent,field)?;match kind{
  FieldKind::Child(_)=>{let BcValue::Ref(child)=value else{return Err(invalid("class child requires exact reference"));};self.check_class_child(parent,field,child)?;let child_cell=self.allowed_class_cell(child)?;{let mut inner=cell.try_borrow_mut().map_err(|_|invalid("active parent borrow"))?;let slot=inner.get_mut(&name).ok_or_else(||invalid("missing lexical child slot"))?;if !matches!(slot,HostValue::Void){return Err(invalid("lexical child replacement"));}*slot=HostValue::Obj(child_cell);}self.handles.class_scope.tags.get_mut(&parent).unwrap().children.insert(field.0,(child,name));self.mark_class_field_initialized(parent,field);self.handles.class_scope.tags.get_mut(&child).unwrap().parent=Some(parent);self.handles.class_scope.frames.get_mut(&self.handles.owner_depth).unwrap().roots.retain(|h|*h!=child);Ok(true)},
  FieldKind::OptionRc=>{let BcValue::Ref(h)=value else{return Err(invalid("owned option requires exact reference"));};if !matches!(self.handles.resolve(h),Some(HostValue::LocalRcOption(_))){return Err(invalid("non-owning or erased value in lexical option slot"));}Ok(false)},
  FieldKind::Scalar=>{self.reject_class_escape(value)?;Ok(false)},
 }}
}
