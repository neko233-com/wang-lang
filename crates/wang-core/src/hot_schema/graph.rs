//! Canonical typed hot graph edge descriptors. Only mutable List and
//! string-key Map are admitted; type IDs come from stable marked schemas.
use crate::{checker::CheckedProject,record::RecordWire,types::Type};
const MAX_SHAPE_DEPTH:usize=8;
#[derive(Clone,Debug)]
pub(crate) struct Shape<'a>{
    pub(crate) text:&'a str,
    pub(crate) kind:Kind<'a>,
}
#[derive(Clone,Debug)]
pub(crate) enum Kind<'a>{
    Scalar,
    Schema(&'a str),
    List(Box<Shape<'a>>),
    Map(Box<Shape<'a>>),
}
pub(crate) fn graph_text(text:&str)->bool{
    text.starts_with("schema:")||collection_text(text)
}
pub(crate) fn collection_text(text:&str)->bool{
    text.starts_with("list<")||text.starts_with("map<string,")
}
fn scalar_text(text:&str)->bool{
    matches!(text,"bool"|"int8"|"int16"|"int32"|"int64"|"uint8"|"uint16"|"uint32"|"uint64"|
        "float32"|"float64"|"string"|"byte[]"|"bytes"|"json")
}
pub(crate) fn parse(text:&str)->Option<Shape<'_>> { parse_at(text,0) }
fn parse_at(text:&str,depth:usize)->Option<Shape<'_>>{
    if depth>MAX_SHAPE_DEPTH||text.len()>4096{return None;}
    let kind=if let Some(id)=text.strip_prefix("schema:"){
        let hex=id.strip_prefix("wsch1:")?;
        if hex.len()!=64||!hex.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){return None;}
        Kind::Schema(id)
    }else if let Some(inner)=text.strip_prefix("list<").and_then(|s|s.strip_suffix('>')){
        Kind::List(Box::new(parse_at(inner,depth+1)?))
    }else if let Some(inner)=text.strip_prefix("map<string,").and_then(|s|s.strip_suffix('>')){
        Kind::Map(Box::new(parse_at(inner,depth+1)?))
    }else if scalar_text(text){Kind::Scalar}else{return None;};
    Some(Shape{text,kind})
}
impl Shape<'_>{
    pub(crate) fn schema_id(&self)->Option<&str>{
        match &self.kind{
            Kind::Schema(id)=>Some(id),
            Kind::List(inner)|Kind::Map(inner)=>inner.schema_id(),
            Kind::Scalar=>None,
        }
    }
}
pub(crate) fn collection(ty:&Type)->bool{
    matches!(ty,Type::List(_)|Type::Map(_, _))
}
pub(crate) fn supported(ty:&Type)->bool{supported_at(ty,0)}
fn supported_at(ty:&Type,depth:usize)->bool{
    if depth>MAX_SHAPE_DEPTH{return false;}
    match ty{
        Type::List(inner)=>supported_at(inner,depth+1),
        Type::Map(key,val) if **key==Type::Str=>supported_at(val,depth+1),
        Type::Bytes|Type::Json|Type::Struct(_)=>true,
        _=>RecordWire::from_type(ty).is_some(),
    }
}
pub(crate) fn target(ty:&Type)->Option<&str>{
    match ty{
        Type::Struct(key)=>Some(key),
        Type::List(inner)=>target(inner),
        Type::Map(key,val) if **key==Type::Str=>target(val),
        _=>None,
    }
}
pub(crate) fn valid_field(project:&CheckedProject,module:usize,ty:&Type)->bool{
    supported(ty)&&target(ty).is_none_or(|key|project.structs.get(key).is_some_and(|def|
        project.modules[def.module].package_root==project.modules[module].package_root&&!def.is_value&&def.type_params.is_empty()&&def.generic_instance.is_none()
            &&matches!(super::read(def),Ok(Some(_)))))
}
pub(crate) fn collection_feature(project:&CheckedProject)->bool{
    project.structs.values().any(|def|super::read(def).ok().flatten().is_some_and(|schema|
        schema.fields.values().any(|field|collection(field.ty))))
    ||project.globals.values().any(|g|g.hot&&collection(&g.ty)&&target(&g.ty).is_some()&&valid_field(project,g.module,&g.ty))
}

/// The WBC exact type map is needed when the old simple-name graph identity
/// cannot distinguish module ownership, including direct hot global roots.
pub(crate) fn type_map_feature(project:&CheckedProject)->bool{
    let cross=|module,ty:&Type|target(ty).and_then(|key|project.structs.get(key)).is_some_and(|def|def.module!=module&&valid_field(project,module,ty));
    let mut counts=std::collections::BTreeMap::new();
    for def in project.structs.values(){*counts.entry(def.name.as_str()).or_insert(0usize)+=1;}
    project.structs.values().any(|def|super::read(def).ok().flatten().is_some_and(|schema|
        counts.get(def.name.as_str()).copied().unwrap_or(0)>1||schema.fields.values().any(|field|cross(def.module,field.ty))))
        ||project.globals.values().any(|g|g.hot&&cross(g.module,&g.ty))
}
