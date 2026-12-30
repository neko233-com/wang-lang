// Draft child of editor::refactor; no workspace mutation.
// Explicit local migration of file import alias/stem + checked qualified bindings.
// The existing checked snapshot, edit_plan, and final snapshot verification
// provide exact byte/hash custody. Other alias uses refuse rather than guess.
use super::*;

pub const ALIAS_FORMAT: &str = "wang-refactor-import-alias/1";
const ALIAS_SITE: Refusal = Refusal { code: "E_IMPORT_ALIAS_SITE", message: "select one exact local file import alias or implicit stem" };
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

struct FileImportDecl{token:Span,explicit:bool}
fn file_alias_token(unit:&ModuleUnit,alias:&str)->Result<FileImportDecl,Refusal>{
    use crate::ast::ImportPath;
    let mut matches=unit.ast.items.iter().filter_map(|item|{
        let Item::Import(import)=item else{return None;};
        let ImportPath::File(path)=&import.path else{return None;};
        let visible=import.alias.as_deref().or_else(||Path::new(path).file_stem().and_then(|stem|stem.to_str()));
        (visible==Some(alias)).then_some(import)
    });
    let import=matches.next().ok_or(ALIAS_SITE)?;
    if matches.next().is_some(){return Err(ALIAS_SITE);}
    let (tokens,diagnostics)=lexer::lex_range(unit.source.clone(),import.span.start as usize,import.span.end as usize);
    if has_errors(&diagnostics){return Err(ALIAS_SITE);}
    if import.alias.is_none(){
        let [keyword,path,semi,eof]=tokens.as_slice()else{return Err(ALIAS_SITE);};
        if !matches!(keyword.kind,TokenKind::Import)||!matches!(&path.kind,TokenKind::Str(parts)if parts.iter().all(|p|matches!(p,StrPart::Text(_))))
            ||!matches!(semi.kind,TokenKind::Semi)||!matches!(eof.kind,TokenKind::Eof){return Err(ALIAS_SITE);}
        return Ok(FileImportDecl{token:path.span,explicit:false});
    }
    let mut sites=tokens.windows(2).filter_map(|pair|{
        (matches!(pair[0].kind,TokenKind::As)&&matches!(&pair[1].kind,TokenKind::Ident(value)if value==alias)).then_some(pair[1].span)
    });
    let token=sites.next().ok_or(ALIAS_SITE)?;
    if sites.next().is_some(){return Err(ALIAS_SITE);}
    Ok(FileImportDecl{token,explicit:true})
}

/// A non-edited old identifier must be an actual local binding or a known
/// local field/method token from the existing scope-aware editor index. Every
/// other candidate (including types/annotations/uninstantiated bodies)
/// refuses. Literal text/comment spans never enter this lexer traversal.
/// Interpolation is re-lexed exactly like the Index builder.
pub(super) fn prove_coverage(unit: &ModuleUnit, old: &str,
    edited: &BTreeSet<(u32, u32)>) -> Result<(), Refusal> {
    // All checker-proven raw qualifier tokens need no independent editor
    // name approximation. Only an uncovered token (e.g. a lexical shadow)
    // asks the existing bounded index for exact evidence.
    let mut index=None;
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
                    if index.is_none(){index=Some(crate::editor::Index::new(&unit.source.text).map_err(|_|ALIAS_SCOPE)?);}
                    let symbol=index.as_ref().ok_or(ALIAS_SCOPE)?.query(pos,None).map_err(|_| ALIAS_SCOPE)?;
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
    let (root,base)=open_snapshot_mode(project,expected,true)?;
    let owner = base.names.iter().position(|x| x == file).ok_or(ALIAS_SITE)?;
    let modules = &base.loaded.modules;
    let unit = &modules[owner];
    // Conservative initial rule: fresh identifier anywhere in frozen graph.
    // Avoid capture in value/type/namespace and uninstantiated template scope.
    if modules.iter().filter(|unit| embedded_descriptor(unit).is_none()).any(|unit| used_ident(&unit.source, replacement)) { return Err(NAME); }
    let declaration=file_alias_token(unit,old)?;
    let token=declaration.token;
    let target = *unit.aliases.get(old).ok_or(ALIAS_SITE)?;
    if embedded_descriptor(unit).is_some() || target == owner || target >= modules.len() || embedded_descriptor(&modules[target]).is_some() { return Err(ALIAS_SITE); }
    if !unit.source_file_aliases.contains(old){return Err(ALIAS_SITE);}
    let (original,evidence) = check_import_alias(modules.clone(), &base.loaded,owner,old,target).map_err(|_| CHECK)?;
    // A string-based reflection contract cannot prove that an alias spelling
    // has no runtime meaning; refuse rather than alter or preserve it blindly.
    if !evidence.valid||!exact_byte_reflections(&original,&evidence.byte_reflections) { return Err(ALIAS_SCOPE); }
    let prior_factory=evidence.editor_factory;
    let prior_reflections=evidence.byte_reflections;
    let prior=evidence.sites;
    let mut edited=BTreeSet::new();
    if declaration.explicit{edited.insert((token.start,token.end));}
    for &span in prior.keys() {
        if !edited.insert(span) { return Err(ALIAS_SCOPE); }
    }
    if edited.len()+usize::from(!declaration.explicit)>MAX_EDITS{return Err(BOUNDS);}
    prove_coverage(unit, old, &edited)?;
    let mut source_edits=edited.iter().map(|&(start,end)|RawEdit{
        start:start as usize,end:end as usize,old:old.to_owned(),replacement:replacement.to_owned()
    }).collect::<Vec<_>>();
    if !declaration.explicit{
        let raw=unit.source.text.get(token.start as usize..token.end as usize).ok_or(ALIAS_SITE)?;
        source_edits.push(RawEdit{start:token.start as usize,end:token.end as usize,
            old:raw.to_owned(),replacement:format!("{raw} as {replacement}")});
    }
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
    let canonical_decl=file_alias_token(&overlay[owner],replacement).map_err(|_|PATCH)?;
    if !canonical_decl.explicit{return Err(PATCH);}
    let (after,after_evidence)=check_import_alias(overlay.clone(),&base.loaded,owner,replacement,target).map_err(|_|PATCH)?;
    if strict&&!crate::ownership::check(&after).is_empty(){return Err(PATCH);}
    if !after_evidence.valid||prior_factory!=after_evidence.editor_factory||!same_qualifier_bindings(&prior,&after_evidence.sites)||!exact_byte_reflections(&after,&after_evidence.byte_reflections)||!same_byte_reflections(&prior_reflections,&after_evidence.byte_reflections,owner,&file_plan){return Err(PATCH);}
    let after_sites=after_evidence.sites;
    // Since all new identifier tokens were introduced by our edits, verify
    // the edited graph's replacement token inventory too, and refuse any
    // newly unbound reference.
    let new_decl=canonical_decl.token;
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
            for name in ["Main.wang", "Logic.wang", "Other.wang", "legacy.wang", "wang.toml"] { let _ = fs::remove_file(self.0.join(name)); }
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
    fn reviewed_implicit_file_alias_migration_preserves_literal_path() {
        let code="import \"legacy.wang\"; fn main() { Io.Println(legacy.Value()); }\n";
        let f=Fixture::new(code);
        fs::write(f.0.join("legacy.wang"),"pub fn Value() -> int32 { return 7; }").unwrap();
        let project=Project::discover(&f.0).unwrap();
        let errors=crate::driver::build_project(&project,None).err().expect("ordinary rejects retired alias");
        assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_MODULE_ALIAS_CASE")));
        let p=plan_import_alias(&f.0,"Main.wang","legacy","Legacy",None).unwrap();
        assert_eq!(p.checked_qualifier_count,1);
        assert_eq!(p.file.edits.len(),2);
        let (_,actual)=plan_file("Main.wang",code,p.file.edits).unwrap();
        assert_eq!(actual,"import \"legacy.wang\" as Legacy; fn main() { Io.Println(Legacy.Value()); }\n");
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),code);
        // Only the owned tiny unit fixture is changed to prove ordinary source
        // no longer needs migration after the explicit canonical overlay.
        fs::write(f.0.join("Main.wang"),actual).unwrap();
        assert!(crate::driver::build_project(&project,None).is_ok());
    }
    #[test]
    fn explicit_mixed_closed_graph_keeps_builtin_identity_for_reviewed_migration() {
        let old = r#"import "Logic.wang" as logic;
import baseenc;
fn main() { Io.Println(logic.Value()); Io.Println(baseenc.base64(true).encode(b"f")); }
"#;
        let fixture=Fixture::new(old);
        let project=Project::discover(&fixture.0).unwrap();
        assert!(crate::driver::build_project(&project,None).is_err());
        let local=plan_import_alias(&fixture.0,"Main.wang","logic","Logic",None).unwrap();
        assert!(local.inputs.iter().any(|input|input.path=="<wang-stdlib>/BaseEnc.wang"&&input.sha256.is_some()));
        assert_eq!(local.target_file,"Logic.wang");
        assert_eq!(local.file.edits.len(),2);
        let (_,prepared)=plan_file("Main.wang",old,local.file.edits).unwrap();
        assert!(prepared.contains("import baseenc;"));
        fs::write(fixture.0.join("Main.wang"),&prepared).unwrap();
        let errors=crate::driver::build_project(&project,None).err().expect("remaining old embedded import refuses");
        assert!(errors.iter().any(|e|e.code.as_deref()==Some("E_LEGACY_MODULE_NAME")));
        let builtin=plan_builtin_alias(&fixture.0,"Main.wang","baseenc","BaseEnc",None).unwrap();
        let (_,canonical)=plan_file("Main.wang",&prepared,builtin.file.edits).unwrap();
        fs::write(fixture.0.join("Main.wang"),canonical).unwrap();
        assert!(crate::driver::build_project(&project,None).is_ok());
        assert_eq!(fs::read_to_string(fixture.0.join("Logic.wang")).unwrap(),"pub fn Value() -> int32 { return 7; }\n");
    }
    #[test]
    fn static_local_byte_typeof_preserves_unrelated_raw_source_but_dynamic_reflect_refuses() {
        let text=r#"import "Logic.wang" as logic;
fn main() {
 const local:bytes=b"f";
 Io.Println(logic.Value());
 AssertEq(Reflect.TypeOf(local),"byte[]");
}
"#;
        let f=Fixture::new(text);
        let p=plan_import_alias(&f.0,"Main.wang","logic","Logic",None).unwrap();
        assert_eq!(p.file.edits.len(),2);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("AssertEq(Reflect.TypeOf(local),\"byte[]\");"));
        assert_eq!(fs::read_to_string(f.0.join("Main.wang")).unwrap(),text);
        for refused in [
          r#"import "Logic.wang" as logic; fn main(){const local:any=b"f"; Io.Println(logic.Value()); Io.Println(Reflect.TypeOf(local));}"#,
          r#"import "Logic.wang" as logic; fn main(){const local:bytes=b"f"; Io.Println(logic.Value()); Io.Println(Reflect.IsType(local,"byte[]"));}"#,
          r#"import "Logic.wang" as logic; fn main(){Io.Println(logic.Value()); Io.Println(Reflect.TypeOf(b"f"));}"#,
        ]{
            let f=Fixture::new(refused);
            assert!(plan_import_alias(&f.0,"Main.wang","logic","Logic",None).is_err());
        }
    }
    #[test]
    fn editor_factory_generated_binding_is_not_a_source_token() {
        let text=r#"import "Logic.wang" as ui;
@Editor.Toolbar("Check",id="check")
fn Verify(request:ui.Request){Io.Println(request.value);}
"#;
        let host=r#"
@Editor.Host pub fn Open()->Request{return new Request{value:7};}
pub class Request{
 value:int32;
 pub fn Trigger(name:string,id:string)->bool{return id=="check";}
}
"#;
        let f=Fixture::new(text);
        fs::write(f.0.join("Logic.wang"),host).unwrap();
        let p=plan_import_alias(&f.0,"Main.wang","ui","EditorHost",None).unwrap();
        assert_eq!(p.checked_qualifier_count,1);
        assert_eq!(p.file.edits.len(),2);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("as EditorHost;"));
        assert!(out.contains("request:EditorHost.Request"));
        assert_eq!(fs::read_to_string(f.0.join("Logic.wang")).unwrap(),host);
        // An SDK callback produces an additional generated qualified call,
        // deliberately unsupported until its own exact provenance is proved.
        fs::write(f.0.join("Logic.wang"),format!("{host}\n@Editor.Toolbar(\"Other\",id=\"other\") pub fn Other(){{}}")).unwrap();
        assert!(plan_import_alias(&f.0,"Main.wang","ui","EditorHost",None).is_err());
    }
    #[test]
    fn concrete_generic_qualifiers_keep_exact_template_and_instance() {
        let text=r#"import "Logic.wang" as generic;
import "Other.wang" as Other;
fn main() {
 const x=generic.Identity(7);
 const y=generic.Identity<int32>(8);
 const z=Other.Identity(9);
 AssertEq(x+y+z,24);
}
"#;
        let f=Fixture::new(text);
        fs::write(f.0.join("Logic.wang"),"pub fn Identity<T>(value:T)->T {return value;}").unwrap();
        fs::write(f.0.join("Other.wang"),"pub fn Identity<T>(value:T)->T {return value;}").unwrap();
        let p=plan_import_alias(&f.0,"Main.wang","generic","Generic",None).unwrap();
        assert_eq!(p.checked_qualifier_count,2);
        assert_eq!(p.file.edits.len(),3);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("Generic.Identity<int32>(8)"));
        assert!(out.contains("Other.Identity(9)"));
    }
    #[test]
    fn checked_window_callback_exact_target_not_first_class_value() {
        let text=r#"import "Logic.wang" as reader;
fn main() {
 const owner=b"abc";
 AssertEq(Bytes.WithReadWindow(owner,0,2,reader.Scan),2);
}
"#;
        let f=Fixture::new(text);
        fs::write(f.0.join("Logic.wang"),"pub fn Scan(value:memview)->int32 { return value.Len(); }").unwrap();
        let p=plan_import_alias(&f.0,"Main.wang","reader","Reader",None).unwrap();
        assert_eq!(p.checked_qualifier_count,1);
        assert_eq!(p.file.edits.len(),2);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("Reader.Scan"));
        let f=Fixture::new("import \"Logic.wang\" as reader; fn main(){const callback=reader.Scan;}");
        fs::write(f.0.join("Logic.wang"),"pub fn Scan(value:memview)->int32 { return value.Len(); }").unwrap();
        assert!(plan_import_alias(&f.0,"Main.wang","reader","Reader",None).is_err());
    }
    #[test]
    fn bounded_interface_qualifiers_are_actual_nominal_types() {
        let text=r#"import "Logic.wang" as rules;
class Actor implements rules.IAdd {
 readonly bias:int32;
 fn Add(value:int32)->int32 {return self.bias+value;}
}
fn combine<T:rules.IAdd>(left:T,n:int32)->int32{return left.Add(n);}
fn main(){const a=new Actor{bias:3};AssertEq(combine(a,2),5);}
"#;
        let f=Fixture::new(text);
        fs::write(f.0.join("Logic.wang"),"pub interface IAdd {fn Add(value:int32)->int32;}").unwrap();
        let p=plan_import_alias(&f.0,"Main.wang","rules","Rules",None).unwrap();
        assert_eq!(p.checked_qualifier_count,2);
        assert_eq!(p.file.edits.len(),3);
        let (_,out)=plan_file("Main.wang",text,p.file.edits).unwrap();
        assert!(out.contains("T:Rules.IAdd"));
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
