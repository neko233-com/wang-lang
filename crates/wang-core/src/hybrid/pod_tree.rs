//! Verified compiler-private nested POD trees. No raw reference or erased ABI.
use super::{abi::TypeHandle,image::{WangImage,TypeDef,TypeKind,TypeRef,ImageError}};
use crate::layout::{LocalWideShape,checked_pod_tree_shape};
use std::collections::{HashMap,HashSet};
pub(crate) struct Shapes{
    pub(crate) all:HashMap<TypeHandle,LocalWideShape>,
    pub(crate) tree:HashSet<TypeHandle>,
}
pub(crate) fn shapes(image:&WangImage)->Result<Shapes,ImageError>{
    let defs=image.types.iter().map(|t|(t.id,t)).collect::<HashMap<_,_>>();
    let mut all=HashMap::new();let mut tree=HashSet::new();
    fn resolve(id:TypeHandle,defs:&HashMap<TypeHandle,&TypeDef>,all:&mut HashMap<TypeHandle,LocalWideShape>,tree:&mut HashSet<TypeHandle>,path:&mut Vec<TypeHandle>)->Option<LocalWideShape>{
        if path.len()>=16||path.contains(&id){return None;}
        // All recursive children must be marked even if their flat wide shape
        // was already independently validated before reaching this tree.
        if tree.contains(&id){return all.get(&id).copied();}
        let def=*defs.get(&id)?;
        if def.kind!=TypeKind::Struct||def.generic_params!=0||!def.interfaces.is_empty()||!def.layout.ref_offsets.is_empty(){return None;}
        path.push(id);
        let mut fields=Vec::new();let mut names=HashSet::new();
        for f in &def.fields{
            if !names.insert(f.name.as_str())||f.access!=super::image::FieldAccess::Legacy{return None;}
            let (width,align,child)=match f.ty{
                TypeRef::I32|TypeRef::U32|TypeRef::F32=>(4,4,None),
                TypeRef::I64|TypeRef::U64=>(8,8,None),
                TypeRef::Ref(child)=>{
                    let d=*defs.get(&child)?;let shape=resolve(child,defs,all,tree,path)?;
                    (d.layout.size_bytes,d.layout.align_bytes,Some(shape))
                }
                _=>return None
            };
            if f.size!=width{return None;}
            fields.push((f.offset,width,align,child));
        }
        path.pop();
        let shape=checked_pod_tree_shape(fields,def.layout.size_bytes,def.layout.align_bytes)?;
        tree.insert(id);all.insert(id,shape);Some(shape)
    }
    for def in &image.types{
        if def.kind!=TypeKind::Struct||def.layout.size_bytes<=16{continue;}
        if def.fields.iter().any(|field|matches!(field.ty,TypeRef::Ref(_))){
            resolve(def.id,&defs,&mut all,&mut tree,&mut Vec::new()).ok_or(ImageError::WideLocalRecordBoundary(def.id.0))?;
        }else{
            let shape=def.wide_local_mask().ok_or(ImageError::WideLocalRecordBoundary(def.id.0))?;
            all.insert(def.id,shape);
        }
    }
    Ok(Shapes{all,tree})
}
