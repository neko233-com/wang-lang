//! Stable Git tag selection for manifest dependencies with `require`.
//!
//! Discovery is read-only over the admitted Git transport; cache mutation and
//! rollback stay in the existing update transaction. No registry or release
//! approval store is consulted.
use super::{admitted_git_protocol, configure_transport_git, Dependency};
use std::process::Command;

fn component(raw: Option<&str>) -> Option<u64> {
    let text = raw?;
    (!text.is_empty() && text.len() <= 20 && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0')))
        .then(|| text.parse().ok())
        .flatten()
}

/// Canonical stable `major.minor.patch` with an optional leading `v` tag prefix.
pub(super) fn tag_version(tag: &str) -> Option<(u64, u64, u64)> {
    let body = tag.strip_prefix('v').unwrap_or(tag);
    let mut parts = body.split('.');
    let result = (component(parts.next())?, component(parts.next())?, component(parts.next())?);
    (parts.next().is_none()).then_some(result)
}

pub(super) fn tag_matches(requirement: &str, tag: &str) -> bool {
    if tag_version(tag).is_none() {
        return false;
    }
    let body = tag.strip_prefix('v').unwrap_or(tag);
    super::portable_release::range_plan::local_requirement_matches(requirement, body) == Some(true)
}

fn remote_tags(origin: &str, name: &str) -> Result<Vec<String>, String> {
    let protocol = admitted_git_protocol(origin)?;
    let mut git = Command::new("git");
    configure_transport_git(&mut git, protocol, Some(origin))?;
    let output = git
        .args(["ls-remote", "--tags", "--refs", origin])
        .output()
        .map_err(|e| format!("E_GIT_VERSION_QUERY: cannot run git for dependency {name}: {e}"))?;
    if !output.status.success() {
        return Err(format!("E_GIT_VERSION_QUERY: cannot list Git tags for dependency {name}"));
    }
    let text = std::str::from_utf8(&output.stdout)
        .map_err(|_| format!("E_GIT_VERSION_QUERY: non-UTF-8 Git tag advertisement for dependency {name}"))?;
    let mut tags = Vec::new();
    for line in text.lines() {
        let Some((oid, reference)) = line.split_once('\t') else {
            return Err(format!("E_GIT_VERSION_QUERY: malformed Git tag advertisement for dependency {name}"));
        };
        if oid.is_empty() || !super::is_commit_id(oid) {
            return Err(format!("E_GIT_VERSION_QUERY: invalid Git tag object for dependency {name}"));
        }
        let Some(tag) = reference.strip_prefix("refs/tags/") else { continue };
        if tag.ends_with("^{}") {
            continue;
        }
        if !super::valid_lock_ref_name(tag) {
            return Err(format!("E_GIT_VERSION_QUERY: unsafe Git tag name for dependency {name}"));
        }
        tags.push(tag.to_owned());
    }
    Ok(tags)
}

/// Select the highest stable tag satisfying `dep.require`.
pub(super) fn select_tag(name: &str, dep: &Dependency) -> Result<String, String> {
    let requirement = dep
        .require
        .as_deref()
        .ok_or_else(|| format!("E_GIT_VERSION_REQUIREMENT: dependency {name} has no stable requirement"))?;
    let origin = dep
        .git
        .as_deref()
        .ok_or_else(|| format!("E_GIT_VERSION_REQUIREMENT: dependency {name} has no Git origin"))?;
    let tags = remote_tags(origin, name)?;
    let mut matched: Vec<((u64, u64, u64), String)> = Vec::new();
    for tag in tags {
        let Some(version) = tag_version(&tag) else { continue };
        if !tag_matches(requirement, &tag) {
            continue;
        }
        matched.push((version, tag));
    }
    let Some(highest) = matched.iter().map(|(version, _)| *version).max() else {
        return Err(format!(
            "E_GIT_VERSION_NO_MATCH: no stable Git tag for dependency {name} satisfies requirement `{requirement}`"
        ));
    };
    let mut selected: Vec<String> = matched.into_iter()
        .filter(|(version, _)| *version == highest)
        .map(|(_, tag)| tag)
        .collect();
    selected.sort();
    selected.dedup();
    if selected.len() > 1 {
        let display = selected.join("`, `");
        return Err(format!(
            "E_GIT_VERSION_AMBIGUOUS: dependency {name} has multiple Git tags `{display}` for the selected version"
        ));
    }
    selected.pop().ok_or_else(|| format!(
        "E_GIT_VERSION_NO_MATCH: no stable Git tag for dependency {name} satisfies requirement `{requirement}`"
    ))
}

/// Check that a locked tag still satisfies the manifest requirement.
pub(super) fn locked_tag_matches(name: &str, requirement: &str, tag: &str) -> Result<(), String> {
    if tag_matches(requirement, tag) {
        Ok(())
    } else {
        Err(format!(
            "E_GIT_VERSION_REQUIREMENT: locked Git tag `{tag}` for dependency {name} does not satisfy requirement `{requirement}`; run wang get --update in the lock-owning package"
        ))
    }
}
