//! Explicit, process-scoped player projection. Apply once to every frontend
//! input before derives, signature collection and backend metadata creation.
use super::*;
use crate::lexer::{lex, TokenKind};
use std::sync::OnceLock;

static PLAYER: OnceLock<()> = OnceLock::new();

/// Selected by the CLI before it creates worker threads. Cannot silently
/// change phase halfway through a build, or leak to external child processes.
#[doc(hidden)]
pub fn select_player_projection() {
    let _ = PLAYER.set(());
}

#[doc(hidden)]
pub fn is_player_projection() -> bool {
    PLAYER.get().is_some()
}

fn editor_dir(path: &str) -> bool {
    path.split(['/', '\\'])
        .any(|part| part.eq_ignore_ascii_case("editor"))
}

fn remove_item(annotations: &[Annotation], executable: bool) -> bool {
    annotations.iter().any(|attr| {
        attr.name == "Editor.Only"
            || executable
                && matches!(
                    attr.name.as_str(),
                    "Editor.Host"
                        | "Editor.Register"
                        | "Editor.Inspect"
                        | "Editor.Button"
                        | "Editor.Toolbar"
                        | "Editor.Preview"
                )
    })
}

fn metadata(spans: &mut Vec<(Span, bool)>, attrs: &[Annotation]) {
    for attr in attrs {
        if attr.name.starts_with("Editor.") {
            spans.push((attr.span, false));
        }
    }
}

fn declaration(
    spans: &mut Vec<(Span, bool)>,
    attrs: &[Annotation],
    span: Span,
    executable: bool,
) -> bool {
    if remove_item(attrs, executable) {
        let range = attrs.iter().fold(span, |s, a| s.join(a.span));
        spans.push((range, true));
        true
    } else {
        metadata(spans, attrs);
        false
    }
}

fn function(spans: &mut Vec<(Span, bool)>, f: &FnDecl) {
    let full = f
        .body
        .as_ref()
        .map_or(f.span, |body| f.span.join(body.span));
    declaration(spans, &f.annotations, full, true);
}

/// A syntax-only view (also used by the CLI ast query). Blanking whole
/// byte spans preserves source positions and removes bodies even from
/// source-bearing Web bundles. Reparse to keep source and AST inseparable.
#[doc(hidden)]
pub fn player_source(
    source: &Arc<SourceFile>,
    ast: &ModuleAst,
) -> Result<Option<(Arc<SourceFile>, ModuleAst)>, Vec<Diagnostic>> {
    let mut spans = Vec::new();
    for item in &ast.items {
        match item {
            Item::Fn(f) => function(&mut spans, f),
            Item::Struct(s) => {
                if declaration(&mut spans, &s.annotations, s.span, false) {
                    continue;
                }
                for field in &s.fields {
                    metadata(&mut spans, &field.annotations);
                }
                for f in s.methods.iter().chain(&s.associated) {
                    function(&mut spans, f);
                }
            }
            Item::Interface(i) => {
                if declaration(&mut spans, &i.annotations, i.span, false) {
                    continue;
                }
                for f in &i.methods {
                    function(&mut spans, f);
                }
            }
            Item::Enum(e) => {
                if declaration(&mut spans, &e.annotations, e.span, false) {
                    continue;
                }
                for v in &e.variants {
                    metadata(&mut spans, &v.annotations);
                }
            }
            Item::Global(g) => {
                declaration(&mut spans, &g.annotations, g.span, false);
            }
            Item::Import(i) => {
                if matches!(&i.path,ImportPath::File(path) if editor_dir(path)) {
                    return Err(vec![Diagnostic::error_code(
                        Some(source.clone()),
                        i.span,
                        "E_EDITOR_IMPORT",
                        "player source cannot import from an Editor directory",
                    )]);
                }
            }
        }
    }
    if spans.is_empty() {
        return Ok(None);
    }
    let (tokens, errors) = lex(source.clone());
    if crate::source::has_errors(&errors) {
        return Err(errors);
    }
    let mut bytes = source.text.as_bytes().to_vec();
    for (mut span, whole) in spans {
        if whole {
            // Keep hidden modifiers from changing the next declaration.
            let start = tokens.partition_point(|t| t.span.end <= span.start);
            if let Some(token) = start.checked_sub(1).and_then(|i| tokens.get(i)) {
                if token.kind.is_public_modifier_before(tokens.get(start).map(|next| &next.kind)) {
                    span.start = token.span.start;
                }
            }
            let end = tokens.partition_point(|t| t.span.start < span.end);
            if let Some(token) = tokens
                .get(end)
                .filter(|t| matches!(t.kind, TokenKind::Semi))
            {
                span.end = token.span.end;
            }
        }
        let invalid = || {
            vec![Diagnostic::error_code(
                Some(source.clone()),
                span,
                "E_EDITOR_PROJECTION",
                "invalid editor declaration span",
            )]
        };
        let cut = bytes
            .get_mut(span.start as usize..span.end as usize)
            .ok_or_else(invalid)?;
        for byte in cut {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        vec![Diagnostic::error_plain(
            "invalid UTF-8 boundary in editor projection",
        )]
    })?;
    let projected = SourceFile::new(source.path.clone(), text);
    let (ast, diagnostics) = crate::parser::parse_file(projected.clone());
    if crate::source::has_errors(&diagnostics) {
        return Err(diagnostics);
    }
    Ok(Some((projected, ast)))
}

pub(super) fn project(modules: &mut [ModuleUnit], entry: usize) -> Result<(), Vec<Diagnostic>> {
    let root = modules
        .get(entry)
        .map(|m| m.package_root.clone())
        .unwrap_or_default();
    for m in modules {
        for base in [&root, &m.package_root] {
            if m.source
                .path
                .strip_prefix(base)
                .ok()
                .and_then(|p| p.parent())
                .is_some_and(|p| editor_dir(&p.to_string_lossy()))
            {
                return Err(vec![Diagnostic::error_code(
                    Some(m.source.clone()),
                    Span::default(),
                    "E_EDITOR_IMPORT",
                    "player build cannot include an Editor directory",
                )]);
            }
        }
        if let Some((source, ast)) = player_source(&m.source, &m.ast)? {
            m.source = source;
            m.ast = ast;
        }
    }
    Ok(())
}
