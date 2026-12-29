//! Private lexical packed owner + loan state. Draft; exact integration pending.
use super::*;
use crate::{ir::{PackedLoanMode,PackedOp,PackedReadWindow,packed_wbc::Op as P},types::PackedElement};
use crate::packed_storage::{self,Storage};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64,Ordering};
pub(super) const PACKED_TAG:u32=0xffff_fffb; // confirm unused after queued changes
static NEXT_PACKED:AtomicU64=AtomicU64::new(1);
fn nonce()->Option<u64>{
    let low=NEXT_PACKED.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|n|(n<=u64::from(u32::MAX)).then_some(n+1)).ok()?;
    Some((u64::from(PACKED_TAG)<<32)|low)
}
#[derive(Clone,Copy,Debug)]
struct Loan { token:u64,mode:PackedLoanMode,window:PackedReadWindow }
#[derive(Debug)]
struct Owner { token:u64,element:PackedElement,storage:Storage,loans:[Option<Loan>;2] }
impl Owner{
    fn top(&self)->Option<Loan>{self.loans[1].or(self.loans[0])}
}
#[derive(Debug)]
pub(super) struct Frame { namespace:Arc<()>,depth:usize,owners:[Option<Owner>;2],order:[u64;4],length:usize }
#[derive(Clone,Copy)]
enum Access { Owner(usize), Loan(usize,Loan) }
impl Frame {
    pub(super) fn new(namespace:Arc<()>,depth:usize)->Option<Self>{
        (depth>0).then_some(Self{namespace,depth,owners:[None,None],order:[0;4],length:0})
    }
    pub(super) fn matches(&self,namespace:&Arc<()>,depth:usize)->bool{
        self.depth==depth&&Arc::ptr_eq(&self.namespace,namespace)
    }
    pub(super) fn live(&self)->bool{self.owners.iter().any(Option::is_some)}
    pub(super) fn close(&mut self){self.depth=0;self.length=0;for slot in self.owners.iter_mut().rev(){drop(slot.take());}}
    pub(super) fn allocate(&mut self,element:PackedElement,capacity:i32)->Option<u64>{
        if self.depth==0{return None;}
        let slot=self.owners.iter().position(Option::is_none)?;
        let token=nonce()?;
        let storage=packed_storage::allocate(i64::from(capacity))?;
        self.owners[slot]=Some(Owner{token,element,storage,loans:[None,None]});Some(token)
    }
    // Only the current top of each loan stack is an authorized active loan.
    // Paused parent and expired nonce are refused before any access.
    fn access(&self,token:u64)->Option<Access>{
        for (i,owner) in self.owners.iter().enumerate(){
            let Some(owner)=owner else{continue};
            if owner.token==token{return Some(Access::Owner(i))}
            if let Some(active)=owner.top().filter(|loan|loan.token==token){return Some(Access::Loan(i,active))}
        }None
    }
    pub(super) fn begin(&mut self,parent:u64,mode:PackedLoanMode,start:i32,count:i32)->Option<u64>{
        let access=self.access(parent)?;
        let (owner_slot,loan_slot,window)=match access{
            Access::Owner(i)=>{
                let owner=self.owners[i].as_ref()?;
                if owner.top().is_some(){return None}
                let data=owner.storage.try_borrow().ok()?;
                let len=packed_storage::count_and_capacity(&data)?.0;
                (i,0,PackedReadWindow::checked(len,i64::from(start),i64::from(count))?)
            },
            Access::Loan(i,loan)=>{
                let owner=self.owners[i].as_ref()?;
                if mode!=PackedLoanMode::Write||loan.mode!=PackedLoanMode::Write||owner.loans[1].is_some(){return None}
                (i,1,loan.window.subwindow(i64::from(start),i64::from(count))?)
            }
        };
        if self.length>=self.order.len(){return None;}
        let token=nonce()?;
        self.owners[owner_slot].as_mut()?.loans[loan_slot]=Some(Loan{token,mode,window});self.order[self.length]=token;self.length+=1;Some(token)
    }
    pub(super) fn end(&mut self,token:u64)->Option<()>{
        if self.length==0||self.order[self.length-1]!=token{return None;}
        let Access::Loan(i,active)=self.access(token)? else{return None};
        let owner=self.owners[i].as_mut()?;
        let slot=usize::from(owner.loans[1].is_some());
        if owner.loans[slot]?.token!=active.token{return None}
        owner.loans[slot]=None;self.length-=1;Some(())
    }
    fn lane_authority(&self,token:u64,element:Option<PackedElement>,operation:PackedOp,index:Option<i32>,span:bool)->Option<(usize,Option<i64>)>{
        let (i,view)=match self.access(token)?{Access::Owner(i)=>(i,None),Access::Loan(i,l)=>(i,Some(l))};
        let owner=self.owners[i].as_ref()?;
        if element.is_some_and(|e|e!=owner.element)||view.is_some()!=span{return None}
        let absolute=if let Some(view)=view{
            if !view.mode.allows_span(operation){return None}
            match index{Some(n)=>Some(view.window.index(i64::from(n))?),None=>None}
        }else{
            if let Some(loan)=owner.top(){
                if !matches!((loan.mode,operation),(PackedLoanMode::Read,PackedOp::Len|PackedOp::Capacity|PackedOp::Get)){return None}
            }
            index.map(i64::from)
        };
        Some((i,absolute))
    }
    // Exact typed caller wrappers implement Len/Capacity/Get/Set/TryPush and
    // CopyFrom/CopyWithin/Packet via lane_authority and current checked ranges.
    // Keep owner vs span op families separate so a forged SpanGet(owner) fails.
}
impl Drop for Frame{fn drop(&mut self){self.close();}}

pub(super) fn is_private(v:BcValue)->bool{matches!(v,BcValue::Ref(h) if (h>>32)as u32==PACKED_TAG)}
fn invalid()->VmError{VmError::Native("E_PACKED_OWNER: invalid, expired, foreign, out-of-order or out-of-bounds packed authority".into())}
fn raw(v:BcValue)->Option<u64>{if let BcValue::Ref(h)=v{is_private(v).then_some(h)}else{None}}
fn int(v:BcValue)->Option<i32>{if let BcValue::I32(n)=v{Some(n)}else{None}}
fn bits(e:PackedElement,v:BcValue)->Option<u32>{match(e,v){
    (PackedElement::F32,BcValue::F64(f))=>Some(crate::builtins::numeric_f32_bits(f)),
    (PackedElement::I32|PackedElement::U32,BcValue::I32(n))=>Some(n as u32),_=>None}}
fn lane(e:PackedElement,b:u32)->BcValue{match e{
    PackedElement::F32=>BcValue::F64(crate::builtins::numeric_f32_value(b)),
    _=>BcValue::I32(b as i32)}}
enum Output{Wire(BcValue),Packet(crate::value::Float32x4)}
impl Frame{
    fn run(&mut self,op:P,args:&[BcValue],packet:Option<crate::value::Float32x4>)->Option<Output>{
        use PackedOp as O;use P::*;
        let v=match (op,args){
            (New(e),[cap])=>BcValue::Ref(self.allocate(e,int(*cap)?)?),
            (Read|Write,[parent,start,count])=>BcValue::Ref(self.begin(raw(*parent)?,if op==Read{PackedLoanMode::Read}else{PackedLoanMode::Write},int(*start)?,int(*count)?)?),
            (End,[token])=>{self.end(raw(*token)?)?;BcValue::Ref(0)},
            (Len|Capacity|SpanLen,[token])=>{
                let t=raw(*token)?;let span=op==SpanLen;
                let (i,_)=self.lane_authority(t,None,if op==Capacity{O::Capacity}else{O::Len},None,span)?;
                let owner=self.owners[i].as_ref()?;
                let n=if span{owner.top()?.window.len()}else{
                    let data=owner.storage.try_borrow().ok()?;let(n,c)=packed_storage::count_and_capacity(&data)?;
                    if op==Capacity{c}else{n}
                };
                BcValue::I32(i32::try_from(n).ok()?)
            }
            (Get(e)|SpanGet(e),[token,index])=>{
                let(i,at)=self.lane_authority(raw(*token)?,Some(e),O::Get,Some(int(*index)?),matches!(op,SpanGet(_)))?;
                let data=self.owners[i].as_ref()?.storage.try_borrow().ok()?;
                lane(e,packed_storage::read_bits(&data,at?)?)
            }
            (Set(e)|SpanSet(e),[token,index,value])=>{
                let b=bits(e,*value)?;
                let(i,at)=self.lane_authority(raw(*token)?,Some(e),O::Set,Some(int(*index)?),matches!(op,SpanSet(_)))?;
                let mut data=self.owners[i].as_ref()?.storage.try_borrow_mut().ok()?;
                packed_storage::write_bits(&mut data,at?,b)?;BcValue::Ref(0)
            }
            (Push(e),[token,value])=>{
                let b=bits(e,*value)?;let(i,_)=self.lane_authority(raw(*token)?,Some(e),O::TryPush,None,false)?;
                let mut data=self.owners[i].as_ref()?.storage.try_borrow_mut().ok()?;
                let(n,c)=packed_storage::count_and_capacity(&data)?;
                BcValue::I64(i64::from(packed_storage::append(&mut data,n,c,b,crate::interp::try_grow_bytes)))
            }
            (Copy,[dst,src,da,sa,count])=>{
                let Access::Loan(di,dw)=self.access(raw(*dst)?)? else{return None};
                let Access::Loan(si,sw)=self.access(raw(*src)?)? else{return None};
                let de=self.owners[di].as_ref()?;let se=self.owners[si].as_ref()?;
                if di==si||dw.mode!=PackedLoanMode::Write||sw.mode!=PackedLoanMode::Read||de.element!=se.element||Rc::ptr_eq(&de.storage,&se.storage){return None;}
                let mut d=de.storage.try_borrow_mut().ok()?;let s=se.storage.try_borrow().ok()?;
                BcValue::I64(i64::from(packed_storage::copy_from(&mut d,dw.window,&s,sw.window,i64::from(int(*da)?),i64::from(int(*sa)?),i64::from(int(*count)?))?))
            }
            (Within,[token,da,sa,count])=>{
                let Access::Loan(i,w)=self.access(raw(*token)?)? else{return None};
                if w.mode!=PackedLoanMode::Write{return None}
                let mut d=self.owners[i].as_ref()?.storage.try_borrow_mut().ok()?;
                BcValue::I64(i64::from(packed_storage::copy_within(&mut d,w.window,i64::from(int(*da)?),i64::from(int(*sa)?),i64::from(int(*count)?))?))
            }
            (Load4,[token,offset])=>{
                let Access::Loan(i,w)=self.access(raw(*token)?)? else{return None};
                let owner=self.owners[i].as_ref()?;
                if owner.element!=PackedElement::F32||w.mode!=PackedLoanMode::Read{return None}
                let data=owner.storage.try_borrow().ok()?;let(n,_)=packed_storage::count_and_capacity(&data)?;
                let range=w.window.packet_byte_range(n,i64::from(int(*offset)?))?;
                let b:&[u8;16]=data.get(range)?.try_into().ok()?;
                let f=std::array::from_fn(|i|f32::from_bits(u32::from_le_bytes(b[i*4..i*4+4].try_into().unwrap())));
                return Some(Output::Packet(crate::value::Float32x4(f)))
            }
            (Store4,[token,offset,_])=>{
                let Access::Loan(i,w)=self.access(raw(*token)?)? else{return None};
                let owner=self.owners[i].as_ref()?;
                if owner.element!=PackedElement::F32||w.mode!=PackedLoanMode::Write{return None}
                let mut data=owner.storage.try_borrow_mut().ok()?;let(n,_)=packed_storage::count_and_capacity(&data)?;
                let range=w.window.packet_byte_range(n,i64::from(int(*offset)?))?;
                let mut bytes=[0u8;16];
                for (f,out) in packet?.0.into_iter().zip(bytes.chunks_exact_mut(4)){out.copy_from_slice(&crate::ir::canonical_f32_bits(f.to_bits()).to_le_bytes());}
                data.get_mut(range)?.copy_from_slice(&bytes);BcValue::Ref(0)
            }
            _=>return None
        };Some(Output::Wire(v))
    }
}
impl HybridHost<'_>{
    pub(super) fn packed_builtin(&mut self,op:P,args:&[BcValue])->Result<BcValue,VmError>{
        let namespace=self.symbols.filter(|s|s.packed_wbc_enabled).ok_or_else(invalid)?.nominal_namespace.clone();
        let depth=self.handles.owner_depth;
        if depth==0{return Err(invalid())}
        let packet=if op==P::Store4{
            let [_,_,BcValue::Ref(h)]=args else{return Err(invalid());};
            let Some(HostValue::Float32x4(v))=self.handles.resolve(*h) else{return Err(invalid());};Some(v.clone())
        }else{None};
        let owner=self.handles.active_owners();
        if owner.packed.is_none(){
            if !matches!(op,P::New(_)){return Err(invalid());}
            owner.packed=Some(Rc::new(std::cell::RefCell::new(Frame::new(namespace.clone(),depth).ok_or_else(invalid)?)));
        }
        let cell=owner.packed.as_ref().cloned().ok_or_else(invalid)?;
        let mut frame=cell.try_borrow_mut().map_err(|_|invalid())?;
        if !frame.matches(&namespace,depth){return Err(invalid());}
        let result=frame.run(op,args,packet).ok_or_else(invalid)?;
        drop(frame);
        Ok(match result{Output::Wire(v)=>v,Output::Packet(v)=>host_to_bc(&HostValue::Float32x4(v),self.handles)})
    }
    pub(super) fn finish_packed_frame(&mut self){
        if let Some(frame)=self.handles.owner_frames.last_mut().filter(|f|f.depth==self.handles.owner_depth){
            if let Some(cell)=frame.packed.take(){cell.borrow_mut().close();}
        }
    }
    pub(super) fn packed_live(&self)->bool{
        self.handles.owner_frames.iter().any(|f|f.packed.as_ref().is_some_and(|c|c.try_borrow().map_or(true,|p|p.live())))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn private_packed_frame_exact_active_loan_identity_and_transaction(){
        let ns=Arc::new(());let other=Arc::new(());let mut frame=Frame::new(ns.clone(),1).unwrap();
        assert!(frame.matches(&ns,1)&&!frame.matches(&other,1)&&!frame.matches(&ns,2));
        assert!(frame.allocate(PackedElement::I32,-1).is_none());
        let left=frame.allocate(PackedElement::I32,0).unwrap();let right=frame.allocate(PackedElement::I32,0).unwrap();
        assert!(frame.allocate(PackedElement::I32,0).is_none());
        let l=BcValue::Ref(left);let r=BcValue::Ref(right);
        for v in [10,20,30]{assert!(matches!(frame.run(P::Push(PackedElement::I32),&[l,BcValue::I32(v)],None),Some(Output::Wire(BcValue::I64(1)))));}
        for _ in 0..3{frame.run(P::Push(PackedElement::I32),&[r,BcValue::I32(0)],None).unwrap();}
        assert!(frame.run(P::Get(PackedElement::U32),&[l,BcValue::I32(0)],None).is_none());
        let read=frame.begin(left,PackedLoanMode::Read,0,3).unwrap();
        let write=frame.begin(right,PackedLoanMode::Write,0,3).unwrap();
        assert!(frame.end(read).is_none());
        assert!(frame.run(P::Push(PackedElement::I32),&[l,BcValue::I32(4)],None).is_none());
        assert!(frame.run(P::Get(PackedElement::I32),&[r,BcValue::I32(0)],None).is_none());
        let (rr,ww)=(BcValue::Ref(read),BcValue::Ref(write));
        assert!(matches!(frame.run(P::Copy,&[ww,rr,BcValue::I32(0),BcValue::I32(0),BcValue::I32(4)],None),Some(Output::Wire(BcValue::I64(0)))));
        assert!(matches!(frame.run(P::SpanGet(PackedElement::I32),&[ww,BcValue::I32(0)],None),Some(Output::Wire(BcValue::I32(0)))));
        assert!(matches!(frame.run(P::Copy,&[ww,rr,BcValue::I32(0),BcValue::I32(0),BcValue::I32(3)],None),Some(Output::Wire(BcValue::I64(1)))));
        let child=frame.begin(write,PackedLoanMode::Write,1,2).unwrap();
        assert!(frame.end(write).is_none());
        assert!(frame.run(P::SpanGet(PackedElement::I32),&[ww,BcValue::I32(0)],None).is_none());
        assert!(matches!(frame.run(P::SpanGet(PackedElement::I32),&[BcValue::Ref(child),BcValue::I32(0)],None),Some(Output::Wire(BcValue::I32(20)))));
        frame.end(child).unwrap();assert!(frame.end(child).is_none());
        let fresh=frame.begin(write,PackedLoanMode::Write,1,2).unwrap();assert_ne!(child,fresh);
        assert!(frame.run(P::SpanGet(PackedElement::I32),&[BcValue::Ref(child),BcValue::I32(0)],None).is_none());
        frame.end(fresh).unwrap();frame.end(write).unwrap();frame.end(read).unwrap();
        let weak=Rc::downgrade(&frame.owners[0].as_ref().unwrap().storage);
        frame.close();assert!(!frame.live()&&weak.upgrade().is_none());assert!(frame.access(left).is_none());assert!(!frame.matches(&ns,1)&&frame.allocate(PackedElement::I32,0).is_none());
    }
}
