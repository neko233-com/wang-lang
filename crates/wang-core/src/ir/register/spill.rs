//! Private compact-WBC scalar lexical slot proof. No Ref, pointer or owner carrier.
use super::{Kind,Op};
use crate::types::{Type,IntTy,UIntTy,FloatTy};
use crate::ir::Integer;
use std::collections::{BTreeMap,BTreeSet,VecDeque};
pub(crate) const SLOT_CHARGE_BYTES:usize=32;
pub(crate) const FRAME_BYTES:usize=1<<20;
pub(crate) const MAX_SLOTS:usize=FRAME_BYTES/SLOT_CHARGE_BYTES;
// Existing compact register masks remain constant-width. Charge each spill IR
// op for its value + verifier step/masks/edges, bounded by explicit bytes.
pub(crate) const IR_BYTES:usize=16<<20;
pub(crate) const MAX_IR_OPS:usize=IR_BYTES/(std::mem::size_of::<Op>()+256);
const PROOF_ROWS:usize=(16<<20)/64;
const PROOF_WORK:usize=1<<24;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Event{Store(u32,u8),Load(u32,u8),Clear(u32,u8)}
pub(crate) fn source_primitive(ty:&Type)->bool{matches!(ty,Type::Int(_)|Type::UInt(_)|Type::Float(FloatTy::F64)|Type::Bool|Type::LitInt(_)|Type::LitFloat(_))}
pub(crate) fn tag(kind:Kind)->Option<u8>{Some(match kind{
 Kind::Integer(Integer::Signed(IntTy::I8|IntTy::I16|IntTy::I32))|Kind::Integer(Integer::Unsigned(UIntTy::U8|UIntTy::U16|UIntTy::U32))=>1,
 Kind::Integer(Integer::Signed(IntTy::I64))|Kind::Integer(Integer::Unsigned(UIntTy::U64))=>2,
 Kind::Float(FloatTy::F64)=>3,Kind::Bool=>2,_=>return None})}
pub(crate) fn ir_event(op:&Op)->Option<Event>{match *op{
 Op::SpillStore{slot,kind,..}=>Some(Event::Store(slot,tag(kind)?)),Op::SpillLoad{slot,kind,..}=>Some(Event::Load(slot,tag(kind)?)),Op::SpillClear{slot,kind}=>Some(Event::Clear(slot,tag(kind)?)),_=>None}}
/// Exact contiguous kind layout plus forward sparse definite-assignment proof.
/// Ordinary methods do not enter the block proof at all. A clear is lexical
/// retirement: every subsequent load must prove a new store on every path.
pub(crate) fn prove(len:usize,event:impl Fn(usize)->Option<Event>,edges:impl Fn(usize)->[Option<usize>;2])->Result<Option<Vec<u8>>,&'static str>{
 let mut types=BTreeMap::new();for pc in 0..len{if let Some(e)=event(pc){let(slot,kind)=match e{Event::Store(s,k)|Event::Load(s,k)|Event::Clear(s,k)=>(s,k)};if !matches!(kind,1..=3)||slot as usize>=MAX_SLOTS{return Err("scalar spill slot budget or type");}if types.insert(slot,kind).is_some_and(|old|old!=kind){return Err("conflicting scalar spill slot type");}}}
 if types.is_empty(){return Ok(None)}if len==0||types.keys().copied().enumerate().any(|(i,s)|s as usize!=i){return Err("noncontiguous scalar spill layout");}
 let layout:Vec<_>=types.into_values().collect();let mut leaders=BTreeSet::from([0usize]);let mut backedge=None;
 for pc in 0..len {let next=edges(pc);for n in next.into_iter().flatten(){if n>=len{return Err("unsupported spill control flow");}if n<=pc&&(n==pc||backedge.replace((n,pc)).is_some()){return Err("unsupported scalar spill loop shape");}if n!=pc+1{leaders.insert(n);}}if next!=[None,if pc+1<len{Some(pc+1)}else{None}]&&next!=[Some(pc+1),None]&&pc+1<len{leaders.insert(pc+1);}}
 let leaders:Vec<_>=leaders.into_iter().collect();
 if let Some((header,latch))=backedge {
    prove_single_loop(len,&leaders,&event,&edges,header,latch)?;
    return Ok(Some(layout));
 }let mut incoming=BTreeMap::from([(0usize,BTreeSet::<u32>::new())]);let(mut rows,mut work)=(0usize,0usize);
 for(i,&start)in leaders.iter().enumerate(){let end=leaders.get(i+1).copied().unwrap_or(len);let Some(mut state)=incoming.remove(&start)else{if (start..end).any(|pc|event(pc).is_some()){return Err("unreachable spill operation");}continue};rows=rows.checked_sub(state.len()).ok_or("spill proof accounting")?;
  for pc in start..end{work=work.checked_add(1).ok_or("spill proof work overflow")?;if work>PROOF_WORK{return Err("spill proof work budget");}match event(pc){Some(Event::Store(s,_))=>{state.insert(s);},Some(Event::Load(s,_))=>{if !state.contains(&s){return Err("uninitialized scalar spill load");}},Some(Event::Clear(s,_))=>{if !state.remove(&s){return Err("uninitialized scalar spill clear");}},None=>{}}}
  for target in edges(end-1).into_iter().flatten(){if target<end||target>=len||leaders.binary_search(&target).is_err(){return Err("invalid scalar spill block edge");}work=work.checked_add(state.len()).ok_or("spill proof work overflow")?;if work>PROOF_WORK{return Err("spill proof work budget");}if let Some(old)=incoming.get_mut(&target){let prior=old.len();old.retain(|s|state.contains(s));rows=rows.checked_sub(prior-old.len()).ok_or("spill proof accounting")?;}else{rows=rows.checked_add(state.len()).ok_or("spill proof row overflow")?;if rows>PROOF_ROWS{return Err("spill proof rows budget");}incoming.insert(target,state.clone());}}
 }
 if !incoming.is_empty(){return Err("unprocessed spill edges");}Ok(Some(layout))
}

/// Only one natural lexical while loop is admitted. The old forward-only
/// verifier is unchanged for every acyclic method. The wire layout and slot
/// operations are unchanged; one new CFG shape receives its own bounded
/// must-initialization proof, also on decoded untrusted images.
fn prove_single_loop(
    len:usize, leaders:&[usize], event:&impl Fn(usize)->Option<Event>,
    edges:&impl Fn(usize)->[Option<usize>;2], header:usize, latch:usize,
)->Result<(),&'static str>{
    if len>MAX_IR_OPS||header==0||header>=latch||latch+1>=len||
        !matches!(edges(latch),[Some(n),None]|[None,Some(n)] if n==header){
        return Err("unsupported scalar spill loop shape");
    }
    let exit=latch+1;
    let mut exits=0usize;
    for pc in 0..len{
        let next=edges(pc);let inside=(header..=latch).contains(&pc);
        // No arbitrary entry, stale slot reuse across an outside predecessor,
        // early returns, multiple exits, self-loops, or nested/back-to-back latches.
        if inside&&next==[None,None]{return Err("unsupported scalar spill loop exit");}
        for n in next.into_iter().flatten(){
            let target_inside=(header..=latch).contains(&n);
            if target_inside&&!inside&&!(n==header&&pc+1==header){
                return Err("unsupported scalar spill loop entry");
            }
            if inside&&!target_inside{
                if n!=exit||pc==latch||
                    !next.into_iter().flatten().any(|other|other==pc+1&&other<=latch){
                    return Err("unsupported scalar spill loop exit");
                }
                exits=exits.checked_add(1).ok_or("spill loop exits overflow")?;
            }
        }
    }
    if exits!=1{return Err("unsupported scalar spill loop exit");}

    let mut incoming=vec![None::<BTreeSet<u32>>;leaders.len()];
    incoming[0]=Some(BTreeSet::new());
    let mut queued=vec![false;leaders.len()];queued[0]=true;
    let mut pending=VecDeque::from([0usize]);
    let(mut rows,mut work)=(0usize,0usize);
    let charge=|work:&mut usize,n:usize|->Result<(),&'static str>{
        *work=work.checked_add(n).ok_or("spill proof work overflow")?;
        if *work>PROOF_WORK{return Err("spill proof work budget");}Ok(())
    };
    // Each first arrival inserts a finite set; subsequent arrivals only
    // remove bits. Transfer store/clear is monotone. Check reads only after
    // convergence, not on an optimistic first predecessor.
    while let Some(i)=pending.pop_front(){
        queued[i]=false;
        let start=leaders[i];let end=leaders.get(i+1).copied().unwrap_or(len);
        let initial=incoming[i].as_ref().ok_or("missing scalar spill input")?;
        charge(&mut work,initial.len())?;
        let mut state=initial.clone();
        for pc in start..end{
            charge(&mut work,1)?;
            match event(pc){
                Some(Event::Store(s,_))=>{state.insert(s);}
                Some(Event::Clear(s,_))=>{state.remove(&s);}
                _=>{}
            }
        }
        for target in edges(end-1).into_iter().flatten(){
            let j=leaders.binary_search(&target).map_err(|_|"invalid scalar spill block edge")?;
            charge(&mut work,state.len())?;
            let changed=if let Some(old)=incoming[j].as_mut(){
                let prior=old.len();charge(&mut work,prior)?;
                old.retain(|s|state.contains(s));
                rows=rows.checked_sub(prior-old.len()).ok_or("spill proof accounting")?;
                old.len()!=prior
            }else{
                rows=rows.checked_add(state.len()).ok_or("spill proof row overflow")?;
                if rows>PROOF_ROWS{return Err("spill proof rows budget");}
                incoming[j]=Some(state.clone());true
            };
            if changed&&!queued[j]{queued[j]=true;pending.push_back(j);}
        }
    }
    for(i,&start)in leaders.iter().enumerate(){
        let end=leaders.get(i+1).copied().unwrap_or(len);
        let Some(mut state)=incoming[i].take()else{
            charge(&mut work,end-start)?;
            if(start..end).any(|pc|event(pc).is_some()){return Err("unreachable spill operation");}
            continue
        };
        for pc in start..end{
            charge(&mut work,1)?;
            match event(pc){
                Some(Event::Store(s,_))=>{state.insert(s);}
                Some(Event::Load(s,_))=>{if !state.contains(&s){return Err("uninitialized scalar spill load");}}
                Some(Event::Clear(s,_))=>{if !state.remove(&s){return Err("uninitialized scalar spill clear");}}
                None=>{}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod loop_tests{
    use super::*;
    // 0 initializes slot; 1 checks/uses it; 2 exits or enters the body;
    // 3 is a body step; 4 is the only latch; 5 is the exit.
    fn edge(pc:usize)->[Option<usize>;2]{match pc{
        0|1|3=>[None,Some(pc+1)],2=>[Some(5),Some(3)],4=>[Some(1),None],_=>[None,None]
    }}
    fn event(pc:usize)->Option<Event>{match pc{
        0=>Some(Event::Store(0,2)),1|3=>Some(Event::Load(0,2)),_=>None
    }}
    #[test]fn loop_must_initialize_on_entry_and_every_iteration(){
        assert_eq!(prove(6,event,edge),Ok(Some(vec![2])));
        assert!(prove(6,|pc|if pc==3{Some(Event::Clear(0,2))}else{event(pc)},edge).is_err());
        assert!(prove(6,|pc|if pc==0{None}else{event(pc)},edge).is_err());
        assert!(prove(6,event,|pc|if pc==0{[Some(2),None]}else{edge(pc)}).is_err());
        assert!(prove(6,event,|pc|if pc==3{[Some(1),Some(4)]}else{edge(pc)}).is_err());
        assert!(prove(6,event,|pc|if pc==3{[Some(5),None]}else{edge(pc)}).is_err());
    }
}
