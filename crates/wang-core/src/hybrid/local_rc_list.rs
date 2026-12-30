//! Verify exact direct lexical local Rc list sites independently of source.
use super::{abi::TypeHandle,bytecode::{self,CodeUnit,Op,RegType},container::Lib2Error,image::{MethodFlags,TypeKind,TypeRef,WangImage},program::WbcProgram};
use std::collections::{BTreeMap,BTreeSet};
pub(super) fn bad()->Lib2Error{Lib2Error::InvalidSchemaIdentities("E_WBC_LOCAL_RC_LIST: invalid exact lexical owner plan".into())}
pub(super) fn builtin(id:u32)->bool{(bytecode::BUILTIN_LOCAL_RC_LIST_PUSH..=bytecode::BUILTIN_LOCAL_RC_LIST_SET).contains(&id)}
#[derive(Debug,Clone,Default)]pub(super) struct Plan{pub sites:BTreeMap<(usize,usize),TypeHandle>,pub marker:Option<Vec<u8>>}
#[derive(Clone,Copy,Debug)]enum Mark{Live(usize),Dead}
pub(super) fn plan(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Plan,Lib2Error>{
    let mut result=Plan::default();let mut rows=Vec::new();let mut work=0usize;
    let has_native=image.methods.iter().any(|m|m.flags.contains(MethodFlags::NATIVE));
    let types:BTreeMap<_,_>=image.types.iter().map(|t|(t.id,t)).collect();
    let mut defs:BTreeMap<usize,Option<_>>=BTreeMap::new();
    for m in &image.methods{if let Some(c)=m.code.filter(|c|c.unit==0){defs.entry(c.method as usize).and_modify(|e|*e=None).or_insert(Some(m));}}
    for (method,body) in code.methods.iter().enumerate(){
        if !body.code.iter().any(|i|i.op==Op::NewLocalRcList||i.op==Op::CallBuiltin&&builtin(i.imm)){continue;}
        let p=program.ok_or_else(bad)?;let m=defs.get(&method).and_then(|e|*e).ok_or_else(bad)?;
        let mirror=p.functions.get(m.handle.0 as usize).ok_or_else(bad)?;
        if m.flags.0!=MethodFlags::STATIC||m.name=="main"||mirror.id!=m.handle.0||mirror.name!=m.name||mirror.code_index as usize!=method||p.resumes.iter().any(|r|r.function==m.handle.0)||!body.handlers.is_empty()||body.code.len()>4096||body.code.is_empty(){return Err(bad());}
        if has_native{return Err(bad());}
        let regs=body.num_regs as usize;let mut marks=BTreeMap::<u8,Mark>::new();let mut live=BTreeSet::new();let mut created=0usize;
        let check=|r:u8|->Result<(),Lib2Error>{if r as usize>=regs{Err(bad())}else{Ok(())}};
        let window=|b:u8,c:u8|->Result<Vec<u8>,Lib2Error>{let end=(b as usize).checked_add(c as usize).ok_or_else(bad)?;if end>regs||end>256{return Err(bad());}Ok((b as usize..end).map(|r|r as u8).collect())};
        for (pc,i) in body.code.iter().copied().enumerate(){work+=1;if work>1_048_576{return Err(bad());}
            let mut writes=None;
            match i.op{
                Op::NewLocalRcList=>{
                    check(i.a)?;if i.b!=0||i.c!=0||created>=16{return Err(bad());}
                    let nominal=TypeHandle(i.imm);let ty=*types.get(&nominal).ok_or_else(bad)?;
                    if nominal.0==0||ty.kind!=TypeKind::Class||ty.generic_params!=0||!ty.interfaces.is_empty()||ty.fields.is_empty()||ty.fields.len()>16||!ty.layout.ref_offsets.is_empty()||!ty.fields.iter().all(|f|matches!(f.ty,TypeRef::Bool|TypeRef::I8|TypeRef::I16|TypeRef::I32|TypeRef::I64|TypeRef::U8|TypeRef::U16|TypeRef::U32|TypeRef::U64|TypeRef::F32|TypeRef::F64)){return Err(bad());}
                    if result.sites.insert((method,pc),nominal).is_some()||result.sites.len()>65536{return Err(bad());}
                    live.insert(pc);marks.insert(i.a,Mark::Live(pc));created+=1;
                    if rows.len()>=65536{return Err(bad());}rows.push((method,pc,i.op as u8,i.a,i.b,i.c,i.imm,nominal.0,pc,ty.layout_hash));
                }
                Op::Mov=>{check(i.a)?;check(i.b)?;if let Some(mark)=marks.get(&i.b).copied(){if matches!(mark,Mark::Dead){return Err(bad());}marks.insert(i.a,mark);}else{marks.remove(&i.a);}}
                Op::CallBuiltin if builtin(i.imm)=>{
                    let args=window(i.b,i.c)?;let sig=bytecode::builtin_sig(i.imm).ok_or_else(bad)?;if args.len()!=sig.params.len(){return Err(bad());}check(i.a)?;
                    let Some(Mark::Live(site))=args.first().and_then(|r|marks.get(r)).copied()else{return Err(bad());};
                    if !live.contains(&site)||args[1..].iter().any(|r|marks.contains_key(r)){return Err(bad());}
                    let nominal=*result.sites.get(&(method,site)).ok_or_else(bad)?;let ty=*types.get(&nominal).ok_or_else(bad)?;
                    if rows.len()>=65536{return Err(bad());}rows.push((method,pc,i.op as u8,i.a,i.b,i.c,i.imm,nominal.0,site,ty.layout_hash));
                    if i.imm==bytecode::BUILTIN_LOCAL_RC_LIST_RELEASE{live.remove(&site);for mark in marks.values_mut(){if matches!(mark,Mark::Live(s) if *s==site){*mark=Mark::Dead;}}}
                    writes=Some(i.a);
                }
                Op::Jmp|Op::Jz|Op::Jnz|Op::TaskLaunch|Op::TaskLaunchWith|Op::TaskLaunchAsync|Op::CallNative|Op::CallVirtual|Op::CallIndirect|Op::MakeFn|Op::MakeDelegate|Op::MakeScopedCallable|Op::CallDelegate|Op::CallScopedCallable|Op::Rethrow|Op::FinallyEnd|Op::Halt=>return Err(bad()),
                Op::Ret=>{if pc+1!=body.code.len()||!live.is_empty()||i.b==1&&marks.contains_key(&i.a){return Err(bad());}}
                Op::CallLocal=>{if window(i.b,i.c)?.iter().any(|r|marks.contains_key(r)){return Err(bad());}let target=code.methods.get(i.imm as usize).ok_or_else(bad)?;if target.sig.ret!=RegType::Void{writes=Some(i.a);}}
                Op::GetField=>{if marks.contains_key(&i.b){return Err(bad());}writes=Some(i.a);}
                Op::SetField=>{if marks.contains_key(&i.a)||marks.contains_key(&i.b){return Err(bad());}}
                _=>{let(reads,dst,definite)=super::class_lease::reads_and_write(i,regs,image).map_err(|_|bad())?;if reads.iter().any(|r|marks.contains_key(r))||!definite&&dst.is_some_and(|r|marks.contains_key(&r)){return Err(bad());}writes=dst;}
            }
            if let Some(r)=writes{check(r)?;marks.remove(&r);}
        }
        if created==0||!live.is_empty()||body.code.last().is_none_or(|i|i.op!=Op::Ret){return Err(bad());}
    }
    if !rows.is_empty(){let mut out=b"wang.local-rc-list/1".to_vec();out.extend_from_slice(&u32::try_from(rows.len()).map_err(|_|bad())?.to_le_bytes());for (m,pc,op,a,b,c,imm,nominal,origin,hash) in rows{out.extend_from_slice(&u32::try_from(m).map_err(|_|bad())?.to_le_bytes());out.extend_from_slice(&u32::try_from(pc).map_err(|_|bad())?.to_le_bytes());out.extend_from_slice(&[op,a,b,c]);out.extend_from_slice(&imm.to_le_bytes());out.extend_from_slice(&nominal.to_le_bytes());out.extend_from_slice(&u32::try_from(origin).map_err(|_|bad())?.to_le_bytes());out.extend_from_slice(&hash);}result.marker=Some(out);}
    Ok(result)
}
