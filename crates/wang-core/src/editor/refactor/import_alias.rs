// Draft child of editor::refactor; no workspace mutation.
// Explicit local file import + checked ordinary qualified direct calls only.
// The existing checked snapshot, edit_plan, and final snapshot verification
// provide exact byte/hash custody. Other alias uses refuse rather than guess.
use super::*;

pub const ALIAS_FORMAT: &str = "wang-refactor-import-alias/1";
const ALIAS_SITE: Refusal = Refusal { code: "E_IMPORT_ALIAS_SITE", message: "select one explicit local file import alias" };
const ALIAS_SCOPE: Refusal = Refusal { code: "E_IMPORT_ALIAS_SCOPE", message: "an alias occurrence is outside the checked direct-call or proven local-binding lane" };

#[derive(Debug, Serialize)]
pub struct ImportAliasPlan {
    pub scope: &'static str,
    pub snapshot_sha256: String,
    pub plan_sha256: String,
    pub inputs: Vec<SnapshotInput>,
    pub import_file: String,
    pub target_file: String,
    pub old: String,
    pub replacement: String,
    pub declaration: SymbolSite,
    pub checked_call_count: usize,
    pub file: PlannedFile,
}

fn explicit_alias_token(unit: &ModuleUnit, alias: &str) -> Result<Span, Refusal> {
    use crate::ast::ImportPath;
    let mut matches = unit.ast.items.iter().filter_map(|item| {
        let Item::Import(import) = item else { return None; };
        if import.alias.as_deref() != Some(alias)
            || !matches!(&import.path, ImportPath::File(_)) { return None; }
        Some(import)
    });
    let import = matches.next().ok_or(ALIAS_SITE)?;
    if matches.next().is_some() { return Err(ALIAS_SITE); }
    let (tokens, diagnostics) = lexer::lex_range(unit.source.clone(), import.span.start as usize, import.span.end as usize);
    if has_errors(&diagnostics) { return Err(ALIAS_SITE); }
    let mut sites = tokens.windows(2).filter_map(|pair| {
        (matches!(pair[0].kind, TokenKind::As)
         && matches!(&pair[1].kind, TokenKind::Ident(value) if value == alias))
            .then_some(pair[1].span)
    });
    let token = sites.next().ok_or(ALIAS_SITE)?;
    if sites.next().is_some() { return Err(ALIAS_SITE); }
    Ok(token)
}

/// Retain checked expression identity and member, not position (which moves).
fn qualified_sites(modules: &[ModuleUnit], program: &CheckedProject,
    owner: usize, alias: &str, target: usize) -> Result<BTreeMap<ExprId, (String, Span)>, Refusal> {
    qualified_sites_kind(modules, program, owner, alias, target, true)
}
pub(super) fn qualified_sites_kind(modules: &[ModuleUnit], program: &CheckedProject,
    owner: usize, alias: &str, target: usize, file_import: bool) -> Result<BTreeMap<ExprId, (String, Span)>, Refusal> {
    let unit = modules.get(owner).ok_or(ALIAS_SITE)?;
    if unit.aliases.get(alias) != Some(&target) || unit.source_file_aliases.contains(alias) != file_import {
        return Err(ALIAS_SITE);
    }
    let mut next = 0;
    let mut sites = BTreeMap::new();
    let mut invalid = false;
    for module in modules {
        let mut ast = module.ast.clone();
        ast.renumber_observed(&mut next, &mut |_, _| {}, &mut |expr| {
            if module.id != owner { return; }
            let ExprKind::Call { callee, .. } = &expr.kind else { return; };
            let ExprKind::Field { base, name: member } = &callee.kind else { return; };
            let ExprKind::Ident(spelling) = &base.kind else { return; };
            if spelling != alias { return; }
            let Some(Res::Fn { module: actual, name, is_extern: false, .. }) =
                program.resolutions.get(expr.id as usize) else { return; };
            if *actual != target || name != member { return; }
            let Some(token) = token_suffix(&unit.source, base.span, alias) else {
                invalid = true; return;
            };
            if sites.insert(expr.id, (member.clone(), token)).is_some() { invalid = true; }
        });
    }
    if invalid { return Err(ALIAS_SCOPE); }
    Ok(sites)
}

/// A non-edited old identifier must be an actual local binding or a known
/// local field/method token from the existing scope-aware editor index. Every
/// other candidate (including types/annotations/uninstantiated bodies)
/// refuses. Literal text/comment spans never enter this lexer traversal.
/// Interpolation is re-lexed exactly like the Index builder.
pub(super) fn prove_coverage(unit: &ModuleUnit, old: &str,
    edited: &BTreeSet<(u32, u32)>) -> Result<(), Refusal> {
    let index = crate::editor::Index::new(&unit.source.text).map_err(|_| ALIAS_SCOPE)?;
    let map = crate::editor::utf16_map(&unit.source.text);
    let mut ranges = vec![(unit.source.code_start(), unit.source.text.len())];
    let mut seen_edits = BTreeSet::new();
    while let Some((start, end)) = ranges.pop() {
        let (tokens, diagnostics) = lexer::lex_range(unit.source.clone(), start, end);
        if has_errors(&diagnostics) { return Err(ALIAS_SCOPE); }
        for token in tokens {
            match token.kind {
                TokenKind::Ident(value) if value == old => {
                    let span = (token.span.start, token.span.end);
                    if edited.contains(&span) { seen_edits.insert(span); continue; }
                    let pos = *map.get(span.0 as usize).ok_or(ALIAS_SCOPE)?;
                    let symbol = index.query(pos, None).map_err(|_| ALIAS_SCOPE)?;
                    if symbol.name != old || !symbol.offsets.contains(&pos)
                        || !matches!(symbol.kind, "local" | "parameter" | "loop" | "field" | "method")
                    { return Err(ALIAS_SCOPE); }
                }
                TokenKind::Str(parts) => ranges.extend(parts.into_iter().filter_map(|part| {
                    let StrPart::Expr(_, span) = part else { return None; };
                    Some((span.start as usize, span.end as usize))
                })),
                _ => {}
            }
        }
    }
    if &seen_edits != edited { return Err(ALIAS_SCOPE); }
    Ok(())
}

pub fn plan_import_alias(project: &Path, file: &str, old: &str,
    replacement: &str, expected: Option<&str>) -> Result<ImportAliasPlan, Refusal> {
    plan_import_alias_mode(project,file,old,replacement,expected,false)
}
pub(super) fn plan_import_alias_mode(project: &Path,file:&str,old:&str,
    replacement:&str,expected:Option<&str>, strict:bool)->Result<ImportAliasPlan,Refusal> {
    if path_label(Path::new(file)).as_deref() != Some(file) { return Err(INPUT); }
    if old == replacement || !validate_name(old) || !validate_name(replacement)
        || !replacement.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        || !replacement.bytes().all(|b| b.is_ascii_alphanumeric()) { return Err(NAME); }
    let (root, base) = open_snapshot(project, expected)?;
    let owner = base.names.iter().position(|x| x == file).ok_or(ALIAS_SITE)?;
    let modules = &base.loaded.modules;
    let unit = &modules[owner];
    // Conservative initial rule: fresh identifier anywhere in frozen graph.
    // Avoid capture in value/type/namespace and uninstantiated template scope.
    if modules.iter().any(|unit| used_ident(&unit.source, replacement)) { return Err(NAME); }
    let token = explicit_alias_token(unit, old)?;
    let target = *unit.aliases.get(old).ok_or(ALIAS_SITE)?;
    if target == owner || target >= modules.len() { return Err(ALIAS_SITE); }
    let original = check(modules.clone(), &base.loaded).map_err(|_| CHECK)?;
    // A string-based reflection contract cannot prove that an alias spelling
    // has no runtime meaning; refuse rather than alter or preserve it blindly.
    if original.resolutions.iter().any(|r| matches!(r, Res::Builtin { name } if name.starts_with("Reflect."))) { return Err(ALIAS_SCOPE); }
    let prior = qualified_sites(modules, &original, owner, old, target)?;
    let mut edited = BTreeSet::from([(token.start, token.end)]);
    for (_, span) in prior.values() {
        if !edited.insert((span.start, span.end)) { return Err(ALIAS_SCOPE); }
    }
    if edited.len() > MAX_EDITS { return Err(BOUNDS); }
    prove_coverage(unit, old, &edited)?;
    let source_edits = edited.iter().map(|&(start, end)| RawEdit {
        start: start as usize, end: end as usize,
        old: old.to_owned(), replacement: replacement.to_owned(),
    }).collect();
    let (file_plan, replaced) = plan_file(file, &unit.source.text, source_edits).map_err(|_| BOUNDS)?;
    let mut overlay = modules.clone();
    let bytes: usize = modules.iter().map(|m| m.source.text.len()).sum();
    if (bytes - unit.source.text.len()).checked_add(replaced.len()).filter(|n| *n <= loader::REFACTOR_INPUT_BYTES).is_none() {
        return Err(BOUNDS);
    }
    let source = SourceFile::new(unit.source.path.clone(), replaced);
    let (ast, diagnostics) = parser::parse_file(source.clone());
    if has_errors(&diagnostics) { return Err(PATCH); }
    overlay[owner].source = source;
    overlay[owner].ast = ast;
    if overlay[owner].aliases.remove(old) != Some(target)
        || !overlay[owner].source_file_aliases.remove(old)
        || overlay[owner].aliases.insert(replacement.to_owned(), target).is_some()
        || !overlay[owner].source_file_aliases.insert(replacement.to_owned()) { return Err(PATCH); }
    explicit_alias_token(&overlay[owner], replacement).map_err(|_| PATCH)?;
    let after = check(overlay.clone(), &base.loaded).map_err(|_| PATCH)?;
    if strict && !crate::ownership::check(&after).is_empty() { return Err(PATCH); }
    let after_sites = qualified_sites(&overlay, &after, owner, replacement, target).map_err(|_| PATCH)?;
    if !prior.iter().map(|(id, (member, _))| (id, member)).eq(
        after_sites.iter().map(|(id, (member, _))| (id, member))) { return Err(PATCH); }
    // Since all new identifier tokens were introduced by our edits, verify
    // the edited graph's replacement token inventory too, and refuse any
    // newly unbound reference.
    let new_decl = explicit_alias_token(&overlay[owner], replacement).map_err(|_| PATCH)?;
    let mut new_edited = BTreeSet::from([(new_decl.start, new_decl.end)]);
    for (_, span) in after_sites.values() { new_edited.insert((span.start, span.end)); }
    prove_coverage(&overlay[owner], replacement, &new_edited).map_err(|_| PATCH)?;
    ensure_current(project, &root, &base)?;
    let mut hash = Sha256::new();
    hash.update(b"wang-refactor-import-alias/1\0");
    for value in [&base.sha, &base.names[owner], &base.names[target], &file_plan.base_sha256, &file_plan.result_sha256] {
        hash_field(&mut hash, value.as_bytes());
    }
    hash_field(&mut hash, old.as_bytes());
    hash_field(&mut hash, replacement.as_bytes());
    hash_count(&mut hash, file_plan.edits.len());
    for edit in &file_plan.edits {
        hash_count(&mut hash, edit.start);
        hash_count(&mut hash, edit.end);
    }
    Ok(ImportAliasPlan {
        scope: "checked-explicit-local-file-import-direct-calls",
        snapshot_sha256: base.sha.clone(), plan_sha256: hex(&hash.finalize()),
        inputs: snapshot_inputs(&base), import_file: base.names[owner].clone(),
        target_file: base.names[target].clone(), old: old.to_owned(),
        replacement: replacement.to_owned(),
        declaration: SymbolSite { path: file.to_owned(), start: token.start as usize, end: token.end as usize },
        checked_call_count: prior.len(), file: file_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(main: &str) -> Self {
            let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("wang-alias-{}-{n}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("wang.toml"), "[package]\nname = \"AliasFixture\"\nentry = \"Main.wang\"\n").unwrap();
            fs::write(dir.join("Logic.wang"), "pub fn Value() -> int32 { return 7; }\n").unwrap();
            fs::write(dir.join("Main.wang"), main).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["Main.wang", "Logic.wang", "wang.toml"] { let _ = fs::remove_file(self.0.join(name)); }
            let _ = fs::remove_dir(&self.0);
        }
    }
    #[test]
    fn explicit_import_direct_calls_shadow_and_literal_preserved() {
        let text = "import \"Logic.wang\" as logic;\n// logic.Value()\nfn main() { Io.Println(logic.Value()); Io.Println(\"logic.Value()\"); { const logic = 9; Io.Println(logic); } Io.Println(\"number={logic.Value()}\"); }\n";
        let f = Fixture::new(text);
        let plan = plan_import_alias(&f.0, "Main.wang", "logic", "Logic", None).unwrap();
        assert_eq!(plan.checked_call_count, 2);
        assert_eq!(plan.file.edits.len(), 3);
        let (_, output) = plan_file("Main.wang", text, plan.file.edits.clone()).unwrap();
        assert!(output.contains("as Logic;"));
        assert!(output.contains("Io.Println(Logic.Value());"));
        assert!(output.contains("// logic.Value()"));
        assert!(output.contains("\"logic.Value()\""));
        assert!(output.contains("const logic = 9; Io.Println(logic);"));
        assert!(output.contains("number={Logic.Value()}"));
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(), text);
        let repeated = plan_import_alias(&f.0, "Main.wang", "logic", "Logic", Some(&plan.snapshot_sha256)).unwrap();
        assert_eq!(plan.plan_sha256, repeated.plan_sha256);
        fs::write(f.0.join("Logic.wang"), "pub fn Value() -> int32 { return 8; }\n").unwrap();
        assert_eq!(plan_import_alias(&f.0, "Main.wang", "logic", "Logic", Some(&plan.snapshot_sha256)).unwrap_err().code, STALE.code);
    }
    #[test]
    fn collision_native_name_wrong_case_and_unsupported_use_refuse() {
        let f = Fixture::new("import \"Logic.wang\" as logic;\nfn main() { const Logic = 1; Io.Println(logic.Value() + Logic); }\n");
        assert_eq!(plan_import_alias(&f.0, "Main.wang", "logic", "Logic", None).unwrap_err().code, NAME.code);
        assert_eq!(plan_import_alias(&f.0, "Main.wang", "logic", "Io", None).unwrap_err().code, NAME.code);
        assert_eq!(plan_import_alias(&f.0, "Main.wang", "Logic", "LogicModule", None).unwrap_err().code, ALIAS_SITE.code);
        let f = Fixture::new("import \"Logic.wang\" as logic;\nfn main() { const callback = logic.Value; Io.Println(callback()); }\n");
        // A first-class callable is outside the initial direct-call lane.
        assert!(plan_import_alias(&f.0, "Main.wang", "logic", "Logic", None).is_err());
    }
}
