use std::sync::Arc;

use crate::ast::*;
use crate::lexer::{self, StrPart, Token, TokenKind};
use crate::source::{Diagnostic, SourceFile, Span};

pub fn parse_file(file: Arc<SourceFile>) -> (ModuleAst, Vec<Diagnostic>) {
    let (tokens, lex_diags) = lexer::lex(file.clone());
    let mut parser = Parser::new(file, tokens);
    parser.diagnostics.extend(lex_diags);
    let ast = parser.parse_module();
    (ast, parser.diagnostics)
}

mod script;
pub(crate) use script::parse_script;
pub use script::{ScriptEntry, ScriptInput};

/// Go-style default visibility: a capitalized declaration is exported.
/// `pub` remains an explicit escape hatch for lowercase API names such as
/// `datetime.now`.
fn exported_name(name: &str, explicit_pub: bool) -> bool {
    explicit_pub
        || name
            .chars()
            .next()
            .map(|c| c.is_uppercase())
            .unwrap_or(false)
}

// Recursive descent and the tree it builds have independent costs. A flat
// chain of additions does not recurse here, but checking and dropping it do.
pub(crate) const MAX_SYNTAX_DEPTH: usize = 32;
const MAX_EXPR_HEIGHT: u8 = 64;
const I64_MIN_MAGNITUDE: u64 = i64::MIN.unsigned_abs();
// Reserved for sequence lowering. '$' cannot start a source identifier.
pub(crate) const FOR_TEMP_PREFIX: &str = "$wang_for_";

struct Parser {
    depth: usize,
    heights: Vec<u8>,
    file: Arc<SourceFile>,
    tokens: Vec<Token>,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    next_id: ExprId,
    /// Extra function declarations parsed from an `extern "dll" { ... }` block.
    deferred: Vec<FnDecl>,
    // Enabled only while parsing free statements and script imports.
    script_body: bool,
    script_return: bool,
    // Only a control header borrows these statement delimiters for recovery.
    condition_header: Option<&'static str>,
    // Match patterns parse through parse_unary; `ident =>` there is the arm
    // arrow, not a lambda expression.
    allow_lambda: bool,
}

impl Parser {
    fn new(file: Arc<SourceFile>, tokens: Vec<Token>) -> Self {
        Self {
            file,
            tokens,
            pos: 0,
            diagnostics: Vec::new(),
            next_id: 0,
            depth: 0,
            heights: Vec::new(),
            deferred: Vec::new(),
            script_body: false,
            script_return: false,
            condition_header: None,
            allow_lambda: true,
        }
    }

    fn alloc_id(&mut self) -> ExprId {
        let id = self.next_id;
        self.next_id += 1;
        // Explicit-main scripts reparse with IDs starting at zero.
        self.heights.truncate(id as usize);
        self.heights.push(1);
        id
    }

    fn parent_id<'a>(&mut self, span: Span, children: impl IntoIterator<Item = &'a Expr>) -> ExprId {
        let tallest = children.into_iter()
            .map(|child| self.heights[child.id as usize])
            .max().unwrap_or(0);
        self.alloc_parent(span, tallest)
    }

    fn alloc_parent(&mut self, span: Span, tallest: u8) -> ExprId {
        let height = tallest.saturating_add(1);
        if height > MAX_EXPR_HEIGHT {
            self.stop_at_limit(span, "expression tree exceeds 64 levels");
        }
        let id = self.alloc_id();
        self.heights[id as usize] = height;
        id
    }

    fn stop_at_limit(&mut self, span: Span, reason: &str) {
        // Terminate this token stream, not the process. EOF is already a
        // recovery token in each production, including nested script input.
        self.pos = self.tokens.len() - 1;
        if !self.depth_error() {
            self.diagnostics.push(Diagnostic::error_code(
                Some(self.file.clone()), span, "E_SYNTAX_DEPTH", reason,
            ));
        }
    }

    fn depth_error(&self) -> bool {
        self.diagnostics.last().and_then(|d| d.code.as_deref()) == Some("E_SYNTAX_DEPTH")
    }

    fn nested<T>(&mut self, parse: fn(&mut Self) -> T) -> T {
        if self.depth >= MAX_SYNTAX_DEPTH {
            self.stop_at_limit(self.peek_span(), "syntax nesting exceeds 32 levels");
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn str_parts_text(&mut self, parts: Vec<StrPart>) -> String {
        let mut text = String::new();
        for part in parts {
            match part {
                StrPart::Text(t) => text.push_str(&t),
                StrPart::Expr(_, span) => {
                    self.error(span, "string literals in an extern declaration cannot contain interpolation");
                }
            }
        }
        text
    }

    fn peek(&self) -> &TokenKind {
        &self.tokens[self.pos.min(self.tokens.len() - 1)].kind
    }

    fn peek_span(&self) -> Span {
        self.tokens[self.pos.min(self.tokens.len() - 1)].span
    }

    fn prev_span(&self) -> Span {
        if self.pos == 0 {
            self.peek_span()
        } else {
            self.tokens[self.pos - 1].span
        }
    }

    fn at(&self, kind: &TokenKind) -> bool {
        self.peek() == kind
    }

    fn at_public_modifier(&self) -> bool {
        self.peek().is_public_modifier_before(self.tokens.get(self.pos + 1).map(|token| &token.kind))
    }

    fn consume_public_modifier(&mut self) -> bool {
        if self.at_public_modifier() { self.advance(); true } else { false }
    }

    fn at_static_global_modifier(&self) -> bool {
        matches!(self.peek(), TokenKind::Ident(name) if name == "static")
            && matches!(self.tokens.get(self.pos + 1).map(|token| &token.kind),
                Some(TokenKind::Const | TokenKind::Var | TokenKind::Hot))
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek(), TokenKind::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.pos.min(self.tokens.len() - 1)].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, kind: &TokenKind) -> Option<Token> {
        if self.at(kind) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn expect(&mut self, kind: &TokenKind, message: &str) -> Token {
        if self.at(kind) {
            self.advance()
        } else if *kind == TokenKind::Semi && self.script_boundary() {
            let end = self.prev_span().end;
            Token { kind: TokenKind::Semi, span: Span { start: end, end } }
        } else {
            self.error(
                self.peek_span(),
                format!("{}; found {}", message, self.peek().describe()),
            );
            Token {
                kind: kind.clone(),
                span: self.peek_span(),
            }
        }
    }

    fn expect_ident(&mut self, what: &str) -> (String, Span) {
        if let TokenKind::Ident(name) = self.peek().clone() {
            let span = self.advance().span;
            (name, span)
        } else {
            let span = self.peek_span();
            self.error(
                span,
                format!("expected {}, found {}", what, self.peek().describe()),
            );
            ("<error>".to_string(), span)
        }
    }

    /// Member names may collide with contextual keywords, notably the `new`
    /// in `list.new()`, `map.new()`, `set.new()` and `queue.new()`.
    fn expect_member_name(&mut self, what: &str) -> (String, Span) {
        if let TokenKind::New = self.peek() {
            let span = self.advance().span;
            ("new".to_string(), span)
        } else {
            self.expect_ident(what)
        }
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        if self.depth_error() {
            return;
        }
        self.diagnostics
            .push(Diagnostic::error(Some(self.file.clone()), span, message));
    }

    fn error_code(&mut self, span: Span, code: &'static str, message: impl Into<String>) {
        if self.depth_error() { return; }
        self.diagnostics.push(Diagnostic::error_code(Some(self.file.clone()), span, code, message));
    }

    fn parse_module(&mut self) -> ModuleAst {
        let mut items = Vec::new();
        while !self.at_eof() {
            let before = self.pos;
            if let Some(item) = self.parse_item() {
                items.push(item);
            }
            for d in self.deferred.drain(..) {
                items.push(Item::Fn(d));
            }
            if self.pos == before {
                self.advance();
            }
        }
        ModuleAst { items }
    }

    fn parse_item(&mut self) -> Option<Item> {
        let mut annotations = self.parse_annotations();
        let is_pub = self.consume_public_modifier();
        annotations.extend(self.parse_annotations());
        if matches!(self.peek(),TokenKind::Ident(name) if name=="private")&&self.tokens.get(self.pos+1).is_some_and(|t|t.kind==TokenKind::Struct){
            let private=self.advance().span;
            if is_pub{self.error(private,"struct cannot be both public and private");}
            return Some(Item::Struct(self.parse_struct(false,Some(private),annotations)));
        }
        if self.at_static_global_modifier() { self.advance(); }
        match self.peek().clone() {
            TokenKind::Fn => Some(Item::Fn(self.parse_fn(false, is_pub, annotations))),
            TokenKind::Async => {
                let start = self.advance().span;
                let mut decl = self.parse_fn(false, is_pub, annotations);
                decl.is_async = true;
                decl.span = start.join(decl.span);
                Some(Item::Fn(decl))
            }
            TokenKind::Extern => {
                let start = self.advance().span;
                // Library-binding form: `extern "kernel32.dll" { fn ...; }`.
                if let TokenKind::Str(parts) = self.peek().clone() {
                    if !annotations.is_empty() {
                        self.error(start, "annotations on an extern DLL block are not supported");
                    }
                    let literal_span = self.peek_span();
                    let before_name = self.diagnostics.len();
                    let dll = self.str_parts_text(parts);
                    if self.diagnostics.len() == before_name {
                        if let Some(reason) = crate::ffi::library_name_error(&dll) {
                            self.diagnostics.push(Diagnostic::error_code(
                                Some(self.file.clone()), literal_span, crate::ffi::LIBRARY_NAME_CODE, reason,
                            ));
                        }
                    }
                    self.advance();
                    self.expect(&TokenKind::LBrace, "expected `{` after extern DLL name");
                    let mut first: Option<FnDecl> = None;
                    while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                        let before = self.pos;
                        let mut d = self.parse_fn(true, is_pub, Vec::new());
                        if self.pos == before { self.advance(); }
                        d.dll = Some(dll.clone());
                        if first.is_none() {
                            first = Some(d);
                        } else {
                            self.deferred.push(d);
                        }
                    }
                    self.expect(&TokenKind::RBrace, "expected `}` to close extern block");
                    let Some(decl) = first else {
                        self.error(self.prev_span(), "extern block must declare at least one function");
                        return None;
                    };
                    return Some(Item::Fn(decl));
                }
                // Bare form: `extern fn X() -> T;`.
                self.expect(&TokenKind::Fn, "expected `fn` after `extern`");
                let mut decl = self.parse_fn_signature(start);
                decl.is_pub = is_pub;
                decl.annotations = annotations;
                self.expect(&TokenKind::Semi, "expected `;` after extern declaration");
                Some(Item::Fn(decl))
            }
            TokenKind::Struct | TokenKind::Class => {
                Some(Item::Struct(self.parse_struct(is_pub, None, annotations)))
            }
            TokenKind::Enum => {
                Some(Item::Enum(self.parse_enum(is_pub, annotations)))
            }
            TokenKind::Interface => {
                Some(Item::Interface(self.parse_interface(is_pub, annotations)))
            }
            TokenKind::Import => {
                if is_pub {
                    self.error(self.prev_span(), "imports cannot be public");
                }
                if !annotations.is_empty() {
                    self.error(annotations[0].span, "imports cannot have annotations");
                }
                Some(Item::Import(self.parse_import()))
            }
            TokenKind::Const | TokenKind::Var | TokenKind::Hot => {
                Some(Item::Global(self.parse_global(is_pub, annotations)))
            }
            TokenKind::Ident(ref name) if name=="package"=>{
                let span=self.advance().span;
                self.error_code(span,"E_SOURCE_PACKAGE_DECLARATION","Wang has no source package declaration; each source file is a module");
                self.synchronize_item();None
            }
            other => {
                let span = self.peek_span();
                self.error(
                    span,
                    format!(
                        "expected an item (`fn`, `struct`, `import`, `const`, `var`, `extern`), found {}",
                        other.describe()
                    ),
                );
                self.synchronize_item();
                None
            }
        }
    }

    fn parse_annotations(&mut self) -> Vec<Annotation> {
        let mut annotations = Vec::new();
        while self.at(&TokenKind::At) {
            let start = self.advance().span;
            let (mut name, mut name_span) = self.expect_ident("annotation name");
            while self.eat(&TokenKind::Dot).is_some() {
                let (part, part_span) = self.expect_ident("annotation name");
                name.push('.');
                name.push_str(&part);
                name_span = name_span.join(part_span);
            }
            let replacement = if matches!(name.as_str(), "EditorOnly" | "Editor.Predicate" | "Editor.OnChanged") {
                Some("Editor.Only")
            } else if name == "extension" {
                Some(EXTENSION_ANNOTATION)
            } else {
                test_annotation::replacement_for_retired(&name)
            };
            if let Some(replacement) = replacement {
                self.error_code(name_span, "E_ANNOTATION_RENAMED", format!("annotation `@{name}` was renamed to `@{replacement}`"));
            } else if !name.split('.').all(lexer::is_annotation_segment) {
                self.error_code(name_span, "E_ANNOTATION_CASE", format!("annotation `@{name}` must use PascalCase in every segment"));
            }
            let mut args = Vec::new();
            if self.eat(&TokenKind::LParen).is_some() {
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    let named = matches!(self.peek(), TokenKind::Ident(_))
                        && matches!(
                            self.tokens.get(self.pos + 1).map(|t| &t.kind),
                            Some(TokenKind::Eq)
                        );
                    if named {
                        let (key, _) = self.expect_ident("annotation argument name");
                        self.expect(
                            &TokenKind::Eq,
                            "expected `=` after annotation argument name",
                        );
                        let value = self.parse_anno_value(callback_role(&name, Some(&key), args.is_empty()).is_some());
                        args.push(AnnoArg::Named(key, value));
                    } else {
                        let binding = callback_role(&name, None, args.is_empty()).is_some();
                        args.push(AnnoArg::Pos(self.parse_anno_value(binding)));
                    }
                    if self.eat(&TokenKind::Comma).is_none() {
                        break;
                    }
                }
                self.expect(
                    &TokenKind::RParen,
                    "expected `)` after annotation arguments",
                );
            }
            let span = start.join(self.prev_span());
            annotations.push(Annotation { name, args, span });
        }
        annotations
    }

    fn parse_anno_value(&mut self, binding: bool) -> AnnoValue {
        let negative = self.eat(&TokenKind::Minus).is_some();
        let token = self.advance();
        let value = match token.kind {
            TokenKind::Int(v) => AnnoValue::Int(if negative { -v } else { v }),
            TokenKind::WideInt(I64_MIN_MAGNITUDE) if negative => AnnoValue::Int(i64::MIN),
            TokenKind::WideInt(_) => {
                self.signed_magnitude_error(token.span);
                AnnoValue::Int(0)
            }
            TokenKind::Float(literal) => {
                let wide = literal.binary64();
                AnnoValue::Float(if negative { -wide } else { wide })
            }
            TokenKind::Str(parts) => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        StrPart::Text(t) => text.push_str(&t),
                        StrPart::Expr(_, _) => {
                            self.error(
                                token.span,
                                "annotation strings cannot contain interpolation",
                            );
                        }
                    }
                }
                AnnoValue::Str(text)
            }
            TokenKind::True => AnnoValue::Bool(true),
            TokenKind::False => AnnoValue::Bool(false),
            TokenKind::Ident(operator)
                if matches!(operator.as_str(), "nameof" | "typeof")
                    && self.eat(&TokenKind::LParen).is_some() =>
            {
                if negative { self.error(token.span, "a name query cannot be negated"); }
                let mut path = vec![self.expect_ident("declaration name").0];
                while self.eat(&TokenKind::Dot).is_some() {
                    path.push(self.expect_ident("member name").0);
                }
                let end = self.expect(&TokenKind::RParen, "expected closing parenthesis after declaration path");
                AnnoValue::Query { operator, path, span: token.span.join(end.span) }
            }
            TokenKind::Ident(name) if binding || self.at(&TokenKind::Dot) => {
                if negative { self.error(token.span, "a callback reference cannot be negated"); }
                let mut path = vec![name];
                while self.eat(&TokenKind::Dot).is_some() {
                    path.push(self.expect_ident("callback member name").0);
                }
                AnnoValue::FunctionRef { path, span: token.span.join(self.prev_span()) }
            }
            TokenKind::Ident(name) => AnnoValue::Str(name),
            other => {
                self.error(
                    token.span,
                    format!(
                        "expected an annotation literal (number, string, bool or name), found {}",
                        other.describe()
                    ),
                );
                AnnoValue::Str(String::new())
            }
        };
        value
    }

    /// Recover after a malformed class/struct member: skip tokens up to the
    /// next member boundary so one bad field does not cascade into a pile of
    /// unrelated diagnostics.
    fn synchronize_member(&mut self) {
        while !self.at_eof() {
            match self.peek() {
                TokenKind::RBrace
                | TokenKind::Fn
                | TokenKind::Extern
                | TokenKind::Async
                | TokenKind::At => return,
                TokenKind::Semi | TokenKind::Comma => {
                    self.advance();
                    return;
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn synchronize_item(&mut self) {
        while !self.at_eof() {
            if self.at_public_modifier() || self.at_static_global_modifier() { return; }
            match self.peek() {
                TokenKind::Fn
                | TokenKind::Struct
                | TokenKind::Enum
                | TokenKind::Interface
                | TokenKind::Import
                | TokenKind::Extern
                | TokenKind::Pub
                | TokenKind::Readonly
                | TokenKind::Const
                | TokenKind::Var
                | TokenKind::Hot => return,
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_fn(&mut self, is_extern: bool, is_pub: bool, annotations: Vec<Annotation>) -> FnDecl {
        let start = self.expect(&TokenKind::Fn, "expected `fn`").span;
        let mut decl = self.parse_fn_signature(start);
        decl.is_pub = exported_name(&decl.name, is_pub);
        decl.annotations = annotations;
        if is_extern {
            self.expect(&TokenKind::Semi, "expected `;` after extern declaration");
            return decl;
        }
        if self.at(&TokenKind::Semi) {
            self.advance();
        } else {
            let body = self.parse_block();
            decl.body = Some(body);
        }
        decl
    }

    fn parse_fn_signature(&mut self, start: Span) -> FnDecl {
        let (name, _) = self.expect_ident("function name");
        let mut type_params = Vec::new();
        let mut type_bounds = Vec::new();
        if self.eat(&TokenKind::Lt).is_some() {
            loop {
                let (param, span) = self.expect_ident("type parameter");
                if type_params.iter().any(|existing| existing == &param) {
                    self.error(span, format!("duplicate type parameter `{}`", param));
                }
                if self.eat(&TokenKind::Colon).is_some() {
                    loop {
                        type_bounds.push((type_params.len(), self.parse_type()));
                        if self.eat(&TokenKind::Plus).is_none() {
                            break;
                        }
                    }
                }
                type_params.push(param);
                if self.eat(&TokenKind::Comma).is_none() {
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "expected `>` after type parameters");
        }
        self.expect(&TokenKind::LParen, "expected `(` after function name");
        let mut params = Vec::new();
        if !self.at(&TokenKind::RParen) {
            loop {
                // A parameter literally named "take" keeps working.
                let mode = if self.at(&TokenKind::Var) {
                    ParamMode::BorrowMut
                } else if matches!(self.peek(), TokenKind::Ident(s) if s == "take")
                    && self.tokens.get(self.pos + 1).is_some_and(|t| matches!(t.kind, TokenKind::Ident(_)))
                {
                    ParamMode::Take
                } else {
                    ParamMode::Borrow
                };
                let modifier = (mode != ParamMode::Borrow).then(|| self.advance().span);
                let (pname, pspan) = self.expect_ident("parameter name");
                self.expect(&TokenKind::Colon, "expected `:` after parameter name");
                let ty = self.parse_type();
                params.push(Param {
                    name: pname,
                    ty,
                    span: modifier.map_or(pspan, |span| span.join(pspan)),
                    mode,
                });
                if self.eat(&TokenKind::Comma).is_none() {
                    break;
                }
                if self.at(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "expected `)` after parameters");
        let ret = if self.eat(&TokenKind::Arrow).is_some() {
            Some(self.parse_type())
        } else {
            None
        };
        let end = self.prev_span();
        FnDecl {
            name,
            is_pub: false,
            is_async: false,
            type_params,
            type_bounds,
            annotations: Vec::new(),
            params,
            ret,
            body: None,
            dll: None,
            span: start.join(end),
        }
    }

    /// Type declarations are module items only. Diagnose the forbidden
    /// syntax explicitly and recover past its balanced body without adding
    /// a nested AST declaration or confusing the containing closing brace.
    fn reject_nested_type_declaration(&mut self)->bool{
        let is_type=|kind:&TokenKind|matches!(kind,TokenKind::Class|TokenKind::Struct|TokenKind::Interface|TokenKind::Enum);
        if !is_type(self.peek()){
            let modifier=matches!(self.peek(),TokenKind::Pub)||matches!(self.peek(),TokenKind::Ident(name) if name=="private"||name=="public");
            if !modifier||!self.tokens.get(self.pos+1).is_some_and(|token|is_type(&token.kind)){return false;}
            self.advance();
        }
        let span=self.advance().span;
        self.diagnostics.push(Diagnostic::error_code(Some(self.file.clone()),span,"E_NESTED_TYPE_DECLARATION",
            "classes, structs, interfaces and enums may only be declared at module scope; use a separate top-level type and compose instances through fields"));
        while !self.at_eof()&&!self.at(&TokenKind::LBrace)&&!self.at(&TokenKind::RBrace)&&!self.at(&TokenKind::Semi){self.advance();}
        if self.eat(&TokenKind::LBrace).is_some(){
            let mut depth=1usize;
            while depth!=0&&!self.at_eof(){
                match self.advance().kind{TokenKind::LBrace=>depth=depth.saturating_add(1),TokenKind::RBrace=>depth-=1,_=>{}}
            }
        }
        self.eat(&TokenKind::Semi);
        true
    }

    fn parse_struct(&mut self, is_pub: bool, private:Option<Span>, annotations: Vec<Annotation>) -> StructDecl {
        let is_value = self.at(&TokenKind::Struct);
        let start = if self.at(&TokenKind::Class) {
            self.advance().span
        } else {
            self.expect(&TokenKind::Struct, "expected `class` or `struct`")
                .span
        };
        let (name, _) = self.expect_ident("class name");
        let mut type_params = Vec::new();
        if self.eat(&TokenKind::Lt).is_some() {
            loop {
                let (param, span) = self.expect_ident("type parameter");
                if type_params.iter().any(|existing| existing == &param) {
                    self.error(span, format!("duplicate type parameter `{}`", param));
                }
                type_params.push(param);
                if self.eat(&TokenKind::Comma).is_none() {
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "expected `>` after type parameters");
        }
        let mut implements = Vec::new();
        let mut implements_spans = Vec::new();
        if self.eat(&TokenKind::Implements).is_some() {
            loop {
                let (first, first_span) = self.expect_ident("interface name");
                let (name, name_span) = if self.eat(&TokenKind::Dot).is_some() {
                    let (second, span) = self.expect_ident("interface name");
                    (format!("{}.{}", first, second), span)
                } else {
                    (first, first_span)
                };
                implements.push(name);
                implements_spans.push(name_span);
                if self.eat(&TokenKind::Comma).is_none() {
                    break;
                }
            }
        }
        self.expect(&TokenKind::LBrace, "expected `{` after class name");
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut associated = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let member_annotations = self.parse_annotations();
            let member_pub = self.consume_public_modifier();
            if self.reject_nested_type_declaration(){continue;}
            if matches!(self.peek(), TokenKind::Ident(name) if name == "static")
                && self.tokens.get(self.pos + 1).is_some_and(|token| token.kind == TokenKind::Fn)
            {
                self.advance();
                associated.push(self.parse_fn(false, member_pub, member_annotations));
                self.eat(&TokenKind::Semi);
                continue;
            }
            if self.at(&TokenKind::Fn) || self.at(&TokenKind::Extern) || self.at(&TokenKind::Async)
            {
                let mut is_extern = false;
                if self.at(&TokenKind::Extern) {
                    self.advance();
                    is_extern = true;
                }
                let mut is_async = false;
                if self.at(&TokenKind::Async) {
                    self.advance();
                    is_async = true;
                }
                let mut method = self.parse_fn(is_extern, member_pub, member_annotations);
                method.is_async = is_async;
                // Capitalized methods are public by default; lowercase methods
                // stay module-private unless explicitly marked `pub`.
                methods.push(method);
                self.eat(&TokenKind::Semi);
                continue;
            }
            // A hot migration default belongs to a reference-class field.
            // Do not reinterpret metadata on classes, methods or value fields.
            if !is_value {
                for annotation in &member_annotations {
                    if annotation.name == "default" {
                        self.error(annotation.span, format!(
                            "class field annotation `@default` was renamed to `@{HOT_FIELD_DEFAULT_ANNOTATION}`",
                        ));
                    }
                }
            }
            if member_pub {
                self.error(
                    self.prev_span(),
                    "fields are public; `pub` is only allowed on classes, functions and globals",
                );
            }
            // Contextual: `private: int32` remains an ordinary public field
            // named "private"; only a following field name / readonly opts in.
            let is_private = matches!(self.peek(), TokenKind::Ident(name) if name == "private")
                && matches!(self.tokens.get(self.pos + 1).map(|token| &token.kind),
                    Some(TokenKind::Ident(_) | TokenKind::Readonly));
            if is_private { self.advance(); }
            let readonly = self.eat(&TokenKind::Readonly).is_some();
            let (fname, fspan) = self.expect_ident("field name");
            self.expect(&TokenKind::Colon, "expected `:` after field name");
            let ty = self.parse_type();
            fields.push(FieldDecl {
                name: fname,
                readonly,
                is_private,
                annotations: member_annotations,
                ty,
                span: fspan,
            });
            if self.eat(&TokenKind::Semi).is_none() {
                if self.at(&TokenKind::Comma) {
                    self.error(
                        self.peek_span(),
                        "field separator must be `;`, not `,`",
                    );
                    self.advance();
                } else {
                    self.error(self.peek_span(), "expected `;` after field");
                }
                self.synchronize_member();
            }
        }
        let end = self
            .expect(&TokenKind::RBrace, "expected `}` after class body")
            .span;
        // The wide local value lane has no callable/storage export. Preserve
        // the normal PascalCase spelling without implicitly exporting it.
        let wide_local = is_value && (fields.len() > 4 || {
            // Exact builtin scalar names have known widths before semantic
            // resolution. Natural padding may exceed 16B even with <5 fields.
            let mut end=0u32;
            let mut align=4u32;
            let flat=fields.iter().all(|field| {
                let TypeRefKind::Named { module:None,name,args }=&field.ty.kind else { return false; };
                if !args.is_empty() { return false; }
                let width=match name.as_str() {
                    "int32" | "rune" | "uint32" | "float32" => 4,
                    "int" | "int64" | "uint" | "uint64" => 8,
                    _ => return false,
                };
                end=end.next_multiple_of(width)+width;
                align=align.max(width);
                true
            });
            flat && end.next_multiple_of(align)>16
        });
        if wide_local && is_pub {
            self.error(start, "wide local value structs cannot be explicitly exported");
        }
        StructDecl {
            name: name.clone(),
            is_value,
            is_pub: private.is_none() && !wide_local && exported_name(&name, is_pub),
            is_private:private.is_some(),
            annotations,
            type_params,
            implements,
            implements_spans,
            fields,
            methods,
            associated,
            span: private.unwrap_or(start).join(end),
        }
    }

    fn parse_enum(&mut self, is_pub: bool, annotations: Vec<Annotation>) -> EnumDecl {
        let start = self
            .expect(&TokenKind::Enum, "expected `enum`")
            .span;
        let (name, _) = self.expect_ident("enum name");
        self.expect(&TokenKind::LBrace, "expected `{` after enum name");
        let mut variants = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            if self.reject_nested_type_declaration(){continue;}
            let annotations = self.parse_annotations();
            let (variant_name, variant_span) = self.expect_ident("enum variant name");
            let (value, case_signature) = if self.eat(&TokenKind::Eq).is_some() {
                (self.parse_enum_value(), None)
            } else if self.eat(&TokenKind::LParen).is_some() {
                let case = if self.at(&TokenKind::RParen) {
                    EnumCaseSignature::Unit
                } else {
                    EnumCaseSignature::Value(self.parse_type())
                };
                self.expect(&TokenKind::RParen, "expected `)` after enum case");
                (0, Some(case))
            } else {
                self.error(
                    variant_span,
                    format!(
                        "enum variant `{}` must declare an explicit integer value, e.g. `{} = 0`; implicit auto-increment is not allowed",
                        variant_name, variant_name
                    ),
                );
                (0, None)
            };
            variants.push(EnumVariant {
                name: variant_name,
                annotations,
                value,
                case_signature,
                span: variant_span,
            });
            if self.eat(&TokenKind::Comma).is_none() {
                if self.at(&TokenKind::RBrace) {
                    break;
                }
                self.error(self.peek_span(), "expected `,` between enum variants");
                self.synchronize_item();
                break;
            }
        }
        let end = self
            .expect(&TokenKind::RBrace, "expected `}` after enum body")
            .span;
        EnumDecl {
            name: name.clone(),
            is_pub: exported_name(&name, is_pub),
            annotations,
            variants,
            span: start.join(end),
        }
    }

    fn signed_magnitude_error(&mut self, span: Span) {
        self.diagnostics.push(Diagnostic::error_code(
            Some(self.file.clone()), span, "E_INT_LITERAL_RANGE",
            "integer literal is too large for int64",
        ));
    }

    fn parse_enum_value(&mut self) -> i64 {
        let token = self.advance();
        match token.kind {
            TokenKind::Int(v) => v,
            TokenKind::WideInt(_) => {
                self.signed_magnitude_error(token.span);
                0
            }
            TokenKind::Minus => {
                let next = self.advance();
                match next.kind {
                    TokenKind::Int(v) => v.wrapping_neg(),
                    TokenKind::WideInt(I64_MIN_MAGNITUDE) => i64::MIN,
                    TokenKind::WideInt(_) => {
                        self.signed_magnitude_error(token.span.join(next.span));
                        0
                    }
                    other => {
                        self.error(
                            next.span,
                            format!("expected an integer literal after `-`, found {}", other.describe()),
                        );
                        0
                    }
                }
            }
            other => {
                self.error(
                    token.span,
                    format!("enum variant value must be an integer literal, found {}", other.describe()),
                );
                0
            }
        }
    }

    fn parse_interface(&mut self, is_pub: bool, annotations: Vec<Annotation>) -> InterfaceDecl {        let start = self
            .expect(&TokenKind::Interface, "expected `interface`")
            .span;
        let (name, _) = self.expect_ident("interface name");
        self.expect(&TokenKind::LBrace, "expected `{` after interface name");
        let mut methods = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let member_annotations = self.parse_annotations();
            let member_pub = self.consume_public_modifier();
            if self.reject_nested_type_declaration(){continue;}
            if self.at(&TokenKind::Async) {
                let span = self.advance().span;
                self.diagnostics.push(Diagnostic::error_code(
                    Some(self.file.clone()),
                    span,
                    "E_INTERFACE_ASYNC_UNSUPPORTED",
                    "interface methods must be declared synchronously",
                ));
            }
            let method = self.parse_fn(false, member_pub, member_annotations);
            if method.body.is_some() {
                self.error(method.span, "interface methods cannot have a body");
            }
            methods.push(method);
            self.eat(&TokenKind::Semi);
        }
        let end = self
            .expect(&TokenKind::RBrace, "expected `}` after interface body")
            .span;
        InterfaceDecl {
            name: name.clone(),
            is_pub: exported_name(&name, is_pub),
            annotations,
            methods,
            span: start.join(end),
        }
    }

    fn parse_import(&mut self) -> ImportDecl {
        let start = self.expect(&TokenKind::Import, "expected `import`").span;
        let path = match self.peek().clone() {
            TokenKind::Str(parts) => {
                let span = self.advance().span;
                let text: String = parts
                    .iter()
                    .map(|p| match p {
                        StrPart::Text(t) => t.clone(),
                        StrPart::Expr(_, _) => String::new(),
                    })
                    .collect();
                if parts.iter().any(|p| matches!(p, StrPart::Expr(_, _))) {
                    self.error(span, "import paths cannot contain interpolation");
                }
                ImportPath::File(text)
            }
            TokenKind::Ident(name) => {
                self.advance();
                ImportPath::Package(name)
            }
            other => {
                let span = self.peek_span();
                self.error(
                    span,
                    format!(
                        "expected a package name or file path after `import`, found {}",
                        other.describe()
                    ),
                );
                ImportPath::Package("<error>".to_string())
            }
        };
        let alias = if self.eat(&TokenKind::As).is_some() {
            Some(self.expect_ident("import alias").0)
        } else {
            None
        };
        let end = self
            .expect(&TokenKind::Semi, "expected `;` after import")
            .span;
        ImportDecl {
            path,
            alias,
            span: start.join(end),
        }
    }

    fn parse_global(&mut self, is_pub: bool, annotations: Vec<Annotation>) -> GlobalDecl {
        let mut hot = false;
        if self.at(&TokenKind::Hot) {
            hot = true;
            self.advance();
        }
        let start = self.peek_span();
        let mutable = match self.peek() {
            TokenKind::Var => {
                self.advance();
                true
            }
            TokenKind::Const => {
                self.advance();
                false
            }
            _ => {
                self.error(self.peek_span(), "expected `const` or `var`");
                self.advance();
                false
            }
        };
        let (name, _) = self.expect_ident("variable name");
        let ty = if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_type())
        } else {
            None
        };
        let init = if self.eat(&TokenKind::Eq).is_some() {
            Some(self.parse_expression())
        } else {
            None
        };
        let end = self
            .expect(&TokenKind::Semi, "expected `;` after variable declaration")
            .span;
        if hot && !mutable {
            self.error(
                start.join(end),
                "`hot` globals must be declared with `var` so their state can be restored",
            );
        }
        GlobalDecl {
            name: name.clone(),
            is_pub: exported_name(&name, is_pub),
            mutable,
            hot,
            annotations,
            ty,
            init,
            span: start.join(end),
        }
    }

    fn parse_type(&mut self) -> TypeRef {
        let owned=matches!(self.peek(),TokenKind::Ident(name) if name=="owned")&&matches!(self.tokens.get(self.pos+1).map(|t|&t.kind),Some(TokenKind::Ident(name)) if name=="closure")&&matches!(self.tokens.get(self.pos+2).map(|t|&t.kind),Some(TokenKind::LParen));
        let scoped=owned||(matches!(self.peek(),TokenKind::Ident(name) if name=="closure")&&matches!(self.tokens.get(self.pos+1).map(|t|&t.kind),Some(TokenKind::LParen)));
        if self.at(&TokenKind::Fn)||scoped {
            let start = self.advance().span;
            if owned { self.advance(); }
            self.expect(&TokenKind::LParen, "expected `(` after callable type");
            let mut params = Vec::new();
            if !self.at(&TokenKind::RParen) {
                loop {
                    params.push(self.nested(Self::parse_type));
                    if self.eat(&TokenKind::Comma).is_none() { break; }
                }
            }
            self.expect(&TokenKind::RParen, "expected `)` after function type parameters");
            self.expect(&TokenKind::Arrow, "expected `->` and return type");
            let ret = Box::new(self.nested(Self::parse_type));
            let span = start.join(ret.span);
            return TypeRef { kind: TypeRefKind::Function { params, ret, scoped, owned }, span };
        }
        if self.at(&TokenKind::LBracket) {
            let start = self.advance().span;
            let element = Box::new(self.nested(Self::parse_type));
            let kind = if self.eat(&TokenKind::Semi).is_some() {
                let length_token = self.advance();
                let length = if let TokenKind::Int(length) = length_token.kind {
                    length
                } else {
                    self.error(length_token.span, "expected a fixed array length literal");
                    0
                };
                TypeRefKind::FixedArray { element, length, length_span: length_token.span }
            } else {
                TypeRefKind::Array(element)
            };
            let end = self
                .expect(&TokenKind::RBracket, "expected `]` after array type")
                .span;
            return TypeRef { kind, span: start.join(end) };
        }
        let (first, start) = self.expect_ident("type name");
        // Only the built-in buffer has a postfix spelling. Leave nonempty
        // brackets for expression indexing, and [byte] for ordinary arrays.
        if first == "byte" && self.at(&TokenKind::LBracket)
            && matches!(self.tokens.get(self.pos + 1).map(|t| &t.kind), Some(TokenKind::RBracket))
        {
            self.advance();
            let end = self.advance().span;
            return TypeRef {
                kind: TypeRefKind::Named { module: None, name: "byte[]".into(), args: Vec::new() },
                span: start.join(end),
            };
        }
        let (module, name) = if self.eat(&TokenKind::Dot).is_some() {
            let (second, _) = self.expect_ident("type name");
            (Some(first), second)
        } else {
            (None, first)
        };
        let args = self.parse_type_arguments();
        TypeRef {
            kind: TypeRefKind::Named { module, name, args },
            span: start,
        }
    }

    fn parse_type_arguments(&mut self) -> Vec<TypeRef> {
        let mut args = Vec::new();
        if self.eat(&TokenKind::Lt).is_some() {
            if self.at(&TokenKind::Gt) {
                self.error(self.peek_span(), "generic type arguments cannot be empty");
            } else {
                loop {
                    args.push(self.nested(Self::parse_type));
                    if self.eat(&TokenKind::Comma).is_some() {
                        continue;
                    }
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "expected `>` after generic type arguments");
        }
        args
    }

    fn parse_block(&mut self) -> Block {
        let start = self
            .expect(&TokenKind::LBrace, "expected `{` to start a block")
            .span;
        let mut stmts = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let before = self.pos;
            if let Some(stmt) = self.nested(Self::parse_statement) {
                stmts.push(stmt);
            }
            if self.pos == before {
                self.advance();
            }
        }
        let end = self
            .expect(&TokenKind::RBrace, "expected `}` to close the block")
            .span;
        Block {
            stmts,
            span: start.join(end),
        }
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        if self.reject_nested_type_declaration(){return None;}
        match self.peek().clone() {
            TokenKind::Ident(name) if name=="using" && self.tokens.get(self.pos+1).is_some_and(|token|matches!(token.kind,TokenKind::Const|TokenKind::Var)) => {
                let start=self.advance().span;
                let mutable=self.at(&TokenKind::Var);
                let mut binding=self.parse_let(mutable);
                if let Stmt::Let{using_resource,span,..}=&mut binding{
                    *using_resource=true;
                    *span=start.join(*span);
                }
                Some(binding)
            },
            TokenKind::Const => Some(self.parse_let(false)),
            TokenKind::Var => Some(self.parse_let(true)),
            TokenKind::If => Some(self.parse_if()),
            TokenKind::While => Some(self.parse_while()),
            TokenKind::For => Some(self.parse_for()),
            TokenKind::Return => Some(self.parse_return()),
            TokenKind::Break => {
                let span = self.advance().span;
                self.expect(&TokenKind::Semi, "expected `;` after `break`");
                Some(Stmt::Break(span))
            }
            TokenKind::Continue => {
                let span = self.advance().span;
                self.expect(&TokenKind::Semi, "expected `;` after `continue`");
                Some(Stmt::Continue(span))
            }
            TokenKind::Wang => {
                let span = self.advance().span;
                if matches!(self.peek(), TokenKind::Ident(name) if name == "func") {
                    let next_is_call = self
                        .tokens
                        .get(self.pos + 1)
                        .map(|token| matches!(token.kind, TokenKind::LParen))
                        .unwrap_or(false);
                    if !next_is_call {
                        self.advance();
                    }
                }
                let call = self.parse_expression();
                let end = self
                    .expect(&TokenKind::Semi, "expected `;` after `wang func` coroutine")
                    .span;
                Some(Stmt::Spawn {
                    call,
                    span: span.join(end),
                })
            }
            TokenKind::LBrace => Some(Stmt::Block(self.parse_block())),
            TokenKind::Semi => {
                self.advance();
                None
            }
            _ => Some(self.parse_expr_statement()),
        }
    }

    fn parse_let(&mut self, mutable: bool) -> Stmt {
        let start = self.advance().span;
        let (name, _) = self.expect_ident("variable name");
        let ty = if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_type())
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "expected `=` in variable declaration");
        let init = self.parse_expression();
        let end = self
            .expect(&TokenKind::Semi, "expected `;` after variable declaration")
            .span;
        Stmt::Let {
            name,
            mutable,
            using_resource:false,
            ty,
            init,
            span:start.join(end),
        }
    }

    fn parse_condition(&mut self, keyword: &'static str) -> Expr {
        // Parse normally, including grouping, so expression spans, IDs, depth
        // limits and error recovery are unchanged. A bare but otherwise valid
        // expression is fully consumed before reporting the missing envelope.
        let start = self.pos;
        let before = self.diagnostics.len();
        let previous_header = self.condition_header.replace(keyword);
        let cond = self.parse_expression();
        self.condition_header = previous_header;
        if self.diagnostics.len() == before
            && !self.depth_error()
            && !fully_parenthesized(&self.tokens[start..self.pos])
        {
            self.diagnostics.push(Diagnostic::error_code(
                Some(self.file.clone()),
                self.tokens[start].span.join(self.prev_span()),
                "E_CONDITION_PARENS",
                format!("wrap the entire `{keyword}` condition in parentheses: `{keyword} (condition) {{ ... }}`"),
            ));
        }
        cond
    }

    /// Do not reinterpret a following else, sibling statement, or containing
    /// close brace as the body of a control statement with a missing opening.
    fn parse_control_block(&mut self, keyword: &str) -> Block {
        if self.at(&TokenKind::LBrace) {
            return self.parse_block();
        }
        let at = self.peek_span().start;
        let span = Span { start: at, end: at };
        if !self.depth_error() {
            self.diagnostics.push(Diagnostic::error_code(
                Some(self.file.clone()), span, "E_CONTROL_BLOCK",
                format!("expected `{{` to start the `{keyword}` block"),
            ));
        }
        Block { stmts: Vec::new(), span }
    }

    fn parse_if(&mut self) -> Stmt {
        let start = self.advance().span;
        let cond = self.parse_condition("if");
        let then_block = self.parse_control_block("if");
        let else_block = if self.eat(&TokenKind::Else).is_some() {
            if self.at(&TokenKind::If) {
                let nested = self.nested(Self::parse_if);
                Some(Block {
                    span: token_span_stmt(&nested),
                    stmts: vec![nested],
                })
            } else {
                Some(self.parse_control_block("else"))
            }
        } else {
            None
        };
        let end = else_block
            .as_ref()
            .map(|b| b.span)
            .unwrap_or(then_block.span);
        Stmt::If {
            cond,
            then_block,
            else_block,
            span: start.join(end),
        }
    }

    fn parse_while(&mut self) -> Stmt {
        let start = self.advance().span;
        let cond = self.parse_condition("while");
        let body = self.parse_control_block("while");
        Stmt::While {
            cond,
            body,
            span: start.join(self.prev_span()),
        }
    }

    fn parse_for(&mut self) -> Stmt {
        let start = self.advance().span;
        let first = self.expect_ident("loop variable");
        let (index, (var, var_span)) = if self.eat(&TokenKind::Comma).is_some() {
            let element = self.expect_ident("loop element");
            if element.0 == first.0 {
                self.error(element.1, "loop index and element must be distinct");
            }
            (Some(first), element)
        } else {
            (None, first)
        };
        self.expect(&TokenKind::In, "expected `in` after loop variable");
        let iterable = self.parse_expression();
        let body = self.parse_block();
        let span = start.join(self.prev_span());
        let (start_expr, end_expr) = match iterable.kind {
            ExprKind::Range { start, end } => {
                if index.is_some() {
                    self.error(var_span, "range loops accept one binding");
                }
                (start, end)
            }
            _ => {
                // `for x in xs { ... }` iterates an indexable sequence once,
                // lowering to the same bounded index loop used by VM/WBC/AOT:
                //   { let $iter = xs; for $i in 0..$iter.Len() {
                //       [let index = $i;] let x = $iter[$i]; { original body } } }
                let iter_span = iterable.span;
                let iter_name = format!("{FOR_TEMP_PREFIX}iter_{}", start.start);
                let index_name = format!("{FOR_TEMP_PREFIX}idx_{}", start.start);
                let iter_ident = |parser: &mut Self, span: Span| Expr {
                    id: parser.alloc_id(),
                    kind: ExprKind::Ident(iter_name.clone()),
                    span,
                };
                let index_ident = |parser: &mut Self, span: Span| Expr {
                    id: parser.alloc_id(),
                    kind: ExprKind::Ident(index_name.clone()),
                    span,
                };
                let len_receiver = iter_ident(self, iter_span);
                let len_field = Expr {
                    id: self.parent_id(iter_span, [&len_receiver]),
                    kind: ExprKind::Field {
                        base: Box::new(len_receiver),
                        name: "Len".to_string(),
                    },
                    span: iter_span,
                };
                let len_call = Expr {
                    id: self.parent_id(iter_span, [&len_field]),
                    kind: ExprKind::Call {
                        callee: Box::new(len_field),
                        args: Vec::new(),
                    },
                    span: iter_span,
                };
                let zero = Expr {
                    id: self.alloc_id(),
                    kind: ExprKind::Int(0),
                    span: var_span,
                };
                let index_receiver = iter_ident(self, iter_span);
                let index_expr = index_ident(self, var_span);
                let element = Expr {
                    id: self.parent_id(
                        var_span.join(iter_span),
                        [&index_receiver, &index_expr],
                    ),
                    kind: ExprKind::Index {
                        base: Box::new(index_receiver),
                        index: Box::new(index_expr),
                    },
                    span: var_span,
                };
                let mut stmts = Vec::with_capacity(2 + usize::from(index.is_some()));
                if let Some((name, span)) = index {
                    stmts.push(Stmt::Let {
                        name,
                        mutable:false,
                        using_resource:false,
                        ty:None,
                        init: index_ident(self, span),
                        span,
                    });
                }
                stmts.push(Stmt::Let {
                    name: var,
                    mutable:false,
                    using_resource:false,
                    ty:None,
                    init: element,
                    span: var_span,
                });
                stmts.push(Stmt::Block(body));
                let loop_body = Block {
                    stmts,
                    span: iter_span.join(span),
                };
                let index_loop = Stmt::For {
                    var: index_name,
                    start: zero,
                    end: len_call,
                    body: loop_body,
                    span,
                };
                let bind_iterable = Stmt::Let {
                    name: iter_name,
                    mutable:false,
                    using_resource:false,
                    ty:None,
                    init: iterable,
                    span: iter_span,
                };
                return Stmt::Block(Block {
                    stmts: vec![bind_iterable, index_loop],
                    span,
                });
            }
        };
        Stmt::For {
            var,
            start: *start_expr,
            end: *end_expr,
            body,
            span,
        }
    }

    fn parse_return(&mut self) -> Stmt {
        let start = self.advance().span;
        if self.script_body { self.script_return = true; }
        let value = if self.at(&TokenKind::Semi) || self.script_boundary() {
            self.script_body.then(|| self.zero(start))
        } else {
            Some(self.parse_expression())
        };
        let end = self
            .expect(&TokenKind::Semi, "expected `;` after return")
            .span;
        Stmt::Return {
            value,
            span: start.join(end),
        }
    }

    fn parse_expr_statement(&mut self) -> Stmt {
        let expr = self.parse_expression();
        let op = match self.peek() {
            TokenKind::Eq => Some(AssignOp::Set),
            TokenKind::PlusEq => Some(AssignOp::Add),
            TokenKind::MinusEq => Some(AssignOp::Sub),
            TokenKind::StarEq => Some(AssignOp::Mul),
            TokenKind::SlashEq => Some(AssignOp::Div),
            TokenKind::PercentEq => Some(AssignOp::Mod),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let value = self.parse_expression();
            let end = self
                .expect(&TokenKind::Semi, "expected `;` after assignment")
                .span;
            let span = expr.span.join(end);
            Stmt::Assign {
                target: expr,
                op,
                value,
                span,
            }
        } else {
            // `let` and `val` remain ordinary contextual identifiers. Only
            // annotate an already-invalid legacy declaration-shaped statement;
            // retain the original parser message, byte span and recovery.
            let legacy_binding = matches!(&expr.kind, ExprKind::Ident(name) if name == "let" || name == "val")
                && matches!(self.peek(), TokenKind::Ident(_))
                && self.tokens.get(self.pos + 1).is_some_and(|token| matches!(token.kind, TokenKind::Eq | TokenKind::Colon));
            let before = self.diagnostics.len();
            let end = self
                .expect(&TokenKind::Semi, "expected `;` after expression")
                .span;
            if legacy_binding && self.diagnostics.len() == before + 1 {
                self.diagnostics[before].code = Some("E_LEGACY_BINDING".into());
            }
            let mut expr = expr;
            expr.span = expr.span.join(end);
            Stmt::Expr(expr)
        }
    }

    fn parse_expression(&mut self) -> Expr {
        self.nested(Self::parse_range)
    }

    fn parse_range(&mut self) -> Expr {
        let start = self.parse_or();
        if self.eat(&TokenKind::DotDot).is_some() {
            let end = self.parse_or();
            let span = start.span.join(end.span);
            Expr {
                id: self.parent_id(span, [&start, &end]),
                kind: ExprKind::Range {
                    start: Box::new(start),
                    end: Box::new(end),
                },
                span,
            }
        } else {
            start
        }
    }

    fn parse_or(&mut self) -> Expr {
        let mut left = self.parse_and();
        while self.eat(&TokenKind::PipePipe).is_some() {
            let right = self.parse_and();
            left = self.binary(BinOp::Or, left, right);
        }
        left
    }

    fn parse_and(&mut self) -> Expr {
        let mut left = self.parse_equality();
        while self.eat(&TokenKind::AmpAmp).is_some() {
            let right = self.parse_equality();
            left = self.binary(BinOp::And, left, right);
        }
        left
    }

    fn parse_equality(&mut self) -> Expr {
        let mut left = self.parse_comparison();
        loop {
            let op = match self.peek() {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison();
            left = self.binary(op, left, right);
        }
        left
    }

    fn parse_comparison(&mut self) -> Expr {
        let mut left = self.parse_additive();
        loop {
            let op = match self.peek() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::Le,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_additive();
            left = self.binary(op, left, right);
        }
        left
    }

    fn parse_additive(&mut self) -> Expr {
        let mut left = self.parse_multiplicative();
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplicative();
            left = self.binary(op, left, right);
        }
        left
    }

    fn parse_multiplicative(&mut self) -> Expr {
        let mut left = self.parse_unary();
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary();
            left = self.binary(op, left, right);
        }
        left
    }

    fn parse_unary(&mut self) -> Expr {
        let start = self.peek_span();
        let lambda = if self.allow_lambda {
            if let (
                Some(crate::lexer::Token { kind: TokenKind::Ident(param), span: param_span, .. }),
                Some(crate::lexer::Token { kind: TokenKind::Eq, span: eq_span, .. }),
                Some(crate::lexer::Token { kind: TokenKind::Gt, span: gt_span, .. }),
            ) = (
                self.tokens.get(self.pos),
                self.tokens.get(self.pos + 1),
                self.tokens.get(self.pos + 2),
            ) {
                if eq_span.end == gt_span.start {
                    Some((param.clone(), *param_span, 3))
                } else {
                    None
                }
            } else if let (
                Some(crate::lexer::Token { kind: TokenKind::LParen, span: lp_span, .. }),
                Some(crate::lexer::Token { kind: TokenKind::RParen, span: rp_span, .. }),
                Some(crate::lexer::Token { kind: TokenKind::Eq, span: eq_span, .. }),
                Some(crate::lexer::Token { kind: TokenKind::Gt, span: gt_span, .. }),
            ) = (
                self.tokens.get(self.pos),
                self.tokens.get(self.pos + 1),
                self.tokens.get(self.pos + 2),
                self.tokens.get(self.pos + 3),
            ) {
                if eq_span.end == gt_span.start {
                    Some((String::new(), *lp_span, 4))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some((param, span_start, advance)) = lambda {
            for _ in 0..advance {
                self.advance();
            }
            let body = self.parse_expression();
            let span = span_start.join(body.span);
            let id = self.parent_id(span, [&body]);
            return Expr {
                id,
                kind: ExprKind::Lambda { param, body: Box::new(body) },
                span,
            };
        }
        if self.eat(&TokenKind::Await).is_some() {
            let expr = self.nested(Self::parse_unary);
            let span = start.join(expr.span);
            return Expr {
                id: self.parent_id(span, [&expr]),
                kind: ExprKind::Await(Box::new(expr)),
                span,
            };
        }
        let op = match self.peek() {
            TokenKind::Minus => Some(UnOp::Neg),
            TokenKind::Bang => Some(UnOp::Not),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let expr = self.nested(Self::parse_unary);
            let span = start.join(expr.span);
            let id = self.parent_id(span, [&expr]);
            let kind = if matches!((op, &expr.kind), (UnOp::Neg, ExprKind::WideInt(I64_MIN_MAGNITUDE))) {
                ExprKind::Int(i64::MIN)
            } else {
                ExprKind::Unary { op, expr: Box::new(expr) }
            };
            return Expr { id, kind, span };
        }
        let mut expr = self.parse_postfix();
        while self.eat(&TokenKind::As).is_some() {
            let ty = self.parse_type();
            let span = expr.span.join(ty.span);
            expr = Expr {
                id: self.parent_id(span, [&expr]),
                kind: ExprKind::Cast {
                    expr: Box::new(expr),
                    ty,
                },
                span,
            };
        }
        expr
    }

    fn parse_match_pattern(&mut self) -> MatchPattern {
        if matches!(self.peek(), TokenKind::Ident(name) if name == "_") {
            self.advance();
            return MatchPattern::Any;
        }
        if self.eat(&TokenKind::LBracket).is_some() {
            let mut items = Vec::new();
            let mut rest = None;
            while !self.at_eof() && !self.at(&TokenKind::RBracket) {
                if let Some(comma) = self.eat(&TokenKind::Comma) {
                    // Keep a missing element local to this list. Treating its
                    // separator as an expression would lose the next element,
                    // then confuse the enclosing list and the next match arm.
                    if !self.depth_error() {
                        self.diagnostics.push(Diagnostic::error_code(
                            Some(self.file.clone()), comma.span, "E_MATCH_PATTERN_ELEMENT",
                            "expected a list pattern element before `,`",
                        ));
                    }
                    continue;
                }
                if let Some(token) = self.eat(&TokenKind::DotDot) {
                    if rest.replace(items.len()).is_some() {
                        self.error(token.span, "only one `..` is allowed in a list pattern");
                    }
                } else {
                    items.push(self.nested(Self::parse_match_pattern));
                }
                if self.eat(&TokenKind::Comma).is_none() { break; }
            }
            self.expect(&TokenKind::RBracket, "expected `]` after list pattern");
            return MatchPattern::Sequence { items, rest };
        }
        // Keep a signed constant intact for checking against narrow types.
        let prior_allow_lambda = self.allow_lambda;
        self.allow_lambda = false;
        let mut value = self.parse_unary();
        self.allow_lambda = prior_allow_lambda;
        if let ExprKind::Call { callee, args } = &value.kind {
            if let ExprKind::Field { base, name } = &callee.kind {
                if let ExprKind::Ident(owner) = &base.kind {
                    if let Some(variant) = crate::types::InlineVariant::from_member(owner, name) {
                        match (variant.has_payload(), args.as_slice()) {
                            (false, []) => return MatchPattern::InlineSum { variant, binding: None },
                            (true, [arg]) => {
                                if let ExprKind::Ident(binding) = &arg.kind {
                                    return MatchPattern::InlineSum {
                                        variant,
                                        binding: (binding != "_").then(|| (binding.clone(), arg.span)),
                                    };
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        if let ExprKind::Unary { op: UnOp::Neg, expr } = &value.kind {
            if let ExprKind::Int(n) = &expr.kind {
                value.kind = ExprKind::Int(n.wrapping_neg());
            }
        }
        MatchPattern::Constant(value)
    }

    fn parse_match(&mut self, start: Span, subject: Expr) -> Expr {
        self.advance(); // opening brace
        let mut arms = Vec::new();
        while !self.at_eof() && !self.at(&TokenKind::RBrace) {
            let at = self.peek_span();
            let pattern = self.nested(Self::parse_match_pattern);
            let guard = if self.eat(&TokenKind::If).is_some() {
                self.expect(&TokenKind::LParen, "expected `(` before match guard");
                let guard = self.parse_expression();
                self.expect(&TokenKind::RParen, "expected `)` after match guard");
                Some(guard)
            } else { None };
            let eq = self.expect(&TokenKind::Eq, "expected `=>` after match pattern");
            let gt = self.expect(&TokenKind::Gt, "expected `=>` after match pattern");
            if eq.span.end != gt.span.start {
                self.error(eq.span.join(gt.span), "write the match arrow as `=>`");
            }
            let result = self.parse_expression();
            arms.push(MatchArm { pattern, guard, span: at.join(result.span), result });
            if self.eat(&TokenKind::Comma).is_none() { break; }
        }
        let end = self.expect(&TokenKind::RBrace, "expected `}` or another comma-separated match arm");
        let mut tallest = self.heights[subject.id as usize];
        let mut visit = |child: &Expr| tallest = tallest.max(self.heights[child.id as usize]);
        for arm in &arms {
            arm.pattern.visit(&mut visit);
            if let Some(guard) = &arm.guard { visit(guard); }
            visit(&arm.result);
        }
        Expr {
            id: self.alloc_parent(start.join(end.span), tallest),
            kind: ExprKind::Match { subject: Box::new(subject), arms },
            span: start.join(end.span),
        }
    }

    fn try_call_type_arguments(&mut self) -> Option<Vec<TypeRef>> {
        // Most comparisons can be ruled out without consuming a token.
        // A type parse only changes the cursor and diagnostics. Reuse it so
        // the lookahead cannot drift from qualified/nested/array type syntax.
        let start = self.pos;
        match self.tokens.get(start + 1).map(|token| &token.kind) {
            Some(TokenKind::Ident(_)) if !matches!(
                self.tokens.get(start + 2).map(|token| &token.kind),
                Some(TokenKind::Gt | TokenKind::Lt | TokenKind::Comma | TokenKind::Dot | TokenKind::LBracket)
            ) => return None,
            Some(TokenKind::Ident(_) | TokenKind::LBracket | TokenKind::Gt) => {}
            _ => return None,
        }
        let attached = self.prev_span().end == self.peek_span().start;
        let diagnostics = self.diagnostics.len();
        let args = self.parse_type_arguments();
        // "a < b, c > (d)" is two expressions. Keep spaced specializations
        // with explicit built-in types, and use adjacency to disambiguate
        // lists of otherwise ordinary names without consulting local scopes.
        let comparison_list = !attached && args.len() > 1 && args.iter().all(|arg| {
            matches!(&arg.kind, TypeRefKind::Named { name, args, .. }
                if args.is_empty() && crate::types::Type::from_name(name).is_none())
        });
        if !comparison_list && self.at(&TokenKind::LParen)
            && (self.diagnostics.len() == diagnostics || args.is_empty())
        {
            return Some(args);
        }
        if !self.depth_error() {
            self.pos = start;
            self.diagnostics.truncate(diagnostics);
        }
        None
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();
        loop {
            match self.peek().clone() {
                TokenKind::Lt
                    if matches!(expr.kind, ExprKind::Ident(_) | ExprKind::Field { .. }) =>
                {
                    let start = expr.span;
                    let Some(type_args) = self.try_call_type_arguments() else { break };
                    let span = start.join(self.prev_span());
                    let id = self.parent_id(span, [&expr]);
                    expr = Expr {
                        id,
                        kind: ExprKind::TypeApply {
                            callee: Box::new(expr),
                            type_args,
                        },
                        span,
                    };
                }
                TokenKind::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    if !self.at(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expression());
                            if self.eat(&TokenKind::Comma).is_none() {
                                break;
                            }
                            if self.at(&TokenKind::RParen) {
                                break;
                            }
                        }
                    }
                    let end = self
                        .expect(&TokenKind::RParen, "expected `)` after arguments")
                        .span;
                    let span = expr.span.join(end);
                    if matches!(&expr.kind, ExprKind::Ident(name) if name == "match")
                        && self.at(&TokenKind::LBrace)
                    {
                        if args.len() != 1 {
                            self.error(span, "match requires exactly one subject");
                        }
                        let subject = args.pop().unwrap_or(expr);
                        expr = self.parse_match(span, subject);
                        continue;
                    }
                    expr = Expr {
                        id: self.parent_id(span, args.iter().chain([&expr])),
                        kind: ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                        span,
                    };
                }
                TokenKind::Question => {
                    let q_span = self.advance().span;
                    let span = expr.span.join(q_span);
                    let namespace = Expr {
                        id: self.alloc_parent(span, 0),
                        kind: ExprKind::Ident("Result".to_string()),
                        span,
                    };
                    let callee = Expr {
                        id: self.parent_id(span, [&namespace]),
                        kind: ExprKind::Field {
                            base: Box::new(namespace),
                            name: "Try".to_string(),
                        },
                        span,
                    };
                    let id = self.parent_id(span, [&callee, &expr]);
                    expr = Expr {
                        id,
                        kind: ExprKind::Call {
                            callee: Box::new(callee),
                            args: vec![expr],
                        },
                        span,
                    };
                }
                TokenKind::Dot => {
                    self.advance();
                    let (name, name_span) = self.expect_member_name("field or method name");
                    let span = expr.span.join(name_span);
                    expr = Expr {
                        id: self.parent_id(span, [&expr]),
                        kind: ExprKind::Field {
                            base: Box::new(expr),
                            name,
                        },
                        span,
                    };
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expression();
                    let end = self
                        .expect(&TokenKind::RBracket, "expected `]` after index")
                        .span;
                    let span = expr.span.join(end);
                    expr = Expr {
                        id: self.parent_id(span, [&expr, &index]),
                        kind: ExprKind::Index {
                            base: Box::new(expr),
                            index: Box::new(index),
                        },
                        span,
                    };
                }
                _ => break,
            }
        }
        expr
    }

    fn parse_primary(&mut self) -> Expr {
        if let Some(keyword) = self.condition_header {
            if matches!(
                self.peek(),
                TokenKind::RParen | TokenKind::LBrace | TokenKind::RBrace | TokenKind::Else
                    | TokenKind::Semi | TokenKind::Const | TokenKind::Var | TokenKind::Return
                    | TokenKind::If | TokenKind::While | TokenKind::For | TokenKind::Break
                    | TokenKind::Continue | TokenKind::Wang | TokenKind::Eof
            ) {
                let token = self.peek_span();
                if !self.depth_error() {
                    self.diagnostics.push(Diagnostic::error_code(
                        Some(self.file.clone()), token, "E_CONDITION_EXPR",
                        format!("expected an expression in the `{keyword}` condition; found {}", self.peek().describe()),
                    ));
                }
                // Keep the closing parenthesis/body opener for its owner.
                // Invalid trees never enter checking or execution.
                return Expr {
                    id: self.alloc_id(),
                    kind: ExprKind::Int(0),
                    span: Span { start: token.start, end: token.start },
                };
            }
        }
        let token = self.advance();
        let span = token.span;
        match token.kind {
            TokenKind::Int(v) => Expr {
                id: self.alloc_id(),
                kind: ExprKind::Int(v),
                span,
            },
            TokenKind::WideInt(v) => Expr {
                id: self.alloc_id(),
                kind: ExprKind::WideInt(v),
                span,
            },
            TokenKind::Float(v) => Expr {
                id: self.alloc_id(),
                kind: ExprKind::Float(v),
                span,
            },
            TokenKind::True | TokenKind::False => Expr {
                id: self.alloc_id(),
                kind: ExprKind::Bool(matches!(token.kind, TokenKind::True)),
                span,
            },
            TokenKind::Ident(name) => Expr {
                id: self.alloc_id(),
                kind: ExprKind::Ident(name),
                span,
            },
            TokenKind::Str(parts) => {
                let mut segments = Vec::new();
                for part in parts {
                    match part {
                        StrPart::Text(text) => segments.push(StrSeg::Text(text)),
                        StrPart::Expr(raw, expr_span) => {
                            if let Some(expr) = self.parse_interpolation(&raw, expr_span) {
                                segments.push(StrSeg::Expr(expr));
                            }
                        }
                    }
                }
                Expr {
                    id: self.parent_id(span, segments.iter().filter_map(|part| match part {
                        StrSeg::Expr(e) => Some(e),
                        StrSeg::Text(_) => None,
                    })),
                    kind: ExprKind::Str(segments),
                    span,
                }
            }
            TokenKind::BytesLit(text) => Expr {
                id: self.alloc_id(),
                kind: ExprKind::BytesLit(text.into_bytes()),
                span,
            },
            TokenKind::LParen => {
                let expr = self.parse_expression();
                self.expect(&TokenKind::RParen, "expected `)` after expression");
                expr
            }
            TokenKind::LBracket => {
                let mut items = Vec::new();
                if !self.at(&TokenKind::RBracket) {
                    loop {
                        items.push(self.parse_expression());
                        if self.eat(&TokenKind::Comma).is_none() {
                            break;
                        }
                        if self.at(&TokenKind::RBracket) {
                            break;
                        }
                    }
                }
                let end = self
                    .expect(&TokenKind::RBracket, "expected `]` after array literal")
                    .span;
                Expr {
                    id: self.parent_id(span.join(end), &items),
                    kind: ExprKind::Array(items),
                    span: span.join(end),
                }
            }
            TokenKind::New => {
                let (module, name) = self.parse_path();
                let type_args = self.parse_type_arguments();
                self.expect(&TokenKind::LBrace, "expected `{` after struct name");
                let mut fields = Vec::new();
                while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                    let (fname, _) = self.expect_ident("field name");
                    self.expect(&TokenKind::Colon, "expected `:` after field name");
                    let value = self.parse_expression();
                    fields.push((fname, value));
                    if self.eat(&TokenKind::Comma).is_none() {
                        break;
                    }
                }
                let end = self
                    .expect(&TokenKind::RBrace, "expected `}` after struct literal")
                    .span;
                Expr {
                    id: self.parent_id(span.join(end), fields.iter().map(|(_, v)| v)),
                    kind: ExprKind::StructLit {
                        module,
                        name,
                        type_args,
                        fields,
                    },
                    span: span.join(end),
                }
            }
            other => {
                self.error(
                    span,
                    format!("expected an expression, found {}", other.describe()),
                );
                Expr {
                    id: self.alloc_id(),
                    kind: ExprKind::Int(0),
                    span,
                }
            }
        }
    }

    fn parse_path(&mut self) -> (Option<String>, String) {
        let (first, _) = self.expect_ident("type name");
        if self.eat(&TokenKind::Dot).is_some() {
            let (second, _) = self.expect_ident("type name");
            (Some(first), second)
        } else {
            (None, first)
        }
    }

    fn parse_interpolation(&mut self, raw: &str, span: Span) -> Option<Expr> {
        let (tokens, mut diags) =
            lexer::lex_range(self.file.clone(), span.start as usize, span.end as usize);
        let mut sub = Parser::new(self.file.clone(), tokens);
        sub.next_id = self.next_id;
        sub.depth = self.depth;
        sub.heights = std::mem::take(&mut self.heights);
        sub.diagnostics.append(&mut diags);
        let expr = sub.parse_expression();
        if !sub.at_eof() {
            sub.error(
                sub.peek_span(),
                "unexpected tokens after interpolation expression",
            );
        }
        self.next_id = sub.next_id;
        if sub.depth_error() {
            self.pos = self.tokens.len() - 1;
        }
        self.heights = sub.heights;
        self.diagnostics.extend(sub.diagnostics);
        if raw.trim().is_empty() {
            None
        } else {
            Some(expr)
        }
    }

    fn binary(&mut self, op: BinOp, left: Expr, right: Expr) -> Expr {
        let span = left.span.join(right.span);
        Expr {
            id: self.parent_id(span, [&left, &right]),
            kind: ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            span,
        }
    }
}

/// The first '(' must pair with the last ')', not merely enclose the left
/// operand of e.g. (a) && (b). Comments and strings are not delimiters.
fn fully_parenthesized(tokens: &[Token]) -> bool {
    let [open, inner @ .., close] = tokens else {
        return false;
    };
    if open.kind != TokenKind::LParen || close.kind != TokenKind::RParen {
        return false;
    }
    let mut depth = 0;
    for token in inner {
        match token.kind {
            TokenKind::LParen => depth += 1,
            TokenKind::RParen if depth == 0 => return false,
            TokenKind::RParen => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

fn token_span_stmt(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Let { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::If { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Break(span)
        | Stmt::Continue(span)
        | Stmt::Return { span, .. }
        | Stmt::Spawn { span, .. } => *span,
        Stmt::Expr(e) => e.span,
        Stmt::Block(b) => b.span,
    }
}
