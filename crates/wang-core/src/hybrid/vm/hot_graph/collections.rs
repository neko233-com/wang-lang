//! Exact typed List/Map graph edges share the object/buffer migration memo.
//! Backing identity is private; mixed cycles and contradictory descriptors
//! fail before a partially constructed node is exposed.
use super::*;
use crate::hot_schema::graph::{Kind,Shape};

fn collection_key(value:&HostValue)->Option<(u8,usize)>{
    match value{
        HostValue::List(values)=>Some((1,Rc::as_ptr(values) as usize)),
        HostValue::Map(values)=>Some((2,Rc::as_ptr(values) as usize)),
        _=>None,
    }
}
fn shape_tag(shape:&Shape<'_>)->Option<u8>{
    match &shape.kind{Kind::List(_)=>Some(1),Kind::Map(_)=>Some(2),_=>None}
}

impl Migration{
    pub(in super::super) fn collection_root(&mut self,handles:&mut HostHandleTable,value:&HostValue,candidate:&HostValue,
        shape:&Shape<'_>,old:&LoadedLib,new:&LoadedLib,path:&str)->Result<BcValue,VmModuleError>{
        let id=collection_key(value).ok_or_else(||hot_schema_bad(format!("`{path}`: old typed collection has wrong runtime tag")))?;
        if shape_tag(shape)!=Some(id.0)||collection_key(candidate).is_none_or(|key|key.0!=id.0){
            return Err(hot_schema_bad(format!("`{path}`: typed root collection descriptor/tag mismatch")));
        }
        let copy=self.collection(value,shape,old,new,path,0)?;
        if let Some(handle)=self.collection_roots.get(&id){return Ok(BcValue::Ref(*handle));}
        let handle=handles.insert(copy,TypeHandle(0));
        self.collection_roots.insert(id,handle);
        Ok(BcValue::Ref(handle))
    }
    pub(super) fn copy_typed(&mut self,value:&HostValue,shape:&Shape<'_>,old:&LoadedLib,new:&LoadedLib,
        path:&str,depth:usize)->Result<HostValue,VmModuleError>{
        if depth>crate::hot_schema::MAX_SCHEMA_GRAPH_DEPTH{
            return Err(hot_schema_bad(format!("`{path}`: typed hot graph depth exceeds limit")));
        }
        match &shape.kind{
            Kind::Scalar=>self.copy_scalar(value,shape.text,path),
            Kind::Schema(id)=>{
                let HostValue::Obj(child)=value else{return Err(hot_schema_bad(format!("`{path}`: nested field is not a schema object")));};
                self.object(child,old,new,schema(old,id,path)?,schema(new,id,path)?,path,depth)
            }
            Kind::List(_)|Kind::Map(_)=>self.collection(value,shape,old,new,path,depth),
        }
    }
    fn collection(&mut self,value:&HostValue,shape:&Shape<'_>,old:&LoadedLib,new:&LoadedLib,
        path:&str,depth:usize)->Result<HostValue,VmModuleError>{
        let id=collection_key(value).ok_or_else(||hot_schema_bad(format!("`{path}`: expected typed List or Map")))?;
        if shape_tag(shape)!=Some(id.0){return Err(hot_schema_bad(format!("`{path}`: wrong hot collection tag")));}
        if let Some((prior,copy))=self.collections.get(&id){
            if prior!=shape.text{return Err(hot_schema_bad(format!("`{path}`: shared collection has contradictory type descriptors")));}
            return Ok(copy.clone());
        }
        if !self.collection_active.insert(id){
            return Err(hot_schema_bad(format!("`{path}`: cyclic mixed hot collection graph")));
        }
        let result=(||{
            match (&shape.kind,value){
                (Kind::List(inner),HostValue::List(values))=>{
                    let values=values.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot list")))?;
                    self.graph_budget(values.len(),path)?;
                    let mut out=Vec::new();
                    out.try_reserve_exact(values.len()).map_err(|_|hot_schema_bad(format!("`{path}`: hot list allocation refused")))?;
                    for (index,value) in values.iter().enumerate(){
                        out.push(self.copy_typed(value,inner,old,new,&format!("{path}[{index}]"),depth+1)?);
                    }
                    Ok(HostValue::list(out))
                }
                (Kind::Map(inner),HostValue::Map(values))=>{
                    let values=values.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot map")))?;
                    let edges=values.len().checked_mul(2).ok_or_else(||hot_schema_bad(format!("`{path}`: hot map edge overflow")))?;
                    self.graph_budget(edges,path)?;
                    let mut out=Vec::new();
                    out.try_reserve_exact(values.len()).map_err(|_|hot_schema_bad(format!("`{path}`: hot map allocation refused")))?;
                    let mut keys=HashSet::new();
                    for (index,(key,value)) in values.iter().enumerate(){
                        let HostValue::Str(key)=key else{return Err(hot_schema_bad(format!("`{path}[{index}]`: hot Map key is not string")));};
                        if !keys.insert(key.clone()){return Err(hot_schema_bad(format!("`{path}[{index}]`: duplicate string key in hot Map")));}
                        let copy=self.copy_typed(value,inner,old,new,&format!("{path}[{index}].value"),depth+1)?;
                        out.push((HostValue::Str(key.clone()),copy));
                    }
                    Ok(HostValue::map(out))
                }
                _=>Err(hot_schema_bad(format!("`{path}`: invalid hot collection descriptor/value"))),
            }
        })();
        self.collection_active.remove(&id);
        let value=result?;
        self.collections.insert(id,(shape.text.to_owned(),value.clone()));
        Ok(value)
    }
}
