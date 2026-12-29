//! Internal one-object Mac arm64 codegen experiment. Not a CLI/session or
//! cross-process cache. All externally linked products are fresh in this gate.
use super::*;
use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Weak,
    },
    time::Instant,
};
use wang_core::{
    driver::{LocalWbcReadset, SourceWatchSession},
    project::{LocalWorkspaceRoot, WbcGenerationPublisher},
};
const MAX_OBJECT: usize = 16 * 1024 * 1024;
const MAX_WHM: usize = 2 * 1024 * 1024;
const MAX_EVIDENCE: usize = 256 * 1024;

#[derive(PartialEq, Eq)]
struct ExactKey {
    digest: [u8; 32],
    triple: String,
    callconv: String,
    pointer_bits: u8,
    flags: Vec<(String, String)>,
    retained: BTreeMap<String, RetainedBy>,
}
struct Product {
    object: Vec<u8>,
    metadata: MetadataEvidence,
    whm: Vec<u8>,
}
struct Row {
    checked: Weak<CheckedProject>,
    key: ExactKey,
    product: Arc<Product>,
}
#[derive(Default)]
struct Memo {
    row: Option<Row>,
}
#[derive(Debug)]
struct Stats {
    admission_us: u128,
    codegen_us: u128,
    hit: bool,
}
impl Memo {
    fn get(
        &mut self,
        build: &Build,
        readset: &LocalWbcReadset,
        publisher: &WbcGenerationPublisher,
        reuse: bool,
    ) -> Result<(Arc<Product>, Stats), String> {
        let start = Instant::now();
        if !readset.matches_checked_build(build) || readset.verify_current(publisher).is_err() {
            return Err("exact current checked local source required".into());
        }
        // Deliberately narrow first experiment. Do not infer typed/plugin
        // or cross-target admission from an ordinary scalar program.
        if build.program.uses_source_derives()
            || build.program.is_hosted_source_only()
            || build.program.has_direct_value_struct_globals()
            || build.program.uses_typed_tasks()
            || !build.pruned_modules.is_empty()
        {
            return Err("ordinary local hosted scalar memo scope".into());
        }
        if !wang_core::ownership::check(&build.program).is_empty() {
            return Err("strict ownership check failed".into());
        }
        let compiler = AotCompiler::new(build, false, None, Vec::new(), false)?;
        if compiler.self_link_win64
            || compiler.has_typed_owner()
            || compiler.runtime.plugin.is_some()
            || compiler.root_plan.is_some()
            || compiler.test_mode
            || !compiler.pruned_modules.is_empty()
            || !compiler.pruned_names.is_empty()
            || !compiler.pruned_packages.is_empty()
        {
            return Err("ordinary local hosted scalar memo scope".into());
        }
        // Existing compiler creation re-runs declaration, reachability and
        // ordering proof; storage admissibility also runs on every lookup.
        compiler.check_register_storage()?;
        let isa = compiler.module.isa();
        let mut flags: Vec<_> = isa
            .flags()
            .iter()
            .chain(isa.isa_flags())
            .map(|f| (f.name.to_string(), f.to_string()))
            .collect();
        flags.sort_unstable();
        let key = ExactKey {
            digest: *readset.digest(),
            triple: isa.triple().to_string(),
            callconv: format!("{:?}", compiler.call_conv),
            pointer_bits: compiler.module.target_config().pointer_bits(),
            flags,
            retained: compiler.retained_by.clone(),
        };
        let checked = Arc::downgrade(&build.program);
        let admission_us = start.elapsed().as_micros();
        if reuse {
            if let Some(row) = self
                .row
                .as_ref()
                .filter(|row| row.checked.ptr_eq(&checked) && row.key == key)
            {
                return Ok((
                    row.product.clone(),
                    Stats {
                        admission_us,
                        codegen_us: 0,
                        hit: true,
                    },
                ));
            }
        }
        let start = Instant::now();
        let (object, metadata, whm) = compiler.compile()?;
        let codegen_us = start.elapsed().as_micros();
        if object.is_empty()
            || object.len() > MAX_OBJECT
            || whm.len() > MAX_WHM
            || serde_json::to_vec(&metadata)
                .map_err(|e| e.to_string())?
                .len()
                > MAX_EVIDENCE
        {
            return Err("local memo product exceeds experiment bound".into());
        }
        let product = Arc::new(Product {
            object,
            metadata,
            whm,
        });
        if reuse {
            self.row = Some(Row {
                checked,
                key,
                product: product.clone(),
            });
        }
        Ok((
            product,
            Stats {
                admission_us,
                codegen_us,
                hit: false,
            },
        ))
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn reserve() -> io::Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..16 {
            let path = Path::new("/private/tmp").join(format!(
                "wang-object-memo-proof-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("cannot reserve proof scratch"))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn fixture(root: &Path, delta: i64) {
    fs::write(
        root.join("Leaf.wang"),
        format!("pub fn Add(seed:int)->int{{return seed+{delta};}}"),
    )
    .unwrap();
}
fn equal(a: &Product, b: &Product) {
    assert_eq!(a.object, b.object);
    assert_eq!(a.whm, b.whm);
    assert_eq!(
        serde_json::to_vec(&a.metadata).unwrap(),
        serde_json::to_vec(&b.metadata).unwrap()
    );
}
fn link_and_run(
    scratch: &Scratch,
    product: &Product,
    label: &str,
    runtime: &NativeTestRuntime,
    expected: i64,
) -> u128 {
    let dir = scratch.0.join(label);
    fs::create_dir(&dir).unwrap();
    let obj = dir.join("program.o");
    let exe = dir.join("program");
    fs::write(&obj, &product.object).unwrap();
    assert!(
        runtime
            .macos
            .as_ref()
            .and_then(|s| s.objects(&Triple::host()))
            .is_some(),
        "verified process runtime still current"
    );
    let start = Instant::now();
    link_hosted(
        &obj,
        &exe,
        &dir,
        false,
        &Triple::host(),
        false,
        false,
        Some(runtime),
        WindowsSubsystem::Console,
    )
    .unwrap();
    let link_us = start.elapsed().as_micros();
    let output = Command::new(&exe).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        expected.to_string()
    );
    assert!(!dir.join(".wang-aot").exists());
    link_us
}
#[test]
#[ignore = "explicit same-compiler local Mac performance candidate; requires verified default Apple toolchain"]
fn actual_mac_immutable_checked_object_memo_and_fresh_links() {
    const COUNT: i64 = 128;
    let scratch = Scratch::reserve().unwrap();
    let root = LocalWorkspaceRoot::open(&scratch.0).unwrap();
    fs::write(
        root.path().join("wang.toml"),
        "[package]\nname='memo-proof'\nentry='Main.wang'\n",
    )
    .unwrap();
    let mut source = "import \"Leaf.wang\" as Leaf;\n".to_owned();
    for i in 0..COUNT {
        source.push_str(&format!("fn F{i:03}(seed:int)->int{{return seed+{i};}}\n"));
    }
    source.push_str("fn main(){var total:int=Leaf.Add(1);");
    for i in 0..COUNT {
        source.push_str(&format!("total+=F{i:03}(1);"));
    }
    source.push_str("Io.Println(ToString(total));}");
    assert!(source.len() < 16 * 1024);
    fs::write(root.path().join("Main.wang"), &source).unwrap();
    fixture(root.path(), 3);
    let publisher = WbcGenerationPublisher::new(&root, Path::new("unused")).unwrap();
    let mut checks = SourceWatchSession::local_only_with_body_replay();
    let build = checks
        .build_explicit_local_wbc_package(&root, None)
        .unwrap();
    let readset = checks.checked_local_wbc_snapshot(&root, &build).unwrap();
    // Separate verified C-object preparation cost and fresh linker from
    // codegen A/B, so a memo cannot appear faster by avoiding tool checks.
    let runtime = NativeTestRuntime::for_batch(8, 1);
    let prepare = Instant::now();
    assert!(
        runtime
            .macos
            .as_ref()
            .and_then(|s| s.objects(&Triple::host()))
            .is_some(),
        "exact default Apple C runtime required"
    );
    eprintln!(
        "memo C runtime prepare_us={}",
        prepare.elapsed().as_micros()
    );
    let mut memo = Memo::default();
    let (first, cold) = memo.get(&build, &readset, &publisher, true).unwrap();
    assert!(!cold.hit);
    assert!(!first.whm.is_empty());
    eprintln!(
        "memo product object={} whm={} metadata_json={}",
        first.object.len(),
        first.whm.len(),
        serde_json::to_vec(&first.metadata).unwrap().len()
    );
    let expected = COUNT * (COUNT - 1) / 2 + COUNT + 4;
    eprintln!(
        "memo cold admission_us={} codegen_us={} object_bytes={} link_us={}",
        cold.admission_us,
        cold.codegen_us,
        first.object.len(),
        link_and_run(&scratch, &first, "cold", &runtime, expected)
    );
    let mut fresh_times = Vec::new();
    let mut hit_times = Vec::new();
    // Paired alternating order, exact same graph and compiler executable.
    for i in 0..3 {
        let order = if i % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        };
        for reuse in order {
            let start = Instant::now();
            let (product, stats) = memo.get(&build, &readset, &publisher, reuse).unwrap();
            let total = start.elapsed().as_micros();
            assert_eq!(stats.hit, reuse);
            equal(&first, &product);
            if reuse {
                hit_times.push(total)
            } else {
                fresh_times.push(total)
            }
            let linked = link_and_run(
                &scratch,
                &product,
                &format!("pair-{i}-{reuse}"),
                &runtime,
                expected,
            );
            eprintln!("memo pair={i} reuse={reuse} admission_us={} codegen_us={} handler_us={total} link_us={linked}",stats.admission_us,stats.codegen_us);
        }
    }
    fixture(root.path(), 4);
    assert!(memo.get(&build, &readset, &publisher, true).is_err());
    let changed = checks
        .build_explicit_local_wbc_package(&root, None)
        .unwrap();
    let snapshot = checks.checked_local_wbc_snapshot(&root, &changed).unwrap();
    assert!(memo.get(&changed, &readset, &publisher, true).is_err());
    let (new, miss) = memo.get(&changed, &snapshot, &publisher, true).unwrap();
    assert!(!miss.hit);
    assert_ne!(first.object, new.object);
    let (fresh, _) = memo.get(&changed, &snapshot, &publisher, false).unwrap();
    equal(&new, &fresh);
    let (hit, stats) = memo.get(&changed, &snapshot, &publisher, true).unwrap();
    assert!(stats.hit);
    equal(&new, &hit);
    let linked = link_and_run(&scratch, &new, "changed", &runtime, expected + 1);
    eprintln!(
        "memo changed admission_us={} codegen_us={} link_us={linked}",
        miss.admission_us, miss.codegen_us
    );
    fs::write(
        root.path().join("Leaf.wang"),
        "pub fn Add(seed:string)->int{return 1;}",
    )
    .unwrap();
    assert!(checks
        .build_explicit_local_wbc_package(&root, None)
        .is_err());
    assert!(memo.get(&changed, &snapshot, &publisher, true).is_err());
    fresh_times.sort_unstable();
    hit_times.sort_unstable();
    eprintln!(
        "memo paired medians fresh_us={} hit_us={}",
        fresh_times[1], hit_times[1]
    );
}
