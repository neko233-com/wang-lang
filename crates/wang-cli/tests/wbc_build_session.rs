#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(dead_code)]
mod support;

use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use wang_core::hybrid::{bytecode::Value as BcValue, vm::HybridRegistry};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        for leaf in ["candidate", "schema", "other"] {
            for n in 1..=8 {
                let dir = self.0.join(leaf).join(format!("generation-{n:04}"));
                if fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_dir()) {
                    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
                }
            }
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Session {
    child: Child,
    input: Option<ChildStdin>,
    lines: mpsc::Receiver<String>,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Session {
    fn open(root: &Path, leaf: &str) -> Self {Self::open_profile(root,leaf,None)}
    fn open_profile(root:&Path,leaf:&str,profile:Option<&str>)->Self{
        let mut command=Command::new(env!("CARGO_BIN_EXE_wang"));
        if let Some(profile)=profile{command.args(["build-lib",".","--session","--out",leaf,"--profile",profile]);}else{command.args(["build-lib",".","--session","--out",leaf]);}
        let mut child=command
            .current_dir(root)
            .env("WANG_HOME", root.join("home"))
            .env("GIT_ALLOW_PROTOCOL", "none")
            .env("WANG_WATCH_STATS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        let (send, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let mut line = String::new();
                match (&mut reader).take(65537).read_line(&mut line) {
                    Ok(0) => break,
                    Ok(n) if n <= 65536 && line.ends_with('\n') => {
                        if send.send(line).is_err() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        });
        Self {
            child,
            input,
            lines,
        }
    }
    fn request(&mut self, op: &str) -> Value {
        let input = self.input.as_mut().unwrap();
        writeln!(
            input,
            "{}",
            json!({"format":"wang-wbc-build-session/1","op":op})
        )
        .unwrap();
        input.flush().unwrap();
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(15))
            .expect("bounded session response");
        serde_json::from_str(&line).unwrap()
    }
    fn finish(mut self, status: i32) -> String {
        let mut input = self.input.take().unwrap();
        writeln!(
            input,
            "{}",
            json!({"format":"wang-wbc-build-session/1","op":"quit"})
        )
        .unwrap();
        drop(input);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(exit) = self.child.try_wait().unwrap() {
                assert_eq!(exit.code(), Some(status));
                break;
            }
            assert!(Instant::now() < deadline, "session did not quit");
            thread::sleep(Duration::from_millis(10));
        }
        let mut trace = String::new();
        self.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut trace)
            .unwrap();
        trace
    }
}
fn fixture(root: &Path) {
    fs::write(
        root.join("wang.toml"),
        "[package]\nname='local-session'\nentry='Lib.wang'\n",
    )
    .unwrap();
    fs::write(
        root.join("Lib.wang"),
        "import \"Leaf.wang\" as Leaf;\npub fn Probe(seed:int)->int { return Leaf.Value(seed); }\n",
    )
    .unwrap();
    leaf(root, 3);
}
fn leaf(root: &Path, value: i32) {
    fs::write(
        root.join("Leaf.wang"),
        format!("pub fn Value(seed:int)->int {{ return seed + {value}; }}\n"),
    )
    .unwrap();
}
fn check_ok(reply: &Value, reused: bool) {
    assert_eq!(reply["format"], "wang-wbc-build/1", "{reply}");
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["checked_reused"], reused, "{reply}");
    assert_eq!(reply["ownership_reused"], reused, "{reply}");
    assert_eq!(reply["checked"]["ownership"], "strict");
}
fn hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
fn artifact(root: &Path, reply: &Value, generation: u8, expected: i64) -> Vec<u8> {
    let dir = format!("candidate/generation-{generation:04}");
    assert_eq!(reply["artifact"]["generation"], dir);
    assert_eq!(reply["artifact"]["activated"], false);
    assert_eq!(reply["artifact"]["wbc_complete"], true);
    let image_path = format!("{dir}/program.wanglib");
    let pack_path = format!("{dir}/program.pack.json");
    assert_eq!(reply["artifact"]["image"]["path"], image_path);
    assert_eq!(reply["artifact"]["pack"]["path"], pack_path);
    let bytes = fs::read(root.join(image_path)).unwrap();
    let pack = fs::read(root.join(pack_path)).unwrap();
    assert_eq!(reply["artifact"]["image"]["sha256"], hash(&bytes));
    assert_eq!(reply["artifact"]["pack"]["sha256"], hash(&pack));
    assert_eq!(reply["artifact"]["image"]["bytes"], bytes.len());
    assert_eq!(reply["artifact"]["pack"]["bytes"], pack.len());
    let manifest: Value = serde_json::from_slice(&pack).unwrap();
    assert_eq!(manifest["image"]["sha256"], hash(&bytes));
    assert_eq!(manifest["execution"]["wbc_complete"], true);
    let mut registry = HybridRegistry::new();
    registry.load(&bytes).unwrap();
    let export = registry
        .export_names()
        .into_iter()
        .find(|name| name.ends_with(".Probe"))
        .unwrap();
    assert_eq!(
        registry.call_export(&export, &[BcValue::I64(1)]).unwrap(),
        BcValue::I64(expected)
    );
    bytes
}

fn cold_matches(root: &Path, reply: &Value, expected: &[u8]) {
    let output = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(root)
        .env("WANG_HOME", root.join("home"))
        .env("GIT_ALLOW_PROTOCOL", "none")
        .args(["build-lib", ".", "--out", "cold"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read(root.join("cold/local-session.wanglib")).unwrap(),
        expected
    );
    let announced = reply["artifact"]["pack"]["path"].as_str().unwrap();
    assert_eq!(
        fs::read(root.join("cold/local-session.pack.json")).unwrap(),
        fs::read(root.join(announced)).unwrap()
    );
}

#[test]
fn eight_frame_check_build_reuses_current_graph_and_atomically_announces_native_free_wbc() {
    let scratch = Scratch(support::exclusive_temp_dir("wbc-build-session"));
    fixture(&scratch.0);
    let root = &scratch.0;
    let mut session = Session::open(root, "candidate");
    let check = session.request("check");
    check_ok(&check, false);
    assert!(!root.join("candidate").exists());
    let generation = root.join("candidate/generation-0001");
    let observer = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if generation.exists() {
                assert!(generation.join("program.wanglib").is_file());
                assert!(generation.join("program.pack.json").is_file());
                return;
            }
            assert!(Instant::now() < deadline, "generation did not appear");
            thread::sleep(Duration::from_millis(1));
        }
    });
    let one = session.request("build");
    check_ok(&one, true);
    observer.join().unwrap();
    assert_eq!(one["checked_source_sha256"], check["checked_source_sha256"]);
    let first = artifact(root, &one, 1, 4);
    cold_matches(root, &one, &first);
    let two = session.request("build");
    check_ok(&two, true);
    assert_eq!(artifact(root, &two, 2, 4), first);
    leaf(root, 4);
    let changed = session.request("check");
    check_ok(&changed, false);
    assert_ne!(
        changed["checked_source_sha256"],
        check["checked_source_sha256"]
    );
    let three = session.request("build");
    check_ok(&three, true);
    assert_eq!(
        three["checked_source_sha256"],
        changed["checked_source_sha256"]
    );
    let new_image = artifact(root, &three, 3, 5);
    assert_ne!(new_image, first);
    cold_matches(root, &three, &new_image);
    fs::write(
        root.join("Leaf.wang"),
        "pub fn Value(seed:int)->int { return \"bad\"; }",
    )
    .unwrap();
    let failed = session.request("build");
    assert_eq!(failed["ok"], false, "{failed}");
    assert_eq!(failed["code"], "E_WBC_BUILD_SESSION_CHECK");
    assert!(!root.join("candidate/generation-0004").exists());
    assert_eq!(artifact(root, &one, 1, 4), first);
    leaf(root, 5);
    let recovered = session.request("build");
    check_ok(&recovered, false);
    artifact(root, &recovered, 4, 6);
    // Exact raw manifest bytes, not merely identical parsed semantic policy.
    let manifest = root.join("wang.toml");
    let mut file = fs::OpenOptions::new().append(true).open(manifest).unwrap();
    writeln!(file, "# new receipt").unwrap();
    drop(file);
    let manifest_changed = session.request("check");
    check_ok(&manifest_changed, false);
    assert_ne!(
        manifest_changed["checked_source_sha256"],
        recovered["checked_source_sha256"]
    );
    assert!(manifest_changed.get("artifact").is_none());
    let trace = session.finish(1);
    let rows: Vec<_> = trace
        .lines()
        .filter(|line| line.starts_with("[wang] wbc-build-session "))
        .collect();
    assert_eq!(rows.len(), 8, "{trace}");
    assert!(rows[1].contains("semantic_hits=1 checks=0"), "{trace}");
    assert!(
        rows[1].contains("ownership_hits=1 ownership_checks=0"),
        "{trace}"
    );
    assert!(rows[7].contains("semantic_hits=0 checks=1"), "{trace}");
    for (row,hits,runs) in [(0,0,0),(1,0,1),(2,1,0),(3,0,0),(4,0,1),(5,0,0),(6,0,1),(7,0,0)]{
        assert!(rows[row].contains(&format!("archive_hits={hits} lowering_runs={runs}")),"{trace}");
    }
    eprintln!("{trace}");
    assert_eq!(fs::read_dir(root.join("candidate")).unwrap().count(), 4);
}

#[test]
fn wbc_archive_memo_never_reads_prior_output_and_revalidates_profile_and_failed_source(){
    let scratch=Scratch(support::exclusive_temp_dir("wbc-archive-memo"));let root=&scratch.0;fixture(root);
    let manifest="[package]\nname='local-session'\nentry='Lib.wang'\n[modules.profiles.local]\nallow=[]\n";
    fs::write(root.join("wang.toml"),manifest).unwrap();
    let mut session=Session::open_profile(root,"candidate",Some("local"));
    let first=session.request("build");check_ok(&first,false);let bytes=artifact(root,&first,1,4);
    let previous=root.join("candidate/generation-0001/program.wanglib");
    fs::set_permissions(&previous,fs::Permissions::from_mode(0o600)).unwrap();fs::write(&previous,b"corrupt-owned-test-output").unwrap();
    let warm=session.request("build");check_ok(&warm,true);assert_eq!(artifact(root,&warm,2,4),bytes);
    assert_eq!(fs::read(&previous).unwrap(),b"corrupt-owned-test-output");
    fs::write(root.join("wang.toml"),manifest.replace("allow=[]","allow=['Io']")).unwrap();
    let changed=session.request("build");check_ok(&changed,false);assert_ne!(changed["checked_source_sha256"],warm["checked_source_sha256"]);artifact(root,&changed,3,4);
    fs::write(root.join("Leaf.wang"),"pub fn Value(seed:int)->int { return \"bad\"; }").unwrap();
    let failure=session.request("build");assert_eq!(failure["ok"],false);assert!(!root.join("candidate/generation-0004").exists());
    leaf(root,3);let repaired=session.request("build");assert_eq!(repaired["ok"],true);artifact(root,&repaired,4,4);
    let trace=session.finish(1);let rows:Vec<_>=trace.lines().filter(|l|l.starts_with("[wang] wbc-build-session ")).collect();assert_eq!(rows.len(),5);
    for (row,hits,runs) in [(0,0,1),(1,1,0),(2,0,1),(3,0,0),(4,0,1)]{assert!(rows[row].contains(&format!("archive_hits={hits} lowering_runs={runs}")),"{trace}");}
}

#[test]
fn missing_namespace_and_unadmitted_options_do_not_publish() {
    let scratch = Scratch(support::exclusive_temp_dir("wbc-build-session-negative"));
    fixture(&scratch.0);
    let root = &scratch.0;
    fs::write(
        root.join("wang.toml"),
        "[package]\nname='local-session'\nentry='Lib.wang'\n",
    )
    .unwrap();
    fs::write(root.join("Lib.wang"),"@WangSchema(id=\"ordinary\",version=1) class State { @WangField(id=1) hp:int; } pub fn Probe(seed:int)->int { return seed; }").unwrap();
    let mut session = Session::open(root, "schema");
    let reply = session.request("build");
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(reply["code"], "E_WBC_BUILD_SESSION_SCHEMA", "{reply}");
    assert!(!root.join("schema").exists());
    session.finish(1);
    let occupied = root.join("occupied");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join("keep"), b"prior").unwrap();
    let denied = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(root)
        .args(["build-lib", ".", "--session", "--out", "occupied"])
        .output()
        .unwrap();
    assert_eq!(denied.status.code(), Some(2));
    assert_eq!(fs::read(occupied.join("keep")).unwrap(), b"prior");
    // Existing one-shot build-lib remains unchanged and emits its schema.
    schema_manifest(root, Some("game.example"));
    let ordinary = Command::new(env!("CARGO_BIN_EXE_wang"))
        .current_dir(root)
        .args(["build-lib", ".", "--out", "ordinary"])
        .output()
        .unwrap();
    assert!(ordinary.status.success(), "{ordinary:?}");
    let bytes = fs::read(root.join("ordinary/local-session.wanglib")).unwrap();
    let image = wang_core::hybrid::Lib2Image::decode(&bytes).unwrap();
    assert!(!image.schema_identities.is_empty());
    // Protocol uses the existing strict bounded object frame contract,
    // never an input path or arbitrary command embedded in a frame.
    fixture(root);
    for (leaf, frames, code, count) in [
        (
            "badframe",
            vec![json!({"format":"wang-wbc-build-session/1","op":"check","path":"outside"})],
            "E_WBC_BUILD_SESSION_FRAME",
            1usize,
        ),
        (
            "limit",
            (0..9)
                .map(|_| json!({"format":"wang-wbc-build-session/1","op":"check"}))
                .collect::<Vec<_>>(),
            "E_WBC_BUILD_SESSION_LIMIT",
            9,
        ),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_wang"))
            .current_dir(root)
            .args(["build-lib", ".", "--session", "--out", leaf])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        for frame in frames {
            writeln!(input, "{frame}").unwrap();
        }
        drop(input);
        let response = child.wait_with_output().unwrap();
        assert_eq!(response.status.code(), Some(2), "{response:?}");
        let rows: Vec<Value> = String::from_utf8_lossy(&response.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), count);
        assert_eq!(rows.last().unwrap()["code"], code);
        assert!(!root.join(leaf).exists());
    }
}

fn schema_manifest(root: &Path, namespace: Option<&str>) {
    let mut content = "[package]\nname='local-session'\nentry='Lib.wang'\n".to_owned();
    if let Some(ns) = namespace {
        content.push_str(&format!("stable_id='{ns}'\n"));
    }
    fs::write(root.join("wang.toml"), content).unwrap();
}
const SCHEMA_V1: &str = r#"
@WangSchema(id="game.state",version=1)
@WangRecord(id="save.state",version=1)
class State { @WangField(id=1) hp:int; }
hot var state:State=new State{hp:19};
pub fn Probe(seed:int)->int{return state.hp+seed;}
"#;
const SCHEMA_V2: &str = r#"
@WangSchema(id="game.state",version=2)
@WangRecord(id="save.state",version=2)
class State { @WangField(id=1) health:int; @WangField(id=2) @Default(7) level:int; }
hot var state:State=new State{health:-1,level:99};
pub fn Probe(seed:int)->int{return state.health+state.level+seed;}
"#;
fn probe(registry: &mut HybridRegistry) -> BcValue {
    let export = registry
        .export_names()
        .into_iter()
        .find(|n| n.ends_with(".Probe"))
        .unwrap();
    registry.call_export(&export, &[BcValue::I64(1)]).unwrap()
}
#[test]
fn consumed_scalar_schema_generation_and_registry_rollback() {
    let scratch = Scratch(support::exclusive_temp_dir("wbc-build-schema-session"));
    let root = &scratch.0;
    schema_manifest(root, Some("game.example"));
    fs::write(root.join("Lib.wang"), SCHEMA_V1).unwrap();
    let mut session = Session::open(root, "candidate");
    let v1 = session.request("build");
    check_ok(&v1, false);
    let old = artifact(root, &v1, 1, 20);
    cold_matches(root, &v1, &old);
    fs::write(root.join("Lib.wang"), SCHEMA_V2).unwrap();
    let v2 = session.request("build");
    check_ok(&v2, false);
    let new = artifact(root, &v2, 2, 99);
    cold_matches(root, &v2, &new);
    let decode = |b: &[u8]| wang_core::hybrid::Lib2Image::decode(b).unwrap();
    let old_image = decode(&old);
    let new_image = decode(&new);
    assert_eq!(old_image.schema_identities.len(), 2);
    assert_eq!(new_image.schema_identities.len(), 2);
    for entry in &old_image.schema_identities {
        let after = new_image
            .schema_identities
            .iter()
            .find(|e| e.kind == entry.kind)
            .unwrap();
        assert_eq!(entry.package_namespace, "game.example");
        assert_eq!(entry.module, "Lib.wang");
        assert_eq!(entry.schema_id, after.schema_id);
        assert_eq!(after.version, 2);
        assert_eq!(entry.fields[0].field_id, after.fields[0].field_id);
        assert_eq!(after.fields[0].name.as_deref(), Some("health"));
    }
    let mut registry = HybridRegistry::new();
    registry.load(&old).unwrap();
    assert_eq!(probe(&mut registry), BcValue::I64(20));
    registry.load(&new).unwrap();
    assert_eq!(probe(&mut registry), BcValue::I64(27));
    schema_manifest(root, None);
    let missing = session.request("build");
    assert_eq!(missing["code"], "E_WBC_BUILD_SESSION_SCHEMA", "{missing}");
    assert!(!root.join("candidate/generation-0003").exists());
    schema_manifest(root, Some("game.other"));
    let other = session.request("build");
    check_ok(&other, false);
    let different = artifact(root, &other, 3, 99);
    cold_matches(root, &other, &different);
    assert_ne!(
        decode(&different).schema_identities[0].schema_id,
        new_image.schema_identities[0].schema_id
    );
    assert!(registry.load(&different).is_err());
    assert_eq!(probe(&mut registry), BcValue::I64(27));
    schema_manifest(root, None);
    fs::write(
        root.join("Lib.wang"),
        r#"@WangSchema(id="leaf",version=1)
class Leaf{@WangField(id=1) hp:int;}
@WangSchema(id="outer",version=1)
class Outer{@WangField(id=1) leaf:Leaf;}
pub fn Probe(seed:int)->int{return seed;}"#,
    )
    .unwrap();
    let graph = session.request("build");
    assert_eq!(graph["code"], "E_WBC_BUILD_SESSION_SCHEMA", "{graph}");
    assert!(!root.join("candidate/generation-0004").exists());
    schema_manifest(root, Some("game.example"));
    fs::write(root.join("Lib.wang"), SCHEMA_V2).unwrap();
    let recovery = session.request("build");
    check_ok(&recovery, false);
    assert_eq!(artifact(root, &recovery, 4, 99), new);
    assert_eq!(
        fs::read(root.join("candidate/generation-0001/program.wanglib")).unwrap(),
        old
    );
    assert_eq!(
        fs::read(root.join("candidate/generation-0002/program.wanglib")).unwrap(),
        new
    );
    session.finish(1);
}

const GRAPH_RECORD: &str = r#"
@WangRecord(id="save.actor",version=1)
class SaveActor{@WangField(id=1) hp:int;}
@WangRecord(id="save.snapshot",version=1)
class Snapshot{@WangField(id=1) actor:SaveActor; @WangField(id=2) count:int;}
var saved:Snapshot=new Snapshot{actor:new SaveActor{hp:17},count:2};
"#;
const GRAPH_OLD: &str = r#"
import "Leaf.wang" as Leaf;
@WangSchema(id="game.root",version=1)
class Root{@WangField(id=1) actor:Leaf.Actor; @WangField(id=2) items:List<Leaf.Actor>;@WangField(id=3) lookup:Map<string,Leaf.Actor>;}
hot var state:Root=new Root{actor:new Leaf.Actor{hp:19},items:List.New(),lookup:Map.New()};
hot var items:List<Leaf.Actor> = List.New();
pub fn Seed()->int{state.items.Push(new Leaf.Actor{hp:3});items.Push(new Leaf.Actor{hp:5});state.lookup.Set("k",new Leaf.Actor{hp:7});return 1;}
pub fn Probe(seed:int)->int{
    var value=state.actor.hp+seed;
    if(state.items.Len()>0){value+=state.items.Get(0).hp;}
    if(items.Len()>0){value+=items.Get(0).hp;}
    if(state.lookup.Has("k")){value+=state.lookup.Get("k").hp;}
    return value;
}
"#;
const GRAPH_NEW: &str = r#"
import "Leaf.wang" as Leaf;
@WangSchema(id="game.root",version=2)
class Root{@WangField(id=1) player:Leaf.Actor; @WangField(id=2) members:List<Leaf.Actor>;@WangField(id=3) byName:Map<string,Leaf.Actor>;}
hot var state:Root=new Root{player:new Leaf.Actor{health:-1,level:99},members:List.New(),byName:Map.New()};
hot var items:List<Leaf.Actor> = List.New();
pub fn Seed()->int{return 1;}
pub fn Probe(seed:int)->int{
    var value=state.player.health+state.player.level+seed;
    if(state.members.Len()>0){value+=state.members.Get(0).health+state.members.Get(0).level;}
    if(items.Len()>0){value+=items.Get(0).health+items.Get(0).level;}
    if(state.byName.Has("k")){value+=state.byName.Get("k").health+state.byName.Get("k").level;}
    return value;
}
"#;
fn graph_fixture(root: &Path, new: bool) {
    let body = if new { GRAPH_NEW } else { GRAPH_OLD };
    fs::write(root.join("Lib.wang"), format!("{body}\n{GRAPH_RECORD}")).unwrap();
    fs::write(
        root.join("Leaf.wang"),
        if new {
            r#"@WangSchema(id="game.actor",version=2)
pub class Actor{@WangField(id=1) health:int;@WangField(id=2) @Default(7) level:int;}"#
        } else {
            r#"@WangSchema(id="game.actor",version=1) pub class Actor{@WangField(id=1) hp:int;}"#
        },
    )
    .unwrap();
}
#[test]
fn consumed_graph_schema_and_portable_record_candidates() {
    use wang_core::{BufferHost, Value as HostValue, Vm};
    let scratch = Scratch(support::exclusive_temp_dir("wbc-build-graph-session"));
    let root = &scratch.0;
    schema_manifest(root, Some("game.graph"));
    graph_fixture(root, false);
    let mut session = Session::open(root, "candidate");
    let first = session.request("build");
    check_ok(&first, false);
    let old = artifact(root, &first, 1, 20);
    cold_matches(root, &first, &old);
    graph_fixture(root, true);
    let second = session.request("build");
    check_ok(&second, false);
    let new = artifact(root, &second, 2, 99);
    cold_matches(root, &second, &new);
    let decode = |b: &[u8]| wang_core::hybrid::Lib2Image::decode(b).unwrap();
    for image in [decode(&old), decode(&new)] {
        assert_eq!(image.schema_identities.len(), 4);
        assert!(image
            .schema_identities
            .iter()
            .all(|s| s.package_namespace == "game.graph"));
        let map = image
            .schema_type_map
            .as_ref()
            .expect("cross-module type map");
        assert_eq!(map.namespace, "game.graph");
        assert!(map.modules.iter().any(|(_, path)| path == "Leaf.wang"));
        assert!(map.modules.iter().any(|(_, path)| path == "Lib.wang"));
        assert!(!image.hot_graph_globals.is_empty());
    }
    let mut registry = HybridRegistry::new();
    registry.load(&old).unwrap();
    let seed = registry
        .export_names()
        .into_iter()
        .find(|n| n.ends_with(".Seed"))
        .unwrap();
    assert_eq!(registry.call_export(&seed, &[]).unwrap(), BcValue::I64(1));
    assert_eq!(probe(&mut registry), BcValue::I64(35));
    registry.load(&new).unwrap();
    assert_eq!(probe(&mut registry), BcValue::I64(63));
    let mut vm = Vm::new(BufferHost::default());
    vm.load_hybrid_module(&old).unwrap();
    let persisted = vm.export_hybrid_record("", "saved").unwrap();
    assert!(persisted.starts_with(b"WNGR\x02"));
    let HostValue::Obj(snapshot) = vm
        .import_hybrid_record("save.snapshot", &persisted)
        .unwrap()
    else {
        panic!("snapshot")
    };
    let snapshot = snapshot.borrow();
    assert!(matches!(snapshot.get("count"), Some(HostValue::Int(2))));
    let Some(HostValue::Obj(actor)) = snapshot.get("actor") else {
        panic!("actor")
    };
    assert!(matches!(actor.borrow().get("hp"), Some(HostValue::Int(17))));
    let mut next = Vm::new(BufferHost::default());
    next.load_hybrid_module(&new).unwrap();
    assert_eq!(next.export_hybrid_record("", "saved").unwrap(), persisted);
    assert!(next
        .import_hybrid_record("save.snapshot", &persisted)
        .is_ok());
    schema_manifest(root, None);
    let missing = session.request("build");
    assert_eq!(missing["code"], "E_WBC_BUILD_SESSION_SCHEMA", "{missing}");
    assert!(!root.join("candidate/generation-0003").exists());
    schema_manifest(root, Some("game.other"));
    let other = session.request("build");
    check_ok(&other, false);
    let different = artifact(root, &other, 3, 99);
    cold_matches(root, &other, &different);
    assert!(registry.load(&different).is_err());
    assert_eq!(probe(&mut registry), BcValue::I64(63));
    assert_eq!(
        fs::read(root.join("candidate/generation-0001/program.wanglib")).unwrap(),
        old
    );
    assert_eq!(
        fs::read(root.join("candidate/generation-0002/program.wanglib")).unwrap(),
        new
    );
    session.finish(1);
}
