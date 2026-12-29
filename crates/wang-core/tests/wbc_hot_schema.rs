//! WBC hot reload migrates @WangSchema class instances by durable field IDs.
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use wang_core::driver::build_project;
use wang_core::hybrid::build::build_lib2;
use wang_core::hybrid::vm::{HybridRegistry, LoadedLib};
use wang_core::hybrid::bytecode::Value as BcValue;
use wang_core::manifest::Project;
use wang_core::wanglib::ArchiveTarget;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch(label: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    for _ in 0..64 {
        let path = base.join(format!(
            "wbc-hot-schema-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create scratch: {error}"),
        }
    }
    panic!("cannot allocate scratch directory");
}

fn compile(root: &PathBuf, source: &str) -> Vec<u8> {
    fs::write(root.join("src/main.wang"), source).unwrap();
    let project = Project::discover(root).unwrap();
    let build = build_project(&project, None).unwrap();
    let (_image, bytes, _report) = build_lib2(&build, ArchiveTarget::Server).unwrap();
    bytes
}

fn make_root(label: &str) -> PathBuf {
    let root = scratch(label);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("wang.toml"),
        "[package]\nname = \"app\"\nstable_id = \"test.app\"\nversion = \"1.0.0\"\nentry = \"src/main.wang\"\n",
    )
    .unwrap();
    root
}

fn export_named(registry: &HybridRegistry, suffix: &str) -> String {
    registry
        .export_names()
        .into_iter()
        .find(|name| name.ends_with(&format!(".{suffix}")) || name == suffix)
        .unwrap_or_else(|| panic!("missing export {suffix}: {:?}", registry.export_names()))
}

fn call_int(registry: &mut HybridRegistry, suffix: &str) -> i64 {
    let name = export_named(registry, suffix);
    match registry.call_export(&name, &[]).unwrap() {
        BcValue::I32(v) => i64::from(v),
        BcValue::I64(v) => v,
        other => panic!("expected integer from {suffix}, got {other:?}"),
    }
}

const V1: &str = r#"
@WangSchema(id = "game.room", version = 1)
class Room {
    @WangField(id = 1) hp: int;
    @WangField(id = 2) title: string;
    @WangField(id = 3) retired: int;
}
hot var room: Room = new Room { hp: 41, title: "cat", retired: 7 };
pub fn hp() -> int { return room.hp; }
pub fn title_ok() -> int { if (room.title == "cat") { return 1; } return 0; }
"#;

const V2: &str = r#"
@WangSchema(id = "game.room", version = 2)
@WangReservedField(id = 3)
class Room {
    @WangField(id = 4) level: int;
    @WangField(id = 2) name: string;
    @WangField(id = 1) health: int;
}
hot var room: Room = new Room { level: 99, name: "new", health: -1 };
pub fn hp() -> int { return room.health; }
pub fn title_ok() -> int { if (room.name == "cat") { return 1; } return 0; }
pub fn level() -> int { return room.level; }
"#;

#[test]
fn hot_schema_class_migrates_field_ids_and_preserves_retained_values() {
    let root = make_root("migrate");
    let v1 = compile(&root, V1);
    let mut registry = HybridRegistry::new();
    let first = registry.load(&v1).unwrap();
    assert_eq!(first.generation, 1);
    assert_eq!(call_int(&mut registry, "hp"), 41);
    assert_eq!(call_int(&mut registry, "title_ok"), 1);

    let v2 = compile(&root, V2);
    // Ordinary builds still declare wire generation 1; each actual
    // installation must have its own strictly increasing runtime generation.
    assert_eq!(wang_core::hybrid::container::Lib2Image::decode(&v2).unwrap().image.generation, 1);
    let loaded = registry.load(&v2).unwrap();
    assert_eq!(loaded.generation, 2);
    assert_eq!(call_int(&mut registry, "hp"), 41);
    assert_eq!(call_int(&mut registry, "title_ok"), 1);
    assert_eq!(call_int(&mut registry, "level"), 0);
}

#[test]
fn same_version_field_reorder_loads_but_renames_require_bump() {
    let root = make_root("reorder");
    let v1 = compile(&root, V1);
    let reordered = r#"
@WangSchema(id = "game.room", version = 1)
class Room {
    @WangField(id = 3) retired: int;
    @WangField(id = 2) title: string;
    @WangField(id = 1) hp: int;
}
hot var room: Room = new Room { retired: 8, title: "new", hp: -1 };
pub fn hp() -> int { return room.hp; }
pub fn title_ok() -> int { if (room.title == "cat") { return 1; } return 0; }
"#;
    let mut registry = HybridRegistry::new();
    registry.load(&v1).unwrap();
    registry.load(&compile(&root, reordered)).unwrap();
    assert_eq!(call_int(&mut registry, "hp"), 41);
    assert_eq!(call_int(&mut registry, "title_ok"), 1);

    let renamed = V1
        .replace("hp: int", "health: int")
        .replace("hp: 41", "health: 41")
        .replace("room.hp", "room.health");
    let root2 = make_root("rename-same-version");
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root2, V1)).unwrap();
    let error = format!("{:?}", registry.load(&compile(&root2, &renamed)).unwrap_err());
    assert!(error.contains("E_HOT_SCHEMA_INCOMPATIBLE") && error.contains("version"), "{error}");
    assert_eq!(call_int(&mut registry, "hp"), 41);
}

#[test]
fn incompatible_schema_edits_reject_and_keep_old_generation() {
    let root = make_root("reject");
    let v1 = compile(&root, V1);
    let cases = [
        (
            V2.replace("@WangReservedField(id = 3)\n", ""),
            "without @WangReservedField",
        ),
        (
            V2.replace("@WangField(id = 1) health: int;", "@WangField(id = 1) health: string;")
                .replace("health: -1", "health: \"x\"")
                .replace("return room.health;", "if (room.health == \"x\") { return 1; } return 0;"),
            "type changed",
        ),
        (
            V2.replace("id = \"game.room\"", "id = \"game.other\""),
            "removed or changed identity",
        ),
        (
            r#"
class Room {
    hp: int;
}
hot var room: Room = new Room { hp: -1 };
pub fn hp() -> int { return room.hp; }
"#.to_string(),
            "removed or changed identity",
        ),
        (
            r#"
@WangSchema(id = "game.room", version = 2)
@WangReservedField(id = 3)
class Room {
    @WangField(id = 4) level: int;
    @WangField(id = 2) name: string;
    @WangField(id = 1) health: int;
}
hot var room: int = 9;
pub fn hp() -> int { return room; }
"#.to_string(),
            "hot global",
        ),
        (
            r#"
@WangSchema(id = "game.room", version = 2)
@WangReservedField(id = 3)
class Room {
    @WangField(id = 4) level: int;
    @WangField(id = 2) name: string;
    @WangField(id = 1) health: int;
}
hot var room: string = "changed";
pub fn hp() -> int { return 0; }
"#.to_string(),
            "hot global type changed",
        ),
    ];
    for (source, expected) in cases {
        let mut registry = HybridRegistry::new();
        registry.load(&v1).unwrap();
        let error = format!("{:?}", registry.load(&compile(&root, &source)).unwrap_err());
        assert!(error.contains("E_HOT_SCHEMA_INCOMPATIBLE"), "{expected}: {error}");
        assert!(error.contains(expected), "expected `{expected}` in {error}");
        assert_eq!(call_int(&mut registry, "hp"), 41);
        assert_eq!(call_int(&mut registry, "title_ok"), 1);
    }
}

#[test]
fn reserved_id_reuse_and_marking_toggle_are_rejected() {
    let root = make_root("reserved-reuse");
    let old = r#"
@WangSchema(id = "game.reserved", version = 1)
@WangReservedField(id = 4)
class Slot {
    @WangField(id = 1) value: int;
}
hot var slot: Slot = new Slot { value: 17 };
pub fn value() -> int { return slot.value; }
"#;
    let reused = r#"
@WangSchema(id = "game.reserved", version = 2)
class Slot {
    @WangField(id = 1) value: int;
    @WangField(id = 4) revived: int;
}
hot var slot: Slot = new Slot { value: -1, revived: -2 };
pub fn value() -> int { return slot.value; }
"#;
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root, old)).unwrap();
    let error = format!("{:?}", registry.load(&compile(&root, reused)).unwrap_err());
    assert!(error.contains("reused reserved field id 4"), "{error}");
    assert_eq!(call_int(&mut registry, "value"), 17);

    let unmarked = old.replace("@WangSchema(id = \"game.reserved\", version = 1)\n", "")
        .replace("@WangReservedField(id = 4)\n", "")
        .replace("@WangField(id = 1) ", "");
    let marked = old.replace("value", "value");
    let root2 = make_root("marking-toggle");
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root2, &unmarked)).unwrap();
    assert_eq!(call_int(&mut registry, "value"), 17);
    let error = format!("{:?}", registry.load(&compile(&root2, &marked)).unwrap_err());
    assert!(error.contains("E_HOT_SCHEMA_INCOMPATIBLE"), "{error}");
    assert_eq!(call_int(&mut registry, "value"), 17);
}

#[test]
fn loaded_lib_exposes_schema_identities() {
    let root = make_root("accessor");
    let bytes = compile(&root, V1);
    let lib = LoadedLib::decode(&bytes).unwrap();
    assert_eq!(lib.schema_identities().len(), 1);
    assert_eq!(lib.schema_identities()[0].declared_id, "game.room");
    assert_eq!(lib.schema_identities()[0].fields.len(), 3);
}

#[test]
fn migrated_instance_aliases_and_new_field_defaults_are_stable() {
    let root = make_root("alias-defaults");
    let v1 = r#"
@WangSchema(id = "game.alias", version = 1)
class Pair {
    @WangField(id = 1) value: int;
}
hot var first: Pair = new Pair { value: 23 };
hot var second: Pair = first;
pub fn first_value() -> int { return first.value; }
pub fn same_object() -> int { if (second.value == 23) { return 1; } return 0; }
"#;
    let v2 = r#"
@WangSchema(id = "game.alias", version = 2)
class Pair {
    @WangField(id = 1) value: int;
    @WangField(id = 2) note: string;
    @WangField(id = 3) level: int;
}
hot var first: Pair = new Pair { value: -1, note: "new", level: 99 };
hot var second: Pair = new Pair { value: -2, note: "other", level: 88 };
pub fn first_value() -> int { return first.value; }
pub fn default_state() -> int {
    if (second.value == 23 && second.note == "" && second.level == 0) { return 1; }
    return 0;
}
pub fn mutate_through_alias() -> int {
    first.value = 50;
    return second.value;
}
"#;
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root, v1)).unwrap();
    assert_eq!(call_int(&mut registry, "first_value"), 23);
    registry.load(&compile(&root, v2)).unwrap();
    assert_eq!(call_int(&mut registry, "first_value"), 23);
    assert_eq!(call_int(&mut registry, "default_state"), 1);
    assert_eq!(call_int(&mut registry, "mutate_through_alias"), 50);
    assert_eq!(call_int(&mut registry, "first_value"), 50);
}

#[test]
fn failed_migration_restores_handle_table_and_generation() {
    let root = make_root("rollback-handles");
    let v1 = compile(&root, V1);
    let mut registry = HybridRegistry::new();
    registry.load(&v1).unwrap();
    let handles = registry.handles().live();
    let bad = V2.replace("@WangReservedField(id = 3)\n", "");
    let error = registry.load(&compile(&root, &bad)).unwrap_err();
    assert!(format!("{error:?}").contains("E_HOT_SCHEMA_INCOMPATIBLE"), "{error:?}");
    assert_eq!(registry.handles().live(), handles);
    assert_eq!(call_int(&mut registry, "hp"), 41);
}


#[test]
fn new_schema_fields_migrate_with_declared_defaults() {
    let root = make_root("declared-defaults");
    let v1 = r#"
@WangSchema(id = "game.box", version = 1)
class Box {
    @WangField(id = 1) value: int;
}
hot var box: Box = new Box { value: 23 };
pub fn box_value() -> int { return box.value; }
"#;
    let v2 = r#"
@WangSchema(id = "game.box", version = 2)
class Box {
    @WangField(id = 1) value: int;
    @WangField(id = 2) @Default(5) level: int;
    @WangField(id = 3) @Default(true) open: bool;
    @WangField(id = 4) @Default(4294967295) mask: uint32;
    @WangField(id = 5) @Default(1.5) ratio: float32;
    @WangField(id = 6) @Default("hello") label: string;
}
hot var box: Box = new Box { value: -1, level: 99, open: false, mask: 1, ratio: 2.0, label: "new" };
pub fn box_value() -> int { return box.value; }
pub fn defaults_ok() -> int {
    if (box.value == 23
        && box.level == 5
        && box.open
        && box.mask == 4294967295
        && box.ratio == 1.5
        && box.label == "hello") {
        return 1;
    }
    return 0;
}
"#;
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root, v1)).unwrap();
    assert_eq!(call_int(&mut registry, "box_value"), 23);
    let bytes = compile(&root, v2);
    let lib = LoadedLib::decode(&bytes).unwrap();
    assert_eq!(lib.schema_defaults().len(), 5);
    registry.load(&bytes).unwrap();
    assert_eq!(call_int(&mut registry, "box_value"), 23);
    assert_eq!(call_int(&mut registry, "defaults_ok"), 1);
}

#[test]
fn invalid_declared_defaults_reject_migration_and_keep_old_generation() {
    let root = make_root("invalid-defaults");
    let v1 = r#"
@WangSchema(id = "game.bad", version = 1)
class Box {
    @WangField(id = 1) value: int;
}
hot var box: Box = new Box { value: 31 };
pub fn box_value() -> int { return box.value; }
"#;
    let cases = [
        (
            r#"
@WangSchema(id = "game.bad", version = 2)
class Box {
    @WangField(id = 1) value: int;
    @WangField(id = 2) @Default("bad") level: int;
}
hot var box: Box = new Box { value: -1, level: 0 };
pub fn box_value() -> int { return box.value; }
"#,
            "does not match field type int",
        ),
        (
            r#"
@WangSchema(id = "game.bad", version = 2)
class Box {
    @WangField(id = 1) value: int;
    @WangField(id = 2) @Default(-1) mask: uint32;
}
hot var box: Box = new Box { value: -1, mask: 0 };
pub fn box_value() -> int { return box.value; }
"#,
            "does not match field type uint32",
        ),
        (
            r#"
@WangSchema(id = "game.bad", version = 2)
class Box {
    @WangField(id = 1) value: int;
    @WangField(id = 2) @Default(3) @Default(4) level: int;
}
hot var box: Box = new Box { value: -1, level: 0 };
pub fn box_value() -> int { return box.value; }
"#,
            "expected one @Default literal",
        ),
    ];
    for (source, expected) in cases {
        let mut registry = HybridRegistry::new();
        registry.load(&compile(&root, v1)).unwrap();
        let bytes = compile(&root, source);
        let error = format!("{:?}", registry.load(&bytes).unwrap_err());
        assert!(error.contains("E_HOT_SCHEMA_INCOMPATIBLE"), "{expected}: {error}");
        assert!(error.contains(expected), "expected `{expected}` in {error}");
        assert_eq!(call_int(&mut registry, "box_value"), 31);
    }
}

#[test]
fn hot_narrow_global_type_change_is_rejected() {
    let root = make_root("narrow-global-type");
    let v1 = "hot var g: int8 = -5;\npub fn value() -> int8 { return g; }\n";
    let v2 = "hot var g: int16 = -5;\npub fn value() -> int16 { return g; }\n";
    let mut registry = HybridRegistry::new();
    registry.load(&compile(&root, v1)).unwrap();
    assert_eq!(call_int(&mut registry, "value"), -5);
    let error = format!("{:?}", registry.load(&compile(&root, v2)).unwrap_err());
    assert!(error.contains("E_HOT_SCHEMA_INCOMPATIBLE") || error.contains("type changed"), "{error}");
    assert_eq!(call_int(&mut registry, "value"), -5);
}
