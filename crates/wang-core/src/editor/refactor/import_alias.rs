// Draft child of editor::refactor; no workspace mutation.
// Explicit local file import + checker-observed nominal and ordinary qualified bindings.
// The existing checked snapshot, edit_plan, and final snapshot verification
// provide exact byte/hash custody. Other alias uses refuse rather than guess.
use super::*;

pub const ALIAS_FORMAT: &str = "wang-refactor-import-alias/1";
const ALIAS_SITE: Refusal = Refusal { code: "E_IMPORT_ALIAS_SITE", message: "select one explicit local file import alias" };
const ALIAS_SCOPE: Refusal = Refusal { code: "E_IMPORT_ALIAS_SCOPE", message: "an alias occurrence is outside the checked qualified-binding or proven local-binding lane" };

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
    pub checked_qualifier_count: usize,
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
    if !unit.source_file_aliases.contains(old){return Err(ALIAS_SITE);}
    let (original,evidence) = check_import_alias(modules.clone(), &base.loaded,owner,old,target).map_err(|_| CHECK)?;
    // A string-based reflection contract cannot prove that an alias spelling
    // has no runtime meaning; refuse rather than alter or preserve it blindly.
    if !evidence.valid||original.resolutions.iter().any(|r| matches!(r, Res::Builtin { name } if name.starts_with("Reflect."))) { return Err(ALIAS_SCOPE); }
    let prior=evidence.sites;
    let mut edited = BTreeSet::from([(token.start, token.end)]);
    for &span in prior.keys() {
        if !edited.insert(span) { return Err(ALIAS_SCOPE); }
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
    let (after,after_evidence)=check_import_alias(overlay.clone(),&base.loaded,owner,replacement,target).map_err(|_|PATCH)?;
    if strict&&!crate::ownership::check(&after).is_empty(){return Err(PATCH);}
    if !after_evidence.valid||!same_qualifier_bindings(&prior,&after_evidence.sites){return Err(PATCH);}
    let after_sites=after_evidence.sites;
    // Since all new identifier tokens were introduced by our edits, verify
    // the edited graph's replacement token inventory too, and refuse any
    // newly unbound reference.
    let new_decl = explicit_alias_token(&overlay[owner], replacement).map_err(|_| PATCH)?;
    let mut new_edited = BTreeSet::from([(new_decl.start, new_decl.end)]);
    for &span in after_sites.keys(){new_edited.insert(span);}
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
        scope: if prior.len()==qualifier_call_count(&prior){"checked-explicit-local-file-import-direct-calls"}else{"checked-explicit-local-file-import-qualifiers"},
        snapshot_sha256: base.sha.clone(), plan_sha256: hex(&hash.finalize()),
        inputs: snapshot_inputs(&base), import_file: base.names[owner].clone(),
        target_file: base.names[target].clone(), old: old.to_owned(),
        replacement: replacement.to_owned(),
        declaration: SymbolSite { path: file.to_owned(), start: token.start as usize, end: token.end as usize },
        checked_call_count:qualifier_call_count(&prior),checked_qualifier_count:prior.len(), file:file_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(main: &str) -> Self {
            use std::sync::atomic::{AtomicU64,Ordering};
            static NEXT:AtomicU64=AtomicU64::new(0);
            let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let root=std::env::temp_dir().canonicalize().unwrap();
            let dir=(0..16).find_map(|_|{
                let sequence=NEXT.fetch_add(1,Ordering::Relaxed);
                let path=root.join(format!("wang-alias-{}-{n}-{sequence}",std::process::id()));
                match fs::create_dir(&path){Ok(())=>Some(path),Err(e)if e.kind()==std::io::ErrorKind::AlreadyExists=>None,Err(e)=>panic!("fixture: {e}")}
            }).expect("unique alias fixture");
            fs::write(dir.join("wang.toml"), "[package]\nname = \"AliasFixture\"\nentry = \"Main.wang\"\n").unwrap();
            fs::write(dir.join("Logic.wang"), "pub fn Value() -> int32 { return 7; }\n").unwrap();
            fs::write(dir.join("Main.wang"), main).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["Main.wang", "Logic.wang", "Other.wang", "wang.toml"] { let _ = fs::remove_file(self.0.join(name)); }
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
    fn typed_nominal_constructor_enum_static_and_shadow_exact() {
        let text=r#"import "Logic.wang" as bones;
import "Other.wang" as Other;
class ReaderImpl implements bones.Reader {
 Value:int32;
 pub fn Read() -> int32 { return self.Value; }
}
fn Use(value:bones.Bone) -> int32 { return value.Value; }
fn main() {
 const p:bones.Point = new bones.Point {X:1};
 const bone:bones.Bone = new bones.Bone {Value:2};
 const other:Other.Bone = new Other.Bone {Value:3};
 const mode:bones.Mood = bones.Mood.Ready;
 const reader:bones.Reader = new ReaderImpl {Value:4};
 const erased:any = new bones.Bone {Value:5};
 const casted = erased as bones.Bone;
 bones.Counter = 6;
 Io.Println(Use(bone)+p.X+other.Value+bones.Counter+reader.Read()+casted.Value+bones.Make().Value);
 {
  const bones:bones.Bone = new bones.Bone {Value:9};
  Io.Println(bones.Value);
 }
 Io.Println("bones.Bone");
}
"#;
        let f=Fixture::new(text);
        fs::write(f.0.join("Logic.wang"),r#"
pub class Bone { Value:int32; }
pub struct Point { X:int32; }
pub interface Reader { fn Read() -> int32; }
pub enum Mood { Ready = 1, Busy = 2 }
pub var Counter:int32 = 7;
pub fn Make() -> Bone { return new Bone {Value:8}; }
"#).unwrap();
        fs::write(f.0.join("Other.wang"),"pub class Bone { Value:int32; }").unwrap();
        let plan=plan_import_alias(&f.0,"Main.wang","bones","Bones",None).unwrap();
        assert_eq!(plan.checked_call_count,1);
        assert_eq!(plan.checked_qualifier_count,16);
        assert_eq!(plan.file.edits.len(),17);
        let (_,output)=plan_file("Main.wang",text,plan.file.edits.clone()).unwrap();
        assert!(output.contains("implements Bones.Reader"));
        assert!(output.contains("value:Bones.Bone"));
        assert!(output.contains("new Bones.Point"));
        assert!(output.contains("as Bones.Bone"));
        assert!(output.contains("Bones.Mood.Ready"));
        assert!(output.contains("Bones.Counter = 6"));
        assert!(output.contains("Other.Bone"));
        assert!(output.contains("const bones:Bones.Bone = new Bones.Bone"));
        assert!(output.contains("Io.Println(bones.Value)"));
        assert!(output.contains(r#""bones.Bone""#));
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),text);
        assert!(plan_import_alias(&f.0,"Main.wang","bones","Bone",None).is_err());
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
