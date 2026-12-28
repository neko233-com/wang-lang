//! Offline workflow preflight. Never pass YAML values to a command interpreter.
use serde_yaml::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(clap::Subcommand)]
pub(crate) enum Action {
    /// Inspect static jobs, dependencies and steps without running them.
    Check {
        /// A workflow file or a directory of workflow files.
        #[arg(default_value = ".github/workflows")]
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Run scripts/verify-kiri.ps1 from the trusted current repository at HEAD.
    Kiri {
        #[arg(long, value_parser = ["smoke", "stable"], default_value = "smoke")]
        scope: String,
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=16), default_value_t = 4)]
        jobs: u8,
    },
}

fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn inspect(doc: &Value) -> Result<Vec<String>, String> {
    let trigger = &doc["on"];
    if !(nonempty(trigger)
        || trigger
            .as_sequence()
            .is_some_and(|a| !a.is_empty() && a.iter().all(nonempty))
        || trigger.as_mapping().is_some_and(|m| !m.is_empty()))
    {
        return Err("missing or invalid on".into());
    }
    let jobs = doc["jobs"]
        .as_mapping()
        .filter(|m| !m.is_empty())
        .ok_or("expected jobs")?;
    let mut graph = BTreeMap::new();
    for (key, job) in jobs {
        let id = key
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("invalid job id")?;
        let fields = job
            .as_mapping()
            .ok_or_else(|| format!("invalid job {id}"))?;
        if fields.contains_key("uses") {
            if !nonempty(&job["uses"])
                || fields.contains_key("steps")
                || fields.contains_key("runs-on")
            {
                return Err(format!("{id}: invalid reusable job"));
            }
        } else {
            let runner = &job["runs-on"];
            if !(nonempty(runner)
                || runner
                    .as_sequence()
                    .is_some_and(|v| !v.is_empty() && v.iter().all(nonempty))
                || runner.as_mapping().is_some_and(|m| !m.is_empty()))
            {
                return Err(format!("{id}: expected runs-on"));
            }
            let steps = job["steps"]
                .as_sequence()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("{id}: expected steps"))?;
            let mut ids = BTreeSet::new();
            for (n, step) in steps.iter().enumerate() {
                let ok = step.as_mapping().is_some_and(|m| {
                    (m.contains_key("run") ^ m.contains_key("uses"))
                        && (nonempty(&step["run"]) || nonempty(&step["uses"]))
                        && (!m.contains_key("id")
                            || (nonempty(&step["id"]) && ids.insert(step["id"].as_str().unwrap())))
                });
                if !ok {
                    return Err(format!(
                        "{id}: invalid step {} (expected one run or uses and unique id)",
                        n + 1
                    ));
                }
            }
        }
        let deps = match &job["needs"] {
            Value::Null if !fields.contains_key("needs") => vec![],
            Value::String(s) => vec![s.as_str()],
            Value::Sequence(v) => v
                .iter()
                .map(|s| s.as_str().ok_or("invalid needs"))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(format!("{id}: invalid needs")),
        };
        graph.insert(id, deps);
    }
    // Kahn's algorithm keeps deep untrusted graphs off the call stack.
    let mut successors = BTreeMap::<&str, Vec<&str>>::new();
    let mut pending = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for (&id, deps) in &graph {
        if deps.is_empty() {
            ready.insert(id);
        }
        pending.insert(id, deps.len());
        for &dep in deps {
            if !graph.contains_key(dep) {
                return Err(format!("{id}: unknown dependency {dep}"));
            }
            successors.entry(dep).or_default().push(id);
        }
    }
    let mut order = Vec::new();
    while let Some(id) = ready.pop_first() {
        order.push(id.to_owned());
        for &next in successors.get(id).into_iter().flatten() {
            let left = pending.get_mut(next).unwrap();
            *left -= 1;
            if *left == 0 {
                ready.insert(next);
            }
        }
    }
    if order.len() != jobs.len() {
        return Err("cyclic job dependencies".into());
    }
    Ok(order)
}

fn files(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.is_dir() {
        return Ok(vec![path.to_owned()]);
    }
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if matches!(p.extension().and_then(|s| s.to_str()), Some("yml" | "yaml")) {
            paths.push(p);
        }
    }
    if paths.is_empty() {
        return Err("no workflows found".into());
    }
    paths.sort();
    Ok(paths)
}

fn read(path: &Path) -> Result<Vec<String>, String> {
    const LIMIT: u64 = 1024 * 1024;
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("expected ordinary workflow file".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT as usize {
        return Err("workflow exceeds 1 MiB".into());
    }
    let doc = serde_yaml::from_slice(&bytes)
        .map_err(|e| format!("invalid YAML at {:?}", e.location()))?;
    inspect(&doc)
}

pub(crate) fn run(action: Action) -> Result<(), String> {
    match action {
        Action::Check { path, json } => {
            let mut rows = vec![];
            let mut ok = true;
            for file in files(&path)? {
                let result = read(&file);
                ok &= result.is_ok();
                if !json {
                    match &result {
                        Ok(jobs) => {
                            println!("{}: {} jobs (static check)", file.display(), jobs.len())
                        }
                        Err(e) => eprintln!("{}: {e}", file.display()),
                    }
                }
                rows.push(serde_json::json!({"path":file,"jobs":result.as_ref().ok(),"error":result.err()}));
            }
            if json {
                println!(
                    "{}",
                    serde_json::json!({"format":"wang-actions-check/1","ok":ok,"workflows":rows})
                );
            }
            if !ok {
                return Err("workflow validation failed".into());
            }
            Ok(())
        }
        Action::Kiri { scope, jobs } => {
            let path = Path::new("scripts/verify-kiri.ps1");
            if !path.is_file() {
                return Err(
                    "run in a trusted Wang repository containing scripts/verify-kiri.ps1".into(),
                );
            }
            let status = Command::new("pwsh")
                .args(["-NoProfile", "-NonInteractive", "-File"])
                .arg(path)
                .args([
                    "-Commit",
                    "HEAD",
                    "-Scope",
                    &scope,
                    "-Jobs",
                    &jobs.to_string(),
                    "-Context",
                    "kiri",
                ])
                .status()
                .map_err(|e| format!("could not launch Kiri gate: {e}"))?;
            if !status.success() {
                return Err(format!("Kiri gate failed ({status})"));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(jobs: &str) -> Result<Vec<String>, String> {
        inspect(&serde_yaml::from_str(&format!("on: push\njobs:\n{jobs}")).unwrap())
    }
    #[test]
    fn static_order_and_rejections() {
        let base = "  build: {runs-on: ubuntu-latest, steps: [{run: 'exit 99'}]}";
        assert_eq!(
            check(&format!(
                "{base}\n  ship: {{uses: './.github/workflows/reuse.yml', needs: build}}"
            ))
            .unwrap(),
            ["build", "ship"]
        );
        for invalid in [
            "  a: {uses: x, needs: b}",
            "  a: {uses: x, needs: b}\n  b: {uses: y, needs: a}",
            "  a: {runs-on: linux, steps: [{run: hi, uses: x}]}",
            "  a: {runs-on: linux, steps: [{id: x, run: hi}, {id: x, uses: y}]}",
            "  a: {uses: x, steps: []}",
        ] {
            assert!(check(invalid).is_err());
        }
    }
}
