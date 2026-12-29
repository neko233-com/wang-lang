//! Pointer-free portable activation row codec. No held tree, account approval,
//! source load, sink or mutation authority lives in this module.
use super::{ConsumerAliasContract, ProjectBindingPlan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ActivationLockRefusal {
    Format,
    ExactBinding,
    StaleProject,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ActivationLock {
    version: u32,
    offline_module: ActivationRow,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ActivationRow {
    alias: String,
    origin: String,
    subdir: String,
    module: String,
    version: String,
    full_ref: String,
    raw_tag: String,
    peeled_commit: String,
    content_id: String,
    release_sha256: String,
}

pub(super) fn expected_row(plan: &ProjectBindingPlan) -> ActivationLock {
    let pin = plan.pin();
    let route = pin.route();
    ActivationLock {
        version: plan.contract().lock_version(),
        offline_module: ActivationRow {
            alias: plan.alias().to_owned(),
            origin: route.origin().as_str().to_owned(),
            subdir: route.subdir().to_owned(),
            module: route.module().to_owned(),
            version: route.version().to_owned(),
            full_ref: pin.full_ref().to_owned(),
            raw_tag: pin.raw_tag().to_owned(),
            peeled_commit: pin.commit().to_owned(),
            content_id: hex::encode(pin.content_digest()),
            release_sha256: hex::encode(pin.release_sha256()),
        },
    }
}

pub(super) const MAX_LOCK_BYTES: usize = 4 * 1024;

pub(super) fn encode(plan: &ProjectBindingPlan) -> Result<String, ActivationLockRefusal> {
    let text = toml::to_string_pretty(&expected_row(plan))
        .map_err(|_| ActivationLockRefusal::Format)?;
    if text.len() > MAX_LOCK_BYTES { return Err(ActivationLockRefusal::Format); }
    Ok(text)
}

pub(super) fn decode(bytes: &[u8], contract: ConsumerAliasContract) -> Result<ActivationLock, ActivationLockRefusal> {
    if bytes.is_empty() || bytes.len() > MAX_LOCK_BYTES { return Err(ActivationLockRefusal::Format); }
    let text = std::str::from_utf8(bytes).map_err(|_| ActivationLockRefusal::Format)?;
    let found: ActivationLock = toml::from_str(text).map_err(|_| ActivationLockRefusal::Format)?;
    // Earlier signed rows are immutable, not implicitly migrated or accepted.
    if found.version != contract.lock_version() || !contract.accepts(&found.offline_module.alias) {
        return Err(ActivationLockRefusal::Format);
    }
    Ok(found)
}
