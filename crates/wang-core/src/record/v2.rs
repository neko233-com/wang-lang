//! Portable WNGR2 value snapshots. No object IDs/alias reconstruction; a
//! repeated acyclic reference is encoded independently, while cycles fail.
use super::*;
use std::{collections::{BTreeSet,HashSet},rc::Rc};
use crate::hybrid::{abi::TypeHandle,image::{TypeKind,TypeRef},vm::LoadedLib};
const MAGIC2:&[u8]=b"WNGR\x02";
const META_PREFIX:&str="record2:";
const MAX_DEPTH:usize=16;
const MAX_SHAPE:usize=8;
const MAX_NODES:usize=4096;
const MAX_ITEMS:usize=4096;
#[derive(Clone,Debug,PartialEq,Eq)]
enum Shape{Scalar(RecordWire),Record(String),List(Box<Shape>),Map(Box<Shape>)}
impl Shape{
    fn text(&self)->String{match self{Self::Scalar(w)=>w.name().into(),Self::Record(id)=>format!("record:{id}"),Self::List(s)=>format!("list<{}>",s.text()),Self::Map(s)=>format!("map<string,{}>",s.text())}}
    fn parse(text:&str,depth:usize)->Option<Self>{
        if depth>MAX_SHAPE||text.len()>1024{return None;}
        if let Some(w)=RecordWire::from_name(text){return Some(Self::Scalar(w));}
        if let Some(id)=text.strip_prefix("record:"){return valid_id(id).then(||Self::Record(id.into()));}
        for (prefix,is_map) in [("list<",false),("map<string,",true)]{
            if let Some(inner)=text.strip_prefix(prefix).and_then(|s|s.strip_suffix('>')){let inner=Box::new(Self::parse(inner,depth+1)?);return Some(if is_map{Self::Map(inner)}else{Self::List(inner)});}
        }None
    }
    fn from_type(project:&CheckedProject,module:usize,ty:&Type,depth:usize)->Option<Self>{
        if depth>MAX_SHAPE{return None;}
        if let Some(w)=RecordWire::from_type(ty){return Some(Self::Scalar(w));}
        match ty{
            Type::Struct(key)=>{let def=project.structs.get(key)?;if def.module!=module||def.is_value||!def.type_params.is_empty()||def.generic_instance.is_some(){return None;}let schema=read_record(def).ok().flatten()?;Some(Self::Record(schema.id.into()))},
            Type::List(t)=>Some(Self::List(Box::new(Self::from_type(project,module,t,depth+1)?))),
            Type::Map(k,v) if **k==Type::Str=>Some(Self::Map(Box::new(Self::from_type(project,module,v,depth+1)?))),
            _=>None,
        }
    }
    fn target(&self)->Option<&str>{match self{Self::Record(id)=>Some(id),Self::List(v)|Self::Map(v)=>v.target(),_=>None}}
}
pub(crate) fn supported(ty:&Type,depth:usize)->bool{depth<=MAX_SHAPE&&(RecordWire::from_type(ty).is_some()||match ty{Type::Struct(_)=>true,Type::List(v)=>supported(v,depth+1),Type::Map(k,v) if **k==Type::Str=>supported(v,depth+1),_=>false})}
pub(crate) fn valid_field(project:&CheckedProject,module:usize,ty:&Type)->bool{Shape::from_type(project,module,ty,0).is_some()}
pub(crate) fn metadata_type(project:&CheckedProject,module:usize,ty:&Type)->String{
    if RecordWire::from_type(ty).is_some(){return ty.to_string();}
    Shape::from_type(project,module,ty,0).map(|s|format!("{META_PREFIX}{}",s.text())).unwrap_or_else(||ty.to_string())
}
pub(crate) fn is_metadata(ty:&str)->bool{ty.starts_with(META_PREFIX)}
pub(crate) fn feature(entries:&[crate::hybrid::container::WbcSchemaIdentity])->bool{entries.iter().any(|e|e.fields.iter().any(|f|f.ty.as_deref().is_some_and(is_metadata)))}
pub(crate) fn validate_metadata(entries:&[crate::hybrid::container::WbcSchemaIdentity])->Result<(),String>{
    use crate::stable_symbols::{schema_identity_id,field_identity_id};
    for entry in entries{
        for field in &entry.fields{
            let Some(text)=field.ty.as_deref().and_then(|ty|ty.strip_prefix(META_PREFIX))else{continue;};
            let shape=Shape::parse(text,0).filter(|s|!matches!(s,Shape::Scalar(_))&&s.text()==text).ok_or("invalid WNGR2 descriptor")?;
            if entry.kind!="record"||entry.schema_id!=schema_identity_id(&entry.package_namespace,"record",&entry.declared_id)||entry.fields.iter().chain(&entry.reserved).any(|f|f.field_id!=field_identity_id(&entry.schema_id,f.declared_id)){return Err("invalid WNGR2 stable schema/field identity".into());}
            if let Some(id)=shape.target(){let mut matches=entries.iter().filter(|child|child.kind=="record"&&child.declared_id==id&&child.package_namespace==entry.package_namespace&&child.module==entry.module);let child=matches.next().ok_or("missing same-module WNGR2 record target")?;if matches.next().is_some()||child.schema_id!=schema_identity_id(&child.package_namespace,"record",&child.declared_id)||child.fields.iter().chain(&child.reserved).any(|f|f.field_id!=field_identity_id(&child.schema_id,f.declared_id)){return Err("ambiguous or noncanonical WNGR2 target".into());}}
        }
    }Ok(())
}
pub(crate) fn is_wire(bytes:&[u8])->bool{bytes.starts_with(MAGIC2)}
pub(crate) fn schema_v2(schema:&Schema<'_>)->bool{schema.fields.values().any(|f|RecordWire::from_type(f.ty).is_none())}
#[derive(Clone)]
struct FieldDef{name:String,shape:Shape}
#[derive(Clone)]
struct Def{version:u32,key:String,name:String,fields:BTreeMap<u32,FieldDef>,reserved:BTreeSet<u32>,pins:BTreeMap<u32,RecordWire>,handle:Option<TypeHandle>}
impl Def{fn v2(&self)->bool{self.fields.values().any(|f|!matches!(f.shape,Shape::Scalar(_)))}}
struct Catalog{defs:BTreeMap<String,Def>}
impl Catalog{
    fn get(&self,id:&str)->Result<&Def,String>{self.defs.get(id).ok_or_else(||format!("record schema `{id}` is not installed"))}
    fn source(project:&CheckedProject,root:&str)->Result<Self,String>{
        fn visit(project:&CheckedProject,id:&str,defs:&mut BTreeMap<String,Def>,depth:usize)->Result<(),String>{
            if defs.contains_key(id){return Ok(());}
            if depth>MAX_DEPTH||defs.len()>=MAX_NODES{return Err("record schema graph exceeds limit".into());}
            let (class,schema)=select(project,id)?;
            let mut fields=BTreeMap::new();for (id,field) in &schema.fields{let shape=Shape::from_type(project,class.module,field.ty,0).ok_or("unsupported WNGR2 field type")?;fields.insert(*id,FieldDef{name:field.name.into(),shape});}
            let targets:Vec<_>=fields.values().filter_map(|f|f.shape.target().map(str::to_owned)).collect();
            defs.insert(id.into(),Def{version:schema.version,key:class.key.clone(),name:class.name.clone(),fields,reserved:schema.reserved.clone(),pins:schema.pinned_retired.clone(),handle:None});
            for child in targets{visit(project,&child,defs,depth+1)?;}Ok(())
        }let mut defs=BTreeMap::new();visit(project,root,&mut defs,0)?;Ok(Self{defs})
    }
    fn wbc(lib:&LoadedLib,root:&str)->Result<Self,String>{
        use crate::stable_symbols::{schema_identity_id,field_identity_id};
        fn identity<'a>(lib:&'a LoadedLib,id:&str)->Result<&'a crate::hybrid::container::WbcSchemaIdentity,String>{let mut candidates=lib.schema_identities().iter().filter(|e|e.kind=="record"&&e.declared_id==id);let entry=candidates.next().ok_or("missing WBC record identity")?;if candidates.next().is_some(){return Err("ambiguous WBC record identity".into());}Ok(entry)}
        fn class<'a>(lib:&'a LoadedLib,entry:&crate::hybrid::container::WbcSchemaIdentity)->Result<&'a crate::hybrid::image::TypeDef,String>{
            let mut candidates=lib.image().types.iter().filter(|ty|ty.kind==TypeKind::Class&&ty.name==entry.class);let def=candidates.next().ok_or("missing WBC record class")?;
            if candidates.next().is_some()||def.fields.len()!=entry.fields.len()||!lib.program().is_some_and(|p|p.modules.iter().filter(|m|m.name==entry.module).count()==1){return Err("ambiguous/incompatible WBC record class".into());}Ok(def)
        }
        fn visit(lib:&LoadedLib,id:&str,defs:&mut BTreeMap<String,Def>,depth:usize)->Result<(),String>{
            if defs.contains_key(id){return Ok(());}if depth>MAX_DEPTH||defs.len()>=MAX_NODES{return Err("record schema graph exceeds limit".into());}
            let entry=identity(lib,id)?;let def=class(lib,entry)?;
            if entry.schema_id!=schema_identity_id(&entry.package_namespace,"record",id)||entry.fields.len()>MAX_FIELDS{return Err("invalid WBC record identity".into());}
            let mut fields=BTreeMap::new();let mut names=BTreeSet::new();
            for field in &entry.fields{
                let name=field.name.as_deref().ok_or("missing WBC record field name")?;let text=field.ty.as_deref().ok_or("missing WBC record field type")?;
                let shape=if let Some(text)=text.strip_prefix(META_PREFIX){Shape::parse(text,0).ok_or("invalid WNGR2 descriptor")?}else{Shape::Scalar(Type::from_name(text).and_then(|ty|RecordWire::from_type(&ty)).ok_or("invalid scalar wire")?)};
                if let Some(target)=shape.target(){let child=identity(lib,target)?;if child.package_namespace!=entry.package_namespace||child.module!=entry.module{return Err("cross-module WNGR2 record target unsupported".into());}}
                let expected=match &shape{Shape::Scalar(w)=>crate::hybrid::build::scalar_of_type(w.ty()).ok_or("invalid scalar layout")?.0,Shape::Record(target)=>TypeRef::Ref(class(lib,identity(lib,target)?)?.id),Shape::List(_)|Shape::Map(_)=>TypeRef::Ref(TypeHandle(0))};
                if !names.insert(name)||field.field_id!=field_identity_id(&entry.schema_id,field.declared_id)||def.fields.iter().find(|f|f.name==name).is_none_or(|f|f.ty!=expected){return Err("invalid WBC record field identity or layout".into());}
                fields.insert(field.declared_id,FieldDef{name:name.into(),shape});
            }
            let mut reserved=BTreeSet::new();let mut pins=BTreeMap::new();for field in &entry.reserved{if field.field_id!=field_identity_id(&entry.schema_id,field.declared_id)||fields.contains_key(&field.declared_id)||!reserved.insert(field.declared_id){return Err("invalid record tombstone".into());}if let Some(wire)=&field.wire{pins.insert(field.declared_id,RecordWire::from_name(wire).ok_or("invalid retired scalar wire")?);}}
            let targets:Vec<_>=fields.values().filter_map(|f|f.shape.target().map(str::to_owned)).collect();
            defs.insert(id.into(),Def{version:entry.version,key:def.name.clone(),name:entry.class.clone(),fields,reserved,pins,handle:Some(def.id)});
            for child in targets{visit(lib,&child,defs,depth+1)?;}Ok(())
        }let mut defs=BTreeMap::new();visit(lib,root,&mut defs,0)?;Ok(Self{defs})
    }
}
#[derive(Clone)]
enum Node{Scalar(Value),Record(BTreeMap<u32,Node>),List(Vec<Node>),Map(Vec<(String,Node)>)}
#[derive(Default)]
struct Budget{nodes:usize,text_bytes:usize,active:HashSet<(u8,usize)>}
impl Budget{
    fn node(&mut self,depth:usize)->Result<(),String>{self.nodes+=1;if depth>MAX_DEPTH||self.nodes>MAX_NODES{return Err("record depth/node limit exceeded".into());}Ok(())}
    fn text(&mut self,len:usize)->Result<(),String>{self.text_bytes=self.text_bytes.checked_add(len).ok_or("record text overflow")?;if self.text_bytes>MAX_RECORD_BYTES{return Err("record exceeds byte limit".into());}Ok(())}
    fn enter(&mut self,key:(u8,usize))->Result<(),String>{if !self.active.insert(key){return Err("cyclic record value".into());}Ok(())}
}
fn normalize(w:RecordWire,v:&Value,wbc:bool)->Value{
    if wbc{match (w.ty(),v){(Type::Bool,Value::Int(word @ (0|1)))=>return Value::Bool(*word==1),(Type::UInt(bits),Value::Int(word))=>return Value::UInt(match bits{UIntTy::U32 if *word<0&&i32::try_from(*word).is_ok()=>*word as u32 as u64,_=>*word as u64}),_=>{}}}v.clone()
}
fn snapshot(cat:&Catalog,shape:&Shape,v:&Value,lib:Option<&LoadedLib>,budget:&mut Budget,depth:usize)->Result<Node,String>{
    budget.node(depth)?;
    match (shape,v){
        (Shape::Scalar(w),v)=>{if let Value::Str(s)=v{budget.text(s.len())?;}Ok(Node::Scalar(normalize(*w,v,lib.is_some())))},
        (Shape::Record(id),Value::Obj(cell))=>{
            let def=cat.get(id)?;let key=(0,Rc::as_ptr(cell) as usize);budget.enter(key)?;
            let obj=cell.try_borrow().map_err(|_|"record object borrowed")?;
            if obj.key!=def.key||obj.name!=def.name||obj.fields.len()!=def.fields.len()||cell.lease.is_some()||lib.zip(def.handle).is_some_and(|(lib,handle)|!lib.record_nominal_matches(cell,handle)){return Err("record object nominal identity or shape mismatch".into());}
            let mut out=BTreeMap::new();for (id,f) in &def.fields{let v=obj.get(&f.name).ok_or("missing initialized record field")?;out.insert(*id,snapshot(cat,&f.shape,v,lib,budget,depth+1)?);}budget.active.remove(&key);Ok(Node::Record(out))
        },
        (Shape::List(inner),Value::List(list))=>{let key=(1,Rc::as_ptr(list) as usize);budget.enter(key)?;let list=list.try_borrow().map_err(|_|"record list borrowed")?;if list.len()>MAX_ITEMS{return Err("record list item limit exceeded".into());}let mut out=Vec::with_capacity(list.len());for v in list.iter(){out.push(snapshot(cat,inner,v,lib,budget,depth+1)?);}budget.active.remove(&key);Ok(Node::List(out))},
        (Shape::Map(inner),Value::Map(map))=>{let key=(2,Rc::as_ptr(map) as usize);budget.enter(key)?;let map=map.try_borrow().map_err(|_|"record map borrowed")?;if map.len()>MAX_ITEMS{return Err("record map item limit exceeded".into());}let mut out=Vec::with_capacity(map.len());let mut seen=BTreeSet::new();for (k,v) in map.iter(){let Value::Str(k)=k else{return Err("record map key must be string".into());};budget.text(k.len())?;if !seen.insert(k.as_ref()){return Err("duplicate record map key".into());}out.push((k.to_string(),snapshot(cat,inner,v,lib,budget,depth+1)?));}out.sort_by(|a,b|a.0.cmp(&b.0));budget.active.remove(&key);Ok(Node::Map(out))},
        _=>Err("record value does not match the declared recursive type".into()),
    }
}
fn append(out:&mut Vec<u8>,bytes:&[u8])->Result<(),String>{if bytes.len()>MAX_RECORD_BYTES.saturating_sub(out.len()){return Err("record exceeds byte limit".into());}out.extend_from_slice(bytes);Ok(())}
fn frame(out:&mut Vec<u8>,bytes:&[u8])->Result<(),String>{append(out,&(bytes.len() as u32).to_le_bytes())?;append(out,bytes)}
fn encode(cat:&Catalog,shape:&Shape,node:&Node,out:&mut Vec<u8>,budget:&mut Budget,depth:usize)->Result<(),String>{
    budget.node(depth)?;
    match (shape,node){
        (Shape::Scalar(w),Node::Scalar(v))=>{let mut payload=Vec::new();encode_field(&mut payload,1,w.ty(),v)?;append(out,&payload[9..])},
        (Shape::Record(id),Node::Record(fields))=>{
            let def=cat.get(id)?;append(out,MAGIC2)?;append(out,&[id.len() as u8])?;append(out,id.as_bytes())?;append(out,&def.version.to_le_bytes())?;append(out,&(def.fields.len() as u16).to_le_bytes())?;
            for (id,field) in &def.fields{let node=fields.get(id).ok_or_else(||format!("missing required record field id {id}"))?;let desc=field.shape.text();let mut payload=Vec::new();encode(cat,&field.shape,node,&mut payload,budget,depth+1)?;append(out,&id.to_le_bytes())?;append(out,&(desc.len() as u16).to_le_bytes())?;append(out,desc.as_bytes())?;frame(out,&payload)?;}Ok(())
        },
        (Shape::List(inner),Node::List(values))=>{if values.len()>MAX_ITEMS{return Err("record list item limit exceeded".into());}append(out,&(values.len() as u32).to_le_bytes())?;for node in values{let mut b=Vec::new();encode(cat,inner,node,&mut b,budget,depth+1)?;frame(out,&b)?;}Ok(())},
        (Shape::Map(inner),Node::Map(values))=>{if values.len()>MAX_ITEMS{return Err("record map item limit exceeded".into());}append(out,&(values.len() as u32).to_le_bytes())?;let mut prior=None;for (k,node) in values{if prior.is_some_and(|p:&str|p>=k.as_str()){return Err("record map keys not canonical".into());}prior=Some(k.as_str());frame(out,k.as_bytes())?;let mut b=Vec::new();encode(cat,inner,node,&mut b,budget,depth+1)?;frame(out,&b)?;}Ok(())},
        _=>Err("record value node does not match descriptor".into()),
    }
}
fn read_frame<'a>(r:&mut Reader<'a>)->Result<&'a[u8],String>{let len=u32::from_le_bytes(r.fixed()?) as usize;r.take(len)}
fn decode(cat:&Catalog,shape:&Shape,bytes:&[u8],exact:bool,budget:&mut Budget,depth:usize)->Result<Node,String>{
    if bytes.len()>MAX_RECORD_BYTES{return Err("record exceeds byte limit".into());}budget.node(depth)?;
    if let Shape::Scalar(w)=shape{return Ok(Node::Scalar(decode_field(1,w.ty(),bytes)?));}
    let mut r=Reader(bytes);let result=match shape{
        Shape::Record(id)=>{let def=cat.get(id)?;if r.take(MAGIC2.len())?!=MAGIC2{return Err("unknown WNGR2 record format".into());}let [size]=r.fixed::<1>()?;if r.take(size.into())?!=id.as_bytes(){return Err("unexpected nested record schema id".into());}let version=u32::from_le_bytes(r.fixed()?);if version==0||version>def.version||exact&&version!=def.version{return Err("unsupported record writer version".into());}let count=u16::from_le_bytes(r.fixed()?) as usize;if count>MAX_FIELDS{return Err("record field count exceeds limit".into());}
            let mut prior=0;let mut fields=BTreeMap::new();for _ in 0..count{let id=u32::from_le_bytes(r.fixed()?);if id<=prior{return Err("record field ids must be positive unique and sorted".into());}prior=id;let len=u16::from_le_bytes(r.fixed()?) as usize;if len>1024{return Err("record descriptor too long".into());}let desc=std::str::from_utf8(r.take(len)?).map_err(|_|"invalid descriptor UTF8")?;let parsed=Shape::parse(desc,0).filter(|s|s.text()==desc).ok_or("invalid canonical record descriptor")?;let payload=read_frame(&mut r)?;
                if let Some(field)=def.fields.get(&id){if field.shape!=parsed{return Err("record field descriptor mismatch".into());}fields.insert(id,decode(cat,&parsed,payload,exact,budget,depth+1)?);}
                else if version<def.version&&def.reserved.contains(&id){let Shape::Scalar(w)=parsed else{return Err("complex retired record fields require explicit migration".into());};if def.pins.get(&id).is_some_and(|p|*p!=w){return Err("retired record wire mismatch".into());}decode(cat,&Shape::Scalar(w),payload,exact,budget,depth+1)?;}
                else{return Err("unknown or reserved record field id".into());}
            }if def.fields.keys().any(|id|!fields.contains_key(id)){return Err("missing required record field".into());}Node::Record(fields)
        },
        Shape::List(inner)=>{let count=u32::from_le_bytes(r.fixed()?) as usize;if count>MAX_ITEMS{return Err("record list item limit exceeded".into());}let mut values=Vec::with_capacity(count.min(64));for _ in 0..count{values.push(decode(cat,inner,read_frame(&mut r)?,exact,budget,depth+1)?);}Node::List(values)},
        Shape::Map(inner)=>{let count=u32::from_le_bytes(r.fixed()?) as usize;if count>MAX_ITEMS{return Err("record map item limit exceeded".into());}let mut values:Vec<(String,Node)>=Vec::with_capacity(count.min(64));for _ in 0..count{let key=std::str::from_utf8(read_frame(&mut r)?).map_err(|_|"invalid record map key UTF8")?;if values.last().is_some_and(|(prior,_)|prior.as_str()>=key){return Err("duplicate or noncanonical record map keys".into());}budget.text(key.len())?;values.push((key.into(),decode(cat,inner,read_frame(&mut r)?,exact,budget,depth+1)?));}Node::Map(values)},
        _=>unreachable!(),
    };if !r.0.is_empty(){return Err("trailing bytes in record payload".into());}Ok(result)
}
fn materialize(cat:&Catalog,shape:&Shape,node:Node,lib:Option<&LoadedLib>)->Result<Value,String>{match (shape,node){
    (Shape::Scalar(_),Node::Scalar(v))=>Ok(v),
    (Shape::Record(id),Node::Record(mut fields))=>{let def=cat.get(id)?;let values=def.fields.iter().map(|(id,f)|Ok((f.name.clone(),materialize(cat,&f.shape,fields.remove(id).ok_or("missing record node")?,lib)?))).collect::<Result<Vec<_>,String>>()?;if let Some(lib)=lib{lib.materialize_checked_record(def.handle.ok_or("missing exact WBC record TypeHandle")?,values)}else{Ok(Value::obj(Obj{key:def.key.clone(),name:def.name.clone(),fields:values}))}},
    (Shape::List(inner),Node::List(values))=>Ok(Value::list(values.into_iter().map(|v|materialize(cat,inner,v,lib)).collect::<Result<Vec<_>,_>>()?)),
    (Shape::Map(inner),Node::Map(values))=>Ok(Value::map(values.into_iter().map(|(k,v)|Ok((Value::str(&k),materialize(cat,inner,v,lib)?))).collect::<Result<Vec<_>,String>>()?)),
    _=>Err("invalid decoded record node".into()),
}}
fn snapshot_bytes(cat:&Catalog,id:&str,v:&Value,lib:Option<&LoadedLib>)->Result<Vec<u8>,String>{let shape=Shape::Record(id.into());let node=snapshot(cat,&shape,v,lib,&mut Budget::default(),0)?;let mut out=Vec::new();encode(cat,&shape,&node,&mut out,&mut Budget::default(),0)?;Ok(out)}
pub(crate) fn export_source(project:&CheckedProject,id:&str,v:&Value)->Result<Vec<u8>,String>{let cat=Catalog::source(project,id)?;snapshot_bytes(&cat,id,v,None)}
pub(crate) fn import_source(project:&CheckedProject,id:&str,bytes:&[u8])->Result<Value,String>{let cat=Catalog::source(project,id)?;if !cat.get(id)?.v2(){return Err("WNGR2 root schema must declare a composite field".into());}let shape=Shape::Record(id.into());materialize(&cat,&shape,decode(&cat,&shape,bytes,false,&mut Budget::default(),0)?,None)}
pub(crate) fn export_wbc(lib:&LoadedLib,id:&str,v:&Value)->Result<Vec<u8>,String>{let cat=Catalog::wbc(lib,id)?;snapshot_bytes(&cat,id,v,Some(lib))}
pub(crate) fn import_wbc(lib:&LoadedLib,id:&str,bytes:&[u8])->Result<Value,String>{let cat=Catalog::wbc(lib,id)?;if !cat.get(id)?.v2(){return Err("WNGR2 root schema must declare a composite field".into());}let shape=Shape::Record(id.into());materialize(&cat,&shape,decode(&cat,&shape,bytes,false,&mut Budget::default(),0)?,Some(lib))}

fn verify_catalog(old:&Catalog,new:&Catalog,root:&str,read_compatible:bool)->Result<(),String>{
    fn visit(old:&Catalog,new:&Catalog,id:&str,root:&str,read_compatible:bool,seen:&mut BTreeSet<String>)->Result<(),String>{
        if !seen.insert(id.into()){return Ok(());}let prior=old.get(id)?;let next=new.get(id)?;
        if next.version<prior.version{return Err("record schema version cannot downgrade".into());}
        for retired in &prior.reserved{if !next.reserved.contains(retired){return Err("record tombstone reused".into());}}
        for (id,wire) in &prior.pins{if next.pins.get(id)!=Some(wire){return Err("record retired wire changed".into());}}
        for (field_id,field) in &prior.fields{
            if let Some(after)=next.fields.get(field_id){if field.shape!=after.shape{return Err(format!("record field id {field_id} changed descriptor"));}if let Some(child)=field.shape.target(){visit(old,new,child,root,read_compatible,seen)?;}}
            else{let Shape::Scalar(wire)=field.shape else{return Err("complex retired record fields require explicit migration".into());};if !next.reserved.contains(field_id)||next.pins.get(field_id).is_some_and(|pin|*pin!=wire){return Err("removed scalar record field must become reserved with correct wire".into());}}
        }
        for (id,wire) in &next.pins{if !prior.pins.contains_key(id)&&prior.fields.get(id).is_none_or(|f|f.shape!=Shape::Scalar(*wire)){return Err("new retired pin requires exact prior active scalar".into());}}
        let adds=next.fields.keys().any(|field|!prior.fields.contains_key(field));
        if adds&&(read_compatible||id!=root){return Err("added nested required field needs explicit per-value migration".into());}
        if next.version==prior.version&&(next.fields.len()!=prior.fields.len()||next.reserved!=prior.reserved||next.pins!=prior.pins){return Err("record shape changed without increasing its version".into());}
        Ok(())
    }
    if !old.get(root)?.v2()||!new.get(root)?.v2(){return Err("WNGR1/WNGR2 root format transition requires an explicit conversion".into());}
    visit(old,new,root,root,read_compatible,&mut BTreeSet::new())
}
pub(crate) fn verify(old:&CheckedProject,new:&CheckedProject,id:&str,read_compatible:bool)->Result<(),String>{
    verify_catalog(&Catalog::source(old,id)?,&Catalog::source(new,id)?,id,read_compatible)
}
pub(crate) fn migrate(old:&CheckedProject,new:&CheckedProject,id:&str,input:&[u8],seed:Option<&[u8]>)->Result<Vec<u8>,String>{
    let old=Catalog::source(old,id)?;let new=Catalog::source(new,id)?;verify_catalog(&old,&new,id,false)?;
    let prior=old.get(id)?;let next=new.get(id)?;
    if prior.version.checked_add(1)!=Some(next.version){return Err("record migration requires adjacent increasing schema versions".into());}
    let adds=next.fields.keys().any(|f|!prior.fields.contains_key(f));
    if adds!=seed.is_some(){return Err(if adds{"new required fields need an explicit fill seed"}else{"no new required field; omit fill seed"}.into());}
    let shape=Shape::Record(id.into());let Node::Record(mut saved)=decode(&old,&shape,input,true,&mut Budget::default(),0)? else{unreachable!()};
    if let Some(seed)=seed{let Node::Record(mut supplied)=decode(&new,&shape,seed,true,&mut Budget::default(),0)? else{unreachable!()};for field in next.fields.keys().filter(|id|!prior.fields.contains_key(id)){saved.insert(*field,supplied.remove(field).ok_or("missing seed field")?);}}
    let mut out=Vec::new();encode(&new,&shape,&Node::Record(saved),&mut out,&mut Budget::default(),0)?;Ok(out)
}
