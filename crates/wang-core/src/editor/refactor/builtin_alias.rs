// Exact compiler-owned embedded module alias migration, not a Git dependency
// or virtual stdlib source edit. Same checked direct-call lane as import_alias.
use super::*;
use super::import_alias::prove_coverage;
use crate::ast::ImportPath;

pub const BUILTIN_ALIAS_FORMAT: &str = "wang-refactor-builtin-alias/1";
const BUILTIN_SITE: Refusal = Refusal { code: "E_BUILTIN_ALIAS_SITE", message: "select one exact locally declared compiler-embedded package alias" };

#[derive(Debug, Serialize)]
pub struct BuiltinAliasPlan {
    pub scope: &'static str,
    pub snapshot_sha256: String,
    pub plan_sha256: String,
    pub inputs: Vec<SnapshotInput>,
    pub source_file: String,
    pub builtin_name: String,
    pub builtin_policy: String,
    pub builtin_version: String,
    pub builtin_source_sha256: String,
    pub old_package: String,
    pub old_alias: String,
    pub replacement_alias: String,
    pub checked_call_count: usize,
    pub checked_qualifier_count:usize,
    pub file: PlannedFile,
}
struct Decl {
    package: &'static crate::builtin_packages::BuiltinPackage,
    declared: String,
    package_token: Span,
    explicit_alias: Option<Span>,
}
fn declaration(unit: &ModuleUnit, old: &str) -> Result<Decl, Refusal> {
    let mut matches = unit.ast.items.iter().filter_map(|item| {
        let Item::Import(import) = item else { return None; };
        let ImportPath::Package(name) = &import.path else { return None; };
        (import.alias.as_deref().unwrap_or(name) == old).then_some((import, name))
    });
    let (import, declared) = matches.next().ok_or(BUILTIN_SITE)?;
    if matches.next().is_some() { return Err(BUILTIN_SITE); }
    let package=crate::builtin_packages::lookup_migration(declared).ok_or(BUILTIN_SITE)?;
    let (tokens, diagnostics) = lexer::lex_range(unit.source.clone(), import.span.start as usize, import.span.end as usize);
    if has_errors(&diagnostics) { return Err(BUILTIN_SITE); }
    let [start, token, remainder @ ..] = tokens.as_slice() else { return Err(BUILTIN_SITE); };
    if !matches!(start.kind, TokenKind::Import) || !matches!(&token.kind, TokenKind::Ident(name) if name == declared) {
        return Err(BUILTIN_SITE);
    }
    let explicit_alias = if import.alias.is_some() {
        let [as_token, alias_token, ..] = remainder else { return Err(BUILTIN_SITE); };
        if !matches!(as_token.kind, TokenKind::As) || !matches!(&alias_token.kind, TokenKind::Ident(name) if name == old) {
            return Err(BUILTIN_SITE);
        }
        Some(alias_token.span)
    } else { None };
    Ok(Decl { package, declared: declared.clone(), package_token: token.span, explicit_alias })
}
fn alias_occurrences(unit: &ModuleUnit, alias: &str, decl: &Decl,
    calls: &checker::QualifierSites) -> Result<BTreeSet<(u32,u32)>, Refusal> {
    let mut result = BTreeSet::new();
    if decl.declared == alias { result.insert((decl.package_token.start,decl.package_token.end)); }
    if let Some(token) = decl.explicit_alias { result.insert((token.start,token.end)); }
    for &span in calls.keys(){
        if !result.insert(span){return Err(BUILTIN_SITE);}
    }
    prove_coverage(unit, alias, &result)?;
    Ok(result)
}
pub fn plan_builtin_alias(project: &Path, file: &str, old: &str,
    replacement: &str, expected: Option<&str>) -> Result<BuiltinAliasPlan, Refusal> {
    plan_builtin_alias_mode(project,file,old,replacement,expected,false)
}
pub(super) fn plan_builtin_alias_mode(project:&Path,file:&str,old:&str,
    replacement:&str,expected:Option<&str>,strict:bool)->Result<BuiltinAliasPlan,Refusal> {
    if path_label(Path::new(file)).as_deref() != Some(file) { return Err(INPUT); }
    if !validate_name(old) || !validate_name(replacement)
        || !loader::is_pascal_module_name(replacement) { return Err(NAME); }
    let (root, base) = open_snapshot_mode(project, expected, true)?;
    let owner = base.names.iter().position(|x| x == file).ok_or(BUILTIN_SITE)?;
    let modules = &base.loaded.modules;
    let unit = &modules[owner];
    if embedded_descriptor(unit).is_some() || (old!=replacement&&used_ident(&unit.source, replacement)) { return Err(NAME); }
    let decl = declaration(unit, old)?;
    let package = decl.package;
    if old==replacement&&(decl.explicit_alias.is_none()||decl.declared==package.name){return Err(NAME);}
    // The exact manifest must not declare either spelling as an external key.
    // Both import spellings must grant the same unchanged package capability.
    if base.loaded.manifest.dependencies.contains_key(&decl.declared)
        || base.loaded.manifest.dependencies.contains_key(package.name)
        || !base.loaded.manifest.modules.is_allowed_migration(&decl.declared,None)
        || !base.loaded.manifest.modules.is_allowed_migration(package.name,None)
        || loader::check_canonical_import_alias(package.name,replacement).is_err() {
        return Err(BUILTIN_SITE);
    }
    let target = *unit.aliases.get(old).ok_or(BUILTIN_SITE)?;
    if modules.get(target).and_then(embedded_descriptor).is_none_or(|d| d.name != package.name || d.policy_name != package.policy_name) {
        return Err(BUILTIN_SITE);
    }
    if unit.source_file_aliases.contains(old){return Err(BUILTIN_SITE);}
    let (original,evidence)=check_import_alias(modules.clone(),&base.loaded,owner,old,target).map_err(|_|CHECK)?;
    if !evidence.valid||!exact_byte_reflections(&original,&evidence.byte_reflections){return Err(SCOPE);}
    let prior_reflections=evidence.byte_reflections;
    let prior=evidence.sites;
    let _ = alias_occurrences(unit, old, &decl, &prior)?;
    let mut edits = Vec::new();
    let mut edit = |span: Span, before: &str, after: &str| {
        if before != after { edits.push(RawEdit { start: span.start as usize, end: span.end as usize, old: before.to_owned(), replacement: after.to_owned() }); }
    };
    match decl.explicit_alias {
        Some(token) => {
            edit(decl.package_token, &decl.declared, package.name);
            edit(token, old, replacement);
        }
        None => {
            let text = if replacement == package.name { package.name.to_owned() } else { format!("{} as {replacement}",package.name) };
            edit(decl.package_token, &decl.declared, &text);
        }
    }
    for &(start,end) in prior.keys(){edit(Span{start,end},old,replacement);}
    let (file_plan, replaced) = plan_file(file, &unit.source.text, edits).map_err(|_| BOUNDS)?;
    let bytes: usize = modules.iter().map(|m| m.source.text.len()).sum();
    if (bytes-unit.source.text.len()).checked_add(replaced.len()).filter(|n| *n<=loader::REFACTOR_INPUT_BYTES).is_none() {
        return Err(BOUNDS);
    }
    let mut overlay = modules.clone();
    let source = SourceFile::new(unit.source.path.clone(), replaced);
    let (ast,diagnostics)=parser::parse_file(source.clone());
    if has_errors(&diagnostics) { return Err(PATCH); }
    overlay[owner].source=source;
    overlay[owner].ast=ast;
    if overlay[owner].aliases.remove(old)!=Some(target)
        || overlay[owner].aliases.insert(replacement.to_owned(),target).is_some()
        || overlay[owner].source_file_aliases.contains(old)
        || overlay[owner].source_file_aliases.contains(replacement) { return Err(PATCH); }
    let new_decl=declaration(&overlay[owner],replacement).map_err(|_|PATCH)?;
    if new_decl.declared != package.name || new_decl.package.name != package.name || new_decl.package.policy_name != package.policy_name {
        return Err(PATCH);
    }
    let (after,evidence)=check_import_alias(overlay.clone(),&base.loaded,owner,replacement,target).map_err(|_|PATCH)?;
    if strict&&!crate::ownership::check(&after).is_empty(){return Err(PATCH);}
    if !after.modules[owner].package_imports.iter().any(|(name,id)|name==package.name&&*id==target){return Err(PATCH);}
    if !evidence.valid||!same_qualifier_bindings(&prior,&evidence.sites)||!exact_byte_reflections(&after,&evidence.byte_reflections)||!same_byte_reflections(&prior_reflections,&evidence.byte_reflections,owner,&file_plan){return Err(PATCH);}
    let after_sites=evidence.sites;
    alias_occurrences(&overlay[owner],replacement,&new_decl,&after_sites).map_err(|_| PATCH)?;
    ensure_current(project,&root,&base)?;
    let mut hash=Sha256::new();
    hash.update(b"wang-refactor-builtin-alias/1\0");
    let builtin_sha=hex(&Sha256::digest(package.source.as_bytes()));
    for field in [base.sha.as_str(),file,package.name,package.policy_name,package.version,builtin_sha.as_str(),
        decl.declared.as_str(),old,replacement,file_plan.base_sha256.as_str(),file_plan.result_sha256.as_str()] {
        hash_field(&mut hash,field.as_bytes());
    }
    hash_count(&mut hash,file_plan.edits.len());
    for e in &file_plan.edits { hash_count(&mut hash,e.start); hash_count(&mut hash,e.end); }
    Ok(BuiltinAliasPlan {
        scope: "checked-local-file-with-exact-compiler-embedded-imports",
        snapshot_sha256:base.sha.clone(),plan_sha256:hex(&hash.finalize()),inputs:snapshot_inputs(&base),
        source_file:file.to_owned(), builtin_name:package.name.to_owned(),builtin_policy:package.policy_name.to_owned(),
        builtin_version:package.version.to_owned(),builtin_source_sha256:builtin_sha,
        old_package:decl.declared,old_alias:old.to_owned(),replacement_alias:replacement.to_owned(),
        checked_call_count:qualifier_call_count(&prior),checked_qualifier_count:prior.len(),file:file_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs,time::{SystemTime,UNIX_EPOCH}};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(code:&str,config:&str)->Self {
            use std::sync::atomic::{AtomicU64,Ordering};
            static NEXT:AtomicU64=AtomicU64::new(0);
            let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let root=std::env::temp_dir().canonicalize().unwrap();
            let dir=(0..16).find_map(|_|{
                let sequence=NEXT.fetch_add(1,Ordering::Relaxed);
                let path=root.join(format!("wang-builtin-alias-{}-{n}-{sequence}",std::process::id()));
                match fs::create_dir(&path){Ok(())=>Some(path),Err(e)if e.kind()==std::io::ErrorKind::AlreadyExists=>None,Err(e)=>panic!("fixture: {e}")}
            }).expect("unique builtin alias fixture");
            fs::write(dir.join("wang.toml"),format!("[package]\nname = \"embedded-alias-fixture\"\nentry = \"Main.wang\"\n{config}")).unwrap();
            fs::write(dir.join("Main.wang"),code).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["Main.wang","wang.toml","wang.lock"] { let _=fs::remove_file(self.0.join(name)); }
            let _=fs::remove_dir(&self.0);
        }
    }
    #[test]
    fn legacy_builtin_implicit_and_explicit_names_exact() {
        for (code,old,replacement,canonical,expected) in [
            ("import baseenc; fn main() { const codec = baseenc.base64(true); }\n","baseenc","BaseEnc","BaseEnc","import BaseEnc; fn main() { const codec = BaseEnc.base64(true); }\n"),
            ("import baseenc as BaseEnc; fn main() { const codec = BaseEnc.base64(true); }\n","BaseEnc","BaseEnc","BaseEnc","import BaseEnc as BaseEnc; fn main() { const codec = BaseEnc.base64(true); }\n"),
            ("import io as streams; fn main() { const s = streams.read_all(\"never-executed\"); }\n","streams","IoStreams","IoStreams","import IoStreams as IoStreams; fn main() { const s = IoStreams.read_all(\"never-executed\"); }\n"),
        ] {
            let f=Fixture::new(code,"");
            let p=plan_builtin_alias(&f.0,"Main.wang",old,replacement,None).unwrap();
            assert_eq!(p.builtin_name,canonical);
            assert_eq!(p.builtin_policy,format!("package:{canonical}"));
            assert_eq!(p.checked_call_count,1);
            assert!(p.inputs.iter().any(|i|i.path == format!("<wang-stdlib>/{canonical}.wang")));
            let (_,out)=plan_file("Main.wang",code,p.file.edits).unwrap();
            assert_eq!(out,expected);
            assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),code);
            assert!(plan_import_alias(&f.0,"Main.wang",old,replacement,None).is_err());
        }
    }
    #[test]
    fn embedded_nominal_annotation_constructor_exact(){
        let code=r#"import csvstream;
fn empty() -> csvstream.Batch {
    return new csvstream.Batch { ok: true, code: "", record: 0, column: 0, rows: List.New() };
}
fn main() {}
"#;
        let f=Fixture::new(code,"");
        let plan=plan_builtin_alias(&f.0,"Main.wang","csvstream","CsvStream",None).unwrap();
        assert_eq!(plan.checked_call_count,0);
        assert_eq!(plan.checked_qualifier_count,2);
        assert_eq!(plan.file.edits.len(),3);
        let (_,output)=plan_file("Main.wang",code,plan.file.edits).unwrap();
        assert!(output.contains("-> CsvStream.Batch"));
        assert!(output.contains("new CsvStream.Batch"));
        assert_eq!(plan.builtin_policy,"package:CsvStream");
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),code);
    }
    #[test]
    fn builtin_alias_static_byte_typeof_exact_scope() {
        let text=r#"import baseenc;
fn main(){
 const local:bytes=b"f";
 Io.Println(baseenc.base64(true).encode(local));
 AssertEq(Reflect.TypeOf(local),"byte[]");
}
"#;
        let f=Fixture::new(text,"");
        let p=plan_builtin_alias(&f.0,"Main.wang","baseenc","BaseEnc",None).unwrap();
        assert_eq!(p.file.edits.len(),2);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("AssertEq(Reflect.TypeOf(local),\"byte[]\");"));
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),text);
    }
    #[test]
    fn retired_builtin_ordinary_diagnostic_and_explicit_migration_keeps_deny() {
        let code="import baseenc; fn main() { const codec=baseenc.base64(true); }";
        let f=Fixture::new(code,"");
        let project=Project::discover(&f.0).unwrap();
        let errors=crate::driver::build_project(&project,None).err().expect("ordinary rejects retired module");
        assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_LEGACY_MODULE_NAME")));
        let plan=plan_builtin_alias(&f.0,"Main.wang","baseenc","BaseEnc",None).unwrap();
        let (_,actual)=plan_file("Main.wang",code,plan.file.edits).unwrap();
        fs::write(f.0.join("Main.wang"),actual).unwrap();
        assert!(crate::driver::build_project(&project,None).is_ok());
        let f=Fixture::new(code,"[modules]\nallow=[\"package:BaseEnc\"]\ndeny=[\"baseenc\"]\n");
        let error=Project::discover(&f.0).err().expect("retired deny refuses before admission");
        assert!(error.contains("E_MODULE_POLICY_NAME"));
        assert!(plan_builtin_alias(&f.0,"Main.wang","baseenc","BaseEnc",None).is_err());
        let f=Fixture::new(code,"[modules]\nallow=[\"package:BaseEnc\"]\ndeny=[\"package:BaseEnc\"]\n");
        assert!(plan_builtin_alias(&f.0,"Main.wang","baseenc","BaseEnc",None).is_err());
        let linked=[("Main.wang".into(),code.into())];
        assert!(crate::driver::build_sources("Main.wang",&linked).err().unwrap().iter().any(|e|e.code.as_deref()==Some("E_LEGACY_MODULE_NAME")));
        let valid=[("Main.wang".into(),"import BaseEnc; fn main() { const codec=BaseEnc.base64(true); }".into())];
        assert!(crate::driver::build_sources("Main.wang",&valid).is_ok());
    }
    #[test]
    fn external_policy_collision_wrong_case_and_native_namespace_refuse() {
        let code="import io; fn main() { const s=io.read_all(\"never\"); }";
        let f=Fixture::new(code,"[modules]\nallow = [\"Io\"]\n");
        assert!(plan_builtin_alias(&f.0,"Main.wang","io","IoStreams",None).is_err());
        let f=Fixture::new(code,"");
        assert!(plan_builtin_alias(&f.0,"Main.wang","io","Io",None).is_err());
        assert!(plan_builtin_alias(&f.0,"Main.wang","IO","IoStreams",None).is_err());
        let f=Fixture::new(code,"[dependencies]\nio = {path=\"missing\"}\n");
        assert!(plan_builtin_alias(&f.0,"Main.wang","io","IoStreams",None).is_err());
        let f=Fixture::new("import External; fn main() {}","[dependencies]\nExternal = {path=\"missing\"}\n");
        assert!(plan_builtin_alias(&f.0,"Main.wang","External","ExternalNew",None).is_err());
    }
}
