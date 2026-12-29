//! Private Windows held project lock check. The pure wire codec is not an
//! authority: both encode and compare require independent approved held tree.
use super::{activation_wire, ApprovedGitRelease, ProjectBindingPlan};
use crate::manifest::store::HeldModuleTree;
pub(crate) use activation_wire::ActivationLockRefusal;
pub(crate) const MAX_LOCK_BYTES: usize = activation_wire::MAX_LOCK_BYTES;

fn require_held_binding(
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<(), ActivationLockRefusal> {
    let pin = approved.pin();
    if plan.pin() != pin || tree.content_id().as_bytes() != pin.content_digest() {
        return Err(ActivationLockRefusal::ExactBinding);
    }
    Ok(())
}

pub(crate) fn encode_proposed(
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<String, ActivationLockRefusal> {
    require_held_binding(plan, approved, tree)?;
    activation_wire::encode(plan)
}

pub(crate) fn verify_existing(
    lock_bytes: &[u8], manifest_bytes: &[u8],
    plan: &ProjectBindingPlan, approved: &ApprovedGitRelease, tree: &HeldModuleTree<'_>,
) -> Result<(), ActivationLockRefusal> {
    let found = activation_wire::decode(lock_bytes, plan.contract())?;
    plan.verify_current(manifest_bytes, Some(lock_bytes))
        .map_err(|_| ActivationLockRefusal::StaleProject)?;
    require_held_binding(plan, approved, tree)?;
    if found != activation_wire::expected_row(plan) {
        return Err(ActivationLockRefusal::ExactBinding);
    }
    Ok(())
}
