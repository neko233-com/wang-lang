//! Run the catalog's actual Wang suites, including tests absent from any hand-written main.
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use wang_core::{
    builtin_packages,
    hybrid::{build::build_wbc_executable, bytecode::drain_wbc_tasks, ExecutionContract},
    testing,
    wanglib::ArchiveTarget,
    BufferHost, Vm,
};

// This test binary runs a single suite serially. os.set_cwd and filesystem
// tests must stay inside its own directory even when a Wang assertion fails.
struct Sandbox {
    previous: PathBuf,
    path: PathBuf,
}

impl Sandbox {
    fn enter() -> Self {
        let previous = env::current_dir().unwrap();
        for id in 0.. {
            let path =
                env::temp_dir().join(format!("wang-builtin-wbc-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => {
                    env::set_current_dir(&path).unwrap();
                    return Self { previous, path };
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
        unreachable!()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        env::set_current_dir(&self.previous).unwrap();
        fs::remove_dir_all(&self.path).unwrap();
    }
}

fn run_suite(path: &Path, package: Option<&str>) -> Result<usize, String> {
    let mut build = testing::build_test(path, None)?;
    let program = Arc::make_mut(&mut build.program);
    let root = &program.modules[program.entry];
    if let Some(package) = package {
        if !root.package_imports.iter().any(|(name, _)| name == package) {
            return Err(format!("{} does not import {package}", path.display()));
        }
    }
    let cases = testing::discover_cases(program, None, |name, _, reason| {
        panic!("{}: {name}: {reason}", path.display())
    })?;
    let mut entries = BTreeSet::new();
    for case in cases.into_iter().filter(|case| case.skip_reason.is_none()) {
        assert_eq!(case.module, program.entry, "non-local test {}", case.name);
        assert!(entries.insert(case.name));
    }
    if entries.is_empty() {
        return Err("no runnable tests".into());
    }

    // Expose only in this in-memory test fixture. Keep the original checked
    // bodies, imports and calls; production visibility and sources are unchanged.
    for f in program.functions.values_mut() {
        if f.module == program.entry && entries.contains(&f.name) {
            f.is_pub = true;
        }
    }
    let target = ArchiveTarget::Server;
    let (lib, bytes, report) = build_wbc_executable(&build, target)?;
    ExecutionContract::for_wbc_build(&report, target)
        .require_strict_wbc()
        .map_err(|e| format!("{e}: {:?}", report.aot_only))?;

    let cwd = std::env::current_dir().unwrap();
    let mut errors = vec![];
    for name in &entries {
        let suffix = format!(".{name}");
        let mut exports = lib
            .image
            .exports
            .iter()
            .filter(|e| e.name.ends_with(&suffix));
        let entry = exports
            .next()
            .ok_or_else(|| format!("missing test export {name}"))?;
        assert!(exports.next().is_none(), "ambiguous test export {name}");
        let mut vm = Vm::new(BufferHost::new());
        vm.load_hybrid_module(&bytes).map_err(|e| e.message)?;
        let result = vm.call_hybrid_export(&entry.name, &[]);
        drain_wbc_tasks();
        std::env::set_current_dir(&cwd).unwrap();
        if let Err(error) = result {
            errors.push(format!("{name}: {}", error.message));
        }
    }
    if errors.is_empty() {
        Ok(entries.len())
    } else {
        Err(errors.join("\n"))
    }
}

fn check_catalog() {
    let _sandbox = Sandbox::enter();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../../../libraries/libraries.json")).unwrap();
    let mut names = BTreeSet::new();
    let mut direct = BTreeSet::new();
    let mut errors = vec![];
    let mut total = 0;
    for item in catalog["builtin_packages"].as_array().unwrap() {
        let name = item["name"].as_str().unwrap();
        assert!(names.insert(name), "duplicate package {name}");
        assert_eq!(item["status"], "implemented", "{name}");
        let path = root.join(item["tests"].as_str().unwrap());
        assert!(direct.insert(path.clone()), "duplicate suite {name}");
        match run_suite(&path, Some(name)) {
            Ok(n) => {
                println!("{name}: {n} WBC passed");
                total += n;
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    assert_eq!(names, builtin_packages::names().collect());
    if let Err(e) = run_suite(&root.join("tests/WbcNumericGuards.test.wang"), None) {
        errors.push(format!("WbcNumericGuards: {e}"));
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    println!("{} packages, {total} WBC passed", names.len());
}

#[test]
fn builtin_packages_run_all_direct_tests_in_wbc() {
    std::thread::Builder::new()
        .stack_size(testing::TEST_WORKER_STACK_BYTES)
        .spawn(check_catalog)
        .unwrap()
        .join()
        .unwrap();
}
