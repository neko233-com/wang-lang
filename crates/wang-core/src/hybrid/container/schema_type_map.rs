//! Required provenance for same-package cross-module hot graph nominal types.
//! The mapping is cross-checked against a qualified name in the image (and
//! its independently verified layout hash) and the program mirror, not merely
//! another printable class name in the schema section.
use super::*;
use crate::hybrid::{abi::TypeHandle,image::TypeKind};
use std::collections::BTreeSet;
const MARKER:&str="wang.hot-schema.type-map/1";
const PREFIX:&str="$wang.hot-schema/1:";

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SchemaTypeEntry {
    pub schema_id:String,
    pub module:u32,
    pub handle:TypeHandle,
    pub layout_hash:[u8;32],
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct SchemaTypeMap {
    pub namespace:String,
    pub modules:Vec<(u32,String)>,
    pub types:Vec<SchemaTypeEntry>,
}
pub(crate) fn qualified(schema_id:&str,module:&str,class:&str)->String{
    format!("{PREFIX}{schema_id}:{module}:{class}")
}
pub(crate) fn display(name:&str)->&str{
    if name.starts_with(PREFIX){name.rsplit_once(':').map_or(name,|(_,display)|display)}else{super::private_field_map::display(name)}
}
fn bad(message:&str)->Lib2Error{Lib2Error::InvalidSchemaIdentities(message.into())}
impl SchemaTypeMap {
    pub(crate) fn encode(&self)->Vec<u8>{
        let mut w=Writer::new();w.str(MARKER);w.str(&self.namespace);
        w.u32(self.modules.len() as u32);
        for (id,path) in &self.modules{w.u32(*id);w.str(path);}
        w.u32(self.types.len() as u32);
        for entry in &self.types{w.str(&entry.schema_id);w.u32(entry.module);w.u32(entry.handle.0);w.bytes(&entry.layout_hash);}
        w.buf
    }
    pub(crate) fn decode(bytes:&[u8])->Result<Self,Lib2Error>{
        let mut r=Reader::new(bytes);
        if r.str()?!=MARKER{return Err(bad("invalid nominal hot schema type map marker"));}
        let namespace=r.str()?;
        let count=r.u32()? as usize;
        if count==0||count>MAX_SCHEMA_IDENTITIES{return Err(bad("nominal schema module count exceeded"));}
        let mut modules=Vec::with_capacity(count.min(64));
        for _ in 0..count{modules.push((r.u32()?,r.str()?));}
        let count=r.u32()? as usize;
        if count==0||count>MAX_SCHEMA_IDENTITIES{return Err(bad("nominal schema type count exceeded"));}
        let mut types=Vec::with_capacity(count.min(64));
        for _ in 0..count{types.push(SchemaTypeEntry{schema_id:r.str()?,module:r.u32()?,handle:TypeHandle(r.u32()?),layout_hash:r.bytes()?.try_into().map_err(|_|bad("invalid nominal schema layout hash"))?});}
        if r.remaining()!=0{return Err(bad("trailing nominal schema type map bytes"));}
        Ok(Self{namespace,modules,types})
    }
    pub(crate) fn module_path(&self,id:u32)->Option<&str>{
        self.modules.binary_search_by_key(&id,|module|module.0).ok().map(|index|self.modules[index].1.as_str())
    }
    pub(crate) fn handle(&self,id:&str)->Option<TypeHandle>{
        self.types.binary_search_by(|entry|entry.schema_id.as_str().cmp(id)).ok().map(|index|self.types[index].handle)
    }
}
/// No old archive with an unqualified simple unique class is changed. Any
/// reserved image name or cross-module graph requires a validated map.
pub(crate) fn validate(map:Option<&SchemaTypeMap>,entries:&[WbcSchemaIdentity],roots:&[HotGraphGlobalEntry],program:Option<&WbcProgram>,image:&WangImage)->Result<(),Lib2Error>{
    let hot:Vec<_>=entries.iter().filter(|entry|entry.kind=="hot").collect();
    let cross_fields=hot.iter().any(|entry|entry.fields.iter().filter_map(|field|field.ty.as_deref()).filter_map(crate::hot_schema::graph::parse).any(|shape|shape.schema_id().is_some_and(|id|exact_graph_target(entries,id).is_some_and(|target|target.module!=entry.module))));
    let cross_roots=roots.iter().any(|root|crate::hot_schema::graph::parse(&root.ty).and_then(|shape|shape.schema_id().map(str::to_owned)).is_some_and(|id|exact_graph_target(entries,&id).is_some_and(|target|program.and_then(|p|p.globals.get(root.slot as usize)).and_then(|g|program.and_then(|p|p.modules.iter().find(|m|m.id==g.module))).is_some_and(|m|m.name!=target.module))));
    let qualified_count=image.types.iter().filter(|def|def.name.starts_with(PREFIX)).count();
    let Some(map)=map else{
        if qualified_count!=0||cross_fields||cross_roots{return Err(bad("required nominal hot schema type map missing"));}
        return Ok(());
    };
    if !crate::hot_schema::valid_id(&map.namespace)||map.types.is_empty()||map.types.len()!=hot.len()||map.types.len()!=qualified_count||map.types.len()>MAX_SCHEMA_IDENTITIES||map.modules.is_empty()||map.modules.len()>MAX_SCHEMA_IDENTITIES{
        return Err(bad("nominal hot schema type map coverage or namespace mismatch"));
    }
    validate_canonical_graph_ids(entries)?;
    let program=program.ok_or_else(||bad("nominal schema type map requires program metadata"))?;
    let mut path_set=BTreeSet::new();let mut last=None;
    for (id,path) in &map.modules{
        if last.is_some_and(|old|old>=*id)||path.len()>MAX_IDENTITY_TEXT_BYTES||path.is_empty()||!path_set.insert(path.as_str())||path.contains(['\\',':'])||path.split('/').any(|part|part.is_empty()||part=="."||part=="..")
            ||program.modules.iter().filter(|module|module.id==*id&&module.name==*path).count()!=1{
            return Err(bad("nominal schema module provenance mismatch"));
        }last=Some(*id);
    }
    let mut handles=BTreeSet::new();
    let mut prior=None;
    for entry in &map.types{
        if prior.is_some_and(|id:&str|id>=entry.schema_id.as_str())||!handles.insert(entry.handle.0){return Err(bad("nominal schema type identities/handles must be unique and sorted"));}
        prior=Some(entry.schema_id.as_str());
        let schema=exact_graph_target(entries,&entry.schema_id).ok_or_else(||bad("nominal schema type missing schema identity"))?;
        let path=map.module_path(entry.module).ok_or_else(||bad("nominal schema type module is missing"))?;
        if schema.package_namespace!=map.namespace||schema.module!=path{return Err(bad("nominal schema type package/module mismatch"));}
        let def=image.type_by_handle(entry.handle).ok_or_else(||bad("nominal schema type handle missing"))?;
        let expected_name=qualified(&schema.schema_id,path,&schema.class);
        if def.kind!=TypeKind::Class||def.generic_params!=0||def.name!=expected_name||def.fields.len()!=schema.fields.len()||def.layout_hash!=entry.layout_hash
            ||crate::hybrid::image::layout_hash(&def.name,def.kind,&def.layout,&def.fields)!=entry.layout_hash
            ||program.types.iter().filter(|ty|ty.id==entry.handle&&ty.mirror_ref==entry.handle.0&&ty.name==expected_name).count()!=1{
            return Err(bad("nominal schema image type/key/layout/program mirror mismatch"));
        }
    }
    Ok(())
}
