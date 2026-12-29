// Draft child of editor::refactor: exact local module/type lookup, no writes.
// Reuse explicit durable wsym1 identity when present; unannotated declarations have no durable ID.
use super::*;

pub const TYPE_LOOKUP_FORMAT: &str = "wang-refactor-module-types/1";
const TYPE_SCOPE: Refusal = Refusal { code: "E_MODULE_TYPE_SCOPE", message: "cannot prove exact checked source declaration token and module" };

#[derive(Debug, Serialize)]
pub struct ModuleTypeSite {
    pub module_file: String,
    pub name: String,
    pub kind: &'static str,
    pub is_public: bool,
    pub compiler_key: String,
    pub stable_symbol_id: Option<String>,
    pub stable_package_id: Option<String>,
    pub source_sha256: String,
    pub name_start: usize,
    pub name_end: usize,
    pub declaration_start: usize,
    pub declaration_end: usize,
}

#[derive(Debug, Serialize)]
pub struct ModuleTypeLookup {
    pub scope: &'static str,
    pub snapshot_sha256: String,
    pub inputs: Vec<SnapshotInput>,
    pub name: String,
    pub module_file: Option<String>,
    pub qualified_from: Option<String>,
    pub qualified: Option<String>,
    pub status: &'static str,
    pub candidates: Vec<ModuleTypeSite>,
}

fn token_at_declaration(unit: &ModuleUnit, span: Span, name: &str, kind: &'static str) -> Result<Span, Refusal> {
    // Parsed declaration span excludes unrelated items; lexer excludes comments
    // and literal contents. Require exactly one keyword/name pair.
    let (tokens, diagnostics) = lexer::lex_range(unit.source.clone(), span.start as usize, span.end as usize);
    if has_errors(&diagnostics) { return Err(TYPE_SCOPE); }
    let mut candidates = tokens.windows(2).filter_map(|pair| {
        let keyword = match &pair[0].kind {
            TokenKind::Class => "class",
            TokenKind::Struct => "struct",
            TokenKind::Enum => "enum",
            TokenKind::Interface => "interface",
            _ => return None,
        };
        (keyword == kind && matches!(&pair[1].kind, TokenKind::Ident(spelling) if spelling == name))
            .then_some(pair[1].span)
    });
    let token = candidates.next().ok_or(TYPE_SCOPE)?;
    if candidates.next().is_some() { return Err(TYPE_SCOPE); }
    Ok(token)
}

pub fn lookup_module_type(project: &Path, module_file: Option<&str>,
    name: &str, expected: Option<&str>) -> Result<ModuleTypeLookup, Refusal> {
    lookup_inner(project, module_file, None, name, expected)
}

/// Resolve a code-visible Module.Type in the exact importing source module.
/// No file-stem guessing, absolute paths, case folding, or first match.
pub fn lookup_qualified_module_type(project: &Path, from_file: &str,
    qualified: &str, expected: Option<&str>) -> Result<ModuleTypeLookup, Refusal> {
    let (alias, name) = qualified.split_once(".").ok_or(INPUT)?;
    if !validate_name(alias) || !validate_name(name) { return Err(INPUT); }
    lookup_inner(project, None, Some((from_file, alias)), name, expected)
}

fn lookup_inner(project: &Path, module_file: Option<&str>, qualifier: Option<(&str, &str)>,
    name: &str, expected: Option<&str>) -> Result<ModuleTypeLookup, Refusal> {
    if !validate_name(name) || module_file.is_some_and(|file| path_label(Path::new(file)).as_deref() != Some(file))
        || qualifier.is_some_and(|(file, _)| path_label(Path::new(file)).as_deref() != Some(file)) {
        return Err(INPUT);
    }
    let (root, base) = open_snapshot(project, expected)?;
    if module_file.is_some_and(|file| !base.names.iter().any(|n| n == file)) { return Err(INPUT); }
    let original = check(base.loaded.modules.clone(), &base.loaded).map_err(|_| CHECK)?;
    let resolved_file = if let Some((from, alias)) = qualifier {
        let from = base.names.iter().position(|file| file == from).ok_or(INPUT)?;
        let module = original.modules.get(from).ok_or(TYPE_SCOPE)?;
        if module.ambiguous_link_target || !module.source_file_aliases.contains(alias) { return Err(TYPE_SCOPE); }
        Some(base.names.get(*module.aliases.get(alias).ok_or(INPUT)?).ok_or(TYPE_SCOPE)?.as_str())
    } else { module_file };
    let stable = crate::stable_symbols::collect_refactor_local_symbols(&original, &base.loaded.manifest, root.path()).map_err(|_| TYPE_SCOPE)?;
    let mut candidates = Vec::new();
    for unit in &base.loaded.modules {
        let file = base.names.get(unit.id).ok_or(TYPE_SCOPE)?;
        if resolved_file.is_some_and(|filter| filter != file) { continue; }
        for item in &unit.ast.items {
            let (kind, spelling, public, span) = match item {
                Item::Struct(d) => (if d.is_value { "struct" } else { "class" }, d.name.as_str(), d.is_pub, d.span),
                Item::Enum(d) => ("enum", d.name.as_str(), d.is_pub, d.span),
                Item::Interface(d) => ("interface", d.name.as_str(), d.is_pub, d.span),
                _ => continue,
            };
            if spelling != name { continue; }
            // Require exact checked declaration in the owner's module, never
            // infer identity from a transient mN ordinal alone.
            let keys: Vec<&str> = match kind {
                "class" | "struct" => original.structs.values()
                    .filter(|d| d.module == unit.id && d.name == name && d.generic_instance.is_none() && d.span == span)
                    .map(|d| d.key.as_str()).collect(),
                "enum" => original.enums.values()
                    .filter(|d| d.module == unit.id && d.name == name && d.span == span)
                    .map(|d| d.key.as_str()).collect(),
                "interface" => original.interfaces.values()
                    .filter(|d| d.module == unit.id && d.name == name && d.span == span)
                    .map(|d| d.key.as_str()).collect(),
                _ => return Err(TYPE_SCOPE),
            };
            let [key] = keys.as_slice() else { return Err(TYPE_SCOPE); };
            let token = token_at_declaration(unit, span, name, kind)?;
            let matches: Vec<_> = stable.iter().filter(|s| s.module == *file && s.kind == kind && s.name == name).collect();
            let durable = match matches.as_slice() { [] => None, [symbol] => Some(*symbol), _ => return Err(TYPE_SCOPE) };
            candidates.push(ModuleTypeSite {
                module_file: file.clone(), name: name.to_owned(), kind, is_public: public,
                compiler_key: (*key).to_owned(),
                stable_symbol_id: durable.map(|s| s.symbol_id.clone()),
                stable_package_id: durable.map(|s| s.package.package_id.clone()),
                source_sha256: hex(&Sha256::digest(unit.source.text.as_bytes())),
                name_start: token.start as usize, name_end: token.end as usize,
                declaration_start: span.start as usize, declaration_end: span.end as usize,
            });
            if candidates.len() > MAX_EDITS { return Err(BOUNDS); }
        }
    }
    candidates.sort_by(|a, b| a.module_file.cmp(&b.module_file).then(a.name_start.cmp(&b.name_start)));
    if candidates.windows(2).any(|pair| pair[0].module_file == pair[1].module_file) {
        // The checked uniqueness contract should reject this prior to lookup;
        // never arbitrarily select one if that invariant regresses.
        return Err(TYPE_SCOPE);
    }
    ensure_current(project, &root, &base)?;
    Ok(ModuleTypeLookup {
        scope: "checked-local-file-import-graph", snapshot_sha256: base.sha.clone(),
        inputs: snapshot_inputs(&base), name: name.to_owned(), module_file: resolved_file.map(str::to_owned),
        qualified_from: qualifier.map(|(from, _)| from.to_owned()),
        qualified: qualifier.map(|(_, alias)| format!("{alias}.{name}")),
        status: match candidates.len() { 0 => "unknown", 1 => "unique", _ => "ambiguous" }, candidates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("wang-module-type-{}-{n}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("wang.toml"), "[package]\nname = \"LookupFixture\"\nstable_id = \"test.lookup.fixture\"\nversion = \"1.0.0\"\nentry = \"Main.wang\"\n").unwrap();
            fs::write(dir.join("Main.wang"), "import \"A.wang\" as First; import \"B.wang\" as Second; fn main() {}\n").unwrap();
            fs::write(dir.join("A.wang"), "// 骨骼\n@WangSymbol(id = \"bone\") pub class Bone { Value:int32; }\n").unwrap();
            fs::write(dir.join("B.wang"), "@WangSymbol(id = \"bone\") pub class Bone { Weight:float64; }\n").unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["Main.wang", "A.wang", "B.wang", "wang.toml"] { let _ = fs::remove_file(self.0.join(name)); }
            let _ = fs::remove_dir(&self.0);
        }
    }
    #[test]
    fn equal_names_in_two_modules_have_distinct_exact_sites() {
        let f = Fixture::new();
        let all = lookup_module_type(&f.0, None, "Bone", None).unwrap();
        assert_eq!(all.status, "ambiguous");
        assert_eq!(all.candidates.len(), 2);
        assert_ne!(all.candidates[0].stable_symbol_id, all.candidates[1].stable_symbol_id);
        assert!(all.candidates.iter().all(|row| row.stable_symbol_id.as_deref().is_some_and(|id| id.starts_with("wsym1:"))));
        assert_eq!(all.candidates[0].stable_package_id, all.candidates[1].stable_package_id);
        for row in &all.candidates {
            let text = fs::read_to_string(f.0.join(&row.module_file)).unwrap();
            assert_eq!(&text[row.name_start..row.name_end], "Bone");
            let one = lookup_module_type(&f.0, Some(&row.module_file), "Bone", Some(&all.snapshot_sha256)).unwrap();
            assert_eq!(one.status, "unique");
            assert_eq!(one.candidates[0].stable_symbol_id, row.stable_symbol_id);
        }
        let first = lookup_qualified_module_type(&f.0, "Main.wang", "First.Bone", Some(&all.snapshot_sha256)).unwrap();
        assert_eq!(first.status, "unique");
        assert_eq!(first.candidates[0].module_file, "A.wang");
        let second = lookup_qualified_module_type(&f.0, "Main.wang", "Second.Bone", Some(&all.snapshot_sha256)).unwrap();
        assert_eq!(second.candidates[0].module_file, "B.wang");
        assert!(lookup_qualified_module_type(&f.0, "Main.wang", "first.Bone", None).is_err());
        assert_eq!(lookup_module_type(&f.0, None, "bone", None).unwrap().status, "unknown");
        assert!(lookup_module_type(&f.0, Some("a.wang"), "Bone", None).is_err());
        fs::write(f.0.join("A.wang"), "pub class Bone { Other:int32; }\n").unwrap();
        assert_eq!(lookup_module_type(&f.0, None, "Bone", Some(&all.snapshot_sha256)).unwrap_err().code, STALE.code);
        fs::write(f.0.join("A.wang"), "pub class Bone { Value:int32; } pub class Bone { Other:int32; }\n").unwrap();
        assert!(lookup_module_type(&f.0, None, "Bone", None).is_err());
    }
}
