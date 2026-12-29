//! Transactional acyclic @WangSchema object graph migration. The old graph
//! is never rewritten: completed detached nodes enter the alias memo only
//! after every retained child has passed exact schema/nominal checks.
use super::*;
mod collections;
use crate::hybrid::container::{WbcSchemaFieldIdentity,WbcSchemaIdentity};
use crate::hybrid::image::{TypeDef,TypeKind};
use crate::value::ObjectCell;

#[derive(Default)]
pub(super) struct Migration {
    objects:HashMap<usize,HostValue>,
    active:HashSet<usize>,
    roots:HashMap<usize,u64>,
    buffers:HashMap<(u8,usize),HostValue>,
    buffer_roots:HashMap<(u8,usize),u64>,
    collections:HashMap<(u8,usize),(String,HostValue)>,
    collection_active:HashSet<(u8,usize)>,
    collection_roots:HashMap<(u8,usize),u64>,
    nodes:usize,
    edges:usize,
}
pub(super) fn schema_type<'a>(lib:&'a LoadedLib,schema:&WbcSchemaIdentity,path:&str)->Result<&'a TypeDef,VmModuleError>{
    let handle=if let Some(map)=&lib.schema_type_map {map.handle(&schema.schema_id)}else{lib.symbols().type_by_name(&schema.class)};
    let Some(def)=handle.and_then(|id|lib.symbols().type_def(id))
        else {return Err(hot_schema_bad(format!("`{path}`: schema class missing or ambiguous in image")));};
    if def.kind!=TypeKind::Class || def.fields.len()!=schema.fields.len() {
        return Err(hot_schema_bad(format!("`{path}`: schema class is ambiguous or field metadata incomplete")));
    }
    Ok(def)
}
fn schema<'a>(lib:&'a LoadedLib,id:&str,path:&str)->Result<&'a WbcSchemaIdentity,VmModuleError>{
    let schemas=lib.schema_identities();
    schemas.binary_search_by(|s|s.schema_id.as_str().cmp(id)).ok()
        .and_then(|index|schemas.get(index)).filter(|s|s.kind=="hot")
        .ok_or_else(||hot_schema_bad(format!("`{path}`: missing exact nested target schema")))
}
impl LoadedLib{
    pub(crate) fn record_nominal_matches(&self,obj:&ObjectCell,handle:TypeHandle)->bool{
        obj.lease.is_none()&&obj.wbc_nominal.as_ref().is_some_and(|(namespace,id)|Arc::ptr_eq(namespace,&self.symbols().nominal_namespace)&&*id==handle.0)
    }
}
pub(super) fn validate_object(obj:&Rc<ObjectCell>,lib:&LoadedLib,def:&TypeDef,path:&str)->Result<(),VmModuleError>{
    if !lib.record_nominal_matches(obj,def.id) {return Err(hot_schema_bad(format!("`{path}`: stale, missing or wrong nominal schema object")));}
    Ok(())
}
fn field_type(lib:&LoadedLib,owner:&HashMap<&str,&crate::hybrid::image::FieldDef>,field:&WbcSchemaFieldIdentity,path:&str)->Result<TypeRef,VmModuleError>{
    let name=field.name.as_deref().ok_or_else(||hot_schema_bad(format!("`{path}`: missing schema field name")))?;
    let declared=field.ty.as_deref().ok_or_else(||hot_schema_bad(format!("`{path}`: missing schema field type")))?;
    let shape=crate::hot_schema::graph::parse(declared).ok_or_else(||hot_schema_bad(format!("`{path}`: invalid hot field descriptor")))?;
    let expected=if let crate::hot_schema::graph::Kind::Schema(id)=shape.kind{
        TypeRef::Ref(schema_type(lib,schema(lib,id,path)?,path)?.id)
    }else if crate::hot_schema::graph::collection_text(declared){
        TypeRef::Ref(TypeHandle(0))
    } else {match declared{
        "bool"=>TypeRef::Bool,
        "int8"=>TypeRef::I8,"int16"=>TypeRef::I16,"int32"=>TypeRef::I32,"int64"=>TypeRef::I64,
        "uint8"=>TypeRef::U8,"uint16"=>TypeRef::U16,"uint32"=>TypeRef::U32,"uint64"=>TypeRef::U64,
        "float32"=>TypeRef::F32,"float64"=>TypeRef::F64,
        "string"=>TypeRef::Ref(crate::hybrid::abi::STRING_TYPE_HANDLE),
        "byte[]"|"bytes"|"json"=>TypeRef::Ref(TypeHandle(0)),
        _=>return Err(hot_schema_bad(format!("`{path}`: unsupported hot field type {declared}"))),
    }};
    if owner.get(name).is_none_or(|field|field.ty!=expected){
        return Err(hot_schema_bad(format!("`{path}`: exact schema field type does not match image")));
    }
    Ok(expected)
}
fn buffer_key(value:&HostValue)->Option<(u8,usize)>{
    match value {
        HostValue::Bytes(v)=>Some((1,Rc::as_ptr(v) as usize)),
        HostValue::Json(v)=>Some((2,Rc::as_ptr(v) as usize)),
        _=>None,
    }
}
impl Migration{
    pub(super) fn root(&mut self,handles:&mut HostHandleTable,obj:&Rc<ObjectCell>,old:&LoadedLib,new:&LoadedLib,
        old_schema:&WbcSchemaIdentity,new_schema:&WbcSchemaIdentity,path:&str)->Result<BcValue,VmModuleError>{
        let copied=self.object(obj,old,new,old_schema,new_schema,path,0)?;
        let id=Rc::as_ptr(obj) as usize;
        if let Some(handle)=self.roots.get(&id){return Ok(BcValue::Ref(*handle));}
        let def=schema_type(new,new_schema,path)?;
        let handle=handles.insert(copied,def.id);
        self.roots.insert(id,handle);
        Ok(BcValue::Ref(handle))
    }
    pub(super) fn buffer_root(&mut self,handles:&mut HostHandleTable,old:&HostValue,new:&HostValue,path:&str)
        ->Result<Option<BcValue>,VmModuleError>{
        let Some(id)=buffer_key(old) else{return Ok(None);};
        if buffer_key(new).is_none_or(|target|target.0!=id.0){
            return Err(hot_schema_bad(format!("`{path}`: hot owned buffer type changed")));
        }
        if let Some(handle)=self.buffer_roots.get(&id){return Ok(Some(BcValue::Ref(*handle)));}
        let copied=self.buffer(old,id,path)?;
        let handle=handles.insert(copied,TypeHandle(0));
        self.buffer_roots.insert(id,handle);
        Ok(Some(BcValue::Ref(handle)))
    }
    fn buffer(&mut self,value:&HostValue,id:(u8,usize),path:&str)->Result<HostValue,VmModuleError>{
        if let Some(copy)=self.buffers.get(&id){return Ok(copy.clone());}
        let copy=match value{
            HostValue::Bytes(bytes)=>{
                let bytes=bytes.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot bytes")))?;
                let mut out=Vec::new();
                out.try_reserve_exact(bytes.len()).map_err(|_|hot_schema_bad(format!("`{path}`: hot bytes allocation refused")))?;
                out.extend_from_slice(&bytes);HostValue::bytes(out)
            }
            HostValue::Json(json)=>{
                let json=json.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot JSON")))?;
                HostValue::json(json.clone())
            }
            _=>return Err(hot_schema_bad(format!("`{path}`: expected owned hot buffer"))),
        };
        self.buffers.insert(id,copy.clone());Ok(copy)
    }
    fn graph_budget(&mut self,edges:usize,path:&str)->Result<(),VmModuleError>{
        self.nodes=self.nodes.checked_add(1).ok_or_else(||hot_schema_bad(format!("`{path}`: hot graph node overflow")))?;
        self.edges=self.edges.checked_add(edges).ok_or_else(||hot_schema_bad(format!("`{path}`: hot graph edge overflow")))?;
        if self.nodes>crate::hot_schema::MAX_SCHEMA_GRAPH_NODES||self.edges>crate::hot_schema::MAX_SCHEMA_GRAPH_EDGES{
            return Err(hot_schema_bad(format!("`{path}`: nested hot schema graph exceeds node or edge budget")));
        }
        Ok(())
    }
    fn copy_scalar(&mut self,value:&HostValue,declared:&str,path:&str)->Result<HostValue,VmModuleError>{
        if let Some(id)=buffer_key(value){
            if !matches!((declared,id.0),("bytes"|"byte[]",1)|("json",2)){
                return Err(hot_schema_bad(format!("`{path}`: wrong owned schema field type")));
            }
            return self.buffer(value,id,path);
        }
        if !matches!((declared,value),
            ("bool",HostValue::Bool(_)|HostValue::Int(0|1))
            |("int8"|"int16"|"int32"|"int64"|"uint8"|"uint16"|"uint32"|"uint64",HostValue::Int(_)|HostValue::UInt(_))
            |("float32"|"float64",HostValue::Float(_))|("string",HostValue::Str(_))){
            return Err(hot_schema_bad(format!("`{path}`: invalid scalar schema field value")));
        }
        Ok(value.clone())
    }
    fn object(&mut self,obj:&Rc<ObjectCell>,old:&LoadedLib,new:&LoadedLib,old_schema:&WbcSchemaIdentity,
        new_schema:&WbcSchemaIdentity,path:&str,depth:usize)->Result<HostValue,VmModuleError>{
        if depth>crate::hot_schema::MAX_SCHEMA_GRAPH_DEPTH || (depth==crate::hot_schema::MAX_SCHEMA_GRAPH_DEPTH && !new_schema.fields.is_empty()) {
            return Err(hot_schema_bad(format!("`{path}`: nested hot schema depth exceeds limit")));
        }
        if old_schema.schema_id!=new_schema.schema_id{
            return Err(hot_schema_bad(format!("`{path}`: nested schema identity changed")));
        }
        let old_def=schema_type(old,old_schema,path)?;
        let new_def=schema_type(new,new_schema,path)?;
        validate_object(obj,old,old_def,path)?;
        let id=Rc::as_ptr(obj) as usize;
        if let Some(copy)=self.objects.get(&id){return Ok(copy.clone());}
        if !self.active.insert(id) {return Err(hot_schema_bad(format!("`{path}`: cyclic nested hot schema graph")));}
        let result=(||{
            self.graph_budget(new_schema.fields.len(),path)?;
            let fields=obj.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot object")))?.clone();
            if fields.name!=old_schema.class||fields.fields.len()!=old_def.fields.len(){
                return Err(hot_schema_bad(format!("`{path}`: old schema object fields incomplete")));
            }
            let old_types:HashMap<_,_>=old_def.fields.iter().map(|f|(f.name.as_str(),f)).collect();
            let new_types:HashMap<_,_>=new_def.fields.iter().map(|f|(f.name.as_str(),f)).collect();
            let old_values:HashMap<_,_>=fields.fields.iter().map(|(name,value)|(name.as_str(),value)).collect();
            if old_types.len()!=old_def.fields.len()||new_types.len()!=new_def.fields.len()||old_values.len()!=fields.fields.len(){
                return Err(hot_schema_bad(format!("`{path}`: duplicate schema field name")));
            }
            let mut out=Vec::with_capacity(new_schema.fields.len());
            for field in &new_schema.fields {
                let name=field.name.as_deref().ok_or_else(||hot_schema_bad(format!("`{path}`: missing field name")))?;
                let field_path=format!("{path}.{name}");
                field_type(new,&new_types,field,&field_path)?;
                let declared=field.ty.as_deref().unwrap_or("");
                let value=if let Some(prior)=old_schema.fields.binary_search_by_key(&field.declared_id,|prior|prior.declared_id).ok().and_then(|index|old_schema.fields.get(index)){
                    field_type(old,&old_types,prior,&field_path)?;
                    if prior.ty!=field.ty{return Err(hot_schema_bad(format!("`{field_path}`: field type changed")));}
                    let prior_name=prior.name.as_deref().unwrap_or("");
                    let value=*old_values.get(prior_name).ok_or_else(||hot_schema_bad(format!("`{field_path}`: missing retained field")))?;
                    let shape=crate::hot_schema::graph::parse(declared)
                        .ok_or_else(||hot_schema_bad(format!("`{field_path}`: invalid typed graph field")))?;
                    self.copy_typed(value,&shape,old,new,&field_path,depth+1)?
                }else{
                    if declared.starts_with("schema:"){
                        return Err(hot_schema_bad(format!("`{field_path}`: added nested schema field requires explicit object default migration")));
                    }
                    if let Some(entry)=new.schema_defaults().iter().find(|entry|entry.schema_id==new_schema.schema_id&&entry.declared_id==field.declared_id){
                        wbc_schema_default_to_host(&entry.value,&field_path)?
                    }else if declared.starts_with("list<"){
                        HostValue::list(Vec::new())
                    }else if declared.starts_with("map<string,"){
                        HostValue::map(Vec::new())
                    }else{
                        wbc_schema_default(declared).ok_or_else(||hot_schema_bad(format!("`{field_path}`: no implicit default for {declared}")))?
                    }
                };
                out.push((name.to_string(),value));
            }
            Ok(HostValue::wbc_obj(crate::value::Obj{key:new_def.name.clone(),name:new_schema.class.clone(),fields:out},
                new.symbols().nominal_namespace.clone(),new_def.id.0))
        })();
        self.active.remove(&id);
        let value=result?;
        self.objects.insert(id,value.clone());Ok(value)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn cyclic_nominal_graph_rejects_before_provisional_node_publication(){
        use crate::{driver::build_project,manifest::Project,hybrid::build::build_lib2,wanglib::ArchiveTarget};
        use std::{fs,path::PathBuf};
        struct Scratch(PathBuf);
        impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let root=std::env::temp_dir().join(format!("wang-hot-cycle-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let scratch=Scratch(root);
        fs::create_dir(scratch.0.join("src")).unwrap();
        fs::write(scratch.0.join("wang.toml"),"[package]\nname='app'\nstable_id='cycle.test'\nversion='1.0.0'\nentry='src/Main.wang'\n").unwrap();
        fs::write(scratch.0.join("src/Main.wang"),r#"@WangSchema(id="cycle.node",version=1) class Node { @WangField(id=1) child:Node; } fn main(){}"#).unwrap();
        let project=Project::discover(&scratch.0).unwrap();
        let build=build_project(&project,None).unwrap();
        let (_,bytes,_)=build_lib2(&build,ArchiveTarget::Server).unwrap();
        let old=LoadedLib::decode(&bytes).unwrap();
        let new=LoadedLib::decode(&bytes).unwrap();
        let old_schema=old.schema_identities().iter().find(|s|s.declared_id=="cycle.node").unwrap();
        let new_schema=new.schema_identities().iter().find(|s|s.declared_id=="cycle.node").unwrap();
        let def=schema_type(&old,old_schema,"cycle").unwrap();
        let object=HostValue::wbc_obj(crate::value::Obj{key:"Node".into(),name:"Node".into(),fields:vec![]},
            old.symbols().nominal_namespace.clone(),def.id.0);
        let HostValue::Obj(rc)=&object else{unreachable!()};
        rc.borrow_mut().fields.push(("child".into(),object.clone()));
        let mut migration=Migration::default();
        let result=migration.object(rc,&old,&new,old_schema,new_schema,"node",0);
        // Test-only deliberate cycle; break it even if the gate fails.
        rc.borrow_mut().fields.clear();
        let error=format!("{:?}",result.unwrap_err());
        assert!(error.contains("cyclic nested hot schema graph"),"{error}");
        assert!(migration.objects.is_empty());
        assert!(migration.active.is_empty());
    }
}
