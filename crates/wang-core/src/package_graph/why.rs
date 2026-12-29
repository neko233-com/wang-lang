//! Bounded read-only explanation from exactly the already checked local graph.
use super::{Graph, Issue, Module, Package};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_HOPS: usize = 64;
const MAX_INCOMING: usize = 64;

#[derive(Serialize)]
pub struct WhyReport {
    scope: &'static str,
    execution: &'static str,
    entry: String,
    target: PackageSite,
    nearest_module: String,
    route: Vec<WhyHop>,
    incoming_count: usize,
    omitted_incoming: usize,
    max_incoming: usize,
    incoming: Vec<WhyIncoming>,
}

#[derive(Serialize)]
struct PackageSite {
    id: String,
    root: String,
    name: Option<String>,
    version: Option<String>,
    lock_sha256: Option<String>,
}

#[derive(Serialize)]
struct ModuleSite {
    id: String,
    package_id: Option<String>,
    package_root: Option<String>,
    file: String,
}

#[derive(Serialize)]
struct WhyHop {
    from: ModuleSite,
    alias: String,
    to: ModuleSite,
}

#[derive(Serialize)]
struct WhyIncoming {
    from: ModuleSite,
    declared: String,
    to: ModuleSite,
}

fn valid_root(path: &str) -> bool {
    path == "." || (!path.is_empty() && path.len() <= 4096
        && !path.chars().any(|ch| ch.is_control() || matches!(ch, ':' | '\\'))
        && path.split('/').all(|part| !matches!(part, "" | "." | "..")))
}

fn site(module: &Module, packages: &BTreeMap<&str, &Package>) -> ModuleSite {
    ModuleSite {
        id: module.id.clone(), package_id: module.package.clone(),
        package_root: module.package.as_deref().and_then(|id| packages.get(id))
            .and_then(|package| package.root.clone()),
        file: module.file.clone(),
    }
}

impl Graph {
    /// Resolve one exact application-relative root, never a display-name
    /// guess. The graph's ephemeral IDs are meaningful only for this query.
    pub fn why_package(&self, root: &str, max_incoming: usize) -> Result<WhyReport, Vec<Issue>> {
        let err = |code, message| vec![Issue::plain(code, message)];
        if !valid_root(root) || max_incoming > MAX_INCOMING {
            return Err(err("E_PACKAGE_GRAPH_TARGET", "expected an exact application-relative package root and incoming limit 0..=64"));
        }
        let mut targets = self.packages.iter().filter(|package| package.root.as_deref() == Some(root));
        let target = targets.next().ok_or_else(|| err("E_PACKAGE_GRAPH_UNKNOWN_PACKAGE", "no selected checked package has that root"))?;
        if targets.next().is_some() {
            return Err(err("E_PACKAGE_GRAPH_AMBIGUOUS_PACKAGE", "more than one selected package has that root"));
        }
        let packages: BTreeMap<_, _> = self.packages.iter().map(|package| (package.id.as_str(), package)).collect();
        let modules: BTreeMap<_, _> = self.modules.iter().map(|module| (module.id.as_str(), module)).collect();
        let metadata = || vec![Issue::metadata()];
        if modules.len() != self.modules.len() || packages.len() != self.packages.len() { return Err(metadata()); }
        let entry = self.entry.as_str();
        if !modules.contains_key(entry) { return Err(metadata()); }

        // Breadth first search guarantees the shortest import-hop count.
        // Alias order (and target as a tiebreaker) makes equal routes stable.
        // Mark each module on enqueue so cycles cannot grow the queue.
        let mut queue = VecDeque::from([entry]);
        let mut prior: BTreeMap<&str, Option<(&str, &str)>> = BTreeMap::from([(entry, None)]);
        let mut found = None;
        while let Some(id) = queue.pop_front() {
            let module = modules[id];
            if module.package.as_deref() == Some(target.id.as_str()) {
                found = Some(id);
                break;
            }
            let mut imports: Vec<_> = module.imports.iter().collect();
            imports.sort_by(|left, right| (&left.alias, &left.target).cmp(&(&right.alias, &right.target)));
            for import in imports {
                let child = import.target.as_str();
                if !modules.contains_key(child) { return Err(metadata()); }
                if prior.contains_key(child) { continue; }
                prior.insert(child, Some((id, import.alias.as_str())));
                queue.push_back(child);
            }
        }
        let nearest = found.ok_or_else(|| err("E_PACKAGE_GRAPH_UNREACHABLE", "the selected package has no checked import route from the entry module"))?;
        let mut route = Vec::new();
        let mut child = nearest;
        while let Some((from, alias)) = prior.get(child).copied().flatten() {
            if route.len() == MAX_HOPS {
                return Err(err("E_PACKAGE_GRAPH_ROUTE_LIMIT", "shortest checked route exceeds 64 import hops"));
            }
            route.push(WhyHop { from: site(modules[from], &packages), alias: alias.to_owned(),
                to: site(modules[child], &packages) });
            child = from;
        }
        route.reverse();

        // Count all direct declared incoming edges from other packages, but
        // retain only the lexicographically first N. No duplicate full graph
        // or unbounded incoming list is added to the response.
        let mut count = 0usize;
        let mut incoming = BTreeSet::new();
        for edge in &self.package_edges {
            let from = modules.get(edge.from.as_str()).ok_or_else(metadata)?;
            let to = modules.get(edge.to.as_str()).ok_or_else(metadata)?;
            if to.package.as_deref() != Some(target.id.as_str()) || from.package == to.package { continue; }
            count += 1;
            if max_incoming != 0 {
                incoming.insert((edge.from.as_str(), edge.declared.as_str(), edge.to.as_str()));
                if incoming.len() > max_incoming { incoming.pop_last(); }
            }
        }
        let omitted_incoming = count.saturating_sub(incoming.len());
        let incoming = incoming.into_iter().map(|(from, declared, to)| WhyIncoming {
            from: site(modules[from], &packages), declared: declared.to_owned(), to: site(modules[to], &packages),
        }).collect();
        Ok(WhyReport {
            scope: "checked-local-import-graph", execution: "none", entry: self.entry.clone(),
            target: PackageSite { id: target.id.clone(), root: root.to_owned(), name: target.name.clone(),
                version: target.version.clone(), lock_sha256: target.lock_sha256.clone() },
            nearest_module: nearest.to_owned(), route, incoming_count: count,
            omitted_incoming, max_incoming, incoming,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package_graph::{Alias, Edge};

    fn package(id: &str, root: &str) -> Package {
        Package { id: id.into(), root: Some(root.into()), name: Some("test".into()),
            version: Some("1.0.0".into()), lock_sha256: None, declarations: None }
    }
    fn module(id: &str, package: &str, imports: &[(&str, &str)]) -> Module {
        Module { id: id.into(), package: Some(package.into()), kind: "local", file: format!("{id}.wang"),
            imports: imports.iter().map(|(alias, target)| Alias { alias: (*alias).into(), target: (*target).into() }).collect() }
    }

    #[test]
    fn why_cycle_terminates_and_unreachable_or_ambiguous_target_refuses() {
        let mut graph = Graph {
            entry: "m0".into(),
            packages: vec![package("p0", "."), package("p1", "Leaf"), package("p2", "Absent")],
            modules: vec![module("m0", "p0", &[("step", "m1")]),
                module("m1", "p0", &[("loop", "m0"), ("leaf", "m2")]),
                module("m2", "p1", &[]), module("m3", "p2", &[])],
            package_edges: vec![Edge { from: "m1".into(), declared: "leaf".into(), to: "m2".into() }],
        };
        let report = graph.why_package("Leaf", 1).unwrap_or_else(|_| panic!("cycle blocked route"));
        assert_eq!(report.route.len(), 2);
        assert_eq!(report.incoming_count, 1);
        let error = graph.why_package("Absent", 1).err().expect("unreachable must refuse");
        assert_eq!(error[0].code, "E_PACKAGE_GRAPH_UNREACHABLE");
        graph.packages.push(package("p3", "Leaf"));
        let error = graph.why_package("Leaf", 1).err().expect("ambiguity must refuse");
        assert_eq!(error[0].code, "E_PACKAGE_GRAPH_AMBIGUOUS_PACKAGE");
    }
}
