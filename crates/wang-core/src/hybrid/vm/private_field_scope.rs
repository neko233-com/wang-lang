//! VM-private module field authority. Runtime nominal identity is minted by
//! NewObj and retained in ObjectCell, not inferred from mutable slot names.
use super::{Arc, FieldHandle, HostValue, HybridHost, LoadedSymbols, TypeHandle, VmError};
use crate::hybrid::{container::private_field_map::{self,Scope},image::{TypeKind,WangImage}};
use std::collections::HashMap;

#[derive(Debug,Clone,Default)]
pub(super) struct PrivateFields {
    scopes:HashMap<TypeHandle,Scope>,
    fields:HashMap<FieldHandle,u32>,
    code_modules:HashMap<usize,u32>,
}
fn denied(message:&str)->VmError{VmError::Native(format!("E_PRIVATE_FIELD_SCOPE: {message}"))}
impl PrivateFields {
    pub(super) fn from_image(image:&WangImage)->Self{
        let scopes:HashMap<_,_>=image.types.iter().filter_map(|ty|
            private_field_map::parse(&ty.name).ok().flatten().map(|scope|(ty.id,scope))
        ).collect();
        if scopes.is_empty(){return Self::default();}
        let mut fields=HashMap::new();
        let mut fid=0u32;
        for ty in &image.types{
            if let Some(scope)=scopes.get(&ty.id){
                for index in &scope.fields{fields.insert(FieldHandle(fid+*index),scope.module);}
            }
            fid+=ty.fields.len() as u32;
        }
        let mut code_modules=HashMap::new();
        let synthetic_modules:HashMap<_,_>=image.types.iter().filter(|ty|ty.kind==TypeKind::Interface&&ty.fields.is_empty()).map(|ty|(ty.id,ty.name.as_str())).collect();
        let module_owners:HashMap<_,_>=scopes.values().filter_map(|scope|
            synthetic_modules.get(&TypeHandle(scope.module)).is_some_and(|path|*path==scope.path).then_some((TypeHandle(scope.module),scope.module))
        ).collect();
        for method in &image.methods{
            let Some(code)=method.code else{continue;};
            if let Some(scope)=scopes.get(&method.owner){
                code_modules.insert(code.method as usize,scope.module);
            }else if let Some(module)=module_owners.get(&method.owner){
                code_modules.insert(code.method as usize,*module);
            }
        }
        Self{scopes,fields,code_modules}
    }
    fn private_bearing(&self,ty:TypeHandle)->bool{
        self.scopes.get(&ty).is_some_and(|scope|!scope.fields.is_empty())
    }
    pub(super) fn check_constructor(&self,method:usize,ty:TypeHandle)->Result<(),VmError>{
        if let Some(scope)=self.scopes.get(&ty).filter(|scope|!scope.fields.is_empty()){
            if self.code_modules.get(&method)!=Some(&scope.module){return Err(denied("private-bearing class construction requires declaring module"));}
        }
        Ok(())
    }
    fn check_method_field(&self,method:usize,field:FieldHandle)->Result<(),VmError>{
        if let Some(module)=self.fields.get(&field){
            if self.code_modules.get(&method)!=Some(module){return Err(denied("private field access requires declaring module"));}
        }
        Ok(())
    }
    pub(super) fn cannot_reflect_construct(&self,target:&str)->bool{
        self.scopes.values().any(|scope|!scope.fields.is_empty()&&scope.display==target)
    }
    /// Reflected writes are public operations regardless of caller module.
    /// For a private-bearing nominal receiver, use verified private field
    /// positions/field names, never the dynamic table's guess.
    pub(super) fn check_reflected_write(&self,symbols:&LoadedSymbols,object:&crate::value::ObjectCell,field:&str)->Result<(),VmError>{
        let borrowed=object.try_borrow().map_err(|_|denied("receiver is borrowed"))?;
        let marked=private_field_map::parse(&borrowed.key).map_err(|_|denied("invalid private receiver provenance"))?;
        let tag=object.wbc_nominal.as_ref();
        let actual=tag.and_then(|(_,id)|self.scopes.get(&TypeHandle(*id))).filter(|scope|!scope.fields.is_empty());
        if actual.is_none()&&marked.as_ref().is_none_or(|scope|scope.fields.is_empty()){return Ok(());}
        let (namespace,id)=tag.ok_or_else(||denied("untagged private receiver"))?;
        if !Arc::ptr_eq(namespace,&symbols.nominal_namespace){return Err(denied("foreign private receiver"));}
        let scope=actual.ok_or_else(||denied("private receiver has no declared scope"))?;
        let def=symbols.type_def(TypeHandle(*id)).ok_or_else(||denied("missing private receiver definition"))?;
        if scope.fields.iter().any(|index|def.fields.get(*index as usize).is_some_and(|slot|slot.name==field)){
            return Err(denied("private field cannot be written reflectively"));
        }
        Ok(())
    }
}
impl HybridHost<'_> {
    pub(super) fn authorize_class_field(&self,method:usize,object:u64,field:FieldHandle)->Result<(),VmError>{
        let Some(symbols)=self.symbols else{return Ok(());};
        let Some((owner,_))=symbols.field_name(field) else{return Err(denied("unknown field"));};
        let private_owner=symbols.private_fields.private_bearing(*owner);
        let Some(HostValue::Obj(receiver))=self.handles.resolve(object) else{
            if private_owner{return Err(denied("private field requires exact class receiver"));}
            return Ok(());
        };
        let private_receiver=match receiver.wbc_nominal.as_ref(){
            // Common same-image public path does not borrow/parse/allocate.
            Some((namespace,id)) if Arc::ptr_eq(namespace,&symbols.nominal_namespace)=>
                symbols.private_fields.private_bearing(TypeHandle(*id)),
            _=>{
                let borrowed=receiver.try_borrow().map_err(|_|denied("receiver is borrowed"))?;
                if borrowed.key.starts_with(private_field_map::PREFIX){
                    private_field_map::parse(&borrowed.key).map_err(|_|denied("invalid private receiver provenance"))?.is_some_and(|scope|!scope.fields.is_empty())
                }else{false}
            },
        };
        if !private_owner&&!private_receiver{return Ok(());}
        let Some((namespace,id))=receiver.wbc_nominal.as_ref() else{return Err(denied("untagged private receiver"));};
        if !Arc::ptr_eq(namespace,&symbols.nominal_namespace)||TypeHandle(*id)!=*owner||!private_owner{
            return Err(denied("private class exact receiver owner or pinned image mismatch"));
        }
        symbols.private_fields.check_method_field(method,field)
    }
}
