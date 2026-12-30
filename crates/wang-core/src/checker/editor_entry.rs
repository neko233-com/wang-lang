//! Lower an editor entry before expression numbering, without a source overlay.
//! Only the host imported by the entry supplies policy, UI and transport. Calls
//! are ordinary expressions: visibility, signatures, ownership, IR and code
//! generation follow exactly the same path as authored Wang.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

static REQUIRE_ENTRY: OnceLock<()> = OnceLock::new();
#[doc(hidden)]
pub fn require_editor_entry() {
    let _ = REQUIRE_ENTRY.set(());
}
#[doc(hidden)]
pub fn editor_entry_required() -> bool {
    REQUIRE_ENTRY.get().is_some()
}

const REQUEST: &str = "#editor_request";
const MODEL: &str = "#editor_instance";
const FORM: &[&str] = &["Editor.Inspector", "Editor.ProjectSettings"];
const METHOD: &[&str] = &["Editor.Button", "Editor.Toolbar"];
const FUNCTION_ROLE: &[&str] = &[
    "Editor.Host",
    "Editor.Button",
    "Editor.Toolbar",
    "Editor.Preview",
    "Editor.Inspect",
    "Editor.Register",
];

type ResultOf<T> = Result<T, Diagnostic>;
fn error(m: &ModuleUnit, s: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error_code(Some(m.source.clone()), s, "E_EDITOR_ENTRY", message)
}
fn origin(m: &ModuleUnit, a: &Annotation) -> String {
    let (line, column) = m.source.line_col(a.span.start);
    format!(
        "@{} declared at {}:{line}:{column}",
        a.name,
        m.source.display_path()
    )
}
fn one<'a>(
    m: &ModuleUnit,
    attrs: &'a [Annotation],
    names: &[&str],
) -> ResultOf<Option<&'a Annotation>> {
    let mut matching = attrs.iter().filter(|a| names.contains(&a.name.as_str()));
    let first = matching.next();
    if let (Some(first), Some(extra)) = (first, matching.next()) {
        return Err(error(
            m,
            extra.span,
            format!(
                "@{} conflicts with @{} on the same declaration",
                extra.name, first.name
            ),
        )
        .with_note(origin(m, first)));
    }
    Ok(first)
}
fn checked_handler(
    m: &ModuleUnit,
    f: &FnDecl,
    imported: bool,
    condition: bool,
    binding: Span,
) -> ResultOf<()> {
    if let Some(host) = f.annotations.iter().find(|a| a.name == "Editor.Host") {
        return Err(error(
            m,
            binding,
            format!(
                "the @Editor.Host factory '{}' cannot also be an editor callback",
                f.name
            ),
        )
        .with_note(origin(m, host)));
    }
    if f.is_extern()
        || f.is_async
        || !f.type_params.is_empty()
        || (imported && !f.is_pub)
        || f.params.iter().any(|p| p.mode != ParamMode::Borrow)
        || f.params.len() > 1
        || (condition
            && (!f.params.is_empty()
                || f.ret.as_ref().map(TypeRef::display).as_deref() != Some("bool")))
    {
        return Err(error(m,f.span,format!("ineligible editor callback '{}': use an accessible synchronous Wang function with no parameters or one host request; predicates require () -> bool",f.name)));
    }
    Ok(())
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Site {
    Function,
    Class,
    Field,
    Method,
    Other,
}

// Enforce binding sites in every direct dependency. Short annotations on
// ordinary dependency declarations belong to their own libraries.
fn placement(
    m: &ModuleUnit,
    attrs: &[Annotation],
    site: Site,
    require_prefix: bool,
) -> ResultOf<()> {
    let hidden = attrs.iter().any(|a| a.name == "Editor.HideInInspector");
    let button = attrs.iter().any(|a| a.name == "Editor.Button");
    for a in attrs {
        if require_prefix
            && matches!(
                a.name.as_str(),
                "Inspector"
                    | "ProjectSettings"
                    | "Toolbar"
                    | "Preview"
                    | "Button"
                    | "Inspect"
                    | "Register"
                    | "OnChanged"
                    | "Predicate"
                    | "ShowIf"
                    | "HideIf"
                    | "DisableIf"
                    | "EnableIf"
                    | "OnValueChanged"
                    | "Label"
                    | "Tooltip"
                    | "Range"
                    | "Min"
                    | "Max"
                    | "Step"
                    | "ReadOnly"
                    | "Group"
                    | "Required"
                    | "Order"
                    | "HideInInspector"
                    | "Dropdown"
                    | "FormerlySerializedAs"
                    | "Default"
            )
        {
            return Err(error(
                m,
                a.span,
                format!("use @Editor.{} in editor entries", a.name),
            ));
        }
        let name = a.name.as_str();
        let allowed = match name {
            "Editor.Button" | "Editor.Toolbar" => matches!(site, Site::Function | Site::Method),
            "Editor.Inspect" | "Editor.Register" | "Editor.Preview" | "Editor.Host" => {
                site == Site::Function
            }
            "Editor.Inspector" | "Editor.ProjectSettings" => site == Site::Class,
            "Editor.OnValueChanged" => site == Site::Field && !hidden,
            "Editor.ShowIf" | "Editor.EnableIf" => {
                (site == Site::Field && !hidden) || (site == Site::Method && button)
            }
            _ => true,
        };
        if !allowed {
            return Err(error(
                m,
                a.span,
                format!("@{name} cannot bind this declaration"),
            ));
        }
    }
    Ok(())
}

// Read the parser's declaration path before nameof is folded. Using the
// reflected short spelling here could bind another class's member.
fn reference(a: &Annotation, key: &str) -> Option<String> {
    let value = a.args.iter().find_map(|arg| match arg {
        AnnoArg::Pos(v) if key == "0" => Some(v),
        AnnoArg::Named(k, v) if k == key => Some(v),
        _ => None,
    })?;
    match value {
        AnnoValue::FunctionRef { path, .. } => Some(path.join(".")),
        AnnoValue::Query { operator, path, .. } if operator == "nameof" => Some(path.join(".")),
        _ => None,
    }
}

// Hygienic AST constructors. The span is the user's declaration, never a
// generated file name or an offset into an unrelated module.
#[derive(Clone, Copy)]
struct At(Span);
impl At {
    fn expr(self, kind: ExprKind) -> Expr {
        Expr {
            id: 0,
            kind,
            span: self.0,
        }
    }
    fn ident(self, s: &str) -> Expr {
        self.expr(ExprKind::Ident(s.to_owned()))
    }
    fn text(self, s: &str) -> Expr {
        self.expr(ExprKind::Str(vec![StrSeg::Text(s.to_owned())]))
    }
    fn member(self, base: &str, name: &str) -> Expr {
        self.expr(ExprKind::Field {
            base: Box::new(self.ident(base)),
            name: name.to_owned(),
        })
    }
    fn invoke(self, base: Option<&str>, name: &str, args: Vec<Expr>) -> Expr {
        let callee = base.map_or_else(|| self.ident(name), |b| self.member(b, name));
        self.expr(ExprKind::Call {
            callee: Box::new(callee),
            args,
        })
    }
    fn host(self, name: &str, args: Vec<Expr>) -> Expr {
        self.invoke(Some(REQUEST), name, args)
    }
    fn bind(self, name: &str, init: Expr) -> Stmt {
        Stmt::Let {
            name:name.to_owned(),
            mutable:false,
            using_resource:false,
            ty:None,
            init,
            span: self.0,
        }
    }
    fn guard(self, cond: Expr, stmts: Vec<Stmt>) -> Stmt {
        Stmt::If {
            cond,
            then_block: Block {
                stmts,
                span: self.0,
            },
            else_block: None,
            span: self.0,
        }
    }
    fn compare(self, op: BinOp, left: Expr, right: Expr) -> Expr {
        self.expr(ExprKind::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }
    fn read(self, m: &ModuleUnit, owner: &str, f: &FieldDecl) -> ResultOf<Expr> {
        let visible = !f
            .annotations
            .iter()
            .any(|a| a.name == "Editor.HideInInspector");
        let text = if visible {
            self.host("Read", vec![self.text(owner), self.text(&f.name)])
        } else {
            self.text("0")
        };
        let ty = f.ty.display();
        Ok(match ty.as_str() {
            "string" if !visible => self.text(""),
            "string" => text,
            "bool" => self.compare(BinOp::Eq, text, self.text("true")),
            "int32" => self.invoke(None, "ParseI32", vec![text]),
            "int" | "int64" => self.invoke(None, "ParseI64", vec![text]),
            "float" | "float64" => self.invoke(None, "ParseF64", vec![text]),
            "float32" => self.expr(ExprKind::Cast {
                expr: Box::new(self.invoke(None, "ParseF64", vec![text])),
                ty: f.ty.clone(),
            }),
            "List" | "Map" | "Set" if !visible => self.invoke(Some(&ty), "New", vec![]),
            _ if !visible
                && matches!(&f.ty.kind,TypeRefKind::Named{module:None,name,args} if !args.is_empty() && matches!(name.as_str(),"List"|"Map"|"Set")) =>
            {
                let TypeRefKind::Named { name, .. } = &f.ty.kind else {
                    unreachable!()
                };
                self.invoke(Some(name), "New", vec![])
            }
            _ => {
                return Err(error(
                    m,
                    f.span,
                    format!(
                        "unsupported editor field '{}.{}' of type {ty}",
                        owner, f.name
                    ),
                ))
            }
        })
    }
}

struct Plan {
    ids: BTreeSet<String>,
    owners: BTreeSet<String>,
    previews: BTreeSet<(String, i64)>,
    hooks: bool,
    declarations: Vec<Stmt>,
    calls: Vec<Stmt>,
}
impl Plan {
    fn command(
        &mut self,
        m: &ModuleUnit,
        a: &Annotation,
        owner: Option<&str>,
        name: &str,
    ) -> ResultOf<String> {
        let id = a.get_arg("id").unwrap_or_else(|| {
            // A declaration's identity is independent of file order, positions
            // and labels. Explicit IDs are useful if the declaration is renamed.
            let full = owner.map_or_else(|| name.to_owned(), |o| format!("{o}.{name}"));
            let hash = full.bytes().fold(0xcbf29ce484222325_u64, |h, c| {
                (h ^ u64::from(c)).wrapping_mul(0x100000001b3)
            });
            format!("e{hash:016x}")
        });
        if id.len() > 32
            || !id.starts_with(|c: char| c.is_ascii_lowercase())
            || !id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            || id == "be_evaluate"
            || !self.ids.insert(id.clone())
        {
            return Err(error(
                m,
                a.span,
                format!("invalid, reserved or duplicate editor command id '{id}'"),
            ));
        }
        Ok(id)
    }
    fn form(
        &mut self,
        m: &ModuleUnit,
        alias: Option<&str>,
        s: &StructDecl,
        at: At,
    ) -> ResultOf<()> {
        if s.is_value
            || !s.type_params.is_empty()
            || (alias.is_some() && !s.is_pub)
            || !self.owners.insert(s.name.clone())
        {
            return Err(error(
                m,
                s.span,
                "editor forms require a unique, accessible concrete class",
            ));
        }
        let owner = &s.name;
        let site = |span| if alias.is_some() { at } else { At(span) };
        let mut predicates = BTreeMap::new();
        let mut handlers = vec![];
        let mut controls = vec![];
        let mut buttons = false;
        let methods = s
            .methods
            .iter()
            .map(|f| (f.name.as_str(), f))
            .collect::<BTreeMap<_, _>>();
        // The annotation checker resolves module aliases before class names.
        // Do not check an imported function and then invoke a local member.
        let form_reference = |a: &Annotation, key: &str| -> ResultOf<Option<String>> {
            let path = reference(a, key);
            if let Some((base, member)) = path.as_deref().and_then(|p| p.split_once('.')) {
                if base == owner && m.aliases.contains_key(base) {
                    return Err(error(
                        m,
                        a.span,
                        format!("'{base}' names both the form and an import alias. Rename the alias or use '{member}' for the local member"),
                    ));
                }
            }
            Ok(path)
        };
        let resolve = |path: &str, span: Span, condition: bool| -> ResultOf<Expr> {
            let member = path.strip_prefix(&format!("{owner}.")).unwrap_or(path);
            let (f, base) = if let Some(f) = methods.get(member) {
                (*f, Some(MODEL))
            } else if !path.contains('.') {
                let free = m.ast.items.iter().find_map(|i| match i {
                    Item::Fn(f) if f.name == path => Some(f),
                    _ => None,
                });
                (
                    free.ok_or_else(|| {
                        error(
                            m,
                            span,
                            format!("editor callback '{path}' must be in the declaring module"),
                        )
                    })?,
                    alias,
                )
            } else {
                return Err(error(
                    m,
                    span,
                    format!("editor callback '{path}' must belong to {owner}"),
                ));
            };
            checked_handler(m, f, alias.is_some(), condition, span)?;
            let p = site(span);
            let args = if f.params.is_empty() {
                vec![]
            } else {
                vec![p.ident(REQUEST)]
            };
            Ok(p.invoke(base, &f.name, args))
        };
        let mut conditions = |attrs: &[Annotation]| -> ResultOf<()> {
            for name in ["Editor.ShowIf", "Editor.EnableIf"] {
                if let Some(a) = one(m, attrs, &[name])? {
                    let path = form_reference(a, "0")?.ok_or_else(|| {
                        error(m, a.span, format!("@{name} needs a declaration reference"))
                    })?;
                    let key = path.rsplit('.').next().unwrap_or("");
                    if let Some(field) = s.fields.iter().find(|f| f.name == key) {
                        if (path.contains('.') && path != format!("{owner}.{key}"))
                            || methods.contains_key(key)
                            || field
                                .annotations
                                .iter()
                                .any(|a| a.name == "Editor.HideInInspector")
                        {
                            return Err(error(
                                m,
                                a.span,
                                format!("condition must name a unique visible field of {owner}"),
                            ));
                        }
                        continue;
                    }
                    predicates.insert(
                        key.to_owned(),
                        (site(a.span), resolve(&path, a.span, true)?),
                    );
                }
            }
            Ok(())
        };
        for field in &s.fields {
            placement(m, &field.annotations, Site::Field, true)?;
            if !field
                .annotations
                .iter()
                .any(|a| a.name == "Editor.HideInInspector")
                && !matches!(
                    field.ty.display().as_str(),
                    "string" | "int" | "int32" | "int64" | "bool" | "float" | "float32" | "float64"
                )
            {
                return Err(error(
                    m,
                    field.span,
                    format!(
                        "unsupported editor field '{}.{}' of type {}",
                        owner,
                        field.name,
                        field.ty.display()
                    ),
                ));
            }
            if field
                .annotations
                .iter()
                .any(|a| a.name == "Editor.HideInInspector")
            {
                continue;
            }
            conditions(&field.annotations)?;
            if let Some(a) = one(m, &field.annotations, &["Editor.OnValueChanged"])? {
                let target = form_reference(a, "0")?
                    .ok_or_else(|| error(m, a.span, "@Editor.OnValueChanged needs a handler"))?;
                let p = site(a.span);
                handlers.push(p.guard(
                    p.host("Edited", vec![p.text(owner), p.text(&field.name)]),
                    vec![Stmt::Expr(resolve(&target, a.span, false)?)],
                ));
                self.hooks = true;
            }
        }
        for method in &s.methods {
            placement(m, &method.annotations, Site::Method, true)?;
            let Some(a) = one(m, &method.annotations, METHOD)? else {
                continue;
            };
            conditions(&method.annotations)?;
            let p = site(a.span);
            let id = self.command(m, a, Some(owner), &method.name)?;
            buttons |= a.name == "Editor.Button";
            controls.push(Stmt::Expr(p.host(
                "Method",
                vec![p.text(owner), p.text(&method.name), p.text(&id)],
            )));
            let target = form_reference(a, "onClick")?.unwrap_or_else(|| method.name.clone());
            handlers.push(p.guard(
                p.host("Matches", vec![p.text(&id)]),
                vec![Stmt::Expr(resolve(&target, a.span, false)?)],
            ));
        }
        self.declarations.push(Stmt::Expr(at.host(
            "Declare",
            vec![at.text(owner), at.expr(ExprKind::Bool(buttons))],
        )));
        self.declarations.extend(controls);
        if handlers.is_empty() && predicates.is_empty() {
            return Ok(());
        }
        self.hooks |= !predicates.is_empty();
        let mut init = vec![];
        let mut capture = vec![];
        let mut changes = vec![];
        for (index, f) in s.fields.iter().enumerate() {
            let p = site(f.span);
            init.push((f.name.clone(), p.read(m, owner, f)?));
            if f.annotations
                .iter()
                .any(|a| a.name == "Editor.HideInInspector")
            {
                continue;
            }
            let old = format!("#before_{index}");
            capture.push(p.bind(&old, p.member(MODEL, &f.name)));
            let changed = p.compare(BinOp::Ne, p.ident(&old), p.member(MODEL, &f.name));
            let value = p.invoke(None, "ToString", vec![p.member(MODEL, &f.name)]);
            changes.push(p.guard(
                changed,
                vec![Stmt::Expr(p.host("Change", vec![p.text(&f.name), value]))],
            ));
        }
        let model = at.expr(ExprKind::StructLit {
            module: alias.map(str::to_owned),
            name: owner.clone(),
            type_args: vec![],
            fields: init,
        });
        let mut body = vec![at.bind(MODEL, model)];
        body.extend(capture);
        body.extend(handlers);
        body.extend(changes);
        body.push(Stmt::Expr(at.host("Finish", vec![at.text(owner)])));
        for (name, (p, result)) in predicates {
            body.push(Stmt::Expr(
                p.host("Predicate", vec![p.text(owner), p.text(&name), result]),
            ));
        }
        self.calls
            .push(at.guard(at.host("Active", vec![at.text(owner)]), body));
        Ok(())
    }
    fn callback(
        &mut self,
        m: &ModuleUnit,
        alias: Option<&str>,
        f: &FnDecl,
        a: &Annotation,
        at: At,
    ) -> ResultOf<()> {
        checked_handler(m, f, alias.is_some(), false, a.span)?;
        if a.name == "Editor.Preview" {
            let suffix = a.get_arg("0").unwrap_or_default();
            let priority = a
                .get_arg("priority")
                .unwrap_or_else(|| "50".into())
                .parse::<i64>()
                .ok();
            if !suffix.starts_with('.')
                || !matches!(priority, Some(0..=999))
                || !self.previews.insert((suffix, priority.unwrap_or_default()))
            {
                return Err(error(
                    m,
                    a.span,
                    "invalid or duplicate @Editor.Preview suffix and priority",
                ));
            }
        }
        let id = self.command(m, a, None, &f.name)?;
        let selected = if let Some(name) = reference(a, "onClick") {
            let handler = m.ast.items.iter().find_map(|item| match item {
                Item::Fn(handler) if handler.name == name => Some(handler),
                _ => None,
            });
            let handler = handler.ok_or_else(|| {
                error(
                    m,
                    a.span,
                    "a top-level button needs a function from its own module",
                )
            })?;
            checked_handler(m, handler, alias.is_some(), false, a.span)?;
            handler
        } else {
            f
        };
        let args = if selected.params.is_empty() {
            vec![]
        } else {
            vec![at.ident(REQUEST)]
        };
        let target = &selected.name;
        self.calls.push(at.guard(
            at.host("Trigger", vec![at.text(&f.name), at.text(&id)]),
            vec![Stmt::Expr(at.invoke(alias, target, args))],
        ));
        Ok(())
    }
}

fn entry(modules: &[ModuleUnit], entry: usize) -> ResultOf<Option<FnDecl>> {
    let Some(root) = modules.get(entry) else {
        return Ok(None);
    };
    let mut inputs = vec![(root, None, Span::default())];
    let mut host = None;
    let mut seen = BTreeSet::new();
    for item in &root.ast.items {
        let Item::Import(import) = item else { continue };
        let ImportPath::File(path) = &import.path else {
            continue;
        };
        let Some(alias) = import
            .alias
            .as_deref()
            .or_else(|| std::path::Path::new(path).file_stem()?.to_str())
        else {
            continue;
        };
        if !root.source_file_aliases.contains(alias) {
            continue;
        }
        let Some(m) = root.aliases.get(alias).and_then(|i| modules.get(*i)) else {
            continue;
        };
        for decl in &m.ast.items {
            if let Item::Fn(f) = decl {
                if let Some(mark) = f.annotations.iter().find(|a| a.name == "Editor.Host") {
                    one(m, &f.annotations, FUNCTION_ROLE)?;
                    if !f.is_pub
                        || f.is_async
                        || f.is_extern()
                        || !f.type_params.is_empty()
                        || !f.params.is_empty()
                        || f.ret.is_none()
                    {
                        return Err(error(
                            m,
                            f.span,
                            "@Editor.Host requires a public synchronous factory with no parameters",
                        ));
                    }
                    if let Some((_, _, _, first_module, first_mark)) = host {
                        return Err(error(
                            m,
                            mark.span,
                            "import exactly one editor SDK exposing @Editor.Host",
                        )
                        .with_note(origin(first_module, first_mark)));
                    }
                    host = Some((alias, f, import.span, m, mark));
                }
            }
        }
        if seen.insert(m.id) {
            inputs.push((m, Some(alias), import.span));
        }
    }
    if host.is_none() && !editor_entry_required() {
        return Ok(None);
    }
    for item in &root.ast.items {
        if let Item::Fn(f) = item {
            if let Some(mark) = f.annotations.iter().find(|a| a.name == "Editor.Host") {
                return Err(error(
                    root,
                    mark.span,
                    "move @Editor.Host from the editor entry to a directly imported SDK",
                ));
            }
        }
    }
    let Some((alias, factory, span, _, _)) = host else {
        return Err(error(root,Span::default(),
        "import exactly one editor SDK exposing @Editor.Host; use @Editor.* declarations instead of a manual main"));
    };
    // Reflection targets use short names, including across modules.
    let mut counts = HashMap::new();
    let mut function_counts = HashMap::new();
    for unit in modules {
        for item in &unit.ast.items {
            if let Item::Struct(s) = item {
                *counts.entry(s.name.as_str()).or_insert(0_usize) += 1;
            } else if let Item::Fn(f) = item {
                *function_counts.entry(f.name.as_str()).or_insert(0_usize) += 1;
            }
        }
    }
    let start = At(span);
    let mut plan = Plan {
        ids: BTreeSet::new(),
        owners: BTreeSet::new(),
        previews: BTreeSet::new(),
        hooks: false,
        declarations: vec![],
        calls: vec![],
    };
    for (m, imported, site) in inputs {
        for item in &m.ast.items {
            match item {
                Item::Fn(f) => {
                    if imported.is_none()
                        && matches!(
                            f.name.as_str(),
                            "ParseI32" | "ParseI64" | "ParseF64" | "ToString"
                        )
                    {
                        return Err(error(
                            m,
                            f.span,
                            format!(
                                "editor entry must not shadow the conversion builtin '{}'",
                                f.name
                            ),
                        ));
                    }
                    if imported.is_none() && f.name == "main" {
                        return Err(error(
                            m,
                            f.span,
                            "remove manual main: the @Editor.Host import provides a checked entry",
                        ));
                    }
                    let event =
                        one(m, &f.annotations, FUNCTION_ROLE)?.filter(|a| a.name != "Editor.Host");
                    placement(
                        m,
                        &f.annotations,
                        Site::Function,
                        imported.is_none() || event.is_some(),
                    )?;
                    if let Some(a) = event {
                        if function_counts.get(f.name.as_str()) != Some(&1) {
                            return Err(error(
                                m,
                                a.span,
                                format!("ambiguous editor function '{}'", f.name),
                            ));
                        }
                        plan.callback(
                            m,
                            imported,
                            f,
                            a,
                            At(if imported.is_none() { a.span } else { site }),
                        )?;
                    }
                }
                Item::Struct(s) => {
                    let form = one(m, &s.annotations, FORM)?;
                    let require_prefix = imported.is_none() || form.is_some();
                    placement(m, &s.annotations, Site::Class, require_prefix)?;
                    for method in &s.associated {
                        placement(m, &method.annotations, Site::Other, require_prefix)?;
                    }
                    if let Some(a) = form {
                        if counts.get(s.name.as_str()) != Some(&1) {
                            return Err(error(
                                m,
                                a.span,
                                format!("ambiguous editor class '{}'", s.name),
                            ));
                        }
                        plan.form(
                            m,
                            imported,
                            s,
                            At(if imported.is_none() { a.span } else { site }),
                        )?;
                    } else {
                        for method in &s.methods {
                            placement(m, &method.annotations, Site::Method, require_prefix)?;
                            if let Some(a) = one(m, &method.annotations, METHOD)? {
                                return Err(error(m,a.span,"editor method needs @Editor.Inspector or @Editor.ProjectSettings on its class"));
                            }
                        }
                        for field in &s.fields {
                            placement(m, &field.annotations, Site::Field, require_prefix)?;
                        }
                    }
                }
                Item::Global(g) => placement(m, &g.annotations, Site::Other, false)?,
                Item::Enum(e) => {
                    placement(m, &e.annotations, Site::Other, false)?;
                    for variant in &e.variants {
                        placement(m, &variant.annotations, Site::Other, false)?;
                    }
                }
                Item::Interface(i) => {
                    placement(m, &i.annotations, Site::Other, false)?;
                    for method in &i.methods {
                        placement(m, &method.annotations, Site::Other, false)?;
                    }
                }
                Item::Import(_) => {}
            }
        }
    }
    let mut stmts = vec![start.bind(REQUEST, start.invoke(Some(alias), &factory.name, vec![]))];
    stmts.extend(plan.declarations);
    if plan.hooks {
        stmts.push(Stmt::Expr(start.host("Hooks", vec![])));
    }
    stmts.extend(plan.calls);
    Ok(Some(FnDecl {
        name: "main".into(),
        is_pub: false,
        is_async: false,
        type_params: vec![],
        type_bounds: vec![],
        annotations: vec![],
        params: vec![],
        ret: None,
        body: Some(Block { stmts, span }),
        dll: None,
        span,
    }))
}

pub(super) fn expand(modules: &mut [ModuleUnit], index: usize) -> Result<Option<usize>, Vec<Diagnostic>> {
    if let Some(main) = entry(modules, index).map_err(|d| vec![d])? {
        let generated_index=modules[index].ast.items.len();
        modules[index].ast.items.push(Item::Fn(main));
        return Ok(Some(generated_index));
    }
    Ok(None)
}
