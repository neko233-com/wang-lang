//! One in-process editor transcript. The fixture never invokes Wang or a hook.
use super::*;
use std::collections::BTreeMap;
use std::fs;

const WORKSPACE: &str = "[workspace]\nmembers=['.']\n";
const MANIFEST: &str = "[package]\nname='same-name'\nversion='0.1.0'\nentry='main.wang'\n";
const ROOT: &str = "fn main() {}\n";
const GOOD: &str = "fn main() { var label: string = \"猫\"; var n: int32 = 7; }\n";
const BAD: &str = "fn main() { var label: string = \"猫\"; var n: int32 = \"错\"; }\n";
const CHECK: &str = "{\"format\":\"wang-check-session/1\",\"op\":\"check\"}\n";
const QUIT: &str = "{\"format\":\"wang-check-session/1\",\"op\":\"quit\"}\n";
const DIRS: [&str; 2] = ["nested", "nested/tool"];
const FILES: [(&str, &str); 5] = [
    ("wang.project.toml", WORKSPACE),
    ("wang.toml", MANIFEST),
    ("main.wang", ROOT),
    ("nested/tool/wang.toml", MANIFEST),
    ("nested/tool/main.wang", GOOD),
];

struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        for n in 0..128 {
            let root = std::env::temp_dir().join(format!("wang-workspace-check-{}-{n}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => {
                    let owned = Self(root);
                    for dir in DIRS { fs::create_dir(owned.0.join(dir)).unwrap(); }
                    for (file, data) in FILES { fs::write(owned.0.join(file), data.as_bytes()).unwrap(); }
                    return owned;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("cannot reserve owned workspace: {error}"),
            }
        }
        panic!("could not reserve an exclusive workspace");
    }

    fn inventory(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut entries = BTreeMap::new();
        for dir in std::iter::once("").chain(DIRS) {
            for entry in fs::read_dir(self.0.join(dir)).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                let rel = if dir.is_empty() { name } else { format!("{dir}/{name}") };
                let kind = entry.file_type().unwrap();
                assert!(kind.is_dir() || kind.is_file(), "unexpected owned entry kind");
                entries.insert(rel, if kind.is_dir() { None } else { Some(fs::read(entry.path()).unwrap()) });
            }
        }
        entries
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        for (file, _) in FILES { let _ = fs::remove_file(self.0.join(file)); }
        for dir in DIRS.into_iter().rev() { let _ = fs::remove_dir(self.0.join(dir)); }
        let _ = fs::remove_dir(&self.0);
    }
}

struct Editor<'a> {
    member: &'a Path,
    transcript: Vec<u8>,
    flushes: usize,
}

impl Write for Editor<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> { self.transcript.write(bytes) }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        match self.flushes {
            2 => fs::write(self.member, BAD.as_bytes()),
            3 => fs::write(self.member, GOOD.as_bytes()),
            _ => Ok(()),
        }
    }
}

#[test]
fn workspace_session_reports_current_same_name_members_and_recovers_after_edit() {
    let tree = Tree::new();
    let initial = tree.inventory();
    assert_eq!(initial.len(), FILES.len() + DIRS.len());
    let member = tree.0.join("nested/tool/main.wang");
    let mut editor = Editor { member: &member, transcript: Vec::new(), flushes: 0 };
    let input = Input { path: tree.0.clone(), profile: None, json: true };
    let stream = format!("{}{QUIT}{CHECK}", CHECK.repeat(4));
    let mut log = Vec::new();
    assert_eq!(serve(&input, crate::inspect::OwnershipMode::Relaxed, stream.as_bytes(), &mut editor, Some(&mut log)).unwrap(), 1);
    assert_eq!(editor.flushes, 4);
    let text = std::str::from_utf8(&editor.transcript).unwrap();
    let frames: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(frames.len(), 4);
    for frame in &frames {
        assert_eq!(frame["format"], FORMAT);
        assert_eq!(frame["diagnostics"], serde_json::json!([]));
        assert_eq!(frame["members"].as_array().unwrap().len(), 2);
        assert_eq!(frame["members"][0]["path"], ".");
        assert_eq!(frame["members"][1]["path"], "nested/tool");
        assert_eq!(frame["members"][0], frames[0]["members"][0]);
    }
    assert_eq!(frames[0]["ok"], true);
    assert_eq!(frames[0]["members"][0]["result"]["modules"], 1);
    assert_eq!(frames[0]["members"][1]["result"]["modules"], 1);
    assert_eq!(frames[1], frames[0]);
    assert_eq!(frames[3], frames[0]);
    assert_eq!(frames[2]["ok"], false);
    let broken = &frames[2]["members"][1];
    assert_eq!(broken["ok"], false);
    assert!(broken["result"].is_null());
    let rows = broken["diagnostics"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    let lo = BAD.find("\"错\"").unwrap();
    let hi = lo + "\"错\"".len();
    assert_eq!(rows[0]["message"], "type mismatch");
    assert_eq!(rows[0]["location"], serde_json::json!({
        "file":"nested/tool/main.wang","start":lo,"end":hi,"line":1,
        "column":1+BAD[..lo].chars().count(),"end_line":1,"end_column":1+BAD[..hi].chars().count(),
    }));
    let stats = std::str::from_utf8(&log).unwrap().lines().collect::<Vec<_>>();
    assert_eq!(stats.len(), 4);
    assert!(stats[0].ends_with("semantic_hits=0 checks=2"), "{log:?}");
    assert!(stats[0].contains("ownership_hits=0 ownership_checks=2"), "{log:?}");
    assert!(stats[1].ends_with("semantic_hits=2 checks=0"), "{log:?}");
    assert!(stats[1].contains("ownership_hits=2 ownership_checks=0 ownership_us=0"), "{log:?}");
    assert!(stats[2].ends_with("semantic_hits=1 checks=1"), "{log:?}");
    assert!(stats[2].contains("ownership_hits=1 ownership_checks=0"), "{log:?}");
    assert_eq!(tree.inventory(), initial);
}

// One shared physical leaf read by four independently checked members.
// Exact cache counts prove syntax reuse only, not sharing of authority or types.
#[test]
fn workspace_session_shares_identical_syntax_but_rechecks_each_affected_member(){
    let owned=Tree::new();
    let root=owned.0.join("diamond");fs::create_dir(&root).unwrap();
    let members=["AppsA","AppsB","Bridge","Shared","Independent"];
    fs::write(root.join("wang.project.toml"),"[workspace]\nrecursive=false\nmembers=['AppsA','AppsB','Bridge','Shared','Independent']\n").unwrap();
    let definitions=[
        ("AppsA","[dependencies]\nBridge={path='../Bridge'}\nShared={path='../Shared'}\n","import Bridge; import Shared; fn main(){AssertEq(Bridge.Total()+Shared.Value(),42);}"),
        ("AppsB","[dependencies]\nShared={path='../Shared'}\n","import Shared; fn main(){AssertEq(Shared.Value(),14);}"),
        ("Bridge","[dependencies]\nShared={path='../Shared'}\n","import Shared; fn Total()->int32{return Shared.Value()*2;}"),
        ("Shared","","fn Value()->int32{return 14;}"),
        ("Independent","","fn main(){Io.Println(7);}"),
    ];
    struct Cleanup(PathBuf,[&'static str;5]);
    impl Drop for Cleanup{fn drop(&mut self){for member in self.1{let p=self.0.join(member);for f in ["wang.toml","Main.wang"]{let _=fs::remove_file(p.join(f));}let _=fs::remove_dir(p);}let _=fs::remove_file(self.0.join("wang.project.toml"));let _=fs::remove_dir(&self.0);}}
    let _cleanup=Cleanup(root.clone(),members);
    for (name,deps,source) in definitions{let member=root.join(name);fs::create_dir(&member).unwrap();fs::write(member.join("wang.toml"),format!("[package]\nname='{name}'\nentry='Main.wang'\n{deps}")).unwrap();fs::write(member.join("Main.wang"),source).unwrap();}
    let input=Input{path:root.clone(),profile:None,json:true};
    let mut s=WorkspaceSession::default();
    let mut check=|n:usize|{
        let reply=s.check(&input,crate::inspect::OwnershipMode::Relaxed,n,true);
        // The normal protocol frame has exactly the same result and stats.
        reply
    };
    // Frame is serialized by protocol; verify actual counters and results
    // using the same existing `Frame` value fields (see super::Frame).
    let cold=check(1); let warm=check(2);
    fs::write(root.join("Shared/Main.wang"),"fn Value()->int32{return 14+0;}").unwrap();let body=check(3);
    fs::write(root.join("Shared/Main.wang"),"fn Value()->string{return \"bad\";}").unwrap();let signature=check(4);
    fs::write(root.join("Shared/Main.wang"),"fn Value()->int32{return 14;}").unwrap();let repaired=check(5);
    fs::write(root.join("AppsA/Main.wang"),"import Bridge; import Shared; fn main(){AssertEq(Bridge.Total()+Shared.Value(),40+2);}").unwrap();let app=check(6);
    for (frame,hits,misses,checks) in [(&cold,4,5,5),(&warm,9,0,0),(&body,8,1,4),(&signature,8,1,4),(&repaired,8,1,4),(&app,8,1,1)]{
        assert!(frame.log.as_ref().unwrap().contains(&format!("syntax_hits={hits} syntax_misses={misses}")),"{:?}",frame.log);
        assert!(frame.log.as_ref().unwrap().ends_with(&format!("checks={checks}")),"{:?}",frame.log);
    }
    for frame in [&cold,&warm,&body,&repaired,&app]{assert_eq!(frame.doc["ok"],true);}
    assert_eq!(signature.doc["ok"],false);
    let rows=signature.doc["members"].as_array().unwrap();
    let failures=rows.iter().filter(|row|row["ok"]==false).map(|row|row["path"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(failures,["AppsA","AppsB","Bridge"]);assert!(rows.iter().filter(|row|row["ok"]==false).all(|row|row["result"].is_null()));
    // A cache hit for identical source bytes cannot authorize a removed import.
    let manifest=root.join("AppsB/wang.toml");let declared=fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest,"[package]\nname='AppsB'\nentry='Main.wang'\n").unwrap();
    let denied=check(7);assert_eq!(denied.doc["ok"],false);
    let rows=denied.doc["members"].as_array().unwrap();
    assert_eq!(rows.iter().filter(|r|r["ok"]==false).map(|r|r["path"].as_str().unwrap()).collect::<Vec<_>>(),["AppsB"]);
    assert!(rows.iter().find(|r|r["path"]=="AppsB").unwrap()["result"].is_null());
    fs::write(&manifest,declared).unwrap();let readmitted=check(8);assert_eq!(readmitted.doc["ok"],true);
}
