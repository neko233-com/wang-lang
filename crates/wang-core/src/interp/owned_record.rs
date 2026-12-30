//! Never put a strong pointer in a raw record. A read of a scalar member is
//! non-owning; a record copy or constructor obtains the new strong count here.
use super::*;
use crate::ir::{OwnedInput, OwnedProjection, Store};
use crate::value::OwnedRecord;

fn bound<'a>(
    scopes: &'a [HashMap<String, Value>],
    operand: &Expr,
    expected: ExprId,
    paired: bool,
) -> Option<&'a OwnedRecord> {
    let ExprKind::Ident(name) = &operand.kind else { return None };
    let Value::OwnedRecord(record) = scopes.iter().rev().find_map(|s| s.get(name))? else {
        return None;
    };
    (record.binding == expected && record.first.is_some() == paired).then_some(record)
}

pub(super) fn project(
    scopes: &[HashMap<String, Value>],
    base: &Expr,
    proof: OwnedProjection,
) -> Option<Value> {
    match proof {
        OwnedProjection::Tag(id) => Some(Value::UInt(u64::from(bound(scopes, base, id, false)?.tag))),
        OwnedProjection::BorrowArc(id) => Some(Value::Arc(bound(scopes, base, id, false)?.owner.clone())),
        OwnedProjection::PairArc { declaration, first } => {
            let record = bound(scopes, base, declaration, true)?;
            let member = if first { record.first.as_ref()? } else { &record.owner };
            Some(Value::Arc(Arc::clone(member)))
        }
    }
}

fn take_source_class_owner(slot:&mut Value,owner:&str)->Option<Value>{
    let Value::Obj(object)=slot else{return None;};
    if std::rc::Rc::strong_count(object)!=1||object.try_borrow().map_or(true,|v|v.key!=owner){return None;}
    // Preserve the lexical slot; remove would reveal a shadowed outer name.
    Some(std::mem::replace(slot,Value::Void))
}

#[cfg(test)]
#[test]
fn source_class_move_rejects_foreign_or_aliased_cells_without_mutation(){
    let mut slot=Value::obj(crate::value::Obj{key:"m0::Holder".into(),name:"Holder".into(),fields:vec![]});
    assert!(take_source_class_owner(&mut slot,"m1::Holder").is_none());
    let alias=slot.clone();
    assert!(take_source_class_owner(&mut slot,"m0::Holder").is_none());
    drop(alias);
    assert!(matches!(take_source_class_owner(&mut slot,"m0::Holder"),Some(Value::Obj(_))));
    assert!(matches!(slot,Value::Void));
    assert!(take_source_class_owner(&mut slot,"m0::Holder").is_none());
}

impl<H: Host> Vm<H> {
    pub(super) fn local_value(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        rhs: &Expr,
        store: Option<&Store>,
    ) -> Result<Value, RuntimeError> {
        if let Some(site)=self.project.as_ref().and_then(|p|p.typed_container_move(rhs.id)) {
            let invalid=||RuntimeError::new(module,rhs.span,"invalid checked typed container move").with_code("E_SOURCE_CLASS_COLLECTION_MOVE");
            if site.module!=module||site.assignment!=store.is_some()||!matches!(&rhs.kind,ExprKind::Ident(name) if name==&site.source){return Err(invalid());}
            let slot=scopes.iter_mut().rev().find_map(|scope|scope.get_mut(&site.source)).ok_or_else(invalid)?;
            if !matches!((&site.ty,&*slot),(Type::List(_),Value::List(_))|(Type::Map(_,_),Value::Map(_))){return Err(invalid());}
            return Ok(std::mem::replace(slot,Value::Void));
        }
        if store.is_none() {
            if let Some(site)=self.project.as_ref().and_then(|p|p.source_class_moves.by_expr.get(&rhs.id)) {
                let invalid=||RuntimeError::new(module,rhs.span,"invalid checked lexical class owner").with_code("E_SOURCE_CLASS_MOVE");
                if site.module!=module||!matches!(&rhs.kind,ExprKind::Ident(name) if name==&site.source){return Err(invalid());}
                let slot=scopes.iter_mut().rev().find_map(|scope|scope.get_mut(&site.source)).ok_or_else(invalid)?;
                return take_source_class_owner(slot,&site.owner).ok_or_else(invalid);
            }
        }
        let Some(project) = self.project.as_ref().filter(|p| p.owned_records.has_transfer(rhs.id))
        else { return self.eval(module, scopes, rhs) };
        let project = Arc::clone(project);
        let invalid = || RuntimeError::new(module, rhs.span, "invalid owning record transfer");
        let plan = crate::ir::owned_transfer(&project, rhs, store)
            .map_err(|e| RuntimeError::new(module, rhs.span, e))?
            .ok_or_else(invalid)?;
        let paired = plan.owns_first();
        if let Some(s) = store {
            bound(scopes, &s.target, plan.destination, paired).ok_or_else(invalid)?;
        }
        let (tag, first, owner) = match plan.input {
            OwnedInput::Copy { source } => {
                let other = bound(scopes, rhs, source, paired).ok_or_else(invalid)?;
                (other.tag, other.first.clone(), Arc::clone(&other.owner))
            }
            OwnedInput::New { tag, owner, .. } => {
                // Evaluate the tag first. No member is live on a failing edge.
                let Value::UInt(number) = self.eval(module, scopes, tag)? else {
                    return Err(invalid());
                };
                let number = u32::try_from(number).map_err(|_| invalid())?;
                // A lexical read clones the Arc; a producer yields an owned Arc.
                let Value::Arc(strong) = self.eval(module, scopes, owner)? else {
                    return Err(invalid());
                };
                (number, None, strong)
            }
            OwnedInput::Pair { owners, .. } => {
                // eval clones a stable lexical Arc or yields the fresh strong.
                // Hold the first in a Rust local, not in the destination: every
                // error while evaluating the second drops that prefix exactly once.
                let Value::Arc(first) = self.eval(module, scopes, owners[0])? else {
                    return Err(invalid());
                };
                let Value::Arc(second) = self.eval(module, scopes, owners[1])? else {
                    return Err(invalid());
                };
                (0, Some(first), second)
            }
        };
        Ok(Value::OwnedRecord(OwnedRecord { binding: plan.destination, tag, owner, first }))
    }
}
